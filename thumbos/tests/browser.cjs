// Optional acceptance test. Supply playwright-core through NODE_PATH.
const {chromium}=require('playwright-core');
const assert=require('node:assert/strict');
const {spawn}=require('node:child_process');
const fs=require('node:fs');
const path=require('node:path');
const os=require('node:os');
const {once}=require('node:events');
(async()=>{
  const tmp=fs.mkdtempSync(path.join(os.tmpdir(),'shoji-'));
  const sim=spawn(path.resolve(process.env.CARGO_TARGET_DIR||'target/desktop','debug/thumbos-sim'),[],{
    windowsHide:true,env:{...process.env,THUMBOS_HOME:path.join(tmp,'drive'),SHOJI_PORT:'0'}});
  let browser;
  try {
    const data=await Promise.race([once(sim.stdout,'data'),once(sim,'exit').then(()=>{throw Error('Simulator exited')})]);
    const url=data[0].toString().match(/http:\/\/127\.0\.0\.1:\d+\//)[0];
    browser=await chromium.launch({headless:true});
    const page=await browser.newPage();
    page.setDefaultTimeout(5000);
    const errors=[];
    page.on('pageerror',e=>errors.push(e.message));
    const click=name=>page.getByRole('button',{name,exact:true}).click();
    const item=name=>page.getByRole('cell',{name,exact:true});
    await page.goto(url);
    await item('Welcome.txt').waitFor();
    if(process.env.SHOJI_CAPTURE)await page.screenshot({path:'.local/web.png'});
    await item('Welcome.txt').click();
    await page.locator('#query').fill('draft');
    const styles=page.locator('#style');
    for(const value of ['1','2','311','95','web']){
      await styles.selectOption(value);
      if(value==='1'||value==='2'){
        const pathbar=await page.locator('#crumbs').boundingBox();
        assert.ok(pathbar.width>1000);
      }
      assert.equal(await page.locator('#query').inputValue(),'draft');
      assert.ok(await page.locator('tr.selected').isVisible());
      assert.ok(await page.getByRole('button',{name:'Export'}).isEnabled());
      if(process.env.SHOJI_CAPTURE)await page.screenshot({path:'.local/web-'+value+'.png'});
      await page.setViewportSize({width:390,height:844});
      assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),value);
      await page.setViewportSize({width:1280,height:720});
    }
    await page.locator('#query').clear();
    await styles.selectOption('311');
    await page.reload();
    await item('Welcome.txt').waitFor();
    assert.equal(await styles.inputValue(),'311');
    await styles.selectOption('web');
    await item('Welcome.txt').dblclick();
    await page.getByText(/Welcome to thumbOS/).waitFor();
    await click('Close');
    page.once('dialog',d=>d.accept('Scratch'));
    await click('New folder');
    await item('Scratch').dblclick();
    await page.getByText('Empty folder').waitFor();
    const buffer=Buffer.alloc(123456,217);
    await page.locator('#picker').setInputFiles({name:'long.bin',mimeType:'application/octet-stream',buffer});
    await item('long.bin').click();
    const downloaded=page.waitForEvent('download');
    await click('Export');
    assert.deepEqual(fs.readFileSync(await (await downloaded).path()),buffer);
    await click('Write protect');
    await page.getByText('Read only',{exact:true}).waitFor();
    assert.ok(await page.getByRole('button',{name:'Import'}).isDisabled());
    await click('Allow writes');
    await click('Eject SSD');
    await click('Mount SSD');
    await item('Scratch').waitFor();
    await page.setViewportSize({width:390,height:844});
    if(process.env.SHOJI_CAPTURE)await page.screenshot({path:'.local/phone.png',fullPage:true});
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    assert.deepEqual(errors,[]);
    console.log('Browser passed: preview, mkdir, navigate, import/export, write protection, eject/mount, mobile width.');
  }finally{
    if(browser)await browser.close();
    if(sim.exitCode===null){sim.kill();await once(sim,'exit')}
    fs.rmSync(tmp,{recursive:true,force:true});
  }
})().catch(e=>{console.error(e);process.exitCode=1});
