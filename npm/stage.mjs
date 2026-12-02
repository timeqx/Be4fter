import { accessSync, chmodSync, constants, copyFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const host = process.platform + '-' + process.arch;
const targets = ['win32-x64', 'win32-arm64', 'darwin-x64', 'darwin-arm64', 'linux-x64', 'linux-arm64'];
const flag = process.argv[2];

for (const target of flag === '--check-all' ? targets : [host]) {
  const binary = target.startsWith('win32-') ? 'be4fter.exe' : 'be4fter';
  const dest = join(root, 'npm', 'native', target, binary);
  if (!flag) {
    mkdirSync(dirname(dest), { recursive: true });
    copyFileSync(join(root, 'target', 'release', binary), dest);
    chmodSync(dest, 0o755);
  } else {
    try {
      accessSync(dest, !target.startsWith('win32-') && process.platform !== 'win32' ? constants.X_OK : constants.R_OK);
    } catch {
      const hint = flag === '--check-all'
        ? 'For a public release, publish the verified be4fter-<version>.tgz from the CI be4fter-npm artifact. npm run build stages only the host binary.'
        : 'Run npm run build on this platform before packing.';
      throw new Error('Missing or non-executable ' + target + ' binary. ' + hint);
    }
  }
}
