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
const snap = { config, state, version: require('../package.json').version, platform: 'win32', menuMmrOcrSupport: { supported: true, picker: 'windows' } };
config.ui.language = 'en';
state.startedAt = '2026-01-01T00:00:00Z';
state.update = { ...state.update, currentVersion: snap.version, latestVersion: snap.version, checkedAt: state.startedAt };
state.streamerStats = { wins: 7, losses: 2, currentMmr: 4100 };
config.protection.matchIntel.streamerAccounts = [
  {accountId: 123456, label: 'First', mmr: 4100, goalMmr: 4500, goalStartMmr: 3900},
  {accountId: 654321, label: 'Second', mmr: 3790, goalMmr: 4000, goalStartMmr: 3500}
];
config.protection.matchIntel.customNotablePlayers = [{accountId: 765432, name: 'Test player', countryCode: 'BR'}];
Object.assign(state.streamerStats, {streamerAccountId: 123456, accountSessions:{123456:{wins:7,losses:2}}});
state.gsi.heroName = 'Earthshaker';
state.matchIntel.players = [{team:'radiant',slot:0,hero:'npc_dota_hero_earthshaker', name:'Test',accountId:123456}];
state.activePrediction = {id:'fixture',profile:'spectator',title:'Fixture?',type:'custom_fixture',status:'ACTIVE',
  outcomes:[{id:'optA',kind:'yes',title:'A',channelPoints:100},{id:'optB',kind:'no',title:'B',channelPoints:17}]};
for (const key of ['predictions', 'spectatorPredictions']) {
  config[key].customTemplates=[{id:'custom_fixture',label:'Fixture',enabled:true,weight:2,
    condition:'metric_by_minute',metric:'total_kills',min:5,max:11,minMinute:10,maxMinute:20,
    titleTemplate:'{hero} {radiant_hero_1} {dire_player_3} {target} {minute}',yesTitle:'A',noTitle:'B'}];
}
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
  const newBroadcastControls = '#highlightHistoryPanel, #broadcastSettings, label:has(> [data-backup-section="broadcast"])';
  return [...document.body.querySelectorAll('*')].filter(el => !['SCRIPT','STYLE'].includes(el.tagName) && !el.closest(newBroadcastControls)).map(el => ({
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
    // Verify the new controls separately, then compare backups with the same sections selected.
    const current = pages[1];
    await current.locator('[data-page-target="twitch"]').click();
    assert.equal(await current.locator('#spoilerFree').isChecked(), false);
    assert.equal(await current.locator('#broadcastDelay').inputValue(), '120');
    const saved = current.waitForRequest(r => r.method()==='POST' && new URL(r.url()).pathname==='/api/config');
    await current.locator('#autoHighlights').check();
    assert.deepEqual((await saved).postDataJSON(), {broadcast:{highlights:true}});
    await current.locator('[data-backup-section="broadcast"]').evaluate(input => { input.checked=false; });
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
    async function posted(path, action) {
      const payloads = await Promise.all(pages.map(async page => {
        const req = page.waitForRequest(r=>r.method()==='POST' && new URL(r.url()).pathname===path);
        await action(page);
        return (await req).postDataJSON();
      }));
      assert.deepEqual(payloads[1],payloads[0],path);
      return payloads[1];
    }
    for (const prefix of ['', 'spectator']) {
      const id = prefix ? 'spectatorPredictionForm' : 'predictionForm';
      const payload = await posted('/api/config', p=>p.locator('#'+id).evaluate(form=>form.requestSubmit()));
      assert.equal(payload[prefix ? 'spectatorPredictions' : 'predictions'].customTemplates[0].id, 'custom_fixture');
    }
    await posted('/api/protection', async p=>{
      await p.locator('[data-action="edit-streamer-account"]').first().dispatchEvent('click');
      await p.locator('#streamerAccountLabel').evaluate(el=>{el.value='Renamed';});
      await p.locator('#addStreamerAccount').dispatchEvent('click');
    });
    const outcome = await posted('/api/twitch/predictions/fixture/resolve', p=>p.locator('#spectatorResolveWin').dispatchEvent('click'));
    assert.equal(outcome.winningOutcomeId,'optA');
    const backup = Buffer.from(JSON.stringify({version:1,sections:{ui:{language:'en'}}}));
    const imported = await posted('/api/backup/import', p=>p.locator('#importBackupFile').setInputFiles({name:'fixture.json',mimeType:'application/json',buffer:backup}));
    assert.deepEqual(imported.backup, JSON.parse(backup));
    const uploaded = await posted('/api/assets', p=>p.locator('#draftScreenshotAsset').setInputFiles({name:'rating.png',mimeType:'image/png',buffer:readFileSync('crates/server/tests/fixtures/rating-en.png')}));
    assert.equal(uploaded.name,'draft-screenshot.png');
    const exports = await Promise.all(pages.map(async p=>{
      const pending=p.waitForEvent('download');
      await p.locator('#exportBackup').dispatchEvent('click');
      const file=await pending;
      return {name:file.suggestedFilename(),data:JSON.parse(readFileSync(await file.path(),'utf8'))};
    }));
    assert.deepEqual(exports[1],exports[0],'Backup download');
    for (const platform of ['linux','darwin']) {
      snap.platform=platform;
      state.update={...state.update,checkedAt:state.startedAt,updateAvailable:true, latestVersion:'9.0.0'};
      const p=await browser.newPage();
      await p.route('https://github.com/Seno47/DotaStreamKit/releases/latest',r=>r.fulfill({body:'release fixture'}));
      await p.goto(base+'/new');
      await p.waitForFunction(()=>document.getElementById('autoInstallUpdates').disabled && !document.getElementById('installUpdate').disabled);
      assert.equal(await p.locator('#installUpdate').textContent(),'Открыть релиз');
      await Promise.all([p.waitForURL('https://github.com/Seno47/DotaStreamKit/releases/latest'),p.locator('#installUpdate').dispatchEvent('click')]);
      await p.close();
    }
    assert.deepEqual(errors,[]);
    console.log('Dashboard parity passed in Russian and English across '+sections.length+' pages.');
  } catch (e) { if(errors.length) console.error(errors); throw e; }
  finally {await browser.close(); for (const client of clients) client.end(); server.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
