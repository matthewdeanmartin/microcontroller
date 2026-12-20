// Live, read-only comparison. No persistent browser state, administration or writes.
const { chromium } = require('playwright-core');
const fs = require('node:fs');
const https = require('node:https');
const { once } = require('node:events');
const assert = require('node:assert/strict');
const ip = process.env.SHOJI_HM_IP;
const host = 'housemetrics.local';
const url = 'https://' + host;
(async () => {
  const request = https.get(url + '/api/v1/series', {
    ca: fs.readFileSync(process.env.SHOJI_CA || '../miniframework/apps/housemetrics/certs/household-ca.crt'),
    ...(ip && {lookup: (_name, _opts, cb) => cb(null, ip, 4), family: 4}),
    agent: false,
  });
  const [response] = await once(request, 'response');
  assert.equal(response.statusCode, 200);
  let data = '';
  for await (const part of response) data += part;
  const id = JSON.parse(data).series.find(m => m.field === 'temp_c' && m.tags.includes('host=housemetrics.local')).id;
  const browser = await chromium.launch({args: ip ? ['--host-resolver-rules=MAP '+host+' '+ip] : []});
  try {
    const page = await browser.newPage({viewport:{width:1100,height:720}});
    await page.addInitScript(id => {
      localStorage.setItem('hm.selected', JSON.stringify([id]));
      localStorage.setItem('hm.live','0');
      localStorage.setItem('hm.range','900000');
    },id);
    const start = performance.now();
    await page.goto(url);
    const plot = page.locator('hm-chart canvas').first();
    await plot.waitFor({state:'visible'});
    console.log('Angular navigation to visible chart (ms)', Math.round(performance.now()-start));
    const timings = [];
    for (let i=0; i<3; ++i) {
      const ready = page.waitForResponse(r => r.url().includes('/api/v1/query?'));
      const t = performance.now();
      await page.getByRole('button',{name:'Refresh', exact:true}).click();
      const answer = await ready;
      assert.equal(answer.status(),200);
      await answer.finished();
      await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve()))));
      await plot.waitFor({state:'visible'});
      timings.push(Math.round(performance.now()-t));
    }
    console.log('Angular refresh (ms)',timings);
  } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
