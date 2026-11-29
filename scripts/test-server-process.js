import { spawn } from 'node:child_process';

// Both servers run against the same API contracts and isolated data fixtures.
export function spawnServer(options) {
  const native = process.env.DOTASTREAMKIT_TEST_SERVER_BIN;
  options = { ...options, env: { ...options.env, DOTASTREAMKIT_SKIP_LEGACY_DATA: '1', DOTASTREAMKIT_SKIP_UPDATE_CHECK: '1', DOTASTREAMKIT_SKIP_RANK_LOOKUPS: '1' } };
  return native ? spawn(native, [], options) : spawn(process.execPath, ['src/server.js'], options);
}
