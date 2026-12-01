#!/usr/bin/env node
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const target = process.platform + '-' + process.arch;
const name = process.platform === 'win32' ? 'be4fter.exe' : 'be4fter';
const binary = fileURLToPath(new URL('../native/' + target + '/' + name, import.meta.url));
const result = spawnSync(binary, process.argv.slice(2), { stdio: 'inherit' });

if (result.error) {
  console.error('be4fter: cannot launch ' + target + ' binary (' + result.error.message + ').');
  process.exitCode = 2;
} else if (result.signal) {
  process.kill(process.pid, result.signal);
} else {
  process.exitCode = result.status;
}
