import { core, encode } from './rust-core.js';

export function isDotaMainMenu(gsi, dotaProcess) {
  return core.main_menu(encode(gsi), encode(dotaProcess));
}

export function parseMmrFromOcrText(text) {
  return core.mmr(String(text || '')) ?? null;
}

export function selectMenuMmrOcrResult(brightResult = {}, dimResult = {}) {
  return JSON.parse(core.select_mmr(encode(brightResult), encode(dimResult)));
}
