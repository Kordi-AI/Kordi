import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { SHARED_PATHS, loadInventory } from './select-checks.mjs';

const repoRoot = fileURLToPath(new URL('../..', import.meta.url));
const runCheck = path.join(repoRoot, 'scripts/ci/run-check.mjs');
const selectChecks = path.join(repoRoot, 'scripts/ci/select-checks.mjs');
const requiredGroupIds = ['frontend', 'visual', 'browser', 'server', 'migrations', 'desktop', 'ios', 'hygiene'];
const expectedSharedPaths = [
  'legal/**',
  'scripts/licenses*',
  'scripts/licenses/**',
  'pnpm-lock.yaml',
  'Cargo.lock',
  'package.json',
  'Cargo.toml',
  'rust-toolchain*',
  'pnpm-workspace.yaml',
  'tsconfig*.json',
  '.github/workflows/**',
  'scripts/ci/**',
  'scripts/prepare-ci-postgres.sh',
  'scripts/test-cloud-migrations.sh',
  'scripts/prepare-tauri-sidecar-placeholders.sh',
];
const packageJson = JSON.parse(readFileSync(path.join(repoRoot, 'package.json'), 'utf8'));
const scripts = packageJson.scripts;

function spawnNode(script, args, options = {}) {
  return spawnSync(process.execPath, [script, ...args], {
    cwd: repoRoot,
    encoding: 'utf8',
    ...options,
  });
}

test('inventory parses with a supported version', () => {
  const inventory = loadInventory();
  assert.equal(inventory.version, 1);
  assert.ok(Array.isArray(inventory.groups));
  assert.equal(inventory.groups.length, requiredGroupIds.length);
});

test('every required group id appears exactly once in the documented order', () => {
  const ids = loadInventory().groups.map((group) => group.id);
  assert.deepEqual(ids, requiredGroupIds);
  assert.equal(new Set(ids).size, ids.length);
});

test('every group declares a workflow, command, runner, and expected outputs', () => {
  for (const group of loadInventory().groups) {
    assert.match(group.workflow, /^[a-z0-9-]+\.yml$/, group.id);
    assert.ok(group.command.trim().length > 0, group.id);
    assert.ok(group.runner.trim().length > 0, group.id);
    assert.ok(group.title.trim().length > 0, group.id);
    assert.ok(Array.isArray(group.outputs) && group.outputs.length > 0, group.id);
    assert.ok(group.outputs.every((output) => output.trim().length > 0), group.id);
    assert.ok(Number.isInteger(group.timeoutMinutes) && group.timeoutMinutes > 0, group.id);
    assert.equal(typeof group.always, 'boolean', group.id);
    assert.equal(typeof group.serial, 'boolean', group.id);
    assert.ok(Array.isArray(group.paths), group.id);
    if (!group.always) {
      assert.ok(group.paths.length > 0, group.id);
    }
  }
});

test('every group command maps to a non-empty package.json script', () => {
  for (const group of loadInventory().groups) {
    const match = group.command.match(/^pnpm ([a-z0-9:_-]+)$/);
    assert.ok(match, `${group.id} command must be a pnpm script: ${group.command}`);
    const script = scripts[match[1]];
    assert.ok(script, `${group.id} references missing package.json script ${match[1]}`);
    assert.ok(script.trim().length > 0, `${group.id} script ${match[1]} is empty`);
  }
});

test('package.json script references resolve to existing scripts', () => {
  const builtins = new Set([
    'exec', 'install', 'run', 'dlx', 'add', 'remove', 'update', 'why', 'list', 'audit',
    'publish', 'pack', 'prune', 'store', 'fetch', 'env', 'config', 'init', 'import', 'link',
    'root', 'bin', 'doctor', 'licenses', 'outdated', 'patch', 'server',
  ]);
  for (const [name, command] of Object.entries(scripts)) {
    for (const match of command.matchAll(/pnpm\s+([a-z0-9][a-z0-9:_-]*)/g)) {
      const referenced = match[1];
      if (builtins.has(referenced)) {
        continue;
      }
      assert.ok(scripts[referenced], `${name} references missing script ${referenced}`);
    }
  }
});

