const { createServer } = require('node:http');
const { readFileSync } = require('node:fs');
const { execFileSync } = require('node:child_process');
const { join } = require('node:path');
const assert = require('node:assert/strict');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const cfg = require('../src/default-config.json');
const legacy = execFileSync('git', ['show', '5172c2c:public/overlay.js'], { encoding: 'utf8' });
const html = readFileSync('public/overlay.html', 'utf8');
const clients = new Set();
let refreshCount = 0;
let frame;
const start = Date.now();
function publish(i) {
  const config = structuredClone(cfg);
  Object.assign(config.protection, {
    queueMode: i % 2 ? 'full' : 'partial',
    minimapSide: i % 2 ? 'right' : 'left',
    minimapSize: i % 2 ? 'large' : 'normal',
    draftHideMode: i % 3 ? 'streamer_team' : 'all',
    minimapStyle: ['simple', 'empty', 'realistic'][i % 3],
    spectatorMatchIntel: {
      ...config.protection.spectatorMatchIntel,
      showPlayerFlags: true,
      showAegisTimer: true,
      showStreamerStats: true,
      showStreamerMmrGoal: true,
      streamerMmrGoalTemplate: i % 2 ? 'sparks' : 'classic',
      streamerMmrGoalPaddingLeft: i * 2,
    },
    matchIntel: {
      ...config.protection.matchIntel,
      showPlayerFlags: true,
      showAegisTimer: true,
      showStreamerStats: true,
      showStreamerMmrGoal: true,
      streamerMmrGoalTemplate: i % 2 ? 'sparks' : 'classic',
      streamerMmrGoalPaddingLeft: i * 2,
    },
    referenceSize: i > 2 ? { width: 2560, height: 1440 } : { width: 1920, height: 1080 },
  });
  const state = {
    activePrediction: {
      id: 'pred-1',
      createdAt: new Date(start).toISOString(),
      predictionWindowSeconds: 86,
      status: 'ACTIVE',
      title: 'Will they win?',
      outcomes: [
        { kind: 'yes', title: 'Да', channelPoints: i % 2 ? 2000 : 350 },
        { kind: 'no', title: 'Нет', channelPoints: 850 },
      ],
    },
    startedAt: 'fixture',
    protection: { draft: i % 3 === 1, topBar: i % 2 === 0, queue: i % 2 === 1, minimap: i % 2 === 0 },
    gsi: {
      connected: true,
      playerActivity: i % 2 ? 'playing' : 'spectating',
      gameState: i > 2 ? 'GAME_IN_PROGRESS' : 'PRE_GAME',
      matchId: String(7023 + i),
      playerTeam: i % 2 ? 'dire' : 'radiant',
      clockTime: i > 2 ? 10 : -3,
    },
    matchIntel: {
      players: [{ accountId: 12, slot: 2 }],
      notablePlayers: [{ slot: 2, name: 'Пример теста', countryCode: i % 2 ? 'RU' : 'FI' }],
      aegis: { accountId: 12, slot: 1, expiresAt: 150 },
      roshanStatus: { phase: i % 3 ? 'dead' : 'window', earliestRemaining: 121, latestRemaining: 228 },
    },
    streamerStats: {
      wins: 2,
      losses: 1,
      medal: { id: '8', stars: 2 },
      currentMmr: 6151,
      accountLeaderboardRank: 153,
      mmrGoal: {
        progress: 30.25,
        startMmr: 5000,
        currentMmr: 6151,
        targetMmr: 7000,
        remainingMmr: 849,
        wins: 8,
        losses: 1,
        winRate: 88.9,
        requiredWins: 34,
      },
    },
  };
  frame = JSON.stringify({ config, state });
  for (const client of clients) client.write('data: ' + frame + '\n\n');
}
(async () => {
  publish(0);
  const server = createServer((req, res) => {
    const p = new URL(req.url, 'http://localhost').pathname;
    if (p === '/api/events') {
      res.writeHead(200, { 'content-type': 'text/event-stream' });
      clients.add(res);
      res.write('data: ' + frame + '\n\n');
      res.on('close', () => clients.delete(res));
      return;
    }
    if (p === '/legacy' || p === '/current') {
      res.setHeader('content-type', 'text/html');
      res.end(
        p === '/legacy'
          ? html.replace('<script type="module" src="/overlay.js">', '<script src="/old.js">')
          : html,
      );
      return;
    }
    if (p === '/api/twitch/predictions/active/refresh' && req.method === 'POST') {
      refreshCount++;
      res.setHeader('content-type', 'application/json');
      res.end(frame);
      return;
    }
    if (p === '/old.js') {
      res.setHeader('content-type', 'text/javascript');
      res.end(legacy);
      return;
    }
    if (['/overlay.js', '/overlay.css', '/wasm/dota_overlay.js', '/wasm/dota_overlay_bg.wasm'].includes(p)) {
      res.setHeader(
        'content-type',
        p.endsWith('js') ? 'text/javascript' : p.endsWith('wasm') ? 'application/wasm' : 'text/css',
      );
      res.end(readFileSync(join('public', p)));
      return;
    }
    res.writeHead(404).end();
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  let browser;
  try {
    browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_BROWSER, headless: true });
    const pages = await Promise.all([browser.newPage(), browser.newPage()]);
    const errors = [];
    await Promise.all(
      pages.map((page) =>
        page.route('https://flagcdn.com/**', (route) => route.fulfill({ status: 200, body: '' })),
      ),
    );
    pages.forEach((page, i) => page.on('pageerror', (e) => errors.push(i + ' ' + e.message)));
    await Promise.all(
      pages.map((p, i) => p.goto('http://127.0.0.1:' + server.address().port + (i ? '/current' : '/legacy'))),
    );
    const dom = () =>
      [
        ...document.querySelectorAll(
          '#queueMask > *,#draftScreenMask > *,#topBarSlots > *,#minimapMask,#minimapMask div,#minimapMask img,#spectatorGameLabel,#matchIntel *,#streamerStats,#streamerStats *,#streamerMmrGoal,#streamerMmrGoal *,#predictionOverlay,#predictionOverlay *',
        ),
      ].map((el) => [
        el.id,
        [...el.classList].sort().join(' '),
        el.hidden,
        el.title,
        el.textContent,
        el.getAttribute('src'),
        Object.fromEntries([...el.style].sort().map((key) => [key, el.style.getPropertyValue(key)])),
      ]);
    for (let i = 0; i < 6; i++) {
      publish(i);
      await Promise.all(
        pages.map((p) =>
          p.waitForFunction((n) => document.querySelectorAll('#queueMask > *').length === n, i % 2 ? 1 : 4, {
            timeout: 12000,
          }),
        ),
      );
      if (i % 2 === 0)
        await Promise.all(
          pages.map((p) =>
            p.waitForFunction(
              (id) => document.querySelector('#spectatorGameLabel').textContent.includes(id),
              String(7023 + i),
              { timeout: 3000 },
            ),
          ),
        );
      await new Promise((r) => setTimeout(r, 800));
      const [before, after] = await Promise.all(pages.map((p) => p.evaluate(dom)));
      // The two subscriptions can tick on opposite sides of the same second.
      for (const rows of [before, after])
        for (const row of rows) {
          if (row[0] === 'predictionOverlay' || row[1] === 'predictionOverlayTimer')
            row[4] = row[4].replace(/\d+:\d\d$/, 'CLOCK');
        }
      assert.deepEqual(after, before, 'overlay frame ' + i);
      assert.deepEqual(errors, []);
    }
    const final = JSON.parse(frame);
    final.state.activePrediction.createdAt = new Date(start - 600000).toISOString();
    final.state.activePrediction.status = 'LOCKED';
    final.state.activePrediction.title = 'Final points';
    frame = JSON.stringify(final);
    for (const client of clients) client.write('data: ' + frame + '\n\n');
    await Promise.all(
      pages.map((p) =>
        p.waitForFunction(
          () =>
            document.querySelector('.predictionOverlayTitle')?.textContent === 'Final points' &&
            document.querySelector('.predictionOverlayTimer')?.textContent === '0:00',
        ),
      ),
    );
    await Promise.all(
      pages.map((p) =>
        p.waitForFunction(
          () => !document.querySelector('#predictionOverlay').classList.contains('visible'),
          undefined,
          { timeout: 8000 },
        ),
      ),
    );
    assert.equal(refreshCount, 2, 'each client refreshes the final result once');
    assert.deepEqual(errors, []);
    console.log(
      'Chromium parity passed for 6 OBS snapshots, prediction animation, final refresh and countdown expiry.',
    );
  } finally {
    if (browser) await browser.close();
    for (const c of clients) c.end();
    server.closeAllConnections();
    server.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
