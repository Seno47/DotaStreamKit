import { spawnSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const targetDir = join(root, 'target');
function run(program, args, env = process.env) {
  const result = spawnSync(program, args, { cwd: root, stdio: 'inherit', env });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}
const crates = [
  { name: 'dota-game-core', outDir: join(root, 'src', 'wasm') },
  { name: 'dota-overlay', outDir: join(root, 'public', 'wasm') }
];
const flags = process.env.CARGO_ENCODED_RUSTFLAGS?.split('\x1f')
  ?? (process.env.RUSTFLAGS || '').split(/\s+/).filter(Boolean);
const cargoHome = resolve(process.env.CARGO_HOME || join(homedir(), '.cargo'));
flags.push('--remap-path-prefix', `${cargoHome}=/cargo`, '--remap-path-prefix', `${resolve(root)}=/workspace`);
run('cargo', ['build', '--locked', '--release', '--target', 'wasm32-unknown-unknown',
  '--target-dir', targetDir, ...crates.flatMap(({ name }) => ['-p', name]), '--lib'],
  { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join('\x1f') });
for (const { name, outDir } of crates) {
  mkdirSync(outDir, { recursive: true });
  run('wasm-bindgen', ['--target', 'web', '--no-typescript', '--out-dir', outDir,
    join(targetDir, 'wasm32-unknown-unknown', 'release', name.replaceAll('-', '_') + '.wasm')]);
}
