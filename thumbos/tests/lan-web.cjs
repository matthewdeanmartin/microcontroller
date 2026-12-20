// Headless test using the pinned server public key and actual LAN address.
// No machine trust changes, screenshots or logged credentials.
const {chromium}=require('playwright-core');
const fs=require('node:fs'),crypto=require('node:crypto');
const key=k=>fs.readFileSync('.local/media/'+k,'utf8').trim();
const url='https://chonkster.local:8443/api/v1/';
const leaf=new crypto.X509Certificate(key('server.pem'));
const pin=crypto.createHash('sha256').update(leaf.publicKey.export({type:'spki',format:'der'})).digest('base64');
async function main(){
 const browser=await chromium.launch({headless:true,args:['--host-resolver-rules=MAP chonkster.local '+key('address'),'--ignore-certificate-errors-spki-list='+pin,'--no-proxy-server']});
 try{
  for(const [username,width] of [['sd',390],['flash-edit',1100]]){
   const context=await browser.newContext({viewport:{width,height:780},httpCredentials:{origin:new URL(url).origin,username,password:key(username+'.token')}});
   const page=await context.newPage();
   const failed=[];
   page.on('pageerror',e=>failed.push(e.name));
   page.setDefaultTimeout(14000);
   await page.goto(url);
   await page.locator('#usage').filter({hasText:'free'}).waitFor();
   if(await page.evaluate(()=>document.body.scrollWidth>innerWidth))throw Error('layout');
   if(process.env.SHOJI_CAPTURE){
     // Never capture unrecognized names on a user's card.
     const names=await page.locator('.item span').allTextContents();
     const safe=['Documents','folder','Media','Shoji LAN sample.txt','Shoji REST sample.txt','Shoji SD sample.txt','Shoji sample.txt','welcome.txt'];
     if(names.length&&names.every(name=>safe.includes(name)))await page.screenshot({path:'.local/files-'+width+'.png',fullPage:true});
   }
   const editor=username.endsWith('edit');
   if(await page.getByText('Upload',{exact:true}).count()!==Number(editor))throw Error('role');
   await page.locator('#find').fill('Shoji REST sample');
   await page.locator('#go').click();
   await page.locator('#message').filter({hasText:'1 item'}).waitFor();
   await page.locator('.item').first().click();
   await page.getByRole('button',{name:'Open',exact:true}).click();
   await page.locator('dialog[open] pre').filter({hasText:'thumbOS verified REST transfer'}).waitFor();
   await page.getByText('Close',{exact:true}).click();
   await page.locator('#root').click();
   await page.locator('#rows').getByText('Shoji sample.txt',{exact:true}).waitFor();
   if(failed.length)throw Error('page');
   await context.close();
   console.log('Direct P4 page, role, filter, preview, navigation and width passed',username,width);
  }
 }finally{await browser.close()}
}
main().catch(e=>{console.error('LAN browser check failed',e.name,e.message.split('\n')[0].slice(0,100));process.exitCode=1});
