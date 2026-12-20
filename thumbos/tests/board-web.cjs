// Requires an active P4 bridge, the SD sample from board.cjs and playwright-core.
const {chromium}=require('playwright-core');
const assert=require('node:assert/strict');
(async()=>{
  const browser=await chromium.launch({headless:true});
  try {
    const page=await browser.newPage({viewport:{width:1140,height:680}});
    page.setDefaultTimeout(6500);
    const errors=[];
    page.on('pageerror',e=>errors.push(e.message));
    await page.goto('http://127.0.0.1:'+(process.env.BOARD_PORT||3111)+'/');
    assert.equal(await page.locator('html').getAttribute('data-device'),'p4');
    if(process.argv.includes('--copy-check')){
      // storage.cjs --copy has already populated both roots. A second copy must be refused.
      await page.getByRole('cell',{name:'Shoji sample.txt',exact:true}).click();
      await page.getByRole('button',{name:'Copy to D:',exact:true}).click();
      await page.locator('#status').filter({hasText:'already exists'}).waitFor();
      assert.ok(!await page.locator('#copyDialog').isVisible());
    }
    await page.locator('#drive button').filter({hasText:/SD card/}).click();
    await page.getByRole('cell',{name:'Shoji SD sample.txt'}).waitFor();
    assert.equal(await page.locator('#volume').textContent(),'P4 SD card');
    await page.getByRole('button',{name:'Scan usage'}).click();
    await page.locator('#scan').filter({hasText:'bytes'}).waitFor();
    if(process.env.SHOJI_CAPTURE)await page.screenshot({path:'.local/p4-sd.png'});
    for(const style of ['1','2','311','95','web']){
      await page.selectOption('#style',style);
      assert.ok(await page.getByRole('button',{name:'SD card (D:)',exact:true}).isVisible());
    }
    await page.getByRole('button',{name:'Internal flash (S:)'}).click();
    await page.locator('#volume').filter({hasText:'P4 internal flash'}).waitFor();
    await page.getByRole('cell',{name:'Shoji sample.txt'}).waitFor();
    assert.equal(await page.locator('#volume').textContent(),'P4 internal flash');
    assert.deepEqual(errors,[]);
    console.log('P4 web passed: SD selection, usage, all styles, flash selection');
  }finally{await browser.close();}
})().catch(err=>{console.error(err);process.exitCode=1;});
