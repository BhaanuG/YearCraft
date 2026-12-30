// Run only against the disposable CI server. No application logic lives here.
const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');

(async () => {
  const origin = 'http://127.0.0.1:3000';
  const browser = await chromium.launch({ channel: 'chrome', headless: true });
  try {
    const page = await browser.newPage({ baseURL: origin, viewport: {width:390,height:844} });
    page.setDefaultTimeout(45000);
    page.on('pageerror', e => console.error(e.message));
    page.on('response', r => { if (r.status() >= 400) console.error(r.status(), new URL(r.url()).pathname); });
    const post = async (path,data) => {
      const response = await page.request.post(path,{data,headers:{Origin:origin}});
      assert(response.ok(),path+' returned '+response.status());
    };
    await post('/api/auth/register',{email:'insights-'+Date.now()+'@example.com',password:'Yearcraft-test-82!',display_name:'Reviewer'});
    const tasks=async()=>(await (await page.request.get('/api/tasks')).json()).map(t=>t.title);
    const deadline=new Date(Date.now()+4*86400000).toISOString().slice(0,10);
    await page.goto('/Goals',{waitUntil:'domcontentloaded'});
    await page.getByLabel('Goal title').fill('Study');
    await page.getByLabel('Deadline (optional)').fill(deadline);
    await page.getByRole('button',{name:'Add goal',exact:true}).click();
    await page.getByText('Due '+deadline,{exact:true}).waitFor();
    await page.goto('/Insights',{waitUntil:'domcontentloaded'});
    try {
      await page.getByText('Why this suggestion?',{exact:true}).click();
      await page.getByText('Create next-step task',{exact:true}).click();
      await page.getByLabel('Next step',{exact:true}).fill('Read chapter one');
      const decide = async label => {
        const result = page.waitForResponse(r => r.url().endsWith('/api/intelligence/feedback') && r.request().method()==='PUT');
        await page.getByRole('button',{name:label,exact:true}).click();
        assert.equal((await result).status(),200);
      };
      await decide('Confirm task');
      assert.deepEqual(await tasks(),['Read chapter one']);
      await page.getByText(/modified.*Study/).click();
      await page.getByText('Undo change',{exact:true}).click();
      await decide('Confirm undo');
      assert.deepEqual(await tasks(),[]);
      await page.getByText(/undone.*Study/).waitFor();
      await page.reload({waitUntil:'domcontentloaded'});
      await page.getByText('Create next-step task',{exact:true}).waitFor();
      await page.setViewportSize({width:1280,height:800});
      await page.getByRole('combobox',{name:'Area'}).selectOption({label:'Habits'});
      await page.getByText('No current suggestions match this view.').waitFor();
      await page.getByRole('combobox',{name:'Area'}).selectOption({label:'Goals'});
      const get = async path => {
        const res = await page.request.get(path);
        assert.equal(res.status(),200,path);
        return res.json();
      };
      await page.getByText('Create next-step task',{exact:true}).click();
      await page.getByLabel('Next step',{exact:true}).fill('Finish first chapter');
      await decide('Add as goal milestone instead');
      assert.equal((await get('/api/goals'))[0].milestones[0].title,'Finish first chapter');
      await page.locator('summary').filter({hasText:/modified.*Study/}).click();
      await page.getByText('Undo change',{exact:true}).click();
      await decide('Confirm undo');
      assert.deepEqual((await get('/api/goals'))[0].milestones,[]);
      await page.getByText('Create next-step task',{exact:true}).waitFor();
      await decide('Dismiss');
      await page.getByText(/dismissed.*Study/).waitFor();
      const prefs=await (await page.request.get('/api/intelligence/preferences')).json();
      const revoke=await page.request.put('/api/intelligence/preferences',{headers:{Origin:origin},data:{...prefs,goals_enabled:false}});
      assert.equal(revoke.status(),200);
      const history=await (await page.request.get('/api/intelligence/history')).json();
      assert.deepEqual(history.history,[]);

      await post('/api/tasks',{title:'Overdue',due_date:'2020-01-01'});
      for (const name of ['Walk','Stretch','Read']) await post('/api/habits',{name});
      const plan=await page.request.put('/api/finances/savings-goals',{
        headers:{Origin:origin},data:{title:'Laptop',target_amount:'80000',current_amount:'32000',target_date:deadline}
      });
      assert.equal(plan.status(),200);
      await page.reload({waitUntil:'domcontentloaded'});
      const action=async (area,prompt,value,confirm) => {
        await page.getByRole('combobox',{name:'Area'}).selectOption({label:area});
        const summary=page.locator('summary').filter({hasText:prompt});
        await summary.click();
        await summary.locator('..').locator('input').fill(value);
        await decide(confirm);
        await page.locator('summary').filter({hasText:/modified/}).first().waitFor();
      };
      await action('Schedule','Add an all-day reminder',deadline,'Confirm reminder');
      assert.equal((await get('/api/calendar/events'))[0].event_date,deadline);
      await action('Habits','Reduce the weekly target','3','Confirm weekly target');
      assert.equal((await get('/api/habits')).filter(h=>h.target_per_week===3).length,1);
      const later=new Date(Date.now()+40*86400000).toISOString().slice(0,10);
      await action('Finances','Choose a later savings deadline',later,'Confirm new deadline');
      assert.equal((await get('/api/finances/savings-goals'))[0].target_date,later);
      const exported=await get('/api/account/export');
      assert.deepEqual(exported.intelligence.history.filter(r=>r.operation).map(r=>r.operation).sort(),['deadline','event','routine']);
      await page.goto('/Today',{waitUntil:'domcontentloaded'});
      await page.getByText('Working hours & estimates',{exact:true}).click();
      const planning=async label=>{
        const response=page.waitForResponse(r=>r.url().endsWith('/api/planning') && r.request().method()==='PUT');
        await page.getByRole('button',{name:label,exact:true}).click();
        assert.equal((await response).status(),200);
      };
      await page.getByText('Overdue',{exact:true}).and(page.locator('summary')).click();
      await page.getByLabel('Total minutes').fill('45');
      await planning('Save estimate');
      await page.getByLabel('Weekdays',{exact:true}).fill('1234567');
      await planning('Save hours');
      await page.getByText('Remove availability',{exact:true}).waitFor();
      const [entry]=(await get('/api/planning')).tasks;
      assert.equal(entry.estimate_minutes,45);
      const cycle=await page.request.put('/api/planning',{headers:{Origin:origin},data:{task:{...entry,prerequisite:entry.id}}});
      assert.equal(cycle.status(),400);
      await page.goto('/Insights',{waitUntil:'domcontentloaded'});
      await page.getByText('Choose a calendar block',{exact:true}).click();
      await decide('Schedule 45 min');
      const block=(await get('/api/calendar/events')).find(e=>e.title==='Overdue');
      assert(block.start_time && block.end_time && !block.all_day);
      await page.goto('/Finances',{waitUntil:'domcontentloaded'});
      await page.getByText('Cash plan & upcoming payments',{exact:true}).click();
      await page.getByLabel('Name or budget category').fill('Checking');
      await page.getByLabel('Plan amount').fill('500.01');
      await page.getByLabel('Keep in reserve').fill('100');
      await page.getByRole('button',{name:'Confirm cash entry'}).click();
      await page.getByText('Cash plan saved.',{exact:true}).waitFor();
      const cash=await get('/api/cash');
      const contribution={id:require('node:crypto').randomUUID(),goal:cash.goals[0].id,account:cash.accounts[0].id,amount:'400.01'};
      const record=data=>page.request.put('/api/cash',{headers:{Origin:origin},data:{contribution:data}});
      const receipts=await Promise.all([record(contribution),record(contribution)]);
      assert(receipts.every(r=>r.ok()));
      assert.equal(Number((await get('/api/cash')).accounts[0].balance),100);
      assert.equal((await record({...contribution,id:require('node:crypto').randomUUID()})).status(),400);
      assert.equal(Number((await get('/api/cash')).goals[0].current_amount),Number(cash.goals[0].current_amount)+400.01);
      const consent=data=>page.request.put('/api/intelligence/preferences',{headers:{Origin:origin},data});
      assert.equal((await consent({...prefs,goals_enabled:true})).status(),200);
      await page.setViewportSize({width:390,height:844});
      await page.goto('/Goals',{waitUntil:'domcontentloaded'});
      await page.getByText('Plan connections',{exact:true}).click();
      await page.getByLabel('Project name').fill('Study group');
      await page.getByLabel('Overdue',{exact:true}).check();
      await page.getByLabel('Funding goal').selectOption(cash.goals[0].id);
      await page.getByRole('button',{name:'Save connections'}).click();
      await page.getByText(/Connections saved/).waitFor();
      const links=await get('/api/goal-links');
      assert.deepEqual(links.plans[0].tasks,[entry.id]);
      assert.equal(links.plans[0].savings,cash.goals[0].id);
      const invalid=await page.request.put('/api/goal-links',{headers:{Origin:origin},data:{...links.plans[0],tasks:[entry.id,entry.id]}});
      assert.equal(invalid.status(),400);
      const other=await browser.newPage({baseURL:origin});
      const headers={Origin:origin};
      const registered=await other.request.post('/api/auth/register',{headers,data:{
        email:'isolation-'+Date.now()+'@example.com',password:'Yearcraft-test-82!',display_name:'Other'
      }});
      assert(registered.ok());
      assert.equal((await other.request.put('/api/goal-links',{headers,data:links.plans[0]})).status(),400);
      assert.equal((await other.request.put('/api/cash',{headers,data:{contribution}})).status(),400);
      assert.equal((await other.request.delete('/api/account',{headers})).status(),200);
      await other.close();
      await post('/api/tasks',{title:'Competing deadline',due_date:deadline});
      const rival=(await get('/api/planning')).tasks.find(t=>t.id!==entry.id);
      const estimate=await page.request.put('/api/planning',{headers,data:{task:{...rival,estimate_minutes:90}}});
      assert.equal(estimate.status(),200);
      await page.goto('/Insights',{waitUntil:'domcontentloaded'});
      await page.getByText('Plan for Study',{exact:true}).first().waitFor();
      assert((await page.getByText(/Other work due by then needs at least 90 minutes/).count())>0);
      assert.equal((await consent({...prefs,finance_enabled:false})).status(),200);
      assert(!JSON.stringify(await get('/api/intelligence/history')).includes('left to fund'));
      const removed=await page.request.delete('/api/account',{headers:{Origin:origin}});
      assert.equal(removed.status(),200);
      assert.equal((await page.request.get('/api/intelligence/history')).status(),401);
    } catch (error) {
      console.error((await page.locator('body').innerText()).slice(-1400));
      throw error;
    }
  } finally {
    await browser.close();
  }
})().catch(e => {console.error(e);process.exitCode=1;});
