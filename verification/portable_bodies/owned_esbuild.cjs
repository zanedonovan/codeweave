'use strict';
// Verification-only lifecycle observer. Activated solely by explicit --require
// in the authenticated main Vitest CLI process, never by test-body aliases.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const crypto = require('node:crypto');
const path = require('node:path');
const V = process.argv[1];
if (!V || path.basename(V) !== 'vitest.mjs' ||
    path.basename(path.dirname(V)) !== 'vitest' || process.argv[2] !== 'run') return;
const N = path.dirname(path.dirname(V));
assert(path.isAbsolute(V) && path.basename(N) === 'node_modules');
assert(process.platform === 'linux' && process.arch === 'x64');
const E = path.join(N, 'esbuild/lib/main.js');
const B = path.join(N, '@esbuild/linux-x64/bin/esbuild');
const P = process.env.CW_LIFECYCLE_RECEIPT;
assert(P && path.isAbsolute(P) && path.basename(P) === 'esbuild-lifecycle.json');
assert(!fs.existsSync(P));
for (const name of ['ESBUILD_BINARY_PATH', 'NODE_OPTIONS', 'NODE_PATH',
                    'LD_PRELOAD', 'LD_AUDIT', 'LD_LIBRARY_PATH']) {
  assert(!Object.hasOwn(process.env, name));
}
const pin = (p, h) => {
  assert.equal(fs.realpathSync(p), p);
  assert.equal(crypto.createHash('sha256').update(fs.readFileSync(p)).digest('hex'), h);
};
pin(V, '39db22f579acf5639bbb17a261408debbde03f4692c0c439e77e7f13aeba74d6');
pin(E, 'ac0772cb9176e4dd1d896be746b82edff699103940c8535a286493cecb69bdee');
pin(B, 'b567f467fdac92c606717c86ea5cd1d6c30145c616776c0f2ff5429ad48586ba');
pin(path.join(N, 'vitest/dist/chunks/cac.CB_9Zo9Q.js'),
  '8481a51dbcf8c959b967c215620fc14bc4ef782aeef927dcab8671a9ab0d165f');
pin(path.join(N, 'vitest/dist/chunks/cli-api.DqsSTaIi.js'),
  '46b1b0faedd7050c3e3132eae84f1803f05a046fe1aecf7a6d09f0ab86f11d5b');
assert.equal(JSON.parse(fs.readFileSync(path.join(N, 'vitest/package.json'))).version, '2.1.9');
assert(!require.cache[E]);

const cp = require('node:child_process');
const real = cp.spawn, seen = [];
const now = () => process.hrtime.bigint().toString();
const cwd = process.cwd();
function observe(...args) {
  const child = Reflect.apply(real, this, args);
  if (args[0] === B && Array.isArray(args[1]) && args[1].length === 2 &&
      args[1][0] === '--service=0.21.5' && args[1][1] === '--ping' &&
      args[2]?.cwd === cwd && args[2]?.windowsHide === true &&
      Array.isArray(args[2]?.stdio) && args[2].stdio.join(',') === 'pipe,pipe,inherit') {
    const record = {
      pid: child.pid, parent: process.pid, command: B, args: [...args[1]],
      spawnCall: now(), spawn: null, exit: null, close: null,
    };
    const exited = new Promise(resolve => child.once('exit', (code, signal) => {
      record.exit = {code, signal, at: now()};
      resolve();
    }));
    const closed = new Promise(resolve => child.once('close', (code, signal) => {
      record.close = {code, signal, at: now()};
      resolve();
    }));
    child.once('spawn', () => { record.spawn = now(); });
    seen.push({child, record, exited, closed});
  }
  return child;
}
cp.spawn = observe;
process.once('beforeExit', async code => {
  const result = {
    status: 'rejected', mainPid: process.pid, beforeExitCode: code,
    beforeExit: now(), beforeExitProcessCode: process.exitCode ?? null,
    service: seen.map(x => x.record), stopCalled: false,
  };
  let timer;
  try {
    assert.equal(cp.spawn, observe);
    cp.spawn = real;
    assert.equal(seen.length, 1);
    const {child, record, exited, closed} = seen[0];
    assert(Number.isInteger(record.pid) && record.pid > 0 && record.spawn !== null &&
      record.exit === null && record.close === null && child.exitCode === null &&
      child.signalCode === null && !child.killed);
    const sdk = require.cache[E]?.exports;
    assert(sdk && sdk.version === '0.21.5' && typeof sdk.stop === 'function');
    child.ref();
    const bound = new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error('known-service-drain-timeout')), 3000);
    });
    result.stopCalled = true;
    result.stopAt = now();
    await Promise.race([Promise.resolve(sdk.stop()).then(() => Promise.all([exited, closed])), bound]);
    assert(record.exit && record.close &&
      record.exit.code === record.close.code && record.exit.signal === record.close.signal);
    assert((record.exit.code === 0 && record.exit.signal === null) ||
      (record.exit.code === null && record.exit.signal === 'SIGTERM'));
    result.status = 'owned_service_closed';
  } catch (error) {
    result.failure = String(error.code ?? error.message).slice(0, 200);
  } finally {
    if (timer !== undefined) clearTimeout(timer);
    // Receipt failure must not manufacture a passing status or force exit.
    result.processCodeAfter = process.exitCode ?? null;
    fs.writeFileSync(P, JSON.stringify(result) + '\n', {flag: 'wx', mode: 0o600});
  }
});
