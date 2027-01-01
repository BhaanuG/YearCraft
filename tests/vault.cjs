const {chromium} = require('playwright-core');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

(async () => {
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
    await b.waitForFunction(()=>ycVaultEpoch()>0);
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
    await b.waitForFunction(n=>ycVaultEpoch()>n,old);
    await assert.rejects(b.evaluate(n=>ycVault('one',n,'{"mode":"snapshot"}'),old));
    await context.close();
    context=await launch();
    const reopened=await tab();
    assert.deepEqual(await run(reopened,'one'),saved);
    assert.equal(saved.rows[key],'cipher2');
    await run(reopened,'one',{...init,replace:true,expected:saved.header,revision:saved.revision});
    assert.equal((await run(reopened,'one')).rows[key],'cipher1');
    await offlinePicker(context,run);
    console.log('IndexedDB restart, isolation, race, abort, lock and replacement passed');
  } finally {
    await context.close();
  }
})().catch(error=>{console.error(error);process.exitCode=1;});

async function offlinePicker(context,run) {
  const worker=fs.readFileSync('crates/server/src/main.rs','utf8')
    .split('let sw = r##"')[1].split('"##')[0].replace('const LOCAL_MODE = false;', 'const LOCAL_MODE = true;');
  const server=require('node:http').createServer((req,res)=>{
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
    await run(page,'aaaaaaaa-bbbb-cccc-dddd-eeee11112222',
      {mode:'commit',expected:null,revision:null,header:'wrapped',rows:{}});
    await page.evaluate(async()=>{await navigator.serviceWorker.register('/sw.js');await navigator.serviceWorker.ready;});
    await page.reload();
    assert.equal(await page.evaluate(async()=>(await fetch('/api/tasks')).text()),'private fixture');
    assert.equal(await page.evaluate(async()=>!!await caches.match('/api/tasks')),false);
    server.close();
    server.closeAllConnections();
    await context.setOffline(true);
    await page.goto(origin+'/Today.rs');
    await page.getByRole('button',{name:'Vault ending 11112222'}).waitFor({timeout:5000});
    assert.equal(await page.evaluate(()=>fetch('/api/tasks').then(()=>true,()=>false)),false);
    console.log('Offline vault picker and private API exclusion passed');
  } finally {
    await context.setOffline(false);
    if(server.listening) server.close();
  }
}
