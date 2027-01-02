const {chromium} = require('playwright-core');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

(async () => {
  // This branch ships the browser vault only. The legacy desktop origin has no bridge.
  const desktop = JSON.parse(fs.readFileSync('desktop/src-tauri/tauri.conf.json','utf8'));
  assert.equal(desktop.bundle.active,false,'Do not package the legacy companion as a local-first client');
  assert.equal(desktop.build.frontendDist,'../src');
  const profile = fs.mkdtempSync(path.join(process.env.RUNNER_TEMP || require('node:os').tmpdir(), 'yc-vault-'));
  const launch = () => chromium.launchPersistentContext(profile,{channel:'chrome',headless:true});
  let context = await launch();
  async function tab() {
    const page = await context.newPage();
    await page.route('http://127.0.0.1:3000/vault-test',route=>route.fulfill({contentType:'text/html',body:'<!doctype html>'}));
    await page.goto('http://127.0.0.1:3000/vault-test');
    await page.addScriptTag({path:'crates/web/src/vault_idb.js'});
    return page;
  }
  const run = (page,owner,cmd={mode:'snapshot'})=>page.evaluate(async ([id,command])=>
    JSON.parse(await ycVault(id,ycVaultEpoch(),JSON.stringify(command))),[owner,cmd]);
  try {
    const a=await tab(), b=await tab();
    const key='one|tasks|1';
    const init={mode:'commit',expected:null,revision:null,header:'wrapped',rows:{[key]:'cipher1'}};
    await run(a,'one',init);
    await require('./until.cjs')(b,()=>ycVaultEpoch()>0);
    const before=await run(a,'one');
    const write={mode:'commit',expected:before.header,revision:before.revision,rows:{[key]:'cipher2'}};
    const results=await Promise.allSettled([run(a,'one',write),run(b,'one',write)]);
    assert.equal(results.filter(r=>r.status==='fulfilled').length,1);
    assert.deepEqual((await run(b,'two')).rows,{});
    await assert.rejects(run(a,'two',init));
    assert.equal((await run(a,'two')).header,null);
    const saved=await run(a,'one');
    await a.evaluate(()=>{
      const put=IDBObjectStore.prototype.put;
      IDBObjectStore.prototype.put=function(value,key){
        if(this.name==='records') throw new DOMException('full','QuotaExceededError');
        return put.call(this,value,key);
      };
    });
    await assert.rejects(run(a,'one',{...write,replace:true,header:'new',revision:saved.revision}));
    assert.deepEqual(await run(a,'one'),saved);
    const old=await b.evaluate(()=>ycVaultEpoch());
    await a.evaluate(()=>{const now=Date.now();Date.now=()=>now+901000;ycVaultEpoch();});
    await require('./until.cjs')(b,n=>ycVaultEpoch()>n,old);
    await assert.rejects(b.evaluate(n=>ycVault('one',n,'{"mode":"snapshot"}'),old));
    await context.close();
    context=await launch();
    const reopened=await tab();
    assert.deepEqual(await run(reopened,'one'),saved);
    assert.equal(saved.rows[key],'cipher2');
    await run(reopened,'one',{...init,replace:true,expected:saved.header,revision:saved.revision});
    assert.equal((await run(reopened,'one')).rows[key],'cipher1');
    await offlinePicker(context,run,async()=>{
      await context.close();
      context=await launch();
      await context.setOffline(true);
      return context.newPage();
    });
    console.log('IndexedDB restart, isolation, race, abort, lock and replacement passed');
  } finally {
    await context.close();
  }
})().catch(error=>{console.error(error);process.exitCode=1;});

