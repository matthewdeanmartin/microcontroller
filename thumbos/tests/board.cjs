// Node 22+. Read-only by default. --write adds a deterministic sample file if absent.
const assert = require('node:assert/strict');
const { once } = require('node:events');
const { createHash } = require('node:crypto');
const deadline = setTimeout(() => {console.error("Board probe timed out");process.exit(1)}, 30000);
async function test() {
  const ws = new WebSocket('ws://127.0.0.1:'+(process.env.BOARD_PORT||3111)+'/shoji/v1');
  await once(ws,'open');
  async function request(ws,op,fields={}) {
    const controller=new AbortController();
    const opts={signal:controller.signal};
    const pending=Promise.race([once(ws,'message',opts),once(ws,'close',opts).then(()=>{throw Error("P4 link lost")})]);
    ws.send(JSON.stringify({op,...fields}));
    const [event]=await pending.finally(()=>controller.abort());
    const reply=JSON.parse(event.data);
    return reply;
  }
  async function send(op,fields={}){
    const reply=await request(ws,op,fields);
    assert.notEqual(reply.type,'error',reply.message);
    return reply;
  }
  try {
    const view=await send('hello');
    assert.equal(view.disk.on_device,true,'Expected a real board');
    console.log(view.title,view.disk,view.total,'items');
    if(process.argv.includes('--wifi')){
      assert.match(view.title,/Wi-Fi/);
      assert.ok(!view.actions.some(a=>['protect','mount','eject'].includes(a.op)));
      assert.equal((await request(ws,'protect')).type,'error');
    }
    if (process.argv.includes('--sd')) {
      const sd=await send('volume_sd');
      console.log(sd.path,sd.disk);
      assert.ok(sd.disk.sd && sd.disk.mounted && sd.disk.capacity>0);
      const name='Shoji SD sample.txt';
      const bytes=Buffer.from("Welcome to Chonkster's removable drive!\r\n");
      if(process.argv.includes('--write')&&!sd.rows.some(row=>row.name===name)){
        assert.ok(!sd.disk.read_only);
        await send('upload',{name,size:bytes.length});
        await send('write',{value:bytes.toString('base64')});
        await send('finish',{value:createHash('sha256').update(bytes).digest('hex')});
      }
      if(process.argv.includes('--write')){
        const other=new WebSocket(ws.url);
        await once(other,'open');
        try{
          await request(other,'hello');
          assert.ok((await request(other,'volume_sd')).disk.sd);
          assert.equal((await send('download',{name})).offset,bytes.length);
          assert.match((await request(other,'eject')).message,/busy/i);
          assert.deepEqual(Buffer.from((await send('read')).data,'base64'),bytes);
          const offline=await send('eject');
          assert.ok(offline.disk.sd && !offline.disk.mounted);
          assert.ok((await send('mount')).disk.sd);
          // Ejecting a volume must invalidate stale displays even after a remount.
          assert.equal((await request(other,'refresh')).disk.mounted,false);
          assert.equal((await request(other,'download',{name})).type,'error');
        }finally{other.close()}
        assert.ok((await send('protect')).disk.read_only);
        assert.equal((await send('protect')).disk.read_only,false);
        let scan=await send('scan');
        while(scan.disk.scanning){
          await new Promise(resolve=>setTimeout(resolve,100));
          scan=await send('refresh');
        }
        assert.match(scan.disk.scan,/bytes/);
        console.log('Verified busy guard, stale display, protection, scan:',scan.disk.scan);
        assert.equal((await send('open',{name})).text,bytes.toString());
        console.log('Verified SD upload, download, eject, remount and preview');
      }
      assert.ok(!(await send('volume_flash')).disk.sd);
    }
    const welcome=view.rows.find(row=>row.name.toUpperCase()==='WELCOME.TXT');
    if (welcome) console.log((await send('open',{name:welcome.name})).text);
    const name='Shoji sample.txt';
    const bytes=Buffer.from('Chonkster • thumbOS • Shoji\r\n'.repeat(2100));
    const hash=createHash('sha256').update(bytes).digest('hex');
    const exists=view.rows.some(row=>row.name===name);
    if(!exists && process.argv.includes('--write') && !process.argv.includes('--sd')){
      await send('upload',{name,size:bytes.length});
      for(let i=0;i<bytes.length;i+=49152){
        const piece=bytes.subarray(i,i+49152);
        assert.equal((await send('write',{size:i,value:piece.toString('base64')})).offset,i+piece.length);
      }
      await send('finish',{value:hash});
      console.log('Published sample on device.');
    }
    if(exists || (process.argv.includes('--write') && !process.argv.includes('--sd'))){
      assert.equal((await send('download',{name})).offset,bytes.length);
      const received=[];
      while(true){
        const r=await send('read');
        received.push(Buffer.from(r.data,'base64'));
        if(r.done)break;
      }
      assert.deepEqual(Buffer.concat(received),bytes);
      console.log('Verified',bytes.length,'bytes, SHA256',hash);
    }
  } finally {ws.close()}
}
test().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>clearTimeout(deadline));
