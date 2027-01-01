// Two separate Chrome launches, with the auth-only server stopped between phases.
const {chromium}=require('playwright-core');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const crypto=require('node:crypto');

(async()=>{
  const phase=process.argv[2];
  assert(['online','offline'].includes(phase));
  const root=process.env.YC_COLD_PROFILE;
  const origin='http://127.0.0.1:'+(process.env.YC_TEST_PORT||'3000');
  if(phase==='online')fs.mkdirSync(root);
  const context=await chromium.launchPersistentContext(path.join(root,'chrome'),{
    channel:'chrome',headless:true,offline:phase==='offline'
  });
  try {
    const page=await context.newPage();
    page.setDefaultTimeout(90000);
    const pass='synthetic-archive-only-27482';
    const input=page.getByLabel('Vault passphrase (separate from login)',{exact:true});
    const click=name=>page.getByRole('button',{name,exact:true}).click();
    const title='Authenticated offline fixture';
    const add=async name=>{
      await page.getByLabel('New task',{exact:true}).fill(name);
      await click('Add task');
      await page.getByRole('checkbox',{name,exact:true}).waitFor();
    };
    if(phase==='online'){
      const res=await context.request.post(origin+'/api/auth/register',{headers:{Origin:origin},
        data:{email:'vault-'+crypto.randomUUID()+'@example.test',password:'Synthetic-ci-2384!'}});
      assert(res.ok());
      await page.goto(origin+'/Today.rs');
      await input.fill(pass);
      await click('Create local vault');
      await click('I have saved it');
      await add(title);
      await page.waitForFunction(async()=>!!(await caches.match('/vault-shell.html')));
      await page.evaluate(async()=>{await navigator.serviceWorker.ready;});
      // Revoke the server session without changing the local encrypted vault.
      assert((await context.request.post(origin+'/api/auth/logout',{headers:{Origin:origin}})).ok());
      assert.equal((await context.request.get(origin+'/api/auth/me')).status(),401);
    }else{
      for(const first of [true,false]){
        const response=await page.goto(origin+'/Today.rs');
        assert(response.fromServiceWorker());
        await page.getByRole('button',{name:/Vault ending/}).click();
        await input.fill(pass);
        await click('Unlock vault');
        await page.getByRole('checkbox',{name:title,exact:true}).waitFor();
        if(first)await add('Saved without server');
        else await page.getByRole('checkbox',{name:'Saved without server',exact:true}).waitFor();
      }
      const privateCache=await page.evaluate(async()=>{
        for(const key of await caches.keys()){
          for(const req of await (await caches.open(key)).keys()){
            if(new URL(req.url).pathname.startsWith('/api/'))return true;
          }
        }
        return false;
      });
      assert.equal(privateCache,false);
    }
    console.log('Authenticated vault cold launch phase passed',phase);
  }finally{await context.close();}
})().catch(e=>{console.error(e.message);process.exitCode=1});
