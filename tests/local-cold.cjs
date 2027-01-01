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
    const unexpected=[];
    context.on('request',request=>{
      const u=new URL(request.url());
      if(!['http:','https:'].includes(u.protocol))return;
      if(u.origin!==origin || request.method()!=='GET' ||
         (u.pathname.startsWith('/api/')&&u.pathname!=='/api/auth/me')){
        unexpected.push(request.resourceType());
      }
    });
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
    const cash=async()=>{
      await open('Finances');
      await page.getByText('Cash plan & upcoming payments',{exact:true}).click();
    };
    const entry=async(type,name,amount,expected)=>{
      await page.getByLabel('Entry type').selectOption(type);
      if(typeof name==='string'){
        await page.getByLabel('Name or budget category').fill(name);
        if(type==='account')await page.getByLabel('Keep in reserve').fill('5');
        if(type==='goal')await page.getByLabel('First payment or target date').fill('2035-10-31');
      }else{
        await page.getByLabel('From account').selectOption({label:name[0]});
        await page.getByLabel('Destination').selectOption({label:name[1]});
      }
      await page.getByLabel('Plan amount').fill(amount);
      await click('Confirm cash entry');
      await page.getByText(expected).first().waitFor({timeout:15000});
    };
    const verifyCash=async()=>{
      await cash();
      await page.getByText(/^Tracked net balance.*133\.33$/).waitFor();
      await page.getByText(/Repayment .*Wallet.*Bicycle/).waitFor();
      await page.getByText(/Transfer .*Wallet.*Checking/).waitFor();
      await page.getByText(/20\.01 of .*80\.00/).waitFor();
      await page.getByText(/0\.00 of .*70\.00 this month/).waitFor();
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
      await add('Collect samples');
      await page.getByText('Working hours & estimates',{exact:true}).click();
      await page.locator('summary').filter({hasText:'Collect samples'}).click();
      const estimate=page.locator('form').filter({has:page.getByRole('button',{name:'Save estimate'})}).filter({visible:true});
      await estimate.getByLabel('Total minutes').fill('45');
      await estimate.getByLabel('Requires').selectOption({label:title});
      await click('Save estimate');
      await page.getByText('Plan saved. Review your next block in Insights.',{exact:true}).waitFor();
      await page.getByLabel('New task',{exact:true}).fill('Review garden every Monday');
      await click('Add task');
      await page.getByRole('checkbox',{name:'Review garden',exact:true}).waitFor();
      await cash();
      await entry('account','Checking','95',/95\.00 .*reserve/);
      await entry('account','Checking','100',/100\.00 .*reserve/);
      await entry('account','Wallet','45.67',/45\.67 .*reserve/);
      await entry('debt','Bicycle','12.34',/Bicycle .*12\.34 owed/);
      await page.getByText(/^Tracked net balance.*133\.33$/).waitFor();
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
      const row=page.locator('.yc-task-row').filter({hasText:'Collect samples'});
      await page.getByText('Working hours & estimates',{exact:true}).click();
      await page.locator('summary').filter({hasText:'Collect samples'}).click();
      const estimate=page.locator('form').filter({has:page.getByRole('button',{name:'Save estimate'})}).filter({visible:true});
      assert.equal(await estimate.getByLabel('Total minutes').inputValue(),'45');
      assert.equal(await estimate.locator('select option:checked').last().innerText(),title);
      await click('Save hours');
      await page.getByText('Plan saved. Review your next block in Insights.',{exact:true}).waitFor();
      await page.getByText('Working hours & estimates',{exact:true}).click();
      await row.getByLabel('Delete task').click();
      await row.getByText('Undo',{exact:true}).click();
      await page.getByText('Organize tasks',{exact:true}).click();
      for(const name of [title,'Collect samples'])await page.getByLabel('Select '+name,{exact:true}).check();
      await page.getByLabel('Change field').selectOption({label:'Tags'});
      await page.getByLabel(/Replace tags/).fill('Garden, GARDEN, spring');
      await click('Apply to selected');
      await page.getByText('Tasks updated.',{exact:true}).waitFor();
      await open('Today');
      await row.getByText(/#garden.*#spring/).waitFor();
      assert.equal(await page.locator('.yc-task-row').filter({hasText:'#garden'}).count(),2);
      await page.getByRole('checkbox',{name:'Review garden',exact:true}).check();
      await page.getByLabel('Task view').selectOption('Upcoming');
      await page.locator('.yc-task-row').filter({hasText:'Review garden'}).first().waitFor();
      console.log('Offline task deletion cancellation, bulk tags and recurrence passed');
      await cash();
      await entry('transfer',['Wallet','Checking'],'10.01',/Transfer .*Wallet.*Checking/);
      await entry('repayment',['Wallet','Bicycle'],'12.34',/Repayment .*Wallet.*Bicycle/);
      await entry('budget','Books','70',/0\.00 of .*70\.00 this month/);
      await entry('goal','Reading fund','80',/0\.00 of .*80\.00/);
      await entry('contribution',['Checking','Reading fund'],'20.01',/20\.01 of .*80\.00/);
      await verifyCash();
      console.log('Offline account, budget, transfer, repayment and savings reconciliation passed');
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
      await page.getByLabel('Deadline (optional)').fill(new Date(Date.now()+4*86400000).toISOString().slice(0,10));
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
      await open('Insights');
      await page.getByText('Compare time plans',{exact:true}).click();
      await page.getByText(/All open work has 45 estimated minutes left/).waitFor();
      await page.getByLabel('Work to compare').selectOption({label:'Project · Offline coursework'});
      await page.getByText(/Offline coursework has one task without an estimate/).waitFor();
      await page.getByText('Create next-step task',{exact:true}).click();
      await page.getByLabel('Next step',{exact:true}).fill('Read chapter one');
      await click('Confirm task');
      await page.getByText(/modified.*Finish course/).first().waitFor();
      await open('Today');
      const nextStep=page.getByRole('checkbox',{name:'Read chapter one',exact:true});
      await nextStep.waitFor();
      await open('Insights');
      await page.locator('summary').filter({hasText:/modified.*Finish course/}).click();
      await page.getByText('Undo change',{exact:true}).click();
      await click('Confirm undo');
      await page.locator('summary').filter({hasText:/undone.*Finish course/}).waitFor();
      await open('Insights');
      await page.getByText('Create next-step task',{exact:true}).waitFor();
      await open('Today');
      await page.getByLabel('Task view').selectOption('All');
      const interview=page.locator('.yc-task-row').filter({hasText:'Interview · Design office'});
      await interview.getByLabel('Delete task').click();
      await interview.getByText('Delete permanently',{exact:true}).click();
      await interview.waitFor({state:'detached'});
      assert.equal(await nextStep.count(),0);
      await open('Goals');
      await page.getByText('Learning and career',{exact:true}).click();
      await page.locator('article').filter({hasText:'Design office'}).filter({hasText:'Reminder 2030-02-15 10:30'}).first().waitFor();
      console.log('Interview history and separate calendar reminder survived task deletion');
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
      await habit.fill('Offline reading');
      await habit.press('Enter');
      const measured=page.locator('.yc-task-row').filter({hasText:'Offline reading'});
      await measured.locator('summary').click();
      await measured.getByLabel('Routine name').fill('Morning');
      await measured.getByLabel('Order in routine').fill('1');
      await measured.getByLabel('Target in seven days').fill('3');
      await measured.getByLabel('Daily quantity (optional)').fill('20');
      await measured.getByLabel('Unit (such as pages)').fill('pages');
      await measured.getByText('Save routine',{exact:true}).click();
      for(const [previous,total] of [[0,12],[12,20]]){
        await measured.getByText(previous+' / 20 pages',{exact:true}).click();
        await measured.getByLabel("Today's total").fill(String(total));
        await measured.getByText('Save total',{exact:true}).click();
        await measured.getByText(total+' / 20 pages',{exact:true}).waitFor();
      }
      await page.locator('[aria-label="Journal text"]:enabled').waitFor();
      assert.equal(await journal.inputValue(),'Private test reflection');
      await page.getByText('Private notes',{exact:true}).click();
      await click('Open notes');
      await page.getByLabel('Search private notes',{exact:true}).fill('Reading');
      await click('Search all notes');
      await page.getByRole('button',{name:/Reading notes/}).click();
      assert.equal(await page.getByLabel('Note text',{exact:true}).inputValue(),'Local fixture only');
      await page.getByLabel('Note text',{exact:true}).fill('Second private revision');
      await click('Save note');
      await page.getByText('Note saved.',{exact:true}).waitFor();
      await page.getByRole('button',{name:/Reading notes/}).click();
      await click('Earlier note revisions');
      await page.getByText('Revision 1 · Reading notes',{exact:true}).click();
      await click('Load revision 1 into editor');
      assert.equal(await page.getByLabel('Note text',{exact:true}).inputValue(),'Local fixture only');
      await click('Save note');
      await page.getByText('Note saved.',{exact:true}).waitFor();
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
      for(const value of [title,event,book,'Reading notes','Private test reflection','Offline walk','Test oats','Design office','Local image','Reading fund','Bicycle','Collect samples']){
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
      await verifyCash();
      await open('Today');
      await measured.getByText('20 / 20 pages',{exact:true}).waitFor();
      await page.getByText('Private notes',{exact:true}).click();
      await click('Open notes');
      await page.getByRole('button',{name:/Reading notes/}).click();
      assert.equal(await page.getByLabel('Note text',{exact:true}).inputValue(),'Local fixture only');
      assert.equal(await page.getByLabel('Note goal',{exact:true}).locator('option:checked').innerText(),'Finish course');
      await click('Earlier note revisions');
      await page.getByText('Revision 2 · Reading notes',{exact:true}).click();
      await page.getByText('Second private revision',{exact:true}).waitFor();
      await open('Insights');
      await page.getByText('Prediction accuracy & evidence',{exact:true}).click();
      await page.getByText('savings-pace-v1',{exact:true}).waitFor();
      await page.getByText(/Evaluated: 0 · Pending: 1 · Expired: 0/).waitFor();
      await open('Library');
      await savedBook.click();
      assert.equal(await pages.inputValue(),'48');
      console.log('Multi-collection offline replacement and corrupted archive rejection passed');
      await open('Focus');
      await click('Start session');
      await page.getByRole('button',{name:'Pause',exact:true}).waitFor();
      // Exercise real timestamps across unlocks, including the vault inactivity clock.
      await new Promise(resolve=>setTimeout(resolve,61000));
      await click('Pause');
      const resume=page.getByRole('button',{name:'Resume',exact:true});
      const failure=page.getByText(/Timer checkpoint failed/);
      await resume.or(failure).waitFor();
      assert.equal(await failure.count(),0,'Pause checkpoint failed');
      await resume.waitFor();
      await open('Focus');
      await click('Resume');
      await page.getByRole('button',{name:'Pause',exact:true}).waitFor();
      await click('Finish & log');
      await page.getByText(/1 min · 1 pauses/).waitFor();
      await open('Focus');
      await page.getByText('1 logged',{exact:true}).waitFor();
      await page.getByText(/1 min · 1 pauses/).waitFor();
      console.log('Offline pause, encrypted timer recovery and session persistence passed');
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
    assert.deepEqual(unexpected,[],'No external, personal API or mutation requests from the app');
    console.log('Authenticated vault cold launch phase passed',phase);
  }finally{await context.close();}
})().catch(e=>{console.error(e.message);process.exitCode=1});