test('shared commands and legacy aliases are preserved', () => {
  const requiredScripts = [
    'check:ci',
    'check:frontend',
    'check:visual',
    'check:browser',
    'check:server',
    'check:migrations',
    'check:desktop',
    'check:ios',
    'check:hygiene',
    'check:english',
    'check:whitespace',
    'check:rust',
    'check:rust:fmt',
    'check:rust:clippy',
    'check:rust:deps',
    'check:rust:test',
    'check:rust:test:core',
    'check:rust:test:desktop',
    'test:scripts',
    'test:ci-scripts',
    'privacy:check',
    'maintainability:check',
    'lint:suppressions:check',
    'select:checks',
  ];
  for (const name of requiredScripts) {
    assert.ok(scripts[name], `missing package.json script ${name}`);
  }
  assert.match(scripts['check:ci'], /select-checks\.mjs/);
  assert.match(scripts['select:checks'], /select-checks\.mjs/);
});

test('platform-bound groups use macOS runners and portable groups use Linux', () => {
  const groups = new Map(loadInventory().groups.map((group) => [group.id, group]));
  for (const id of ['visual', 'browser', 'desktop', 'ios']) {
    assert.ok(/^(macos|xcode)-/.test(groups.get(id).runner), id);
  }
  for (const id of ['frontend', 'server', 'migrations', 'hygiene']) {
    assert.equal(groups.get(id).runner, 'ubuntu-latest', id);
  }
  assert.equal(groups.get('hygiene').always, true);
});

test('check:visual compares Chromium and every WebKit project in one run', () => {
  const visual = loadInventory().groups.find((group) => group.id === 'visual');
  assert.equal(visual.command, 'pnpm check:visual');
  assert.equal(scripts['check:visual'], "pnpm --dir app/desktop test:visual --project chromium --project 'webkit-*'");
  assert.ok(visual.prerequisites.includes('playwright-chromium'));
  assert.ok(visual.prerequisites.includes('playwright-webkit'));
  // WebKit-only focus and layout regressions these projects caught must stay covered.
  const config = readFileSync(path.join(repoRoot, 'app/desktop/playwright.visual.config.ts'), 'utf8');
  for (const project of ['webkit-emoji-picker', 'webkit-focus', 'webkit-start-chat', 'webkit-pinned-stack', 'webkit-group-info']) {
    assert.match(config, new RegExp(`name: '${project}'`), project);
  }
});

test('check:ios compiles the shared Kordi Beta scheme unsigned for the simulator', () => {
  const scheme = path.join(repoRoot, 'app/ios/Kordi.xcodeproj/xcshareddata/xcschemes/Kordi Beta.xcscheme');
  assert.ok(existsSync(scheme), 'shared Kordi Beta scheme must exist');
  const command = scripts['check:ios'];
  assert.match(command, /-scheme 'Kordi Beta'/);
  assert.match(command, /-configuration Beta/);
  assert.match(command, /generic\/platform=iOS Simulator/);
  assert.match(command, /CODE_SIGNING_ALLOWED=NO/);
  assert.match(command, /CODE_SIGNING_REQUIRED=NO/);
});

