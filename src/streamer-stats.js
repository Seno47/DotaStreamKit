import { core, encode } from './rust-core.js';

export const streamOfflineGraceMs = 60_000;
export const rankMedalThresholds = JSON.parse(core.rank_thresholds());
export const calibrationMedal = rankMedalFromMmr(0);

export function repairMojibakeText(value) {
  return core.repair_name(String(value || ''));
}

export function normalizeStreamerStatsConfig(config) {
  const normalized = JSON.parse(core.stats_settings(encode(config)));
  for (const key of Object.keys(normalized)) {
    if (key === '__proto__' || key === 'constructor' || key === 'prototype') continue;
    config[key] = normalized[key];
  }
}

export function normalizeStreamerStatsState(state) {
  return JSON.parse(core.stats_normalize(encode(state)));
}

export function rankMedalFromMmr(mmr) {
  return JSON.parse(core.rank_mmr(encode(mmr)));
}

export function rankMedalFromRankTier(rankTier) {
  return JSON.parse(core.rank_tier(encode(rankTier)));
}

export function selectStreamerMedal(options) {
  return JSON.parse(core.rank_select(encode(options)));
}

export function applyStreamerMatchResult(state, config, result, matchId, now = new Date(), options = {}) {
  const update = JSON.parse(core.stats_apply(encode(state), encode(config), result ?? '', encode(matchId),
    now.toISOString(), options.countStreamSession !== false));
  return update.changed ? update : { state, config, changed: false, configChanged: false };
}

export function updateStreamerSessionPresence(state, effectiveOnline, now = new Date(), options = {}) {
  const elapsed = now.getTime() - Date.parse(state?.offlineSince);
  return JSON.parse(core.stats_presence(encode(state), encode(effectiveOnline), now.toISOString(), elapsed, encode(options)));
}

export function restorePreviousStreamerSession(state, now = new Date()) {
  return JSON.parse(core.stats_restore(encode(state), now.toISOString()));
}

export function resetStreamerSession(state, now = new Date()) {
  return JSON.parse(core.stats_reset(encode(state), now.toISOString()));
}

export function resetStreamerGoalRecord(state, accountId) {
  return JSON.parse(core.stats_goal(encode(state), encode(accountId)));
}