async function offlinePicker(context,run,restart) {
  const pkg=process.env.YC_VAULT_PKG;
  const assets=new Map();
  if(pkg) {
    for(const [name,type] of [['yearcraft-web.js','text/javascript'],['yearcraft-web_bg.wasm','application/wasm']]) {
      const file=path.join(pkg,name);
      assets.set('/pkg/'+name,[type,fs.readFileSync(fs.existsSync(file)?file:file.replace('_bg.wasm','.wasm'))]);
    }
  }
  const worker=fs.readFileSync('crates/server/src/main.rs','utf8')
    .split('let sw = r##"')[1].split('"##')[0].replace('const LOCAL_MODE = false;', 'const LOCAL_MODE = true;');
  const server=require('node:http').createServer((req,res)=>{
    if(assets.has(req.url)){
      const [type,body]=assets.get(req.url);
      res.setHeader('Content-Type',type);
      return res.end(body);
    }
    res.setHeader('Content-Type',req.url.endsWith('.js')?'text/javascript':'text/html');
    if(req.url==='/sw.js') return res.end(worker);
    if(req.url==='/vault-idb.js') return res.end(fs.readFileSync('crates/web/src/vault_idb.js'));
    if(req.url==='/vault-shell.html') return res.end(fs.readFileSync('crates/web/src/local_shell.html'));
    res.end(req.url==='/api/tasks'?'private fixture':'');
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  try {
    const origin='http://127.0.0.1:'+server.address().port;
    const page=await context.newPage();
    await page.goto(origin);
    await page.addScriptTag({url:'/vault-idb.js'});
    const owner='aaaaaaaa-bbbb-cccc-dddd-eeee11112222';
    if(!pkg) await run(page,owner,{mode:'commit',expected:null,revision:null,header:'wrapped',rows:{}});
    await page.evaluate(async()=>{await navigator.serviceWorker.register('/sw.js');await navigator.serviceWorker.ready;});
    await page.reload();
    assert.equal(await page.evaluate(async()=>(await fetch('/api/tasks')).text()),'private fixture');
    assert.equal(await page.evaluate(async()=>!!await caches.match('/api/tasks')),false);
    const pass='synthetic-only-903455';
    const unlock=async(p,action)=>{
      await p.getByLabel('Vault passphrase (separate from login)',{exact:true}).fill(pass);
      await p.getByRole('button',{name:action,exact:true}).click();
    };
    if(pkg){
      // Seed only the account identifier. The app creates its own encrypted header and keys.
      await page.goto(origin+'/Today.rs');
      await page.addScriptTag({url:'/vault-idb.js'});
      await page.evaluate(async id=>{
        document.head.innerHTML='<meta name="yc-storage" content="local">';
        document.documentElement.dataset.offlineVault=id;
        const app=await import('/pkg/yearcraft-web.js');
        await app.default();
        app.open_offline();
      },owner);
      await unlock(page,'Create local vault');
      await page.getByRole('button',{name:'I have saved it'}).click();
      await page.getByLabel('New task',{exact:true}).waitFor();
    }
    server.close();
    server.closeAllConnections();
    await context.setOffline(true);
    await page.goto(origin+'/Today.rs');
    await page.getByRole('button',{name:'Vault ending 11112222'}).waitFor({timeout:5000});
    assert.equal(await page.evaluate(()=>fetch('/api/tasks').then(()=>true,()=>false)),false);
    if(pkg){
      const title='Offline restart fixture';
      const open=async p=>{
        await p.getByRole('button',{name:'Vault ending 11112222'}).click();
        await unlock(p,'Unlock vault');
      };
      await open(page);
      await page.getByLabel('New task',{exact:true}).fill(title);
      await page.getByRole('button',{name:'Add task',exact:true}).click();
      await page.getByRole('checkbox',{name:title,exact:true}).waitFor();
      const finance=async p=>{
        await p.goto(origin+'/Finances.rs');
        await open(p);
        return p.locator('form.yc-fin-tx-form');
      };
      const form=await finance(page);
      await form.getByLabel('Category').fill('Offline groceries');
      await form.getByLabel('Amount').fill('41.25');
      await form.getByLabel('Type').selectOption('expense');
      await form.getByRole('button',{name:'Add',exact:true}).click();
      await page.getByText('Offline groceries',{exact:true}).first().waitFor();
      const fresh=await restart();
      await fresh.goto(origin+'/Today.rs');
      await open(fresh);
      await fresh.getByRole('checkbox',{name:title,exact:true}).waitFor();
      await finance(fresh);
      await fresh.getByText('Offline groceries',{exact:true}).first().waitFor();
      await fresh.locator('.yc-kpi-value.yc-amount-out').filter({hasText:'41.25'}).first().waitFor();
      console.log('WASM vault offline task and expense survived Chrome restart');
    }
    console.log('Offline vault picker and private API exclusion passed');
  } finally {
    if(context.pages().length) await context.setOffline(false);
    if(server.listening) server.close();
  }
}
