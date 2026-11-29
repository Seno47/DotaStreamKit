import { core, encode } from './rust-core.js';

export const aegisDurationSeconds = 5 * 60;
export const roshanRespawnMinSeconds = 8 * 60;
export const roshanRespawnMaxSeconds = 11 * 60;

export function normalizeAccountId(value) {
  return core.game_account(encode(typeof value === 'bigint' ? String(value) : value)) ?? null;
}

export function collectMatchPlayers(payload) {
  return JSON.parse(core.game_players(encode(payload)));
}

export function updateMatchIntel(previousIntel, payload, gsi, players) {
  return JSON.parse(core.game_intel(encode(previousIntel), encode(payload), encode(gsi), encode(players)));
}

export function notablePlayersFromRankCache(players, getCachedRank, customPlayers = []) {
  const ranks = Object.fromEntries(players.filter((p) => p.accountId)
    .map(({ accountId }) => [accountId, getCachedRank(String(accountId))]));
  return JSON.parse(core.game_notable(encode(players), encode(ranks), encode(customPlayers)));
}
