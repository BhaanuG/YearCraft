const {chromium}=require('playwright-core');
const assert=require('node:assert/strict');
(async()=>{
  const origin='http://127.0.0.1:3000';
  const browser=await chromium.launch({channel:'chrome',headless:true});
  try {
    const page=await browser.newPage({baseURL:origin,serviceWorkers:'block'});
    page.setDefaultTimeout(60000);
    const registered=await page.request.post('/api/auth/register',{headers:{Origin:origin},
      data:{email:'vault-'+Date.now()+'@example.test',password:'Local-ci-only-482!',display_name:'Local'}});
    assert(registered.ok());
    const personal=[];
    // Reuse the CI server's auth session and exercise the local-mode shell.
    await page.route('**/*',async route=>{
      const req=route.request();
      const path=new URL(req.url()).pathname;
      if(path.startsWith('/api/')&&!path.startsWith('/api/auth/')){
        personal.push(path.split('/')[2]);return route.abort();
      }
      if(req.resourceType()!=='document')return route.continue();
      const response=await route.fetch();
      const html=await response.text();
      return route.fulfill({response,body:html.replace('content="server"','content="local"')});
    });
    const pass='test-only-local-phrase-26';
    const input=page.getByLabel('Vault passphrase (separate from login)',{exact:true});
    const click=name=>page.getByRole('button',{name,exact:true}).click();
    await page.goto('/Today.rs');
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
