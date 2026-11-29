// Source-checkout convenience command. The portable packages run the server binary directly.
import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const env = { ...process.env };
const windows = process.platform === 'win32';
const rustupCargo = join(homedir(), '.cargo', 'bin', windows ? 'cargo.exe' : 'cargo');
const cargo = existsSync(rustupCargo) ? rustupCargo : 'cargo';
if (windows && spawnSync('cmake', ['--version'], { stdio:'ignore' }).status !== 0) {
  const vswhere = join(env['ProgramFiles(x86)'] || '', 'Microsoft Visual Studio', 'Installer', 'vswhere.exe');
  if (existsSync(vswhere)) {
    const cmake = spawnSync(vswhere, ['-latest', '-products', '*', '-find', 'Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe'], { encoding:'utf8' }).stdout?.trim();
    if (cmake) env.Path = dirname(cmake.split(/\r?\n/)[0]) + ';' + (env.Path || env.PATH);
  }
}
const child = spawn(cargo, ['run', '--locked', '-p', 'dota-server', '--', ...process.argv.slice(2)], { cwd:root, env, stdio:'inherit' });
child.on('error', error => { console.error(error.message); process.exitCode = 1; });
child.on('exit', (code, signal) => { process.exitCode = code ?? (signal ? 1 : 0); });
