// Read-only Wi-Fi stress test. Do not log library names, credentials or URLs.
const https=require('node:https');
const fs=require('node:fs'),path=require('node:path');
const {performance}=require('node:perf_hooks');
const setting=k=>fs.readFileSync('.local/media/'+k,'utf8').trim();
const restricted=process.argv.includes('--private');
const config={hostname:setting('address'),servername:'chonkster.local',port:8443,ca:setting('ca.pem'),
  auth:restricted?'matt:'+setting('matt.token'):'viewer:'+setting('read.token'),agent:false,timeout:20000};
function get(url,range){
  return new Promise((resolve,reject)=>{
    const r=https.get({...config,path:url,headers:range?{Range:range}:{}},resolve);
    r.on('timeout',()=>r.destroy(new Error('timeout')));
    r.on('error',reject);
  });
}
const mib=1024*1024;
const check=ok=>{if(!ok)throw Error('verification')};
async function main(){
  const response=await get('/api/media');
  check(response.statusCode===200);
  let index='';
  for await(const b of response)index+=b;
  const root=path.resolve(process.env.MEDIA_DIR||'C:/github/NAS_MEDIA',restricted?'':'Public');
  const n=+(process.env.STRESS_MIB||32)*mib;
  check(Number.isSafeInteger(n)&&n>=mib);
  const v=JSON.parse(index).filter(e=>e.bytes>=2*n&&path.basename(e.name)===e.name&&fs.existsSync(path.join(root,e.name)))
    .sort((a,b)=>b.bytes-a.bytes)[0];
  check(v);
  const file=fs.openSync(path.join(root,v.name),'r');
  check(fs.fstatSync(file).size===v.bytes);
  console.log('Checking local and remote bytes, file length',v.bytes);
  async function read(start,length,abort=false){
    const begin=performance.now(),end=start+length-1;
    const r=await get('/video/'+v.id,'bytes='+start+'-'+end);
    check(r.statusCode===206&&r.headers['content-range']==='bytes '+start+'-'+end+'/'+v.bytes);
    let pos=0,last=begin,gap=0;
    for await(const b of r){
      const t=performance.now();gap=Math.max(gap,t-last);last=t;
      const expected=Buffer.alloc(b.length);
      check(fs.readSync(file,expected,0,b.length,start+pos)===b.length&&expected.equals(b));
      pos+=b.length;
      if(abort&&pos>=256*1024){r.destroy();return pos}
    }
    check(pos===length);
    return {mbps:+(pos*.008/(performance.now()-begin)).toFixed(2),maxGapMs:Math.round(gap)};
  }
  try{
    const offset=await read(0,8*mib,true);
    console.log('Resumed at',offset,await read(offset,8*mib-offset));
    const begin=performance.now();
    const rates=await Promise.all([read(0,n),read(v.bytes-n,n)]);
    console.log('Two readers',rates,'combined Mbit/s',+(2*n*.008/(performance.now()-begin)).toFixed(2));
    console.log('End seek',await read(v.bytes-mib,mib));
  }finally{fs.closeSync(file)}
}
main().catch(e=>{console.error('Stream test failed',e.name,e.code||'');process.exitCode=1});
