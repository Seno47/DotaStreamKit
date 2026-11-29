import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join } from 'node:path';

// Both servers run against the same API contracts and isolated data fixtures.
export function spawnServer(options) {
  const native = process.env.DOTASTREAMKIT_TEST_SERVER_BIN || join(options.cwd, 'target', 'debug', process.platform === 'win32' ? 'dota-server.exe' : 'dota-server');
  options = { ...options, env: { ...options.env, DOTASTREAMKIT_SKIP_LEGACY_DATA: '1', DOTASTREAMKIT_SKIP_UPDATE_CHECK: '1', DOTASTREAMKIT_SKIP_RANK_LOOKUPS: '1' } };
  if (process.env.DOTASTREAMKIT_TEST_LEGACY === '1') return spawn(process.execPath, ['src/server.js'], options);
  if (!existsSync(native)) throw new Error('Build the native API test host with cargo build --locked -p dota-server.');
  return spawn(native, [], options);
}
