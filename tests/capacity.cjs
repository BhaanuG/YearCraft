// Disposable loopback CI only. No real sessions or external destinations.
const assert=require('node:assert/strict');
const {execFileSync}=require('node:child_process');
const fs=require('node:fs');
assert.equal(process.env.GITHUB_ACTIONS,'true');
assert.equal(process.env.DATABASE_URL,'postgres://postgres:local_ci@localhost/postgres');
function sql(input){
  return execFileSync('psql',['-XqAt','-v','ON_ERROR_STOP=1',process.env.DATABASE_URL],{input,encoding:'utf8'}).trim();
}
async function benchmark(){
  const users=sql(`
    BEGIN;
    CREATE TEMP TABLE bench AS SELECT gen_random_uuid() id,encode(gen_random_bytes(32),'hex') token FROM generate_series(1,500);
    INSERT INTO users(id,email,password_hash) SELECT id,id::text||'@example.test','disabled' FROM bench;
    INSERT INTO user_preferences(user_id) SELECT id FROM bench;
    INSERT INTO sessions(user_id,token_hash,expires_at) SELECT id,encode(digest(token,'sha256'),'hex'),now()+interval '10 minutes' FROM bench;
    INSERT INTO tasks(user_id,title,due_date) SELECT id,'Plan '||n,current_date+n FROM bench CROSS JOIN generate_series(1,20) n;
    COMMIT;
    SELECT id,token FROM bench;
  `).split('\n').map(s=>s.split('|'));
  assert.equal(users.length,500);
  const stat=()=>fs.readFileSync('/proc/'+process.argv[2]+'/stat','utf8').split(' ');
  const ticks=()=>stat().slice(13,15).reduce((n,v)=>n+Number(v),0);
  const hz=Number(execFileSync('getconf',['CLK_TCK']));
  for(const count of [10,50,100,500]){
    const times=[];
    let errors=0;
    const cpu=ticks(),start=performance.now();
    for(let round=0;round<3;round++)await Promise.all(users.slice(0,count).map(async ([id,token])=>{
      const t=performance.now();
      try{
        const r=await fetch('http://127.0.0.1:3000/api/tasks',{headers:{Cookie:'yc_session='+token},redirect:'error',signal:AbortSignal.timeout(15000)});
        if(!r.ok)throw Error();
        const data=await r.json();
        if(data.length!==20||data.some(row=>row.user_id!==id))throw Error();
      }catch{errors++}
      times.push(performance.now()-t);
    }));
    times.sort((a,b)=>a-b);
    const ms=performance.now()-start;
    const rss=fs.readFileSync('/proc/'+process.argv[2]+'/status','utf8').match(/VmRSS:\s+(\d+)/)[1];
    console.log('P4',JSON.stringify({count,requests:times.length,errors,p50:Math.round(times[Math.ceil(times.length*.5)-1]),p95:Math.round(times[Math.ceil(times.length*.95)-1]),rps:Math.round(times.length*1000/ms),cpuMs:Math.round((ticks()-cpu)*1000/hz),rssKiB:Number(rss),connections:Number(sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid()"))}));
    assert.equal(errors,0);
  }
  const origin='http://127.0.0.1:3000';
  const start=performance.now(),cpu=ticks(),latency=[];
  const date=new Date().toISOString().slice(0,10);
  let cycles=0;
  await Promise.all(users.slice(0,12).map(async ([owner,token])=>{
    const request=async(path,method='GET',data)=>{
      const t=performance.now();
      const r=await fetch(origin+'/api/'+path,{method,headers:{Cookie:'yc_session='+token,Origin:origin,'Content-Type':'application/json'},
        body:JSON.stringify(data),redirect:'error',signal:AbortSignal.timeout(15000)});
      const body=await r.text();
      latency.push(performance.now()-t);
      assert(r.ok,method+' '+path.split('/')[0]+' returned '+r.status);
      return body?JSON.parse(body):null;
    };
    const habit=await request('habits','POST',{name:'Read'});
    let round=0;
    while(performance.now()-start<60000){
      const title='Session '+(++round);
      const task=await request('tasks','POST',{title,due_date:date});
      assert.equal(task.user_id,owner);
      await request('tasks/'+task.id,'PATCH',{completed:true});
      await request('calendar/events','POST',{title,event_date:date,start_time:'08:30:00',category:'reminder'});
      await request('finances/transactions','POST',{amount:'5.21',category:'Lunch',is_income:false,occurred_on:date});
      await request('habits/'+habit.id+'/toggle','PUT',{logged_on:date,completed:round%2===1});
      await request('health-logs/water','PUT',{logged_on:date,water_glasses:round%10});
      const note={id:require('node:crypto').randomUUID(),title,body:'Synthetic recovery',collection:'CI',pinned:false,favorite:false,archived:false,revision:0};
      for(let i=0;i<2;i++)assert.equal(await request('notes','PUT',[owner,note]),1);
      const book=await request('notes');
      assert.equal(book.owner,owner);
      assert.equal(book.notes.filter(n=>n.id===note.id).length,1);
      await request('dashboard');
      assert(Array.isArray(await request('intelligence/recommendations')));
      cycles++;
      await new Promise(resolve=>setTimeout(resolve,1500));
    }
  }));
  latency.sort((a,b)=>a-b);
  const ms=performance.now()-start;
  const rss=fs.readFileSync('/proc/'+process.argv[2]+'/status','utf8').match(/VmRSS:\s+(\d+)/)[1];
  console.log('Mixed',JSON.stringify({cycles,requests:latency.length,ms:Math.round(ms),p50:Math.round(latency[Math.floor(latency.length/2)]),
    p95:Math.round(latency[Math.ceil(.95*latency.length)-1]),cpuMs:Math.round((ticks()-cpu)*1000/hz),rssKiB:Number(rss)}));
}
benchmark().catch(e=>{console.error(e.message);process.exitCode=1});
