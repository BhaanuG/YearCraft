// Poll from the runner. Playwright's waitForFunction compiles a predicate
// string inside the page, which can violate the production CSP.
const {setTimeout: delay}=require('node:timers/promises');
module.exports=async function until(page,predicate,arg){
  const end=Date.now()+30000;
  do {
    if(await page.evaluate(predicate,arg))return;
    await delay(100);
  } while(Date.now()<end);
  throw new Error('Browser condition timed out after 30 seconds');
};
