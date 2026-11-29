// Replay the same deterministic game ticks against the frozen pre-migration implementation.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { performance } from 'node:perf_hooks';
import { createContext, runInContext } from 'node:vm';
import { fileURLToPath } from 'node:url';
import { core, encode } from './rust-fixtures/rust-core.js';
import { collectMatchPlayers, updateMatchIntel } from './rust-fixtures/game-intel.js';
import { inferPredictionResult } from './rust-fixtures/prediction-result.js';

const root = fileURLToPath(new URL('..', import.meta.url));
const revision = '5172c2c';
function source(file) {
  return execFileSync('git', ['show', `${revision}:src/${file}.js`], { cwd: root, encoding: 'utf8' });
}
const legacyServer = source('server');
function between(start, end) {
  const first = legacyServer.indexOf(start);
  const last = legacyServer.indexOf(end, first + start.length);
  assert.ok(first >= 0 && last > first);
  return legacyServer.slice(first, last);
}
function legacyModule(name, globals = {}) {
  const context = createContext(globals);
  runInContext(source(name).replace(/^export /gm, ''), context);
  return context;
}
const draftReference = legacyModule('draft-phase');
const intelReference = legacyModule('game-intel');
const predictionReference = legacyModule('prediction-result');
const reference = createContext({
  normalizeAccountId: intelReference.normalizeAccountId,
  inferOwnPickPhase: draftReference.inferOwnPickPhase,
  runtime: { state: { streamerStats: {} } },
});
const oldSnapshot = runInContext(
  [
    between('const inGameStatePattern', 'const dotaProcessName'),
    between('const dotaHeroNamesById', 'const defaultConfig'),
    between('function buildRosterDebug', 'function findStreamerMatchPlayer'),
    between('function inferQueueSearchSignal', 'async function maybeAutomatePrediction'),
    between('function normalizeTeam(value)', 'function normalizeDeploymentConfig'),
    between('function normalizeDraftTeam', 'function clampInt'),
    between('function formatHeroName', 'function randomRange'),
    '(function(previous, payload, matchPlayers, streamerMatchPlayer) {',
    between('  const lifecyclePrevious = gsiLifecyclePrevious(previous);', '  runtime.state.gsi = gsi;')
      .replace('  const matchPlayers = collectMatchPlayers(payload);', '')
      .replace('  const streamerMatchPlayer = findStreamerMatchPlayer(payload, matchPlayers);', ''),
    'return gsi; })',
  ].join('\n'),
  reference,
);

