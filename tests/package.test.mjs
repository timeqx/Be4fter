import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const { version } = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));

test('partial staging directs maintainers to the verified release archive', () => {
  const scratch = mkdtempSync(join(tmpdir(), 'be4fter-partial-'));
  try {
    mkdirSync(join(scratch, 'npm'));
    const stage = join(scratch, 'npm', 'stage.mjs');
    copyFileSync(join(root, 'npm', 'stage.mjs'), stage);
    const result = spawnSync(process.execPath, [stage, '--check-all'], { encoding: 'utf8' });
    assert.notEqual(result.status, 0);
    assert.match(result.stderr, /be4fter-npm artifact/);
    assert.match(result.stderr, /host binary/);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});

test('installed npm tarball runs the example through the public CLI', () => {
  const scratch = mkdtempSync(join(tmpdir(), 'be4fter-package-'));
  const project = join(scratch, 'consumer');
  const npm = process.env.npm_execpath;
  assert.ok(npm, 'run with npm run test:package');
  mkdirSync(project);

  function run(cwd, args) {
    const result = spawnSync(process.execPath, [npm, ...args], {
      cwd, encoding: 'utf8',
      env: { ...process.env, npm_config_cache: join(scratch, 'cache'), npm_config_offline: 'true' }
    });
    assert.equal(result.status, 0, result.error?.message ?? (result.stdout + result.stderr));
    return result.stdout;
  }

  try {
    run(root, ['pack', '--pack-destination', scratch]);
    writeFileSync(join(project, 'package.json'), JSON.stringify({
      name: 'consumer', private: true, scripts: { test: 'node --test greet.test.mjs' }
    }));
    run(project, ['install', '--ignore-scripts', '--no-audit', '--no-fund', join(scratch, 'be4fter-' + version + '.tgz')]);
    const cli = (...args) => run(project, ['exec', '--', 'be4fter', ...args]);
    assert.equal(cli('--version').trim(), 'be4fter ' + version);
    cli('init', '--agent', 'claude', '--agent', 'gemini');
    for (const file of ['CLAUDE.md', 'GEMINI.md']) {
      assert.equal(readFileSync(join(project, file), 'utf8').trim(), '@AGENTS.md');
    }
    const example = join(project, 'node_modules', 'be4fter', 'examples', 'greeting');
    for (const name of ['greet.mjs', 'greet.test.mjs']) copyFileSync(join(example, name), join(project, name));
    for (const name of ['blueprint.json', 'tasks.json']) copyFileSync(join(example, name), join(project, '.be4fter', name));
    cli('approve', 'Approved greeting behavior');
    cli('before', 'T001');
    cli('after', 'T001');
    assert.match(cli('check'), /Release: ready/);
    const blueprint = join(project, '.be4fter', 'blueprint.json');
    const revised = JSON.parse(readFileSync(blueprint, 'utf8'));
    revised.requirements[0].checks = [['npm', 'test']];
    writeFileSync(blueprint, JSON.stringify(revised));
    cli('approve', 'Use the package test script');
    assert.match(cli('check'), /Release: ready/);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});

