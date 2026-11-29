// Compare the dashboard's visible controls and DOM state across both languages and all eight pages.
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const { readFileSync } = require('node:fs');
const { createServer } = require('node:http');
const { join, extname } = require('node:path');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');

const original = name => execFileSync('git', ['show', '5172c2c:public/' + name], { maxBuffer: 4e6 });
const oldHtml = original('index.html').toString().replace(/src="\/app\.js[^"]*"/, 'src="/old.js"');
const oldScript = original('app.js');
const clients = new Set();
const config = require('../src/default-config.json');
const state = require('../src/default-state.json');
const snap = { config, state, version: '1.5.11', platform: 'win32', menuMmrOcrSupport: { supported: true, picker: 'windows' } };
config.ui.language = 'en';
state.startedAt = '2026-01-01T00:00:00Z';
state.update = { ...state.update, currentVersion: snap.version, latestVersion: snap.version, checkedAt: state.startedAt };
state.streamerStats = { wins: 7, losses: 2, currentMmr: 4100 };
state.events = [{at:state.startedAt, type:'test',message:'fixture'}];
const frame = () => 'data: ' + JSON.stringify(snap) + '\n\n';
const server = createServer((req, res) => {
  const path = new URL(req.url, 'http://localhost').pathname;
  if (path === '/api/events') {
    res.writeHead(200, { 'content-type': 'text/event-stream' });
    clients.add(res); res.write(frame()); req.on('close', () => clients.delete(res)); return;
  }
  if (path.startsWith('/api/')) {
    res.setHeader('content-type', 'application/json');
    res.end(JSON.stringify(path === '/api/assets' ? {} : path === '/api/updates/check' ? state.update : snap)); return;
  }
  if (path === '/old' || path === '/new') {
    res.setHeader('content-type', 'text/html; charset=utf-8'); res.end(path === '/old' ? oldHtml : readFileSync('public/index.html')); return;
  }
  if (path === '/old.js') { res.setHeader('content-type', 'text/javascript'); res.end(oldScript); return; }
  if (!/^\/(?:app\.js|[\w.-]+\.css|wasm\/[\w.-]+|(?:default-assets|assets)\/[\w.-]+)$/.test(path)) { res.writeHead(404).end(); return; }
  try {
    const file = join('public', path.replace(/^\/assets\//, 'default-assets/'));
    const bytes = readFileSync(file);
    res.setHeader('content-type', ({ '.wasm':'application/wasm', '.js':'text/javascript', '.css':'text/css', '.png':'image/png' })[extname(file)]);
    res.end(bytes);
  } catch { res.writeHead(404).end(); }
});
function controls() {
  return [...document.body.querySelectorAll('*')].filter(el => !['SCRIPT','STYLE'].includes(el.tagName)).map(el => ({
    tag:el.tagName,id:el.id,
    attributes:[...el.attributes].filter(a=>a.name !== 'id').map(a => [a.name,a.value]).sort((a,b) => a[0].localeCompare(b[0])),
    text:[...el.childNodes].filter(n=>n.nodeType===3).map(n=>n.textContent).join('').replace(/\s+/g,' ').trim(),
    value: ['INPUT','SELECT','TEXTAREA'].includes(el.tagName) ? el.value : null,
    checked: el.checked ?? null, disabled: el.disabled ?? null, open: el.open ?? null,
  }));
}
(async () => {
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const browser = await chromium.launch({headless:true,executablePath:process.env.PLAYWRIGHT_BROWSER});
  const errors = [];
  try {
    const base = 'http://127.0.0.1:' + server.address().port;
    const pages = await Promise.all([browser.newPage(),browser.newPage()]);
    await Promise.all(pages.map(async (p,i) => {
      p.on('pageerror', e=>errors.push(i+' '+e.message));
      await p.route(/^https:\/\//, route=>route.abort());
      await p.clock.setFixedTime(new Date('2026-01-01T12:00:00Z'));
      await p.goto(base + (i ? '/new' : '/old'));
    }));
    await Promise.all(pages.map(p=>p.waitForFunction(()=>document.querySelector('#assetStatus').textContent.includes('/10'))));
    const sections = await pages[0].locator('[data-page-target]').evaluateAll(tabs=>tabs.map(t=>t.dataset.pageTarget));
    for (const language of ['en','ru']) {
      const time = language === 'en' ? '2026-01-01T12:01:00Z' : '2026-01-01T12:02:00Z';
      await Promise.all(pages.map(p=>p.clock.setFixedTime(new Date(time))));
      config.ui.language=language;
      state.gsi.connected=language === 'ru';
      state.twitch={authenticated:language==='en',broadcasterLogin:'fixture',isLive:true};
      for (const client of clients) client.write(frame());
      await Promise.all(pages.map(p=>p.waitForFunction(lang=>document.documentElement.lang === lang && (document.querySelector('#twitchStatus').textContent.includes('fixture') === (lang === 'en')),language)));
      await Promise.all(pages.map(p=>p.waitForFunction(lang=>document.querySelector('#assetStatus').textContent.startsWith(lang==='en'?'Slots:':'Слоты:'),language)));
      for (const section of sections) {
        await Promise.all(pages.map(async p=>{
          await p.locator('[data-page-target="'+section+'"]').click();
          assert.equal(await p.locator('[aria-current="page"]').getAttribute('data-page-target'),section);
        }));
        const [old,current]=await Promise.all(pages.map(p=>p.evaluate(controls)));
        assert.equal(current.length,old.length,language+' '+section+' DOM size');
        for (let i=0;i<old.length;i++) assert.deepEqual(current[i],old[i],language+' '+section+' element '+i);
      }
    }
    for (const [id, value] of [
      ['autoDraft', false], ['rankDisplayMinutes', '29'], ['showPlayerFlags', true],
      ['spectatorRankDisplayMinutes', '31'], ['spectatorGameLabelTemplate', 'Game {game_id}'],
      ['streamerMmrGoalBarHeight', '17'], ['streamerMmrGoalStartSuffix', ' pts']
    ]) {
      const payloads = await Promise.all(pages.map(async page => {
        const request = page.waitForRequest(r=>r.method()==='POST' && r.url().endsWith('/api/protection'));
        await page.locator('#'+id).evaluate((control, val)=>{
          if (typeof val==='boolean') control.checked=val; else control.value=val;
          control.dispatchEvent(new Event('change',{bubbles:true}));
        }, value);
        return (await request).postDataJSON();
      }));
      assert.deepEqual(payloads[1],payloads[0],'Saved dashboard setting '+id);
    }
    assert.deepEqual(errors,[]);
    console.log('Dashboard parity passed in Russian and English across '+sections.length+' pages.');
  } catch (e) { if(errors.length) console.error(errors); throw e; }
  finally {await browser.close(); for (const client of clients) client.end(); server.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
