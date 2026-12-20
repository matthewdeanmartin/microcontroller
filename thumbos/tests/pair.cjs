// --fixture runs from tests/pairing.rs. --live pairs a fresh temporary browser,
// verifies its read-only grants, then removes only that test registration.
const {chromium}=require('playwright-core');
const fs=require('node:fs'),crypto=require('node:crypto');
const offline=process.argv.includes('--offline'); // SD deliberately ejected
const fixture=process.argv.includes('--fixture');
if(!fixture&&!process.argv.includes('--live'))throw Error('Choose --live or run the Rust fixture');
const host='chonkster.local:8443',origin='https://'+host;
const key=name=>fs.readFileSync('.local/media/'+name,'utf8').trim();
const transport=require(fixture?'node:http':'node:https');
const target=fixture?{hostname:'127.0.0.1',port:Number(process.env.PAIR_PORT)}:
 {hostname:key('address'),port:8443,servername:'chonkster.local',ca:key('ca.pem')};
const check=(v,msg)=>{if(!v)throw Error(msg)};
function request(path,method,headers={},body=''){
 return new Promise((resolve,reject)=>{
  const req=transport.request({...target,agent:false,timeout:15000,path,method,
   headers:{...headers,host,'content-length':Buffer.byteLength(body)}},async res=>{
    try{
     const chunks=[];for await(const b of res)chunks.push(b);
     resolve({status:res.statusCode,headers:res.headers,body:Buffer.concat(chunks)});
    }catch(e){reject(e)}
   });
  req.on('error',reject);req.on('timeout',()=>req.destroy(Error('Timeout')));req.end(body);
 });
}
async function owner(action='',obj){
 const reply=await request('/devices'+action,obj?'POST':'GET',{
  authorization:'Bearer '+(fixture?'fixture':key('owner.token')),'x-thumbos':'1'
 },obj?JSON.stringify(obj):'');
 check(reply.status===200,'Owner operation failed');return JSON.parse(reply.body);
}
async function main(){
 const args=['--no-proxy-server','--host-resolver-rules=MAP chonkster.local '+target.hostname];
 if(!fixture){
  const leaf=new crypto.X509Certificate(key('server.pem'));
  const pin=crypto.createHash('sha256').update(leaf.publicKey.export({type:'spki',format:'der'})).digest('base64');
  args.push('--ignore-certificate-errors-spki-list='+pin);
 }
 const browser=await chromium.launch({headless:true,args});
 let id;
 try{
  const page=await browser.newPage({viewport:{width:390,height:780}});
  page.setDefaultTimeout(20000);
  if(fixture)await page.route(origin+'/**',async route=>{
   const req=route.request();
   const res=await request(new URL(req.url()).pathname,req.method(),await req.allHeaders(),req.postData()||'');
   if(res.headers['set-cookie'])res.headers['set-cookie']=res.headers['set-cookie'][0];
   await route.fulfill(res);
  });
  const name='Shoji check '+crypto.randomBytes(5).toString('hex');
  await page.goto(origin+'/pair');
  await page.locator('#start').waitFor();
  if(fixture&&process.env.SHOJI_CAPTURE)await page.screenshot({path:'.local/pair-screen.png'});
  await page.locator('#name').fill(name);
  await page.getByText('Request access').click();
  await page.locator('#waiting').waitFor();
  const code=(await page.locator('#code').textContent()).replace(' ','');
  const pending=(await owner()).pending.find(d=>d.name===name&&d.code===code);
  check(pending&&code.length===8,'Code mismatch');
  id=pending.id;
  await owner('/approve',{id,code,user:'matt',role:'matt'});
  await page.locator('#active').waitFor();
  await page.reload();
  await page.locator('#active').waitFor();
  check((await page.locator('#identity').textContent()).includes(name+' · matt · matt'),'Incorrect paired account');
  check(await page.evaluate(()=>document.body.scrollWidth<=innerWidth&&!document.cookie.includes('thumbos-device')),'Mobile layout or cookie privacy');
  const cookie=(await page.context().cookies()).find(c=>c.name==='__Host-thumbos-device');
  check(cookie?.secure&&cookie.httpOnly&&cookie.sameSite==='Strict','Cookie flags');
  if(!fixture){
   for(const [path,expected] of [['/api/v1/',200],['/api/v1/sd/folders',offline?409:200],['/api/v1/flash/folders',403],['/api/media',offline?503:200],['/devices',403]]){
    const status=await page.evaluate(async p=>(await fetch(p)).status,path);
    check(status===expected,'Incorrect grant '+path);
   }
  }
  await owner('/revoke',{id});id=null;
  await page.reload();
  await page.locator('#start').waitFor();
  console.log('Browser request, owner approval, cookie persistence, access and revocation passed',fixture?'(fixture)':'(P4)');
 }finally{
  try{if(id)await owner('/revoke',{id})}finally{await browser.close()}
 }
}
main().catch(e=>{console.error('Browser pairing failed',e.name,e.message.split('\n')[0].slice(0,100));process.exitCode=1});
