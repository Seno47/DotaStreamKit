import { core, encode } from './rust-core.js';

export function predictionOutcomePoints(prediction) {
  return JSON.parse(core.prediction_points(encode(prediction)));
}

export function hasCompletePredictionOutcomePoints(prediction) {
  return predictionOutcomePoints(prediction) !== null;
}

export function hasPointsOnEveryPredictionOutcome(prediction) {
  return predictionOutcomePoints(prediction)?.every((points) => points > 0) ?? false;
}

export function isPredictionUncontested(prediction) {
  return predictionOutcomePoints(prediction)?.some((points) => points === 0) ?? false;
}

export function isLeftActiveGameViewCancelSignal(previous, gsi) {
  return core.prediction_left(encode(previous), encode(gsi));
}

export function shouldContinueLeftGameViewCancelCandidate(candidate, gsi) {
  return core.prediction_continue(encode(candidate), encode(gsi));
}

export function isPredictionProfileCompatibleWithActivity(profile, playerActivity) {
  return core.prediction_compatible(profile ?? '', playerActivity ?? '');
}

export function withPredictionCreationLifecycle(meta, options = {}) {
  return JSON.parse(core.prediction_creation(encode(meta), encode(options)));
}

export function buildTwitchPredictionCreateBody(options) {
  return JSON.parse(core.prediction_body(encode(options)));
}

export function shouldAutoLockPredictionAtGameTime(prediction, meta, settings, gsi) {
  return core.prediction_lock(prediction?.status ?? '', encode(meta),
    encode({ autoLockAtGameSeconds: settings?.autoLockAtGameSeconds }), encode({ clockTime: gsi?.clockTime }));
}
