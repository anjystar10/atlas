// On made-up data and in CI nothing reaches the internet, whichever way it tries (netguard.js). Each case runs in a process of its own. The address is
// one that can't exist, so even a guard that failed would reach nobody. test/netguard.e2e.js is the same for Electron and the packed app's network.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
const root = path.join(import.meta.dirname, '..'), log = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'guard-')), 'log');
const run = (code, env) => { const e = { ...process.env, ...env }; for (const k of Object.keys(e)) if (e[k] === undefined) delete e[k]; fs.rmSync(log, { force: true });
  const r = spawnSync(process.execPath, ['-e', `const g = require('./netguard.js'); const on = g.install(); (async () => { ${code} })().then((x) => console.log(JSON.stringify({ on, x })))`], { cwd: root, env: { ...e, ATLAS_GUARD_LOG: log }, encoding: 'utf8' });
  return { ...JSON.parse(r.stdout.trim().split('\n').pop()), err: r.stderr, log: fs.existsSync(log) ? fs.readFileSync(log, 'utf8') : '' }; };
const ways = {
  fetch: "return fetch('https://sync.invalid/rest').then(() => 'through', (e) => e.cause.message)",
  https: "return new Promise((r) => require('https').get('https://sync.invalid/', () => r('through')).on('error', (e) => r(e.message)))",
  tls: "return new Promise((r) => require('tls').connect(993, 'sync.invalid').on('error', (e) => r(e.message)))",
  address: "return new Promise((r) => require('net').connect(443, '192.0.2.1').on('connect', () => r('through')).on('error', (e) => r(e.message)))",
};
test('made-up data or CI: every way out is refused, and said aloud', () => {
  for (const env of [{ ATLAS_DATA: 'x', CI: undefined }, { CI: 'true', ATLAS_DATA: undefined, ATLAS_GUARD: undefined }, { ATLAS_DATA: 'x', CI: 'true', ATLAS_GUARD: 'off' }]) for (const [name, code] of Object.entries(ways)) {
    const r = run(code, env); assert.equal(r.on, true); assert.match(r.x, /a test may not reach/, name); assert.match(r.err, /REFUSED/); assert.match(r.log, /sync\.invalid|192\.0\.2\.1/);
  }
  const r = run(ways.fetch, { ATLAS_DATA: 'x', ATLAS_GUARD_OK: 'sync.invalid' }); assert.match(r.x, /may not reach/, 'an expected one is refused all the same'); assert.equal(r.log, '');
});
test('this machine can always be reached, and on his PC the guard is not there', () => {
  const here = "const s = require('http').createServer((q, r) => r.end('hi')); await new Promise((r) => s.listen(0, '127.0.0.1', r)); const t = await (await fetch('http://127.0.0.1:' + s.address().port)).text(); s.close(); s.closeAllConnections(); return t";
  assert.deepEqual([run(here, { ATLAS_DATA: 'x' }).x, run(here, { ATLAS_DATA: 'x' }).log], ['hi', '']);
  const { wanted } = createRequire(import.meta.url)('../netguard.js'); assert.equal(wanted({}), false); assert.equal(wanted({ CI: 'false' }), false); assert.equal(wanted({ CI: 'true', ATLAS_GUARD: 'off' }), false); assert.equal(wanted({ ATLAS_DATA: 'd', ATLAS_GUARD: 'off' }), true);
});
test('it is the first thing the app does', () => {
  const s = fs.readFileSync(path.join(root, 'main.js'), 'utf8'), at = s.indexOf("require('./netguard').install(app)"); assert.ok(at > 0);
  assert.deepEqual([...s.slice(0, at).matchAll(/require\('([^']+)'\)/g)].map((m) => m[1]), ['electron']);
});
