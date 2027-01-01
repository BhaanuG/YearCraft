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
    const book='Offline reading fixture';
    const event='Offline calendar fixture';
    const pages=page.getByLabel('Pages read',{exact:true});
    const savedBook=page.locator('.yc-book-card').filter({hasText:book});
    const remove=page.getByRole('button',{name:'Delete '+event,exact:true});
    const open=async route=>{
      const response=await page.goto(origin+'/'+route+'.rs');
      if(phase==='offline'){
        assert(response.fromServiceWorker());
        await page.getByRole('button',{name:/Vault ending/}).click();
      }
      await input.fill(pass);
      await click('Unlock vault');
      await input.waitFor({state:'hidden'});
    };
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
      await open('Library');
      await page.getByLabel('Book title',{exact:true}).fill(book);
      await page.getByLabel('Total pages',{exact:true}).fill('240');
      await pages.fill('12');
      await click('Add to shelf');
      await savedBook.waitFor();
      await open('Calendar');
      await page.getByPlaceholder('Event title...').fill(event);
      await click('Save event');
      await remove.waitFor();
      await require('./until.cjs')(page,async()=>!!(await caches.match('/vault-shell.html')));
      await page.evaluate(async()=>{await navigator.serviceWorker.ready;});
      // Revoke the server session without changing the local encrypted vault.
      assert((await context.request.post(origin+'/api/auth/logout',{headers:{Origin:origin}})).ok());
      assert.equal((await context.request.get(origin+'/api/auth/me')).status(),401);
    }else{
      for(const first of [true,false]){
        await open('Today');
        await page.getByRole('checkbox',{name:title,exact:true}).waitFor();
        if(first)await add('Saved without server');
        else await page.getByRole('checkbox',{name:'Saved without server',exact:true}).waitFor();
      }
      await open('Library');
      await savedBook.click();
      assert.equal(await pages.inputValue(),'12');
      await pages.fill('48');
      await click('Save progress');
      await savedBook.locator('progress[value="48"]').waitFor();
      await open('Library');
      await savedBook.click();
      assert.equal(await pages.inputValue(),'48');
      await open('Calendar');
      await remove.click();
      await remove.waitFor({state:'detached'});
      await page.getByPlaceholder('Event title...').fill('Saved offline event');
      await click('Save event');
      const replacement=page.getByRole('button',{name:'Delete Saved offline event',exact:true});
      await replacement.waitFor();
      await open('Calendar');
      await replacement.waitFor();
      assert.equal(await remove.count(),0);
      console.log('Offline book progress and calendar replacement passed');
      await open('Goals');
      await page.getByLabel('Goal title',{exact:true}).fill('Finish course');
      await click('Add goal');
      const goal=page.getByRole('link',{name:'Finish course',exact:true});
      await goal.waitFor();
      await click('+10%');
      await page.getByText('10%',{exact:true}).first().waitFor();
      await page.locator('summary').filter({hasText:/^Projects$/}).click();
      await page.getByLabel('Project title',{exact:true}).fill('Offline coursework');
      await click('Save project');
      await page.getByRole('button',{name:'Edit project Offline coursework'}).waitFor();
      await open('Goals');
      await goal.waitFor();
      await page.getByText('10%',{exact:true}).first().waitFor();
      await page.getByText('Learning and career',{exact:true}).click();
      const recordName=page.getByLabel('Course, credential or role and employer');
      for(const [kind,record,step] of [['Course','Rust foundations','Enrolled'],['Internship','Design office','Interview']]){
        await page.getByLabel('Record type',{exact:true}).selectOption(kind);
        await recordName.fill(record);
        await page.getByLabel('Related goal',{exact:true}).selectOption({label:'Finish course'});
        await page.getByLabel('Related project',{exact:true}).selectOption({label:'Offline coursework'});
        await page.getByLabel('Stage',{exact:true}).selectOption(step);
        await click('Save step');
        if(step==='Interview'){
          await page.getByText('Choose a stage and add a date for scheduled steps.',{exact:true}).first().waitFor();
          await page.getByLabel('Task date',{exact:true}).fill('2030-02-15');
          await page.getByLabel('Reminder time',{exact:true}).fill('10:30');
          await click('Save step, task and reminder');
        }
        await page.getByRole('button',{name:'Update '+record,exact:true}).waitFor();
      }
      await open('Goals');
      await page.getByText('Learning and career',{exact:true}).click();
      await page.locator('article').filter({hasText:'Rust foundations'}).filter({hasText:'Enrolled'}).first().waitFor();
      await page.locator('article').filter({hasText:'Design office'}).filter({hasText:'Reminder 2030-02-15 10:30'}).first().waitFor();
      console.log('Offline goal, project, course and internship steps passed');
      await open('Health');
      const meal=page.getByLabel('Meal or grocery item');
      await meal.fill('Test oats');
      await meal.press('Enter');
      await page.getByRole('checkbox',{name:'Test oats'}).click();
      await page.getByText('Meal updated.',{exact:true}).first().waitFor();
      await open('Health');
      const logged=page.getByRole('checkbox',{name:'Test oats'});
      await logged.waitFor();
      assert(await logged.isChecked());
      await open('Year-In-Dots');
      const firstDay=page.locator('button.yc-dot-cell').first();
      await firstDay.click();
      await click('Good');
      await page.getByText(/Mood updated for/).first().waitFor();
      await open('Year-In-Dots');
      await page.locator('button.yc-dot-cell[aria-label$="Good"]').waitFor();
      await open('Today');
      const habit=page.getByPlaceholder('New daily habit...');
      await habit.fill('Offline walk');
      await habit.press('Enter');
      await click('Skip today');
      await page.getByRole('button',{name:'Undo skip'}).waitFor();
      const journal=page.getByLabel('Journal text',{exact:true});
      await journal.fill('Private test reflection');
      await click('Save entry');
      await page.getByText('Saved',{exact:true}).first().waitFor();
      await page.getByText('Private notes',{exact:true}).click();
      await click('Open notes');
      await click('New note');
      await page.getByLabel('Note title',{exact:true}).fill('Reading notes');
      await page.getByLabel('Note text',{exact:true}).fill('Local fixture only');
      await page.getByLabel('Note goal',{exact:true}).selectOption({label:'Finish course'});
      await click('Save note');
      await page.getByText('Note saved.',{exact:true}).waitFor();
      await open('Today');
      await click('Undo skip');
      await page.getByRole('button',{name:'Skip today'}).waitFor();
      await page.locator('[aria-label="Journal text"]:enabled').waitFor();
      assert.equal(await journal.inputValue(),'Private test reflection');
      await page.getByText('Private notes',{exact:true}).click();
      await click('Open notes');
      await page.getByLabel('Search private notes',{exact:true}).fill('Reading');
      await click('Search all notes');
      await page.getByRole('button',{name:/Reading notes/}).click();
      assert.equal(await page.getByLabel('Note text',{exact:true}).inputValue(),'Local fixture only');
      console.log('Offline health, mood, intentional skip, journal and linked note passed');
      await open('Vision-Board');
      await click('+ Add card');
      await page.getByPlaceholder('e.g. Morning runs by the sea').fill('Local image');
      await page.getByLabel('Image from device (optional)').setInputFiles('crates/server/assets/icons/icon-192.png');
      await click('Pin to board');
      const image=page.getByRole('img',{name:'Local image',exact:true});
      await image.waitFor();
      await open('Vision-Board');
      await image.waitFor();
      assert(await image.evaluate(async el=>{await el.decode();return el.naturalWidth>0 && el.src.startsWith('data:image/');}));
      console.log('Encrypted local vision image reopened without a server');
      await open('Settings');
      await page.getByRole('link',{name:'Data & Account',exact:true}).click();
      await page.getByText('Rotate passphrase, backup & local wipe',{exact:true}).click();
      const downloaded=page.waitForEvent('download');
      await click('Export encrypted backup');
      const archive=fs.readFileSync(await (await downloaded).path(),'utf8');
      for(const value of [title,event,book,'Reading notes','Private test reflection','Offline walk','Test oats','Design office','Local image']){
        assert(!archive.includes(value));
      }
      const backup=page.getByLabel('Encrypted backup JSON');
      const damaged=JSON.parse(archive);
      damaged.envelope.ciphertext[0]^=1;
      await input.fill(pass);
      await backup.fill(JSON.stringify(damaged));
      await click('Restore from JSON');
      await page.getByText(/Backup or credential invalid/).waitFor();
      await backup.fill(archive);
      await input.fill(pass);
      page.once('dialog',dialog=>dialog.accept());
      await click('Restore from JSON');
      await page.getByRole('button',{name:'Unlock vault',exact:true}).waitFor();
      await open('Library');
      await savedBook.click();
      assert.equal(await pages.inputValue(),'48');
      console.log('Multi-collection offline replacement and corrupted archive rejection passed');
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
