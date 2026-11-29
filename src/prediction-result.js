import { core, encode } from './rust-core.js';

export function inferPredictionResult(meta, gsi, inferMatchResult = () => null) {
  const useMatchResult = !meta?.type || meta.type === 'manual' || meta.type === 'win_loss';
  const matchResult = useMatchResult ? inferMatchResult(gsi) : null;
  return core.prediction_result(encode(meta), encode(gsi), matchResult ?? '') ?? null;
}

export function latchPredictionResult(meta, gsi, inferMatchResult = () => null, now = new Date()) {
  if (meta?.latchedResult === 'yes' || meta?.latchedResult === 'no') {
    return { result: meta.latchedResult, meta, changed: false };
  }
  const result = inferPredictionResult(meta, gsi, inferMatchResult);
  if (!result) return { result: null, meta, changed: false };
  return { result, meta: { ...meta, latchedResult: result, latchedAt: now.toISOString() }, changed: true };
}
