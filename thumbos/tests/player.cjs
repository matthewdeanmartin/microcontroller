// Run with Playwright on NODE_PATH. Only synthetic names are eligible for a
// screenshot. Real playback remains headless, muted, and out of the logs.
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const {chromium}=require('playwright-core');
const {spawn}=require('node:child_process');
const {once}=require('node:events');
const fixture=process.argv.includes('--fixture');
const port=process.env.MEDIA_PORT||'13123';
const url='http://127.0.0.1:'+port+'/';
const entries=[
  {name:'City Lights.mp4',id:'ab1',bytes:378873213},
  {name:'Winter at the lake.webm',id:'ab2',bytes:90400878},
  {name:'Railway journey.mp4',id:'ab3',bytes:820430008}
];
async function run(){
  const edge='C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
  const browser=await chromium.launch({headless:true,args:['--mute-audio'],...(fs.existsSync(edge)?{executablePath:edge}:{})});
  let backend,session,title=entries[2].name;
  const restricted=process.argv.includes('--private');
  try{
    const page=await browser.newPage({viewport:{width:1160,height:750}});
    page.setDefaultTimeout(30000);
    const errors=[];
    page.on('pageerror',e=>errors.push(e.name));
    if(fixture){
      await page.route('**/*',route=>{
        const u=route.request().url();
        if(u===url){
          const page=fs.readFileSync(path.resolve('src/player.html'),'utf8');
          return route.fulfill({body:restricted?page.replace('<html lang="en">','<html lang="en" data-private="true">'):page,contentType:'text/html'});
        }
        if(u===url+'api/media')return route.fulfill({json:entries});
        return route.abort();
      });
    }else{
      session=fs.mkdtempSync(path.join(require('node:os').tmpdir(),'shoji-player-'));
      const exe=path.join(session,'shoji-media.exe');
      fs.copyFileSync(path.resolve(process.env.MEDIA_BIN||'target/desktop/debug/shoji-media.exe'),exe);
      backend=spawn(exe,[restricted?'media-serve':'media-serve-public'],{
        windowsHide:true,env:{...process.env,MEDIA_PORT:port},stdio:['ignore','pipe','inherit']
      });
      await Promise.race([once(backend.stdout,'data'),once(backend,'exit').then(()=>{throw Error('Relay did not start')})]);
      assert.equal((await fetch(url+'api/sync/test')).status,403);
      assert.equal((await fetch(url+'api/media',{headers:{Origin:'https://example.org'}})).status,403);
      const list=await (await fetch(url+'api/media')).json();
      assert.ok(list.length>0,'Sync a supported video first');
      const v=process.env.PLAY_BYTES?list.find(v=>v.bytes===Number(process.env.PLAY_BYTES)):list[0];
      assert.ok(v,'No title with that byte length');
      title=v.name;
      const stream=url+'video/'+v.id;
      const h=await fetch(stream,{method:'HEAD'});
      assert.equal(h.status,200);
      assert.equal(+h.headers.get('content-length'),v.bytes);
      assert.equal(h.headers.get('accept-ranges'),'bytes');
      const root=path.join(process.env.MEDIA_DIR||'C:/github/NAS_MEDIA',restricted?'':'Public');
      const src=path.join(root,v.name);
      assert.equal(path.dirname(path.resolve(src)),path.resolve(root));
      const file=fs.openSync(src,'r');
      try{
        for(const [start,n] of [[0,1048576],[1048576,8*1048576],[Math.floor(v.bytes*0.56),32768],[v.bytes-4096,4096]]){
          if(start<0||start+n>v.bytes)continue;
          const expected=Buffer.alloc(n);
          assert.equal(fs.readSync(file,expected,0,n,start),n);
          const before=performance.now();
          const r=await fetch(stream,{headers:{Range:'bytes='+start+'-'+(start+n-1)}});
          assert.equal(r.status,206);
          assert.equal(r.headers.get('content-range'),'bytes '+start+'-'+(start+n-1)+'/'+v.bytes);
          const actual=Buffer.from(await r.arrayBuffer());
          assert.ok(actual.equals(expected),'P4 bytes differ from source');
          if(n>=1048576) console.log(n/1048576,'MiB, including HTTPS setup:',(n*0.008/(performance.now()-before)).toFixed(2),'Mbit/s');
        }
      }finally{fs.closeSync(file)}
      assert.equal((await fetch(stream,{headers:{Range:'bytes='+v.bytes+'-'}})).status,416);
    }
    const selection=require('node:crypto').createHash('sha256').update(title).digest('hex');
    await page.goto(url+'#'+selection);
    if(restricted){
      assert.equal(await page.locator('#items button').count(),0);
      assert.equal(await page.locator('#play').isDisabled(),true);
      await page.locator('#reveal').click();
    }
    await page.locator('#items button[aria-pressed=true]').waitFor();
    await page.locator('#items button').first().waitFor();
    const metric=async()=>page.evaluate(()=>{
      const v=document.querySelector('video');
      return {seconds:Math.floor(v.currentTime),duration:Math.round(v.duration),width:v.videoWidth,height:v.videoHeight,decoded:v.getVideoPlaybackQuality().totalVideoFrames};
    });
    if(fixture){
      await page.locator('#items button[aria-pressed=true]').waitFor();
      assert.ok((await page.locator('#items button[aria-pressed=true]').textContent()).includes(entries[2].name));
      assert.equal(page.url(),url);
      assert.ok(await page.evaluate(()=>!document.querySelector('video').currentSrc));
      if(process.env.SHOJI_CAPTURE)await page.screenshot({path:'.local/player.png'});
      await page.locator('input').fill('railway');
      assert.equal(await page.locator('#items button').count(),1);
      await page.locator('input').fill('');
      await page.locator('#reload').click();
      await page.setViewportSize({width:370,height:780});
      assert.equal(await page.evaluate(()=>document.body.scrollWidth<=innerWidth),true);
      if(process.env.SHOJI_CAPTURE)await page.screenshot({path:'.local/player-mobile.png',fullPage:true});
      console.log('Player UI, search, refresh and phone width passed.');
    }else{
      assert.ok(await page.evaluate(()=>!document.querySelector('video').currentSrc));
      await page.evaluate(()=>document.querySelector('video').muted=true);
      let ranges=0;
      page.on('response',r=>{if(r.status()===206)ranges++});
      const start=performance.now();
      await page.locator('#play').click();
      await page.waitForFunction(()=>document.querySelector('video').currentTime>=5,null,{timeout:60000});
      const first=await metric();
      assert.ok(first.decoded>0&&first.width>0&&first.duration>0);
      console.log('Started',first,'elapsed ms',Math.round(performance.now()-start));
      await page.locator('#play').click();
      assert.ok(await page.evaluate(()=>document.querySelector('video').paused));
      const seek=performance.now();
      await page.evaluate(()=>{const v=document.querySelector('video');v.currentTime=v.duration*0.55});
      await page.locator('#play').click();
      await page.waitForFunction(()=>{const v=document.querySelector('video');return !v.seeking&&v.currentTime>v.duration*0.55+5},null,{timeout:60000});
      const second=await metric();
      assert.ok(second.decoded>first.decoded);
      console.log('After seek',second,'elapsed ms',Math.round(performance.now()-seek),'range responses',ranges);
      assert.ok(ranges>=2);
      if(process.argv.includes('--pair')){
        const other=await browser.newPage();
        await other.goto(url+'#'+selection);
        if(restricted)await other.locator('#reveal').click();
        await other.locator('#items button[aria-pressed=true]').waitFor();
        await other.locator('#items button').first().waitFor();
        await other.evaluate(()=>document.querySelector('video').muted=true);
        await other.locator('#play').click();
        await other.waitForFunction(()=>document.querySelector('video').currentTime>=3,null,{timeout:60000});
        const viewers=[page,other];
        const seconds=Number(process.env.PLAY_SECONDS||120);
        const t0=performance.now();
        await Promise.all(viewers.map(tab=>tab.evaluate(()=>{
          const v=document.querySelector('video');
          const q=v.getVideoPlaybackQuality();
          window.baseline={time:v.currentTime,waits:0,drops:q.droppedVideoFrames,frames:q.totalVideoFrames};
          v.addEventListener('waiting',()=>window.baseline.waits++);
        })));
        await Promise.all(viewers.map(tab=>tab.waitForFunction(s=>document.querySelector('video').currentTime>=window.baseline.time+s,seconds,{timeout:seconds*1700+30000})));
        const stats=await Promise.all(viewers.map(tab=>tab.evaluate(()=>{
          const v=document.querySelector('video'),q=v.getVideoPlaybackQuality(),b=window.baseline;
          return {played:Math.floor(v.currentTime-b.time),waits:b.waits,drops:q.droppedVideoFrames-b.drops,frames:q.totalVideoFrames-b.frames};
        })));
        assert.ok(stats.every(v=>v.frames>0));
        console.log('Concurrent playback',stats,'elapsed ms',Math.round(performance.now()-t0));
        await other.close();
      }
      if(process.argv.includes('--minute')){
        const t0=performance.now();
        await page.evaluate(()=>{
          const v=document.querySelector('video');
          window.minute={time:v.currentTime,waits:0,drops:v.getVideoPlaybackQuality().droppedVideoFrames};
          v.addEventListener('waiting',()=>window.minute.waits++);
        });
        await page.waitForFunction(()=>document.querySelector('video').currentTime>=window.minute.time+60,null,{timeout:90000});
        const stats=await page.evaluate(()=>({
          buffering:window.minute.waits,
          dropped:document.querySelector('video').getVideoPlaybackQuality().droppedVideoFrames-window.minute.drops
        }));
        console.log('60 seconds of playback',stats,'elapsed ms',Math.round(performance.now()-t0));
      }
      await page.locator('#stop').click();
      assert.equal(await page.locator('#mode').innerText(),'STOPPED');
      console.log('Authenticated streaming, ranges, playback, pause, seek and stop passed.');
    }
    if(restricted){
      await page.keyboard.press('Escape');
      assert.equal(await page.locator('#items button').count(),0);
      assert.equal(await page.locator('#play').isDisabled(),true);
      assert.ok(!await page.evaluate(()=>document.querySelector('video').getAttribute('src')));
      assert.ok(!(await page.locator('body').innerText()).includes(title));
    }
    assert.deepEqual(errors,[]);
  }finally{
    await browser.close();
    if(backend&&backend.exitCode===null){const closed=once(backend,'close');backend.kill();await closed;}
    if(session){fs.rmSync(path.join(session,'shoji-media.exe'),{force:true});fs.rmdirSync(session);}
  }
}
run().catch(err=>{console.error('Player check failed:',err.name,err.message.split('\n')[0]);process.exitCode=1});