test('check:ios:test runs the KordiUnit plan of the Kordi Beta scheme unsigned on a simulator', () => {
  const groups = new Map(loadInventory().groups.map((group) => [group.id, group]));
  assert.equal(groups.get('ios').command, 'pnpm check:ios:test');
  assert.equal(scripts['check:ios:test'], 'bash scripts/ci/run-ios-tests.sh --plan KordiUnit');
  assert.equal(scripts['check:ios:hosted'], 'bash scripts/ci/run-ios-tests.sh --plan KordiHostedUI');
  const scheme = readFileSync(path.join(repoRoot, 'app/ios/Kordi.xcodeproj/xcshareddata/xcschemes/Kordi Beta.xcscheme'), 'utf8');
  for (const plan of ['KordiAll', 'KordiUnit', 'KordiHostedUI']) {
    assert.ok(existsSync(path.join(repoRoot, `app/ios/${plan}.xctestplan`)), `${plan}.xctestplan must exist`);
    assert.match(scheme, new RegExp(`reference = "container:${plan}\\.xctestplan"`));
  }
  // The merge gate skips exactly the non-gating hosted tests; moving a test between
  // the plans needs the owner's approval.
  const testTarget = (plan) =>
    JSON.parse(readFileSync(path.join(repoRoot, `app/ios/${plan}.xctestplan`), 'utf8')).testTargets[0];
  const hosted = [
    'ConversationScrollNavigationTests/testGoToLatestAfterFarHistoryJumpsShowsTheLatestRows()',
  ];
  assert.deepEqual(testTarget('KordiUnit').skippedTests, hosted);
  assert.deepEqual(testTarget('KordiHostedUI').selectedTests, hosted);
  assert.equal(testTarget('KordiAll').skippedTests, undefined);

  const printPlan = (env) => {
    const result = spawnSync('bash', [path.join(repoRoot, 'scripts/ci/run-ios-tests.sh'), '--print-plan'], {
      cwd: repoRoot,
      encoding: 'utf8',
      env: { ...process.env, ...env },
    });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim().split('\n');
  };
  const home = path.join(os.tmpdir(), 'kordi-ios-home');
  const local = printPlan({ GITHUB_ACTIONS: '', HOME: home, KORDI_IOS_TEST_LOCK_DIR: '' });
  assert.equal(local[0], `lock: ${home}/Library/Caches/kordi-ios-tests/run.lock`);
  assert.match(local[1], /^simulator: shared "Kordi iOS Tests" \(.*iPhone-17-Pro\), shut down after the run$/);
  const ci = printPlan({ GITHUB_ACTIONS: 'true' });
  assert.match(ci[0], /^simulator: new .*iPhone-17-Pro, deleted after the run$/);
  const [build, run] = ci.filter((line) => line.startsWith('xcodebuild '));
  for (const command of [build, run]) {
    assert.match(command, /-scheme Kordi\\ Beta/);
    assert.match(command, /-configuration Beta/);
    assert.match(command, /-testPlan KordiUnit/);
    assert.match(command, /CODE_SIGNING_ALLOWED=NO/);
    assert.match(command, /CODE_SIGNING_REQUIRED=NO/);
  }
  assert.match(build, /platform=iOS Simulator,id=<simulator>.* ONLY_ACTIVE_ARCH=YES build-for-testing$/);
  assert.match(run, /test-without-building$/);
});

test('local iOS test runs take one machine-wide lock and release it on every exit', (t) => {
  const temp = mkdtempSync(path.join(os.tmpdir(), 'kordi-ios-lock-'));
  t.after(() => rmSync(temp, { recursive: true, force: true }));
  // A stub xcrun reports no simulator runtime, so a run fails right after taking the lock.
  const bin = path.join(temp, 'bin');
  mkdirSync(bin);
  writeFileSync(path.join(bin, 'xcrun'), '#!/bin/sh\necho \'{"runtimes":[]}\'\n', { mode: 0o755 });
  const lockRoot = path.join(temp, 'locks');
  const lock = path.join(lockRoot, 'run.lock');
  const run = (timeout) => spawnSync('bash', [path.join(repoRoot, 'scripts/ci/run-ios-tests.sh')], {
    cwd: repoRoot,
    encoding: 'utf8',
    timeout,
    env: { ...process.env, PATH: `${bin}:${process.env.PATH}`, GITHUB_ACTIONS: '', KORDI_IOS_TEST_LOCK_DIR: lockRoot },
  });

  const ended = spawnSync('true').pid;
  mkdirSync(lock, { recursive: true });
  writeFileSync(path.join(lock, 'pid'), String(ended));
  const failed = run(30_000);
  assert.notEqual(failed.status, 0);
  assert.match(failed.stdout, new RegExp(`removing a lock left by an ended iOS test run \\(process ${ended}\\)`));
  assert.match(failed.stderr, /no available iOS runtime/);
  assert.ok(!existsSync(lock), 'a failed run releases the lock');

  mkdirSync(lock, { recursive: true });
  writeFileSync(path.join(lock, 'pid'), String(process.pid));
  const waiting = run(2_000);
  assert.match(waiting.stdout, new RegExp(`waiting for another iOS test run \\(process ${process.pid}\\) to finish`));
  assert.equal(readFileSync(path.join(lock, 'pid'), 'utf8'), String(process.pid), 'a waiting run leaves the holder\'s lock');
});

