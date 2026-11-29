import { readFileSync } from 'node:fs';
import { initSync } from './wasm/dota_game_core.js';

initSync({ module: readFileSync(new URL('./wasm/dota_game_core_bg.wasm', import.meta.url)) });

export * as core from './wasm/dota_game_core.js';
export const encode = (value) => JSON.stringify(value ?? null);
