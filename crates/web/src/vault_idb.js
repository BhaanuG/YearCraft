// Browser primitives only. Rust owns serialization, encryption and validation.
(() => {
  if (window.ycVault) return;
  const pending = new Set();
  const channel = typeof BroadcastChannel === 'function' ? new BroadcastChannel('yc-vault-v1') : null;
  let generation = 0, last = Date.now(), notify;
  const timeout = 15 * 60 * 1000;
  function lock(send) {
    generation++;
    last = Date.now();
    for (const tx of pending) {
      try { tx.abort(); } catch { /* already committed */ }
    }
    if (send) {
      channel?.postMessage('lock');
      if (!channel) {
        try { localStorage.setItem('yc-lock', crypto.randomUUID()); } catch { /* independent idle timers remain */ }
      }
    }
    notify?.();
  }
  function check() {
    const elapsed = Date.now() - last;
    if (elapsed >= timeout || elapsed < 0) lock(true);
    return generation;
  }
  if (channel) channel.onmessage = ({data}) => {
    if (data === 'lock') lock(false);
    if (data === 'activity') { check(); last = Date.now(); }
    if (data === 'change') dispatchEvent(new Event('yc-vault-change'));
  };
  addEventListener('storage', e => { if (e.key === 'yc-lock') lock(false); });
  for (const type of ['keydown','pointerdown','wheel','input']) {
    addEventListener(type, e => {
      if (!e.isTrusted) return;
      check();
      last = Date.now();
      channel?.postMessage('activity');
    }, {capture:true, passive:true});
  }
  addEventListener('pagehide', () => lock(false));
  addEventListener('pageshow', check);
  document.addEventListener('visibilitychange', check);
  setInterval(check, 15000);
  window.ycVaultWatch = callback => { notify = callback; };
  window.ycVaultEpoch = check;
  // Decode and re-encode locally so file metadata and active formats never reach the card.
  window.ycVisionImage = async file => {
    if (file.size > 1572864) throw new Error('Image too large');
    const bytes = new Uint8Array(await file.slice(0,12).arrayBuffer());
    const starts = (...magic) => magic.every((v,i)=>bytes[i]===v);
    if (!starts(0x89,80,78,71,13,10,26,10) && !starts(255,216,255) &&
        !(starts(82,73,70,70) && String.fromCharCode(...bytes.slice(8))==='WEBP'))
      throw new Error('Unsupported image');
    const bitmap = await createImageBitmap(file);
    try {
      const scale=Math.min(1,1200/Math.max(bitmap.width,bitmap.height));
      const canvas=document.createElement('canvas');
      canvas.width=Math.max(1,Math.round(scale*bitmap.width));
      canvas.height=Math.max(1,Math.round(scale*bitmap.height));
      canvas.getContext('2d').drawImage(bitmap,0,0,canvas.width,canvas.height);
      const data=canvas.toDataURL('image/webp',0.85);
      if(data.length>2097152) throw new Error('Image too large');
      return data;
    } finally { bitmap.close(); }
  };
  function download(content,type,filename) {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([content],{type}));
    a.download = filename;
    a.click();
    setTimeout(()=>URL.revokeObjectURL(a.href),1000);
  }
  window.ycLedgerDownload = (csv,calendar=false) => download(csv,
    calendar?'text/calendar;charset=utf-8':'text/csv;charset=utf-8',
    calendar?'yearcraft.ics':'yearcraft-finances.csv');
  window.ycVaultDownload = archive => download(archive,'application/json','yearcraft-encrypted-backup.json');
  window.ycVaultLock = () => lock(true);
  window.ycVault = (owner, epoch, json) => new Promise((resolve,reject) => {
    const command = JSON.parse(json);
    const prefix = owner + '|';
    const range = IDBKeyRange.bound(prefix, owner + '}', false, true);
    const request = indexedDB.open('yearcraft-vault-v1', 1);
    request.onupgradeneeded = () => {
      for (const name of ['headers','records']) {
        if (!request.result.objectStoreNames.contains(name)) request.result.createObjectStore(name);
      }
    };
    request.onerror = () => reject('Storage unavailable');
    request.onsuccess = () => {
      const db = request.result;
      if (check() !== epoch) { db.close(); reject('Session changed'); return; }
      let tx, result, reason = 'Storage transaction failed';
      try {
        const write = command.mode === 'commit';
        tx = db.transaction(['headers','records'],write ? 'readwrite' : 'readonly');
        pending.add(tx);
        tx.onabort = () => { pending.delete(tx); reject(reason); };
        tx.oncomplete = () => {
          pending.delete(tx);
          if (write) {
            channel?.postMessage(command.replace || command.header !== undefined ? 'lock' : 'change');
            dispatchEvent(new Event('yc-vault-change'));
          }
          if (check() === epoch) resolve(JSON.stringify(result));
          else reject('Session changed. Reload before retrying.');
        };
        const headers = tx.objectStore('headers'), records = tx.objectStore('records');
        const current = headers.get(owner), version = headers.get('revision|' + owner);
        version.onsuccess = () => {
          const header = current.result ?? null, revision = version.result ?? null;
          if (!write) {
            result = {header,revision,rows:Object.create(null)};
            if (command.mode === 'snapshot') {
              const cursor = records.openCursor(range);
              cursor.onsuccess = () => {
                const entry = cursor.result;
                if (entry) { result.rows[entry.key] = entry.value; entry.continue(); }
              };
            }
            return;
          }
          if (command.expected !== header || command.revision !== revision) {
            reason = 'Vault changed. Reload before retrying.';
            tx.abort(); return;
          }
          if (command.replace) records.delete(range);
          if (command.header === null) headers.delete(owner);
          else if (command.header !== undefined) headers.put(command.header,owner);
          for (const [key,value] of Object.entries(command.rows)) {
            if (!key.startsWith(prefix)) { tx.abort(); return; }
            if (value === null) records.delete(key);
            else records.put(value,key);
          }
          result = crypto.randomUUID();
          headers.put(result,'revision|' + owner);
        };
      } catch {
        tx?.abort();
        reject(reason);
      } finally { db.close(); }
    };
  });
})();
