// Authenticated P4 API. Only --write adds a small deterministic SD test file.
const fs=require('node:fs'),https=require('node:https'),crypto=require('node:crypto');
const key=k=>fs.readFileSync('.local/media/'+k,'utf8').trim();
const host='chonkster.local:8443';
const auth={hostname:key('address'),port:8443,servername:'chonkster.local',agent:false,timeout:18000,ca:key('ca.pem')};
const check=(ok,label)=>{if(!ok)throw Error(label)};
async function call(user,route,status=200,method='GET',body=Buffer.alloc(0),extra={}){
 const r=await new Promise((resolve,reject)=>{
  const opts={...auth,path:'/api/v1/'+route,method,headers:{Host:host,'X-ThumbOS':'1','Content-Length':body.length,...extra}};
  if(user)opts.auth=user+':'+key((user==='viewer'?'read':user)+'.token');
  const req=https.request(opts,resolve);
  req.on('error',reject);req.on('timeout',()=>req.destroy(Error('Timeout')));req.end(body)
 });
 check(r.statusCode===status,method+' '+route+' expected '+status+' but received '+r.statusCode);
 const chunks=[];for await(const b of r)chunks.push(b);
 return Buffer.concat(chunks);
}
async function main(){
 await call(null,'',401);
 await call('viewer','sd/folders',401);
 for(const volume of ['flash','sd']){
  const other=volume==='sd'?'flash':'sd';
  const index=await call(volume,'');
  check(index.includes('data-edit="false"'),'Read-only page');
  check((await call(volume+'-edit','')).includes('data-edit="true"'),'Editor page');
  await call(volume,other+'/folders',403);
  await call(volume+'-edit',other,403);
  await call(volume,volume+'/folders?path=ShouldNotExist',403,'POST');
  await call(volume+'-edit',volume+'/protection?enabled=false',403,'PUT');
  await call(volume+'-edit',volume+'/folders?path=..%2F',400);
  const disk=JSON.parse(await call(volume,volume));
  check(disk.mounted&&disk.on_device&&!!disk.sd===(volume==='sd'),'Wrong drive');
  const list=JSON.parse(await call(volume,volume+'/folders?q=Shoji'));
  check(list.entries.length>0,'Sample required');
  const sample=await call(volume,volume+'/files?path=Shoji%20sample.txt');
  check(sample.equals(Buffer.from('Chonkster • thumbOS • Shoji\r\n'.repeat(2100))),'Download mismatch');
  console.log(volume,'authentication, authorization, listing and binary download passed.');
 }
 if(process.argv.includes('--write')){
  const name='Shoji LAN sample.txt',route='sd/files?path='+encodeURIComponent(name);
  const bytes=Buffer.from('thumbOS direct HTTPS upload\r\n'.repeat(2048));
  const hash=crypto.createHash('sha256').update(bytes).digest('hex');
  const list=JSON.parse(await call('sd','sd/folders?q='+encodeURIComponent(name)));
  if(!list.entries.length){
   const result=JSON.parse(await call('sd-edit',route,201,'PUT',bytes,{'X-SHA256':hash}));
   check(result.sha256===hash,'Upload verification');
  }
  check((await call('sd',route)).equals(bytes),'Readback failed');
  await call('sd-edit',route,409,'PUT');
  console.log('Verified no overwrite and',bytes.length,'uploaded bytes.');
 }
}
main().catch(e=>{console.error('LAN check failed',e.code||e.message.slice(0,105));process.exitCode=1});