test('hygiene wrapper keeps local defaults and honors the explicit CI comparison', () => {
  const wrapper = path.join(repoRoot, 'scripts/ci/run-hygiene.sh');
  assert.match(scripts['check:hygiene'], /run-hygiene\.sh/);

  const base = 'a'.repeat(40);
  const head = 'b'.repeat(40);
  const local = spawnSync('bash', [wrapper, '--print-plan'], {
    cwd: repoRoot,
    encoding: 'utf8',
    env: { ...process.env, KORDI_CI_BASE: '', KORDI_CI_HEAD: '', KORDI_HYGIENE_BASE: '' },
  });
  assert.equal(local.status, 0, local.stderr);
  assert.ok(local.stdout.includes('node scripts/repository-privacy-guard.mjs\n'));
  assert.ok(!local.stdout.includes('--comparison'));
  assert.ok(local.stdout.includes('bash scripts/check-hygiene.sh\n'));
  assert.ok(local.stdout.includes('node scripts/check-maintainability-ratchet.mjs\n'));
  assert.ok(local.stdout.includes('node scripts/check-eslint-suppressions-ratchet.mjs\n'));
  assert.ok(local.stdout.includes('pnpm test:scripts'));
  assert.ok(local.stdout.includes('pnpm test:ci-scripts'));

  const ci = spawnSync('bash', [wrapper, '--print-plan'], {
    cwd: repoRoot,
    encoding: 'utf8',
    env: {
      ...process.env,
      KORDI_CI_BASE: base,
      KORDI_CI_HEAD: head,
      KORDI_HYGIENE_BASE: base,
    },
  });
  assert.equal(ci.status, 0, ci.stderr);
  assert.ok(ci.stdout.includes(`node scripts/repository-privacy-guard.mjs --comparison ${base}...${head}`));
  assert.ok(ci.stdout.includes(`bash scripts/check-hygiene.sh ${base}...${head}`));
  assert.ok(ci.stdout.includes(`node scripts/check-maintainability-ratchet.mjs ${base}...${head}`));
  assert.ok(ci.stdout.includes(`node scripts/check-eslint-suppressions-ratchet.mjs ${base}...${head}`));

  const hygieneOnly = spawnSync('bash', [wrapper, '--print-plan'], {
    cwd: repoRoot,
    encoding: 'utf8',
    env: {
      ...process.env,
      KORDI_CI_BASE: '',
      KORDI_CI_HEAD: '',
      KORDI_HYGIENE_BASE: base,
    },
  });
  assert.equal(hygieneOnly.status, 0, hygieneOnly.stderr);
  assert.ok(hygieneOnly.stdout.includes(`bash scripts/check-hygiene.sh ${base}...HEAD`));

  const rejected = spawnSync('bash', [wrapper, '--unexpected'], { cwd: repoRoot, encoding: 'utf8' });
  assert.notEqual(rejected.status, 0);
  assert.match(rejected.stderr, /unknown argument/);
});

test('selection policy exposes the required shared paths', () => {
  assert.deepEqual([...SHARED_PATHS], expectedSharedPaths);
});

test('run-check prints the inventory command for every group with --dry-run', () => {
  for (const group of loadInventory().groups) {
    const result = spawnNode(runCheck, [group.id, '--dry-run']);
    assert.equal(result.status, 0, `${group.id}: ${result.stderr}`);
    assert.equal(result.stdout.trim(), group.command, group.id);
  }
});

test('run-check rejects unknown groups with actionable output', () => {
  const result = spawnNode(runCheck, ['not-a-group']);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /unknown check group/);
  assert.match(result.stderr, /frontend/);
  assert.match(result.stderr, /hygiene/);
});

test('run-check reports unavailable platform prerequisites without running', () => {
  const result = spawnNode(runCheck, ['ios'], {
    env: { ...process.env, KORDI_CHECK_PLATFORM: 'linux' },
  });
  assert.equal(result.status, 3);
  assert.match(result.stderr, /unavailable/);
  assert.match(result.stderr, /not reported as passing/);
  assert.equal(result.stdout.trim(), '');
});

test('selection manifests list every group in inventory order', () => {
  const result = spawnNode(selectChecks, ['--all', '--json']);
  assert.equal(result.status, 0, result.stderr);
  const manifest = JSON.parse(result.stdout);
  assert.deepEqual(
    manifest.groups.map((group) => group.id),
    requiredGroupIds,
  );
  assert.equal(manifest.generatedBy, 'scripts/ci/select-checks.mjs');
  assert.equal(manifest.version, 1);
});
