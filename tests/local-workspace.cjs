const {chromium}=require('playwright-core');
const assert=require('node:assert/strict');
(async()=>{
  const origin='http://127.0.0.1:'+(process.env.YC_TEST_PORT||'3000');
  const browser=await chromium.launch({channel:'chrome',headless:true});
  try {
    const page=await browser.newPage({baseURL:origin,serviceWorkers:'block'});
    page.setDefaultTimeout(60000);
    const registered=await page.request.post('/api/auth/register',{headers:{Origin:origin},
      data:{email:'vault-'+Date.now()+'@example.test',password:'Local-ci-only-482!',display_name:'Local'}});
    assert(registered.ok());
    const personal=[];
    const me=await page.request.get('/api/auth/me');
    assert(me.ok());
    assert.deepEqual(Object.keys(await me.json()),['user_id']);
    for(const [method,path] of [['GET','tasks'],['POST','tasks'],['PUT','cash'],['PUT','journal'],['GET','notes'],['GET','intelligence/recommendations'],['GET','environment/weather']]){
      const response=await page.request.fetch('/api/'+path,{method,headers:{Origin:origin}});
      assert.equal(response.status(),403,path);
      assert.match((await response.json()).error,/authentication-only/);
    }
    page.on('request',req=>{
      const url=new URL(req.url());
      if(url.origin!==origin || (url.pathname.startsWith('/api/')&&!url.pathname.startsWith('/api/auth/')))
        personal.push(url.origin===origin?url.pathname.split('/')[2]:'external');
    });
    const pass='test-only-local-phrase-26';
    const input=page.getByLabel('Vault passphrase (separate from login)',{exact:true});
    const click=name=>page.getByRole('button',{name,exact:true}).click();
    await page.goto('/Today.rs');
    assert.equal(await page.locator('meta[name=yc-storage]').getAttribute('content'),'local');
    await input.fill(pass);
    await click('Create local vault');
    await click('I have saved it');
    const title='Synthetic record '+Date.now();
    await page.getByLabel('New task',{exact:true}).fill(title);
    await click('Add task');
    await page.getByRole('checkbox',{name:title,exact:true}).waitFor();
    await page.reload();
    await input.fill(pass);
    await click('Unlock vault');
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
    await page.reload();
    await input.fill(pass);
    await click('Unlock vault');
    await page.getByText(/Record authentication failed/).first().waitFor();
    assert.deepEqual(personal,[]);
  }finally{await browser.close();}
})().catch(e=>{console.error(e.message);process.exitCode=1});