const oldPrediction = predictionReference.inferPredictionResult;
const states = [
  null,
  'INIT',
  'HERO_SELECTION',
  'STRATEGY_TIME',
  'TEAM_SHOWCASE',
  'PRE_GAME',
  'GAME_IN_PROGRESS',
  'POST_GAME',
  'DISCONNECT',
];
const activities = [undefined, '', 'playing', 'spectating', 'watch', 'menu', 'unknown'];
const predictionTypes = [
  'win_loss',
  'manual',
  'radiant_win',
  'dire_win',
  'streamer_deaths',
  'streamer_assists',
  'streamer_kills',
  'game_duration_at_least',
  'last_hits_by_minute',
  'no_death_until',
  'radiant_kills_by_minute',
  'total_kills_by_minute',
  'dire_kills_by_minute',
  'custom_condition',
];
let ticks = 0;
const start = performance.now();
for (let seed = 1; seed <= 256; seed++) {
  let n = seed;
  function next(max) {
    n = (Math.imul(n, 1664525) + 1013904223) >>> 0;
    return Math.floor((n / 4294967296) * max);
  }
  function pick(values) {
    return values[next(values.length)];
  }
  let previous = {};
  let previousIntel = {};
  for (let tick = 0; tick < 24; tick++) {
    const clock = pick([undefined, null, -5, 0, 59, 60, 61, 600, 1800]);
    const packet = JSON.parse(
      JSON.stringify({
        map: {
          game_state: pick(states),
          matchid: pick([undefined, 0, '11', '12']),
          clock_time: clock,
          win_team: pick(['radiant', 'dire', 2, 3, undefined]),
          name: pick(['', 'hero_demo', undefined]),
        },
        player: {
          activity: pick(activities),
          player_slot: pick([0, 128, undefined]),
          kills: pick([undefined, null, '2', 7, 15]),
        },
        hero: pick([undefined, {}, { id: 14 }, { name: 'npc_dota_hero_furion' }, { hero_id: 145 }]),
        allplayers: Object.fromEntries(
          Array.from({ length: next(12) }, (_, i) => [
            `player${i}`,
            {
              accountid: i + 1,
              team_name: i < 6 ? 'radiant' : 'dire',
              player_slot: i < 6 ? Math.max(0, i - 1) : i + 122,
              hero_id: i + 1,
              kills: next(30),
              deaths: pick([2, 3, undefined]),
              assists: next(30),
            },
          ]),
        ),
        events: pick([
          undefined,
          [],
          [{ event_type: 'roshan_killed', game_time: clock }],
          [{ event_type: 'aegis_picked_up', player_id: 0, game_time: clock }],
          [{ event_type: 'roshan_respawned' }],
        ]),
        items: pick([undefined, {}, { slot0: { name: 'item_aegis' } }, { slot0: { name: 'item_blink' } }]),
        draft: pick([undefined, { active_team: 'dire' }, { radiant_picks: [1, 2], dire_picks: [6, 7] }]),
      }),
    );
    const players = collectMatchPlayers(packet);
    const oldPlayers = JSON.parse(JSON.stringify(intelReference.collectMatchPlayers(packet)));
    assert.deepEqual(players, oldPlayers, `roster seed=${seed} tick=${tick}`);
    const streamer = null;
    const expected = JSON.parse(JSON.stringify(oldSnapshot(previous, packet, players, streamer)));
    const now = expected.lastSeenAt;
    expected.lifecycleSeed.lastSeenAt = now;
    delete expected.rosterDebug; // Host presentation, attached after either reducer returns.
    const current = JSON.parse(
      core.gsi_snapshot(encode(previous), encode(packet), encode(players), 'null', 'null', now),
    );
    assert.deepEqual(current, expected, `snapshot seed=${seed} tick=${tick}`);
    const meta = {
      type: pick(predictionTypes),
      deadlineSeconds: 60,
      target: 5,
      condition: pick(['game_duration_at_least', 'metric_reaches_target', 'metric_by_minute']),
      metric: pick(['total_kills', 'clock_minutes', 'deaths']),
    };
    assert.equal(
      inferPredictionResult(meta, current),
      oldPrediction(meta, expected),
      `settlement seed=${seed} tick=${tick}`,
    );
    const oldIntel = JSON.parse(
      JSON.stringify(intelReference.updateMatchIntel(previousIntel, packet, expected, oldPlayers)),
    );
    const intel = updateMatchIntel(previousIntel, packet, current, players);
    assert.deepEqual(intel, oldIntel, `match intel seed=${seed} tick=${tick}`);
    previousIntel = oldIntel;
    previous = expected;
    ticks++;
  }
}
console.log(
  `Rust/JavaScript parity passed: 256 seeds, ${ticks} GSI snapshots, rosters, match intel and prediction decisions (${Math.round(performance.now() - start)} ms).`,
);

