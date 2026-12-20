// Node 22+. Compare the same resources through an existing USB bridge.
// --copy explicitly permits adding two known test files. Never delete or overwrite.
const assert=require('node:assert/strict');
const {once}=require('node:events');
const {createHash}=require('node:crypto');
const port=process.env.BOARD_PORT||3111;
const base='http://127.0.0.1:'+port+'/api/v1/';
async function rest(path,options={}){
  const r=await fetch(base+path,{...options,signal:AbortSignal.timeout(30000)});
  if(!r.ok)throw Error('REST status '+r.status+' for '+path);
  const bytes=Buffer.from(await r.arrayBuffer());
  return {size:bytes.length,value:r.headers.get('content-type').startsWith('application/json')?JSON.parse(bytes):bytes};
}
async function main(){
  const ws=new WebSocket('ws://127.0.0.1:'+port+'/shoji/v1');
  await once(ws,'open');
  async function send(op,fields={}){
    const response=once(ws,'message',{signal:AbortSignal.timeout(8000)});
    ws.send(JSON.stringify({op,...fields}));
    const data=(await response)[0].data;
    const value=JSON.parse(data);
    if(value.type==='error')throw Error(op+' failed: '+value.message);
    return {value,size:Buffer.byteLength(data)};
  }
  try{
    assert.ok((await send('hello')).value.disk.on_device);
    const flash='Shoji sample.txt',sd='Shoji REST sample.txt';
    const bytes=Buffer.from('Chonkster • thumbOS • Shoji\r\n'.repeat(2100));
    const sample=Buffer.from('thumbOS verified REST transfer\r\n');
    const file=(drive,name)=>drive+'/files?path='+encodeURIComponent(name);
    const exists=async(drive,name)=>(await rest(drive+'/folders?q='+encodeURIComponent(name))).value.entries.some(e=>e.name===name);
    const check=async(drive,name,expected)=>assert.ok((await rest(file(drive,name))).value.equals(expected),'Unexpected sample bytes');
    await check('flash',flash,bytes);
    if(process.argv.includes('--copy')){
      if(!await exists('sd',sd)){
        const digest=createHash('sha256').update(sample).digest('hex');
        const r=await rest(file('sd',sd),{method:'PUT',headers:{'X-ThumbOS':'1','X-SHA256':digest},body:sample});
        assert.equal(r.value.sha256,digest);
      }
      await check('sd',sd,sample);
      for(const [from,to,name,expected] of [['flash','sd',flash,bytes],['sd','flash',sd,sample]]){
        if(from==='sd')await send('select_sd');
        if(!await exists(to,name)){
          await send('copy_'+to,{name});
          assert.equal((await send('copy_step')).value.type,'ack');
          const busy=await fetch(base+to+'/eject',{method:'POST',headers:{'X-ThumbOS':'1'}});
          assert.equal(busy.status,503);
          await send('cancel');
          assert.ok(!await exists(to,name));
          let r=await send('copy_'+to,{name}),passes=0;
          while(r.value.type==='ack'){passes++;r=await send('copy_step')}
          assert.ok(passes>=2&&r.value.status.includes('verified'));
          console.log(from,'to',to,'cancel, busy guard, copy and verify passed');
        }
        await check(from,name,expected);
        await check(to,name,expected);
      }
      await send('volume_flash');
    }
    const perf=async(label,a,b)=>{
      const samples=[[],[]],sizes=[];
      for(let n=0;n<11;n++){
        for(const i of (n%2?[1,0]:[0,1])){
          const t=performance.now();
          const r=await [a,b][i]();
          if(n)samples[i].push(performance.now()-t);
          sizes[i]=r.size;
        }
      }
      console.log(label,'Shoji then REST',samples.map((v,i)=>{
        v.sort((x,y)=>x-y);
        return {medianMs:+((v[4]+v[5])/2).toFixed(1),maxMs:+v[9].toFixed(1),responseBytes:sizes[i]};
      }));
    };
    await perf('Flash root',()=>send('refresh'),()=>rest('flash/folders'));
    await perf('Flash space',()=>send('refresh'),()=>rest('flash'));
    await perf('Flash search',()=>send('search',{value:'Shoji'}),()=>rest('flash/folders?q=Shoji'));
    await send('root');
    await perf('69,300-byte export',async()=>{
      let r=await send('download',{name:flash}),size=r.size;
      const parts=[];
      do{r=await send('read');size+=r.size;parts.push(Buffer.from(r.value.data,'base64'))}while(!r.value.done);
      assert.ok(Buffer.concat(parts).equals(bytes));
      return {size};
    },async()=>{
      const r=await rest(file('flash',flash));
      assert.ok(r.value.equals(bytes));return r;
    });
    await send('select_sd');
    await perf('SD root',()=>send('refresh'),()=>rest('sd/folders'));
  }finally{ws.close()}
}
main().catch(e=>{console.error(e.message);process.exitCode=1});
