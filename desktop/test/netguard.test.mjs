// On made-up data and in CI nothing reaches the internet, whichever way it tries (netguard.js). Each case runs in a process of its own. The address is
// one nobody has (example.com is set aside for this), so even a guard that failed would reach no service of his. test/netguard.e2e.js is the same for Electron and the packed app's network.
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
  fetch: "return fetch('https://sync.example.com/rest').then(() => 'through', (e) => e.cause.message)",
  https: "return new Promise((r) => require('https').get('https://sync.example.com/', () => r('through')).on('error', (e) => r(e.message)))",
  tls: "return new Promise((r) => require('tls').connect(993, 'sync.example.com').on('error', (e) => r(e.message)))",
  address: "return new Promise((r) => require('net').connect(443, '192.0.2.1').on('connect', () => r('through')).on('error', (e) => r(e.message)))",
};
test('made-up data or CI: every way out is refused, and said aloud', () => {
  for (const env of [{ ATLAS_DATA: 'x', CI: undefined }, { CI: 'true', ATLAS_DATA: undefined, ATLAS_GUARD: undefined }, { ATLAS_DATA: 'x', CI: 'true', ATLAS_GUARD: 'off' }]) for (const [name, code] of Object.entries(ways)) {
    const r = run(code, env); assert.equal(r.on, true); assert.match(r.x, /a test may not reach/, name); assert.match(r.err, /REFUSED/); assert.equal(r.log, name === 'address' ? '' : 'sync.example.com\n', 'a real address is noted, one set aside for tests only said');
  }
  const r = run(ways.fetch, { ATLAS_DATA: 'x', ATLAS_GUARD_OK: 'sync.example.com' }); assert.match(r.x, /may not reach/, 'an expected one is refused all the same'); assert.equal(r.log, '');
});
test('this machine can always be reached', () => {
  const here = "const s = require('http').createServer((q, r) => r.end('hi')); await new Promise((r) => s.listen(0, '127.0.0.1', r)); const t = await (await fetch('http://127.0.0.1:' + s.address().port)).text(); s.close(); s.closeAllConnections(); return t";
  assert.deepEqual([run(here, { ATLAS_DATA: 'x' }).x, run(here, { ATLAS_DATA: 'x' }).log], ['hi', '']);
  assert.equal(run(here, { ATLAS_DATA: undefined, CI: undefined, GITHUB_ACTIONS: undefined, ATLAS_GUARD: undefined }).on, false);
});
test('it is the first thing the app does', () => {
  const s = fs.readFileSync(path.join(root, 'main.js'), 'utf8'), at = s.indexOf("require('./netguard').install(app)"); assert.ok(at > 0);
  assert.deepEqual([...s.slice(0, at).matchAll(/require\('([^']+)'\)/g)].map((m) => m[1]), ['electron']);
});
const { wanted, installedWith, MARK } = createRequire(import.meta.url)('../netguard.js');
test('his installed app: no variable turns it on, and nothing makes it open his data without the internet', () => {
  const gh = { CI: 'true', GITHUB_ACTIONS: 'true', GITHUB_RUN_ID: '1', RUNNER_TEMP: os.tmpdir() };
  for (const env of [{}, gh, { ATLAS_GUARD: 'on' }, { ATLAS_DATA: 'x' }, { ...gh, ATLAS_GUARD: 'on', ATLAS_DATA: 'x', ATLAS_GUARD_LOG: 'y' }]) assert.equal(wanted(true, env), false, JSON.stringify(env));
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'guard-his-')), his = path.join(base, 'Atlas'), made = path.join(base, 'made'); fs.mkdirSync(path.join(his, 'inside'), { recursive: true }); fs.mkdirSync(made);
  assert.equal(installedWith('', his), 'his'); assert.equal(installedWith(undefined, his), 'his'); assert.equal(installedWith(made, his), 'refused', 'a folder without the mark'); assert.equal(installedWith(path.join(base, 'none'), his), 'refused');
  for (const d of [his, path.join(his, 'inside'), base, path.join(his, '..', 'Atlas')]) { fs.writeFileSync(path.join(d, MARK), ''); assert.equal(installedWith(d, his), 'refused', 'his own folder, marked or not: ' + d); }
  fs.writeFileSync(path.join(made, MARK), ''); assert.equal(installedWith(made, his), 'made-up'); assert.equal(wanted(true, {}, true), true);
  // run from its source, and in the tests
  assert.equal(wanted(false, { CI: 'true' }), true); assert.equal(wanted(false, { ATLAS_GUARD: 'on' }), true); assert.equal(wanted(false, { ...gh, ATLAS_GUARD: 'off' }), false); assert.equal(wanted(false, {}), false); assert.equal(wanted(false, { ATLAS_DATA: 'd', ATLAS_GUARD: 'off' }), true);
  const src = ['main.js', 'preload.js'].map((f) => fs.readFileSync(path.join(root, f), 'utf8')).join(''); assert.ok(!/ATLAS_(?:DATA|GUARD)\s*=[^=]/.test(src) && !src.includes(MARK), 'nothing in the app sets them');
});
test('a thread of a test is behind it too', () => {
  const file = path.join(path.dirname(log), 'thread.mjs'); fs.writeFileSync(file, "import { parentPort } from 'node:worker_threads'; fetch('https://sync.example.com/').then(() => parentPort.postMessage('through'), (e) => parentPort.postMessage(e.cause.message));");
  const r = spawnSync(process.execPath, ['--import', './test/offline.mjs', '-e', `new (require('worker_threads').Worker)(${JSON.stringify(file)}).on('message', (m) => console.log(m))`], { cwd: root, encoding: 'utf8', env: { ...process.env, ATLAS_GUARD_LOG: '' } });
  assert.match(r.stdout, /a test may not reach/, r.stderr);
});
test('every test that Node or Electron runs, here and in CI, is behind it', () => {
  const held = (f) => { const t = fs.readFileSync(path.join(root, f), 'utf8'); return /require\('\.\/offline(?:\.js)?'\)|require\('\.\.\/(?:main\.js|netguard)'\)|crawl-main/.test(t); }, bad = [];
  const look = (where, line) => {
    for (const c of line.split(/&&|\|\||;/)) {
      if (/\bnode\b.*(?:--test\b|\btest\/)/.test(c) && !/--import \.\/(?:desktop\/)?test\/(?:offline|rust)\.mjs/.test(c)) bad.push(`${where}: ${c.trim()}`);
      const e = /\belectron\b.*?\b(test\/[\w.-]+\.m?js)/.exec(c); if (e && !/--import/.test(c) && !held(e[1])) bad.push(`${where}: ${c.trim()}`);
    }
  };
  for (const [name, c] of Object.entries(JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8')).scripts)) if (name.startsWith('test') && name !== 'test:browser') look(name, c);
  const dir = path.join(root, '..', '.github', 'workflows');
  // (rules-cases and consent-*.mjs only write cases to a file; they ask nobody)
  for (const f of fs.readdirSync(dir)) for (const l of fs.readFileSync(path.join(dir, f), 'utf8').split('\n')) if (/\brun:|^\s+(?:npx|node|npm) /.test(l) && !/rust\/crates|crates\/atlas-rules|"desktop\/test\/\$g"/.test(l)) look(f, l);
  assert.deepEqual(bad, []);
  // and every packed app that CI starts is given made-up data, marked as such
  for (const f of fs.readdirSync(dir)) { const t = fs.readFileSync(path.join(dir, f), 'utf8'); if (/win-unpacked\\Atlas\.exe/.test(t)) assert.ok(t.includes('ATLAS_DATA') && t.includes(MARK), f); }
  const ps = fs.readFileSync(path.join(root, 'scripts', 'check-rules.ps1'), 'utf8'); assert.ok(ps.split('$env:ATLAS_DATA =').length === 2 && ps.includes(MARK), 'check-rules.ps1');
});
test('a start that is refused tells him why, and that his data is safe; a test copy is plain to see in both themes', () => {
  const { tellHim } = createRequire(import.meta.url)('../netguard.js'), said = [], show = (...a) => said.push(a.join(' '));
  assert.equal(tellHim(show, {}), true); assert.equal(tellHim(show, { CI: 'true', GITHUB_ACTIONS: 'true' }), true, 'left-over variables never keep it from him'); assert.equal(tellHim(show, { GITHUB_ACTIONS: 'true', RUNNER_ENVIRONMENT: 'github-hosted' }), false); assert.equal(said.length, 2);
  assert.match(said[0], /ATLAS_DATA/); assert.match(said[0], /Your data is safe/); assert.equal(tellHim(() => { throw new Error('no window'); }, {}), false);
  assert.ok(fs.readFileSync(path.join(root, 'netguard.js'), 'utf8').includes('tellHim(); process.exit(88); }'), 'the refused start uses it');
  const css = fs.readFileSync(path.join(root, 'renderer', 'style.css'), 'utf8'), bar = /#testmode \{([^}]*)\}/.exec(css)[1], hex = (k) => new RegExp(`(?:^|[ ;])${k}: #([0-9A-F]{6})`, 'i').exec(bar)[1];
  const light = (h) => { const [r, g, b] = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  assert.ok((light(hex('background')) + 0.05) / (light(hex('color')) + 0.05) > 7, 'its own colours, the same in every theme'); assert.ok(!/var\(|opacity/.test(bar));
});
test('what switches a network off or replaces data first makes sure of the machine', () => {
  const sh = (f) => fs.readFileSync(path.join(root, '..', 'tools', f), 'utf8'), before = (t, ask, act) => { const a = t.indexOf(ask), b = t.search(act); assert.ok(a > 0 && b > 0 && a < b, ask); };
  before(sh('ci/offline-emulator.sh'), 'only-emulator.sh', /^adb shell/m); before(sh('smoke.sh'), 'bash tools/ci/only-emulator.sh || exit 2', /^(?:adb root|adb shell|if ! adb install)/m); before(sh('deep.sh'), 'bash tools/ci/only-emulator.sh || exit 2', /^(?:adb root|adb shell)/m);
  const ps = sh('ci/offline.ps1'); before(ps, '$missing.Count) { throw', /^(?:Set|New)-NetFirewall/m); for (const k of ['GITHUB_ACTIONS', 'RUNNER_ENVIRONMENT', 'GITHUB_RUN_ID', 'RUNNER_TEMP', 'runneradmin']) assert.ok(ps.includes(k), k);
});
