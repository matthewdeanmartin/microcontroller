// Read-only. Measure memory over USB while the radio serves SD data.
// Never print media IDs, credentials or response bodies.
const https=require('node:https');
const fs=require('node:fs');
const {performance}=require('node:perf_hooks');
const {setTimeout:delay}=require('node:timers/promises');
const base='http://127.0.0.1:'+(process.env.BOARD_PORT||3111)+'/api/v1/';
const setting=k=>fs.readFileSync('.local/media/'+k,'utf8').trim();
async function stats(){
  const res=await fetch(base+'resources',{signal:AbortSignal.timeout(6000)});
  if(!res.ok)throw Error();
  return res.json();
}
function get(path,len=0,viewer=true){
  return new Promise((resolve,reject)=>{
    const options={host:setting('address'),port:8443,servername:'chonkster.local',ca:setting('ca.pem'),path,
      timeout:15000,agent:false,headers:len?{Range:'bytes=0-'+(len-1)}:{}};
    if(viewer)options.auth=process.argv.includes('--private')?'matt:'+setting('matt.token'):'viewer:'+setting('read.token');
    const req=https.get(options,res=>{
      if(res.statusCode!==(viewer?(len?206:200):401)){res.resume();reject(Error());return;}
      let bytes=0;
      const parts=[];
      res.on('data',buf=>{bytes+=buf.length;if(!len)parts.push(buf)});
      res.on('error',reject);
      res.on('end',()=>len?(bytes===len?resolve(bytes):reject(Error())):resolve(Buffer.concat(parts)));
    });
    req.on('timeout',()=>req.destroy(new Error()));
    req.on('error',reject);
  });
}
async function main(){
  console.log('Idle',await stats());
  if(process.argv.includes('--idle'))return;
  if(process.argv.includes('--repeat')){
    for(let round=1;round<=5;round++){
      for(let n=0;n<6;n++)await get('/api/media');
      await delay(1000);
      const heap=await stats();
      console.log(round*6,'requests, internal free/largest, PSRAM free',heap.internal.free,heap.internal.largest,heap.psram.free);
    }
    return;
  }
  await get('/api/media',0,false);
  const video=JSON.parse(await get('/api/media')).find(e=>e.bytes>=16*1024*1024);
  if(!video)throw Error();
  const start=performance.now(),samples=[];
  let done=false;
  const load=get('/video/'+video.id,16*1024*1024).finally(()=>{done=true});
  const [bytes]=await Promise.all([load,(async()=>{
    while(!done){
      samples.push(await stats());
      await delay(240);
    }
  })()]);
  const low={};
  for(const kind of ['internal','dma','psram']){
    low[kind]={};
    for(const stat of ['free','minimum','largest'])low[kind][stat]=Math.min(...samples.map(s=>s[kind][stat]));
  }
  console.log('16 MiB over authenticated HTTPS, Mbit/s including USB polling',+(bytes*0.008/(performance.now()-start)).toFixed(2));
  console.log('Lowest during transfer',samples.length,'samples',low);
  await delay(1000);
  console.log('After',await stats());
}
main().catch(e=>{console.error('Memory test failed',e.name,e.code||'');process.exitCode=1});