const defaults = JSON.parse(readFileSync(new URL('../src/default-config.json', import.meta.url)));
const templateRuntime = { state: { gsi: {}, matchIntel: { players: [] } } };
const templateContext = createContext({ defaultConfig: defaults, runtime: templateRuntime });
const referenceDraft = runInContext([
  between('const dotaHeroNamesById', 'const defaultConfig'),
  between('function buildPredictionDraft', 'async function getPredictions'),
  'buildPredictionDraft',
].join('\n'), templateContext);
function randomFor(seed) {
  return () => ((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296);
}
let templates = 0;
for (const profile of ['own', 'spectator']) {
  const settings = structuredClone(profile === 'own' ? defaults.predictions : defaults.spectatorPredictions);
  settings.customTemplates = [{ id: 'custom_example', condition: 'metric_at_least', metric: 'kills',
    min: 3, max: 20, minMinute: 5, maxMinute: 10, weight: 85,
    titleTemplate: '{radiant_hero_2} {target} {minute} {dire_player_1}', yesTitle: '{winning_team}', noTitle: '{hero}' }];
  for (let i = 0; i < 180; i++) {
    const gsi = templateRuntime.state.gsi = i % 4 ? { heroId: 14, activeMatchId: '123',
      playerTeam: 'radiant', clockTime: 300, radiantTeamName: 'Team A', winTeam: 'dire' } : {};
    const players = templateRuntime.state.matchIntel.players = [
      { team: 'radiant', slot: 2, hero: 1, name: 'B', accountId: '567' },
      { team: 'radiant', slot: 1, hero: 'npc_dota_hero_furion', name: 'A' },
      { team: 'dire', slot: 0, hero: 14, name: 'C' },
    ];
    const ids = [...Object.keys(settings.types), 'custom_example'];
    settings.selectedType = ids[i % ids.length];
    settings.selectionMode = i % 3 ? 'selected' : 'random';
    const overrides = i % 11 ? {} : { title: 'Manual?', winTitle: 'Y', loseTitle: 'N' };
    const seed = Math.imul(i + 1, 997);
    templateContext.random = randomFor(seed);
    runInContext('Math.random = random', templateContext);
    const expected = referenceDraft(overrides, settings, profile);
    const actual = JSON.parse(core.prediction_template(encode({
      settings, gsi, players, profile, overrides, fallback: defaults.predictions.types.win_loss,
    }), randomFor(seed)));
    assert.deepEqual(actual, JSON.parse(JSON.stringify(expected)), profile + ' template ' + i);
    templates++;
  }
}
console.log(templates + ' prediction drafts matched the original implementation');

const cfgRef = createContext({
  defaultConfig: defaults, structuredClone, process: { platform: 'win32' },
  merge: legacyModule('safe-merge').merge, normalizeAccountId: intelReference.normalizeAccountId,
  normalizeStreamerStatsConfig: legacyModule('streamer-stats', { Buffer, TextDecoder }).normalizeStreamerStatsConfig,
});
runInContext([
  between('const customPredictionConditions', 'const dotaHeroNamesById'),
  between('function normalizeDeploymentConfig', 'function effectiveBaseUrl'),
  between('function normalizePredictionSettings', 'async function startTwitchAuth'),
  between('function allPredictionTypes', 'function predictionVariables'),
  between('function normalizeCountryCode', 'function computeProtection'),
  'Date.now = () => 1740000000000',
].join('\n'), cfgRef);
let sections = 0;
for (const [key, fn] of Object.entries({
  ui: 'normalizeUiConfig', deployment: 'normalizeDeploymentConfig', updates: 'normalizeUpdateConfig',
  twitch: 'normalizeTwitchConfig', predictions: 'normalizePredictionSettings', spectatorPredictions: 'normalizePredictionSettings',
  matchIntel: 'normalizeMatchIntelConfig', spectatorMatchIntel: 'normalizeMatchIntelConfig',
})) {
  const fallback = defaults[key] || defaults.protection[key];
  for (const fields of [{}, { windowSeconds: '99x', selectionMode: 'wrong', customTemplates: [{ id: '--XX--', max: 60 }, {}] },
    { publicBaseUrl: ' example.com/ ', targetChannelLogin: ' @MiX ', language: 'pl', showAegisRoshan: false,
      streamerMmrGoalSplitPositionsMigrated: false, overlayPositions: { streamerMmrGoal: { x: 17, y: -11 } },
      customPlayers: [{ dotaId: '76561197960265729', nickname: ' X ', countryCode: 'us' }] }]) {
    const input = { ...structuredClone(fallback), ...fields };
    const expected = structuredClone(input);
    cfgRef[fn](expected, key.endsWith('redictions') ? fallback : { spectatorLabel: key === 'spectatorMatchIntel' });
    const actual = JSON.parse(core.config_section(key, encode(input), encode(fallback), true, 1740000000000));
    assert.deepEqual(actual, JSON.parse(JSON.stringify(expected)), key);
    sections++;
  }
}
console.log(sections + ' stored settings fixtures matched the original implementation');
