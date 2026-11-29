import { core, encode } from './rust-core.js';

export function collectDraftHeroCounts({ allplayers, players, draft } = {}, playerTeam = null, playerHeroPicked = false) {
  return JSON.parse(core.draft_counts(encode({ allplayers, players, draft }), encode(playerTeam), playerHeroPicked));
}

export function inferOwnPickPhase({ previous = {}, payload = {}, gameState, playerHeroPicked, playerTeam, lifecycle }) {
  const { ownPickPhaseEnded, ownPickPhaseTargetCount } = previous;
  const { allplayers, players, draft } = payload;
  return JSON.parse(core.draft_phase(encode({
    previous: { ownPickPhaseEnded, ownPickPhaseTargetCount }, payload: { allplayers, players, draft },
    gameState, playerHeroPicked, playerTeam, lifecycle
  })));
}
