const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');
(async()=>{
  const browser=await chromium.launch({channel:'chrome',headless:true});
  try{
    const page=await browser.newPage();
    await page.route('http://127.0.0.1:3000/dialog-test/**',route=>{
      const name=new URL(route.request().url()).pathname.split('/').pop();
      if(['dialog.js','dialog_bg.wasm'].includes(name))return route.fulfill({path:'target/dialog-test/'+name,contentType:name.endsWith('.js')?'text/javascript':'application/wasm'});
      return route.fulfill({contentType:'text/html',body:`<!doctype html><html lang="en"><head><link rel="stylesheet" href="/pkg/yearcraft-web.css"></head><body><script type="module">import init,{mount_dialog} from './dialog.js';await init();mount_dialog()</script></body></html>`});
    });
    await page.goto('http://127.0.0.1:3000/dialog-test/');
    const button=name=>page.getByRole('button',{name,exact:true});
    const focused=async el=>assert(await el.evaluate(node=>document.activeElement===node));
    const key=k=>page.keyboard.press(k);
    for(const width of [390,1280]){
      await page.setViewportSize({width,height:844});
      await button('Open account').focus();
      await key('Enter');
      await page.getByRole('dialog',{name:'Sign in to YearCraft'}).waitFor();
      await focused(page.getByLabel('Email address'));
      await button('Close').focus();
      await key('Shift+Tab');
      await focused(button('Continue'));
      await key('Tab');
      await focused(button('Close'));
      await key('Escape');
      await page.getByRole('dialog').waitFor({state:'detached'});
      await focused(button('Open account'));
    }
  }finally{await browser.close();}
})().catch(e=>{console.error(e.message);process.exitCode=1});
