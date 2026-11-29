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
  { name: 'dota-dashboard', outDir: join(root, 'public', 'wasm') },
  { name: 'dota-overlay', outDir: join(root, 'public', 'wasm') }
];
const flags = process.env.CARGO_ENCODED_RUSTFLAGS?.split('\x1f')
  ?? (process.env.RUSTFLAGS || '').split(/\s+/).filter(Boolean);
const cargoHome = resolve(process.env.CARGO_HOME || join(homedir(), '.cargo'));
flags.push('--remap-path-prefix', `${cargoHome}=/cargo`, '--remap-path-prefix', `${resolve(root)}=/workspace`);
const buildArgs = ['build', '--locked', '--release', '--target', 'wasm32-unknown-unknown', '--target-dir', targetDir, '--lib'];
const buildEnv = { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join('\x1f') };
function bind({ name, outDir }) {
  mkdirSync(outDir, { recursive: true });
  run('wasm-bindgen', ['--target', 'web', '--no-typescript', '--out-dir', outDir,
    join(targetDir, 'wasm32-unknown-unknown', 'release', name.replaceAll('-', '_') + '.wasm')]);
}

const [game, ...browsers] = crates;
run('cargo', [...buildArgs, '-p', game.name, '--features', 'js-api'], buildEnv);
bind(game);
// Browser code links game rules without pulling the Node WebAssembly interface into its own binary.
run('cargo', [...buildArgs, ...browsers.flatMap(({ name }) => ['-p', name])], buildEnv);
for (const browser of browsers) bind(browser);
