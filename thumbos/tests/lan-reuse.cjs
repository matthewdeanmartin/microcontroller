// Bounded, read-only check. No SD access, media or personal filenames in output.
const https=require('node:https'),fs=require('node:fs');
const get=k=>fs.readFileSync('.local/media/'+k,'utf8').trim();
const config={hostname:process.env.MEDIA_IP||get('address'),servername:'chonkster.local',port:8443,ca:get('ca.pem')};
const auth='flash:'+get('flash.token');
const check=(ok,label)=>{if(!ok)throw Error(label)};
const pool=new https.Agent({keepAlive:true,maxSockets:1,maxCachedSessions:0});
const stop=setTimeout(()=>{console.error('Time cap reached');process.exit(1)},90000);
async function read(route,warm,grant=auth,expected=200){
 const start=performance.now();
 const req=https.request({...config,agent:warm?pool:false,method:'GET',auth:grant||undefined,path:'/api/v1/'+route,
    headers:{Host:'chonkster.local:8443',...(warm?{'X-ThumbOS-Session':'reuse'}:{})},timeout:8000});
 const res=await new Promise((resolve,reject)=>{
    req.on('response',resolve);req.on('error',reject);req.on('timeout',()=>req.destroy(Error('timeout')));req.end()
 });
 const data=[];for await(const chunk of res)data.push(chunk);
 check(res.statusCode===expected,'unexpected HTTP status '+res.statusCode);
 return {bytes:Buffer.concat(data),reused:req.reusedSocket,ms:performance.now()-start,connection:res.headers.connection}
}
async function main(){
 const stats=async()=>JSON.parse((await read('flash/resources',false)).bytes);
 const start=await stats();
 const a=await read('flash',true);
 check(a.connection==='keep-alive','no keep-alive');
 const bad=await read('flash',true,null,401);
 check(bad.reused&&bad.connection==='close','missing reauthentication');
 // The bad request closed the first socket. A new session must close after eight reads.
 for(let i=1;i<=8;i++){
    const response=await read('flash',true);
    check(response.reused===(i>1),'unexpected connection change');
    check(response.connection===(i===8?'close':'keep-alive'),'session limit');
 }
 const rounds=[];
 for(const key of ['flash','flash/folders','flash/files?path=Shoji%20sample.txt']){
    const fresh=[],hot=[];let reused=0;
    for(let i=0;i<6;i++){
      const cold=await read(key,false);
      const first=await read(key,true);
      const second=await read(key,true);
      check(cold.bytes.equals(first.bytes)&&first.bytes.equals(second.bytes),'responses differ');
      if(i&&second.reused){fresh.push(cold.ms);hot.push(second.ms);reused++}
    }
    check(reused>=3,'too few reused connections');
    const median=arr=>{
       arr.sort((a,b)=>a-b);
       const mid=Math.floor(arr.length/2);
       return +(arr.length%2?arr[mid]:(arr[mid]+arr[mid-1])/2).toFixed(1);
    };
    rounds.push({workload:key.split('?')[0],pairs:reused,freshMs:median(fresh),reuseMs:median(hot)});
 }
 pool.destroy();
 const end=await stats();
 console.log(JSON.stringify({rounds,internalFree:[start.internal.free,end.internal.free],minimum:end.internal.minimum,largest:end.internal.largest,psramFree:[start.psram.free,end.psram.free],uptime:end.uptime_seconds}));
}
main().catch(e=>{console.error('Check failed',e.code||e.message.slice(0,80));process.exitCode=1}).finally(()=>{pool.destroy();clearTimeout(stop)});
