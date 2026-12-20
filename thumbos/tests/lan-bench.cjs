// Read-only. Both paths go straight to Chonkster over authenticated TLS.
const https=require('node:https'),fs=require('node:fs'),{once}=require('node:events');
const {createInterface}=require('node:readline');
const read=k=>fs.readFileSync('.local/media/'+k,'utf8').trim();
const target={hostname:read('address'),servername:'chonkster.local',port:8443,agent:false,ca:read('ca.pem')};
const headers={Host:'chonkster.local:8443'};
const secret=read('shoji.token'),auth='flash:'+read('flash.token');
const sample=Buffer.from('Chonkster • thumbOS • Shoji\r\n'.repeat(2100));
const runs=Number(process.env.BENCH_RUNS||7);
function check(ok){if(!ok)throw Error('Verification failed')}
function call(options,upgrade=false){
 return new Promise((resolve,reject)=>{
  const req=https.request({...target,...options,timeout:25000},r=>{
   if(r.statusCode!==200||upgrade){r.resume();return reject(Error('HTTP '+r.statusCode))}
   resolve(r)
  });
  req.on('error',reject);
  req.on('timeout',()=>req.destroy(Error('Timeout')));
  if(upgrade)req.on('upgrade',(r,socket,head)=>{
   if(head.length)socket.unshift(head);resolve(socket)
  });
  req.end()
 })
}
async function rest(route){
 const res=await call({path:'/api/v1/flash'+route,headers,auth});
 const parts=[];for await(const b of res)parts.push(b);
 const body=Buffer.concat(parts);
 return {value:route.startsWith('/files')?body:JSON.parse(body),size:body.length}
}
async function connect(){
 const s=await call({path:'/shoji/v1',headers:{...headers,Authorization:'Bearer '+secret,Connection:'Upgrade',Upgrade:'shoji/1'}},true);
 s.setTimeout(25000,()=>s.destroy());
 const reader=createInterface({input:s,crlfDelay:Infinity});
 let seq=0;
 return {
  close:async()=>{s.end();await new Promise(done=>setTimeout(done,150));s.destroy()},
  send:async(op,extra={})=>{
   const response=once(reader,'line',{signal:AbortSignal.timeout(25000)});
   s.write('SH1 '+JSON.stringify([++seq,31,{op,...extra}])+'\n');
   const [line]=await response;
   const prefix='SH1 '+seq+' ';
   check(line.startsWith(prefix));
   const raw=line.slice(prefix.length),value=JSON.parse(raw);
   check(value.type!=='error');
   return {size:Buffer.byteLength(raw),value}
  }
 }
}
const names=entries=>JSON.stringify(entries.map(r=>[r.name,r.folder,r.bytes]));
async function pair(label,shoji,http,verify){
 const times=[[],[]],sizes=[],result=[];
 for(let i=0;i<=runs;i++){
  for(const j of (i%2?[1,0]:[0,1])){
   const before=performance.now();
   result[j]=await [shoji,http][j]();
   const elapsed=performance.now()-before;
   if(i)times[j].push(elapsed);
   sizes[j]=result[j].size;
   if(result[j].close)await result[j].close()
  }
  check(verify(result[0].value,result[1].value))
 }
 console.log(JSON.stringify({label,runs,shojiThenRest:times.map((v,j)=>{
  v.sort((a,b)=>a-b);
  return {medianMs:+((v[Math.floor((runs-1)/2)]+v[Math.floor(runs/2)])/2).toFixed(1),maxMs:+v.at(-1).toFixed(1),bodyBytes:sizes[j]}
 })}))
}
async function main(){
 check(Number.isSafeInteger(runs)&&runs>=1&&runs<=50);
 const root=()=>rest('/folders'),same=(a,b)=>names(a.rows)===names(b.entries)&&a.total===b.total;
 await pair('Flash listing, fresh TLS',async()=>{
  const c=await connect();
  try{return {...await c.send('hello'),close:c.close}}catch(e){await c.close();throw e}
 },root,same);
 const {send,close}=await connect();
 try{
  await send('hello');
  await pair('Flash listing, reused Shoji',()=>send('refresh'),root,same);
  await pair('Free space',()=>send('refresh'),()=>rest(''),(a,b)=>a.disk.free===b.free&&a.disk.capacity===b.capacity);
  await pair('Name filter',()=>send('search',{value:'Shoji'}),()=>rest('/folders?q=Shoji'),same);
  await send('root');
  await pair('69,300-byte file',async()=>{
   let r=await send('download',{name:'Shoji sample.txt'}),size=r.size;
   const parts=[];
   do{r=await send('read');size+=r.size;parts.push(Buffer.from(r.value.data,'base64'))}while(!r.value.done);
   return {size,value:Buffer.concat(parts)}
  },()=>rest('/files?path=Shoji%20sample.txt'),(a,b)=>a.equals(sample)&&b.equals(sample));
 }finally{await close()}
}
main().catch(err=>{console.error('LAN comparison failed',err.code||err.message.slice(0,72));process.exitCode=1});
