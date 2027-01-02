const {chromium}=require('playwright-core');
const assert=require('node:assert/strict');
(async()=>{
  const origin='http://127.0.0.1:'+(process.env.YC_TEST_PORT||'3000');
  const browser=await chromium.launch({channel:'chrome',headless:true});
  try {
    const page=await browser.newPage({baseURL:origin,serviceWorkers:'block'});
    // Reloading every page also revalidates the cookie. Respect the server's
    // 20 auth requests per minute, including the following cold-launch fixture.
    const authRequests=[Date.now(),Date.now()];
    const authFailures=[];
    page.on('response',response=>{
      if(new URL(response.url()).pathname.startsWith('/api/auth/')&&!response.ok())
        authFailures.push(response.status());
    });
    async function paceReload(){
      const oldest=authRequests.at(-12);
      if(oldest) {
        const wait=oldest+61000-Date.now();
        if(wait>0)await new Promise(resolve=>setTimeout(resolve,wait));
      }
    }
    page.setDefaultTimeout(60000);
    const registered=await page.request.post('/api/auth/register',{headers:{Origin:origin},
      data:{email:'vault-'+Date.now()+'@example.test',password:'Local-ci-only-482!',display_name:'Local'}});
    assert(registered.ok());
    const personal=[];
    const me=await page.request.get('/api/auth/me');
    assert(me.ok());
    assert.deepEqual(Object.keys(await me.json()),['user_id']);
    const probes=[
      ['GET','tasks'],['POST','tasks'],['PUT','cash'],['PUT','journal'],['GET','notes'],
      ['GET','intelligence/recommendations'],['GET','environment/weather'],
      // Legacy desktop companion uses a separate WebView profile. Never accept its personal data.
      ['GET','health-logs'],['GET','preferences/targets'],['POST','wellness/events'],
      ['PUT','health-logs/water'],['PUT','mood']
    ];
    for(const [method,path] of probes){
      const response=await page.request.fetch('/api/'+path,{method,headers:{Origin:origin}});
      assert.equal(response.status(),403,path);
      assert.match((await response.json()).error,/authentication-only/);
    }
    page.on('request',req=>{
      const url=new URL(req.url());
      if(url.pathname.startsWith('/api/auth/'))authRequests.push(Date.now());
      if(url.origin!==origin || (url.pathname.startsWith('/api/')&&!url.pathname.startsWith('/api/auth/')))
        personal.push(url.origin===origin?url.pathname.split('/')[2]:'external');
    });
    const pass='test-only-local-phrase-26';
    const input=page.getByLabel('Vault passphrase (separate from login)',{exact:true});
    const click=name=>page.getByRole('button',{name,exact:true}).click();
    const documentResponse=await page.goto('/Today.rs');
    assert.match(documentResponse.headers()['content-security-policy'], /img-src 'self' data:;/);
    assert.equal(await page.locator('meta[name=yc-storage]').getAttribute('content'),'local');
    await input.fill(pass);
    // Fail precisely the 96-bit Web Crypto request, without reading random key material.
    await page.evaluate(()=>{
      const generate=Crypto.prototype.getRandomValues;
      Crypto.prototype.getRandomValues=function(buffer){
        if(buffer.byteLength===12){
          Crypto.prototype.getRandomValues=generate;
          throw new DOMException('Synthetic entropy failure','OperationError');
        }
        return generate.call(this,buffer);
      };
    });
    await click('Create local vault');
    await page.getByText(/CSPRNG failed/).waitFor();
    assert(await page.evaluate(async()=>{
      const db=await new Promise((resolve,reject)=>{
        const req=indexedDB.open('yearcraft-vault-v1');
        req.onsuccess=()=>resolve(req.result);
        req.onerror=()=>reject(req.error);
      });
      const tx=db.transaction(['headers','records']);
      const headers=tx.objectStore('headers').count(),records=tx.objectStore('records').count();
      return new Promise((resolve,reject)=>{
        tx.oncomplete=()=>{db.close();resolve(headers.result===0&&records.result===0);};
        tx.onabort=()=>reject(tx.error);
      });
    }));
    await input.fill(pass);
    await click('Create local vault');
    const recovery=await page.locator('.yc-custom-upload-box code').innerText();
    await click('I have saved it');
    const title='Synthetic record '+Date.now();
    await page.getByLabel('New task',{exact:true}).fill(title);
    await click('Add task');
    await page.getByRole('checkbox',{name:title,exact:true}).waitFor();
    await page.reload();
    await input.fill(pass);
    await click('Unlock vault');
    await page.getByRole('checkbox',{name:title,exact:true}).waitFor();
    await page.goto('/Settings.rs');
    await input.fill(pass);
    await click('Unlock vault');
    await page.getByRole('link',{name:'Data & Account',exact:true}).click();
    assert.equal(await page.locator('a[href="/api/account/export"]').count(),0);
    await page.getByText('Rotate passphrase, backup & local wipe',{exact:true}).click();
    const download=page.waitForEvent('download');
    await click('Export encrypted backup');
    const archive=page.getByLabel('Encrypted backup JSON');
    await require('./until.cjs')(page,()=>Array.from(document.querySelectorAll('textarea')).some(t=>t.value.includes('yearcraft-vault-backup-v1')));
    const copy=await archive.inputValue();
    const file=await download;
    assert.equal(file.suggestedFilename(),'yearcraft-encrypted-backup.json');
    assert(require('node:fs').readFileSync(await file.path(),'utf8')===copy);
    assert(!copy.includes(title)&&!copy.includes(recovery));
    const {header,envelope}=JSON.parse(copy);
    assert.notDeepEqual(header.wrapped_dek_passphrase.salt,header.wrapped_dek_recovery.salt);
    await click('Export encrypted backup');
    await require('./until.cjs')(page,old=>Array.from(document.querySelectorAll('textarea')).some(t=>{
      if(!t.value.includes('yearcraft-vault-backup-v1'))return false;
      return JSON.parse(t.value).envelope.nonce.join(',')!==old;
    }),envelope.nonce.join(','));
    const sample=[header.wrapped_dek_passphrase.nonce,header.wrapped_dek_recovery.nonce,
      envelope.nonce,JSON.parse(await archive.inputValue()).envelope.nonce];
    assert(sample.every(n=>n.length===12&&n.some(b=>b!==0)));
    assert.equal(new Set(sample.map(n=>n.join(','))).size,sample.length);
    const snapshot=()=>page.evaluate(async owner=>ycVault(owner,ycVaultEpoch(),JSON.stringify({mode:'snapshot'})),header.user_id);
    const beforeRestore=await snapshot();
    assert(Object.keys(JSON.parse(beforeRestore).rows).length>=2);
    const future=JSON.parse(copy);
    future.header.schema_version++;
    await archive.fill(JSON.stringify(future));
    await input.fill(pass);
    await click('Restore from JSON');
    await page.getByText('Invalid backup version or settings',{exact:true}).waitFor();
    assert(await snapshot()===beforeRestore,'Unsupported version must not replace the vault');
    await archive.fill(copy);
    await input.fill(pass);
    await page.evaluate(()=>{
      const put=IDBObjectStore.prototype.put;
      let writes=0;
      IDBObjectStore.prototype.put=function(...args){
        const request=put.apply(this,args);
        if(this.name==='records' && ++writes===2){
          IDBObjectStore.prototype.put=put;
          request.addEventListener('success',()=>this.transaction.abort(),{once:true});
        }
        return request;
      };
    });
    page.once('dialog',dialog=>dialog.accept());
    await click('Restore from JSON');
    await page.getByText('Storage transaction failed',{exact:true}).waitFor();
    assert(await snapshot()===beforeRestore,'An interrupted replacement must roll back header, revision and records');
    console.log('Unsupported version and aborted encrypted replacement preserved the original vault');
    await page.goto('about:blank');
    const cdp=await page.context().newCDPSession(page);
    await cdp.send('Storage.clearDataForOrigin',{origin,storageTypes:'indexeddb'});
    await page.goto('/Today.rs');
    await page.getByText('Rotate passphrase, backup & local wipe',{exact:true}).click();
    await archive.fill(copy);
    await page.getByLabel('Restore using a recovery key').check();
    const credential=page.getByLabel('Backup recovery key');
    await credential.fill('incorrect-recovery-key');
    await click('Restore from JSON');
    await page.getByText(/Backup or credential invalid/).waitFor();
    await credential.fill(recovery);
    page.once('dialog',dialog=>dialog.accept());
    await click('Restore from JSON');
    await page.getByRole('button',{name:'Unlock vault',exact:true}).waitFor();
    await input.fill(pass);
    await click('Unlock vault');
    await page.getByRole('checkbox',{name:title,exact:true}).waitFor();
    console.log('Recovered an authenticated account archive after IndexedDB loss');
    for(const route of ['Home','Focus','Insights','Calendar','Health','Goals','Finances','Library','Content','Vision-Board','Year-In-Dots','Monthly-Reset','Today']){
      await paceReload();
      await page.goto('/'+route+'.rs');
      await input.fill(pass);
      await click('Unlock vault');
      await input.waitFor({state:'hidden'});
      await page.locator('main.yc-workspace').getByRole('heading').first().waitFor();
      await page.waitForLoadState('networkidle');
      if(route==='Vision-Board'){
        await click('+ Add card');
        await page.getByPlaceholder('e.g. Morning runs by the sea').fill('Device only');
        await page.getByLabel('Image from device (optional)').setInputFiles('crates/server/assets/icons/icon-192.png');
        await click('Pin to board');
        const image=page.getByRole('img',{name:'Device only',exact:true});
        assert(await image.evaluate(async el=>{await el.decode();return el.naturalWidth>0 && el.src.startsWith('data:image/');}));
      }
      if(route==='Monthly-Reset'){
        await page.getByText('Habit Check-ins',{exact:true}).waitFor();
        const wins=page.getByLabel('Monthly wins',{exact:true});
        for(const text of ['Private reflection','Edited private reflection']){
          await wins.fill(text);
          await click('Save reflection');
          await page.locator('li').getByText(text,{exact:true}).waitFor();
        }
        await paceReload();
        await page.reload();
        await input.fill(pass);
        await click('Unlock vault');
        await page.locator('[aria-label="Monthly wins"]:enabled').waitFor();
        assert.equal(await wins.inputValue(),'Edited private reflection');
      }
      assert.deepEqual(personal,[],route+' must not contact external or personal APIs');
      console.log('Authenticated local route',route);
    }
    await page.getByRole('checkbox',{name:title,exact:true}).waitFor();
    const encrypted=await page.evaluate(async title=>{
      const db=await new Promise(resolve=>{const r=indexedDB.open('yearcraft-vault-v1');r.onsuccess=()=>resolve(r.result)});
      const tx=db.transaction('records','readwrite');
      const rows=tx.objectStore('records');
      const request=rows.openCursor();
      let safe=true,found=false;
      request.onsuccess=()=>{
        const cursor=request.result;
        if(!cursor)return;
        if(cursor.value.includes(title))safe=false;
        if(cursor.key.includes('|tasks|')){
          found=true;
          const row=JSON.parse(cursor.value);
          row.ciphertext[0]^=1;
          cursor.update(JSON.stringify(row));
        }
        cursor.continue();
      };
      return new Promise(resolve=>{tx.oncomplete=()=>{db.close();resolve(found&&safe)}});
    },title);
    assert(encrypted);
    await paceReload();
    await page.reload();
    await input.fill(pass);
    await click('Unlock vault');
    await page.getByText(/Record authentication failed/).first().waitFor();
    assert.deepEqual(personal,[]);
    assert.deepEqual(authFailures,[]);
  }finally{await browser.close();}
})().catch(e=>{console.error(e.message);process.exitCode=1});
