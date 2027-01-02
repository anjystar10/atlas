// Erase Atlas (erase.js, eraselist.js, hello.js, renderer/erase.js): on made-up data in temporary folders only. Nothing is
// left behind, a link is never followed, a stop after any step is finished at the next start, the other device loses
// nothing, every guardrail stops it alone, and nothing but the page leads to it. The whole of it in the real app:
// test/erase.e2e.mjs.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
const require = createRequire(import.meta.url);
const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const E = require('../erase.js'), L = require('../eraselist.js'), K = require('../erasekeep.js'), H = require('../hello.js');

const tmp = fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-erase-')));
process.on('exit', () => { try { fs.rmSync(tmp, { recursive: true, force: true }); } catch {} });
let n = 0; const fresh = (name = 'd') => { const d = path.join(tmp, name + ++n); fs.mkdirSync(d); return d; };
const link = (to, at) => fs.symlinkSync(to, at, 'junction');
const put = (dir, name, text = 'x') => { const f = path.join(dir, name); fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, text); return f; };
const read = (f) => fs.readFileSync(path.join(root, f), 'utf8');
const SRC = [...fs.readdirSync(root), ...fs.readdirSync(path.join(root, 'renderer')).map((f) => 'renderer/' + f)].filter((f) => f.endsWith('.js'));
const enc = { isEncryptionAvailable: () => true, encryptString: (s) => Buffer.from('S' + Buffer.from(s).toString('hex')), decryptString: (b) => { const t = b.toString(); if (t[0] !== 'S') throw new Error('no'); return Buffer.from(t.slice(1), 'hex').toString(); } };

/** A data folder with something in every store of the list, the browser's folders, and links that lead out of it. */
function full({ outside } = {}) {
  const dir = fresh('Atlas');
  const samples = { 'secrets.json': '{"v":1,"values":{"syncCode":"enc:x"}}', 'state.json': JSON.stringify({ deviceId: 'pc', settings: {}, tasks: [{ id: 't' }], memories: [{ id: 'm' }], log: [{ id: 'l' }] }), 'chat.json': '[{"id":"c"}]', 'bots.json': '[]' };
  for (const s of L.STORES) { const name = typeof s.name === 'string' ? s.name : 'secrets.unreadable-123.json'; if (s.dir) put(dir, name + '/deep/er/file.bin'); else put(dir, name, samples[name] || '{}'); }
  put(dir, 'chat.json.tmp'); put(dir, 'Local State', '{}'); put(dir, 'Partitions/atlas-bot/Network/Cookies'); put(dir, 'Local Storage/leveldb/000003.log'); put(dir, 'something-from-an-older-atlas.json');
  const ro = put(dir, 'attach-text/venv/lib/ro.py'); fs.chmodSync(ro, 0o444);
  if (outside) { link(outside, path.join(dir, 'atlas-voice', 'out')); link(outside, path.join(dir, 'attach-text', 'deep', 'out')); link(outside, path.join(dir, 'updates2')); }
  return dir;
}

// ------------------------------------------------------------------ the list

/** Every name the source gives to a file or folder in Atlas's data folder. */
function namesIn(text) {
  const out = new Set();
  for (const re of [/\b(?:host\.(?:write|read)|jsonFile|file|writeAtomic|readJson)\(\s*'([^']+)'/g, /(?:getPath\('userData'\)|DATA\(\)|\bdataDir)\s*,\s*'([^']+)'/g, /create(?:Sealed|Settings)File\(\{[^}]*?\bname:\s*'([^']+)'/g, /\bconst (?:FILE|PREFS) = '([^']+)'/g, /path\.join\(dir, '(updates|[^']+\.(?:json|bin))'/g]) for (const m of text.matchAll(re)) out.add(m[1]);
  return [...out];
}
test('the list knows every file Atlas keeps on this PC: a store added without telling it fails here', () => {
  const missing = SRC.filter((f) => !['erase.js', 'eraselist.js', 'erasekeep.js', 'erasevoice.js', 'renderer/erase.js'].includes(f)).flatMap((f) => namesIn(read(f)).filter((x) => !L.known(x) && !['pctest.txt', 'page.txt', 'package.json'].includes(x)).map((x) => `${x} (${f})`));
  assert.deepEqual(missing, [], 'add these to eraselist.js');
  // the scan really sees the ways the app saves things
  const seen = new Set(SRC.flatMap((f) => namesIn(read(f))));
  for (const s of L.STORES) if (typeof s.name === 'string' && !s.dir && !s.soon) assert.ok(seen.has(s.name), `${s.name} is on the list, but no code names it any more`);
  for (const line of ["host.write('new-store.json', t)", "path.join(app.getPath('userData'), 'new-store.json')", "path.join(dataDir, 'new-store.json')", "createSealedFile({ fs, dir, name: 'new-store.json', safeStorage })", "createSettingsFile({ fs, dir, name: 'new-store.json', check })"]) assert.deepEqual(namesIn(line), ['new-store.json'], line);
  assert.equal(L.known('new-store.json'), null);
});
test('every line of the list says whether it is his or needed: a store added without saying so fails here', () => {
  for (const s of L.STORES) assert.ok((s.his === true) !== (typeof s.keep === 'string' && s.keep.length > 5), `${s.name}: say his: true, or keep: why Atlas needs it`);
  assert.deepEqual(L.STORES.filter((s) => s.keep).map((s) => s.name).sort(), ['atlas-hearing', 'atlas-voice', 'voices'], 'only what he agreed to on 2026-12-24 stays'); assert.deepEqual(Object.keys(K.FOLDERS).sort(), ['atlas-hearing', 'atlas-voice', 'voices']);
  // inside those folders: what the engines' own code names there is either known to be needed, or goes
  const inner = (f, re) => [...new Set([...read(f).matchAll(re)].map((m) => m[1]))].sort();
  assert.deepEqual(inner('atlashear.js', /path\.join\((?:home|cfgFile), '([^']+)'/g), ['config.json', 'venv'], 'atlashear.js keeps something new: does erasekeep.js know whether it is his?'); assert.deepEqual(inner('atlasvoice.js', /path\.join\(home, '([^']+)'/g), ['config.json', 'venv']); assert.deepEqual(inner('voices/shelf.js', /path\.join\((?:home|incoming), '([^']+)'/g), ['incoming', 'wanted.json']);
  for (const [f, n] of [['atlashear.js', /JSON\.stringify\(\{ installed: true, model: st\.model\.id, at: Date\.now\(\) \}/], ['atlasvoice.js', /writeCfg\(\{ installed: true, model: st\.model\.id, at: Date\.now\(\) \}\)/]]) assert.match(read(f), n, f + ' writes something new in its config.json: erasekeep.js drops all but installed and model');
  assert.equal(L.known('voices.tmp').keep, undefined); assert.equal(L.known('atlas-hearing-tuned'), null, 'a name nobody told the list counts as his'); assert.equal(L.known('c8056689-4bc7-400b-89e5-0df2c7ae42ca.tmp').what, 'browser', 'a file of the browser inside Atlas while it is being written');
});
test('and every other place it could keep something: only known code gets at the data folder, and at Windows folders', () => {
  const users = SRC.filter((f) => /getPath\('userData'\)|\bDATA\(\)|\bdataDir\b/.test(read(f))).sort();
  assert.deepEqual(users, ['atlashear.js', 'atlasvoice.js', 'attach.js', 'botfiles.js', 'device.js', 'erase.js', 'main.js', 'selfhost.js', 'trading.js', 'vault.js'], 'a new file works in the data folder: check that eraselist.js knows what it keeps, then add it here');
  const asked = new Set(SRC.flatMap((f) => [...read(f).matchAll(/getPath\('(\w+)'\)/g)].map((m) => m[1])));
  for (const x of asked) assert.ok(['userData', 'documents', 'home', 'downloads', 'pictures', 'appData', 'desktop', 'videos', 'music'].includes(x), `getPath('${x}') is new: does Atlas keep something there?`);
  // the page itself keeps nothing in the browser's own stores
  for (const f of SRC.filter((x) => x.startsWith('renderer/'))) assert.doesNotMatch(read(f), /\b(localStorage|indexedDB|sessionStorage|caches\.open)\b/, f);
});

// ------------------------------------------------------------------ erasing

test('nothing is left, and what a link leads to is untouched', () => {
  const outside = fresh('his'); const mine = put(outside, 'holiday.jpg', 'pixels');
  const dir = full({ outside }); E.writeMarker(fs, dir, false);
  const r = E.finish({ root: dir, waitMs: 0 });
  assert.deepEqual(r, { left: [], filesLeft: false }); assert.deepEqual(fs.readdirSync(dir), []);
  assert.equal(fs.readFileSync(mine, 'utf8'), 'pixels'); assert.deepEqual(fs.readdirSync(outside), ['holiday.jpg']);
});

test('the bots\' files stay, unless he ticked the box; his projects always stay', () => {
  for (const files of [false, true]) {
    const docs = fresh('Documents'), out = fresh('elsewhere'); put(docs, 'Atlas Bot/Trip (abc)/Report.pdf'); put(docs, 'Atlas Projects/app/index.html'); put(docs, 'thesis.docx'); put(out, 'keep.txt'); link(out, path.join(docs, 'Atlas Bot', 'l'));
    const dir = full(); E.writeMarker(fs, dir, files); E.finish({ root: dir, docs, waitMs: 0 });
    assert.equal(fs.existsSync(path.join(docs, 'Atlas Bot', 'Trip (abc)', 'Report.pdf')), !files); assert.equal(fs.existsSync(path.join(docs, 'Atlas Bot')), !files);
    assert.ok(fs.existsSync(path.join(docs, 'Atlas Projects', 'app', 'index.html')) && fs.existsSync(path.join(docs, 'thesis.docx')) && fs.existsSync(path.join(out, 'keep.txt')));
  }
  // an Atlas Bot folder that is a link to somewhere else isn't Atlas's to delete, and doesn't keep Atlas shut
  const docs = fresh('Documents'), out = fresh('elsewhere'); put(out, 'keep.txt'); link(out, path.join(docs, 'Atlas Bot'));
  const dir = full(); E.writeMarker(fs, dir, true); assert.deepEqual(E.finish({ root: dir, docs, waitMs: 0 }), { left: [], filesLeft: true }); assert.ok(fs.existsSync(path.join(out, 'keep.txt')));
});

test('stopped after any step: the marker is still there, the sync code is gone first, and the next start finishes', () => {
  for (const at of [...E.STEPS, 'marker']) {
    const dir = full(); E.writeMarker(fs, dir, false);
    assert.throws(() => E.finish({ root: dir, waitMs: 0, onStep: (s) => { if (s === at) throw new Error('power cut'); } }), /power cut/);
    assert.equal(E.underWay(fs, dir), at !== 'marker', at);
    for (const f of ['secrets.json', 'prefs.json', 'sync-state.json', 'sync-gone.json']) assert.ok(!fs.existsSync(path.join(dir, f)), `${f} after ${at}`);
    if (at !== 'marker') { assert.deepEqual(E.finish({ root: dir, waitMs: 0 }).left, []); }
    assert.deepEqual(fs.readdirSync(dir), [], at);
  }
});
test('stopped in the middle of a step, at every single file: the same', () => {
  let stop = 0, more = true;
  for (; more; stop++) {
    const dir = full(); E.writeMarker(fs, dir, false); let left = stop; more = false;
    const cut = Object.assign(Object.create(fs), Object.fromEntries(['unlinkSync', 'rmdirSync'].map((k) => [k, (...a) => { if (left-- === 0) { more = true; throw Object.assign(new Error('cut'), { cut: true }); } if (left < -1) throw Object.assign(new Error('off'), { code: 'EOFF' }); return fs[k](...a); }])));
    try { E.finish({ fs: cut, root: dir, waitMs: 0 }); } catch {}
    if (more) assert.ok(E.underWay(fs, dir), 'stop ' + stop);
    if (E.underWay(fs, dir)) E.finish({ root: dir, waitMs: 0 });
    assert.deepEqual(fs.readdirSync(dir), [], 'stop ' + stop);
  }
  assert.ok(stop > 40, `${stop} places to stop`);
});

test('a file that is held: Atlas stays closed and unlinked data goes no further; the marker waits for the next start', () => {
  const holding = (name) => Object.assign(Object.create(fs), { unlinkSync: (p) => { if (path.basename(p) === name) throw Object.assign(new Error('held'), { code: 'EBUSY' }); return fs.unlinkSync(p); } });
  const a = full(); E.writeMarker(fs, a, false);
  const r = E.finish({ fs: holding('vault.bin'), root: a, waitMs: 0 }); assert.deepEqual(r.left, ['vault.bin']); assert.deepEqual(fs.readdirSync(a).sort(), ['.erasing', 'vault.bin']);
  const b = full(); E.writeMarker(fs, b, false);
  assert.deepEqual(E.finish({ fs: holding('secrets.json'), root: b, waitMs: 0 }).left, ['secrets.json']); assert.ok(fs.existsSync(path.join(b, 'state.json')), 'while it is still linked nothing else goes');
  // it lets go while Atlas waits
  const c = full(); E.writeMarker(fs, c, false); let t = 0; const slow = Object.assign(Object.create(fs), { unlinkSync: (p) => { if (path.basename(p) === 'vault.bin' && t < 3000) throw Object.assign(new Error('held'), { code: 'EBUSY' }); return fs.unlinkSync(p); } });
  assert.deepEqual(E.finish({ fs: slow, root: c, now: () => t, nap: (ms) => { t += ms; } }).left, []); assert.deepEqual(fs.readdirSync(c), []);
});

/** main.js's first lines, with a stand-in for Electron: returns what happened. */
function start(dir, { packaged = false, env = {}, docs = null, lock = () => true, roaming = path.join(tmp, 'no'), logins = null, boxes = [], waits, holders } = {}) {
  const was = { ...process.env }; Object.assign(process.env, { ATLAS_DATA: dir, ...(docs ? { ATLAS_DOCS: docs } : {}) }, env); for (const k of Object.keys(env)) if (env[k] == null) delete process.env[k];
  const exit = process.exit; let closed = false; process.exit = () => { closed = true; throw new Error('closed'); };
  const app = { isPackaged: packaged, getPath: (k) => (k === 'userData' ? dir : k === 'appData' ? roaming : path.join(tmp, 'no', k)), requestSingleInstanceLock: lock, exit: () => {}, whenReady: () => new Promise(() => {}), setLoginItemSettings: (o) => { if (!logins) throw new Error('must not be reached in a test'); logins.push(o); } };
  try { E.atStart({ app, dialog: { showErrorBox: (a, b) => boxes.push(b) }, ...(waits ? { waits } : {}), ...(holders ? { holders } : {}) }); } catch (e) { if (e.message !== 'closed') throw e; } finally { process.exit = exit; for (const k of Object.keys(process.env)) if (!(k in was)) delete process.env[k]; Object.assign(process.env, was); }
  return closed ? 'closed' : 'opened';
}
test('a start: finishes an erase first; without one, touches nothing; one that was never confirmed is not one', () => {
  const a = full(); fs.rmSync(path.join(a, 'something-from-an-older-atlas.json')); const before = fs.readdirSync(a).sort();
  assert.equal(start(a), 'opened'); assert.deepEqual(fs.readdirSync(a).sort(), before);
  put(a, '.erasing.tmp', '{"v":1'); assert.equal(start(a), 'opened'); assert.deepEqual(fs.readdirSync(a).sort(), before);
  put(a, '.erasing', ''); assert.equal(start(a), 'opened', 'a damaged marker still means it was confirmed'); assert.deepEqual(fs.readdirSync(a), []);
});
test('a copy run from source, or a test, never erases the real folder: it stays closed instead', () => {
  const dir = full(); E.writeMarker(fs, dir, false); const before = fs.readdirSync(dir).sort();
  assert.equal(start(dir, { env: { ATLAS_DATA: null } }), 'closed'); assert.deepEqual(fs.readdirSync(dir).sort(), before);
  assert.equal(start(dir, { packaged: true, env: { ATLAS_DATA: null } }), 'closed'); assert.deepEqual(fs.readdirSync(dir).sort(), before);
});

test('a second start that waited never erases the new Atlas the first one opened (R23-R4)', () => {
  const dir = full(); fs.rmSync(path.join(dir, 'something-from-an-older-atlas.json')); E.writeMarker(fs, dir, false);
  // while it waits for the lock, the first start finishes, opens as new, and closes
  assert.equal(start(dir, { lock: () => { E.finish({ root: dir, waitMs: 0 }); put(dir, 'state.json', '{"deviceId":"new"}'); put(dir, 'secrets.json', '{"new":1}'); return true; } }), 'opened');
  assert.deepEqual(fs.readdirSync(dir).sort(), ['secrets.json', 'state.json']); assert.throws(() => E.finish({ root: dir, waitMs: 0 }), /No erase was confirmed/); assert.deepEqual(fs.readdirSync(dir).sort(), ['secrets.json', 'state.json']);
});
test('the installed app, on a made-up folder: it erases, and Start With Windows goes; a source copy never touches that', () => {
  const up = fresh('Roaming'), dir = path.join(up, 'Atlas'); fs.renameSync(full(), dir); E.writeMarker(fs, dir, false); const logins = [], ctx = process.env.NODE_TEST_CONTEXT;
  try { assert.equal(start(dir, { packaged: true, roaming: up, logins, env: { ATLAS_DATA: null, NODE_TEST_CONTEXT: null } }), 'opened'); } finally { if (ctx) process.env.NODE_TEST_CONTEXT = ctx; }
  assert.deepEqual(fs.readdirSync(dir), []); assert.deepEqual(logins, [{ openAtLogin: false, args: ['--hidden'] }]);
  const other = full(); fs.rmSync(path.join(other, 'something-from-an-older-atlas.json')); E.writeMarker(fs, other, false); logins.length = 0; assert.equal(start(other, { logins }), 'opened'); assert.deepEqual(logins, []); assert.deepEqual(fs.readdirSync(other), []);
});
test('and the real Python an environment\'s python.exe starts: it runs from elsewhere, but holds a file of the folder', { skip: process.platform !== 'win32' && 'Windows only' }, async (t) => {
  const { spawn, spawnSync } = await import('node:child_process'), found = spawnSync('python', ['-c', 'import sys, os; print(os.path.join(sys.base_prefix, "DLLs", "_socket.pyd")); print(os.path.join(sys.base_prefix, "python.exe"))'], { encoding: 'utf8', windowsHide: true });
  if (found.status !== 0) { assert.ok(!process.env.CI, 'CI has a Python'); return t.skip('no Python here'); }
  const dir = full(), venv = path.join(dir, 'atlas-hearing', 'venv'), held = path.join(venv, 'held.pyd'); fs.rmSync(path.join(dir, 'something-from-an-older-atlas.json'));
  assert.equal(spawnSync('python', ['-m', 'venv', '--without-pip', venv], { windowsHide: true }).status, 0); const [lib, real] = found.stdout.trim().split(/\r?\n/); fs.copyFileSync(lib, held);
  // started as the environment's python.exe starts it, but with nothing that ends it when that one is gone
  const p = spawn(real, ['-u', '-c', 'import ctypes, os, sys, time; ctypes.WinDLL(sys.argv[1]); print(os.getpid(), flush=True); time.sleep(120)', held], { windowsHide: true, stdio: ['ignore', 'pipe', 'inherit'] });
  const pid = Number(await new Promise((r) => p.stdout.once('data', (d) => r(String(d)))));
  const alive = () => { try { process.kill(pid, 0); return true; } catch { return false; } }; assert.ok(alive());
  try { E.writeMarker(fs, dir, false); assert.equal(start(dir, { waits: [500, 15000] }), 'opened'); assert.deepEqual(fs.readdirSync(dir), ['atlas-hearing']); assert.deepEqual(fs.readdirSync(path.join(dir, 'atlas-hearing')), ['venv']); assert.ok(!fs.existsSync(held)); assert.equal(alive(), false); } finally { if (alive()) process.kill(pid); }
});
test('what he is told when it can\'t finish: what is in the way, by name, and what helps', () => {
  const boxes = [], held = full(); fs.rmSync(path.join(held, 'something-from-an-older-atlas.json')); E.writeMarker(fs, held, false);
  const unlink = fs.unlinkSync; fs.unlinkSync = (p) => { if (path.basename(p) === 'vault.bin') throw Object.assign(new Error('held'), { code: 'EBUSY' }); return unlink(p); };
  const asked = []; try { assert.equal(start(held, { packaged: true, boxes, waits: [0, 0], holders: (r) => asked.push(r) }), 'closed'); } finally { fs.unlinkSync = unlink; }
  assert.match(boxes[0], /vault\.bin/); assert.ok(boxes[0].includes(held)); assert.match(boxes[0], /another program has them open/); assert.deepEqual(asked, [held, held], 'first it stops what is still running out of the folder');
  const l = path.join(tmp, 'link' + ++n); link(held, l); assert.equal(start(l, { packaged: true, boxes }), 'closed'); assert.match(boxes[1], /link to another place/); assert.doesNotMatch(boxes[1], /another program|[Rr]estart the PC|nothing was erased/); assert.match(boxes[1], /Put the folder back/);
  assert.match(E.stuckWords({ dir: 'X' }), /Something went wrong/);
});
test('a drive mounted in the folder: only the mount goes', () => {
  const dir = full(), other = fresh('drive'), mine = put(other, 'holiday.jpg'), at = path.join(dir, 'atlas-voice', 'mnt'), gone1 = []; fs.mkdirSync(at);
  // Windows calls it a folder, but it is really somewhere else
  const real = Object.assign((p) => fs.realpathSync(p), { native: (p) => (p === at ? other : fs.realpathSync.native(p)) });
  const mounted = Object.assign(Object.create(fs), { realpathSync: real, readdirSync: (p) => { assert.notEqual(p, at, 'its contents are never looked at'); return fs.readdirSync(p); }, rmdirSync: (p) => { gone1.push(p); return fs.rmdirSync(p); } });
  E.remove(mounted, path.join(dir, 'atlas-voice'), dir); assert.ok(gone1.includes(at)); assert.ok(fs.existsSync(mine));
});
// ---- what Atlas needs stays, and nothing of his in it (King Anjy, 2026-12-24)

/** A short list of voices in the shape of tools/voices.json, checked by the real code that reads it. */
const SHA = 'a'.repeat(64), SHELF = { format: 1, default: 'v-george', parts: { 'engine-x': { platforms: ['windows'], files: [{ path: 'run.dll', url: 'https://x/run.dll', size: 40, sha256: SHA }] } }, voices: [{ id: 'v-george', needs: ['engine-x'], files: [{ path: 'george.bin', url: 'https://x/g', size: 25, sha256: SHA }] }, { id: 'v-lewis', needs: ['engine-x'], files: [{ path: 'lewis.bin', url: 'https://x/l', size: 30, sha256: SHA }] }] };
const HIS = 'PLANTED-ANJY', KEY = 'PLANTED-KEY-0001';
/** Both engines installed as their own code leaves them, two voices there, and something of his planted wherever it could be. */
function engines({ noted = true, planted = true } = {}) {
  const dir = full(); fs.rmSync(path.join(dir, 'something-from-an-older-atlas.json')); for (const n of ['atlas-hearing', 'atlas-voice', 'voices']) fs.rmSync(path.join(dir, n), { recursive: true });
  const HM = require('../atlashear.js').MODELS.large, VM = require('../atlasvoice.js').MODELS.small, base = 'atlas-hearing/' + HM.split('/').pop(), py = process.platform === 'win32' ? 'Scripts/python.exe' : 'bin/python', stays = [];
  const good = (f, t = 'plain') => { put(dir, f, t); stays.push(f); };
  for (const [e, m] of [['atlas-hearing', HM], ['atlas-voice', VM]]) { good(`${e}/venv/${py}`); good(`${e}/venv/pyvenv.cfg`); good(`${e}/venv/Lib/site-packages/torch/__init__.py`); put(dir, e + '/config.json', JSON.stringify({ installed: true, model: m, at: 5, ...(planted ? { owner: HIS, token: KEY } : {}) })); stays.push(e + '/config.json'); }
  for (const f of ['config.json', 'model.safetensors', 'tokenizer_config.json', 'vocab.json', 'README.md']) { good(`${base}/${f}`); if (noted) good(`${base}/.cache/huggingface/download/${f}.metadata`, `7278\netag\n${Date.now() / 1000 + 5}\n`); }
  good('voices/engine-x/run.dll', 'e'.repeat(40)); good('voices/v-george/george.bin', 'g'.repeat(25)); good('voices/v-lewis/lewis.bin', 'l'.repeat(30));
  const his = []; const bad = (f, t = `${HIS} ${KEY}`) => { put(dir, f, t); his.push(f); };
  if (planted) {
    for (const f of [base + '-anjy/model.safetensors', base + '-anjy/atlas-tune.json', 'atlas-hearing/adapter/adapter.safetensors', 'atlas-hearing/recordings/one.wav', 'atlas-hearing/words.json', 'atlas-hearing/config.json.tmp', 'atlas-hearing/venv/my-notes.txt', `${base}/taught.json`, `${base}/runs/state.json`,
      'atlas-voice/clone.wav', 'atlas-voice/log.txt', 'atlas-voice/venv/said.log', 'voices/incoming/wanted.json', 'voices/incoming/v-lewis/lewis.bin.part', 'voices/anjy/anjy.bin', 'voices/v-george/note.txt', 'voices/favourite.json']) bad(f);
    link(fresh('his'), path.join(dir, 'atlas-hearing', 'out')); his.push('atlas-hearing/out');
  }
  return { dir, stays: stays.sort(), his, base, HM, VM };
}
const tree = (dir, at = '') => fs.readdirSync(path.join(dir, at)).flatMap((n) => { const r = at ? at + '/' + n : n; return fs.lstatSync(path.join(dir, r)).isDirectory() ? tree(dir, r) : [r]; }).sort();
test('the engines, their plain models and the voices stay; everything of his is gone, in those folders too', () => {
  for (const noted of [true, false]) {
    const { dir, stays, his } = engines({ noted }); E.writeMarker(fs, dir, false); assert.deepEqual(E.finish({ root: dir, shelf: SHELF, waitMs: 0 }), { left: [], filesLeft: false });
    assert.deepEqual(fs.readdirSync(dir).sort(), ['atlas-hearing', 'atlas-voice', 'voices']); assert.deepEqual(tree(dir), stays, 'exactly what is needed'); for (const f of his) assert.ok(!fs.existsSync(path.join(dir, f)), f);
    for (const f of tree(dir)) { const t = fs.readFileSync(path.join(dir, f), 'utf8'); assert.ok(!t.includes(HIS) && !t.includes(KEY) && !f.includes('anjy'), f); }
  }
});
test('right after it, hearing and voices work without a download', async () => {
  const { dir, HM, VM, base } = engines(); E.writeMarker(fs, dir, false); E.finish({ root: dir, shelf: SHELF, waitMs: 0 });
  const down = () => assert.fail('something was downloaded'), started = [];
  // the app's own code, on what is left: hearing starts its server with the plain model
  const hear = require('../atlashear.js').create({ dataDir: dir, appDir: root, get: down, launch: (exe, args) => { started.push([exe, args]); const { EventEmitter } = require('node:events'); return Object.assign(new EventEmitter(), { stdin: { end() {} }, stdout: new EventEmitter(), kill() {} }); } });
  assert.equal(hear.start().running, true); assert.equal(started.length, 1); assert.ok(fs.existsSync(started[0][0])); assert.equal(started[0][1][started[0][1].indexOf('--model') + 1], path.join(dir, ...base.split('/'))); assert.equal(hear.status().installedModel, HM); hear.stop();
  const voice = require('../atlasvoice.js').create({ dataDir: dir, appDir: root }); assert.equal(voice.status().installedModel, VM); assert.ok(fs.existsSync(path.join(dir, 'atlas-voice', 'venv', process.platform === 'win32' ? 'Scripts/python.exe' : 'bin/python'))); assert.deepEqual(JSON.parse(fs.readFileSync(path.join(dir, 'atlas-voice', 'config.json'), 'utf8')), { installed: true, model: VM });
  const file = put(fresh(), 'voices.json', JSON.stringify(SHELF)), { create, readList } = require('../voices/shelf.js'), shelf = create({ home: path.join(dir, 'voices'), list: readList(file), get: down });
  for (const v of ['v-george', 'v-lewis']) { assert.equal(shelf.installed(v), true, v); assert.equal(shelf.need(v).total, 0); } assert.deepEqual(shelf.wanted(), []);
});
test('a model that learned from him goes, and the plain one is used', () => {
  const run = (change) => { const e = engines({ planted: false }), cfg = path.join(e.dir, 'atlas-hearing', 'config.json'); change(e, cfg); E.writeMarker(fs, e.dir, false); assert.deepEqual(E.finish({ root: e.dir, shelf: SHELF, waitMs: 0 }).left, []); return { ...e, cfg: JSON.parse((() => { try { return fs.readFileSync(cfg, 'utf8'); } catch { return 'null'; } })()), model: fs.existsSync(path.join(e.dir, ...e.base.split('/'))) }; };
  const tuned = run((e, cfg) => { put(e.dir, 'atlas-hearing/anjy-first/model.safetensors'); put(e.dir, 'atlas-hearing/anjy-first/config.json'); fs.writeFileSync(cfg, JSON.stringify({ installed: true, model: 'anjy-first' })); }); assert.deepEqual(tuned.cfg, { installed: true, model: tuned.HM }); assert.ok(tuned.model); assert.ok(!fs.existsSync(path.join(tuned.dir, 'atlas-hearing', 'anjy-first')));
  // changed in place: the downloader's own notes tell
  const later = (e) => { const f = path.join(e.dir, ...e.base.split('/'), 'model.safetensors'), t = Date.now() / 1000 + 900; fs.utimesSync(f, t, t); };
  for (const [name, change] of [['written over', later], ['with the tuning tool\'s note', (e) => put(e.dir, e.base + '/atlas-tune.json')], ['with an add-on', (e) => put(e.dir, e.base + '/adapter_model.safetensors')]]) { const x = run(change); assert.equal(x.model, false, name); assert.equal(x.cfg, null, name + ': hearing asks to be set up, and never uses it'); assert.ok(fs.existsSync(path.join(x.dir, 'atlas-hearing', 'venv')), 'its Python stays'); }
});
test('a kept folder that is something else goes as it is: a link, a file, a list that can\'t be read; an unfinished install', () => {
  const his = fresh('his'), mine = put(his, 'holiday.jpg'), a = engines({ planted: false }); fs.rmSync(path.join(a.dir, 'voices'), { recursive: true }); link(his, path.join(a.dir, 'voices')); E.writeMarker(fs, a.dir, false); assert.deepEqual(E.finish({ root: a.dir, shelf: SHELF, waitMs: 0 }).left, []); assert.deepEqual(fs.readdirSync(a.dir).sort(), ['atlas-hearing', 'atlas-voice']); assert.ok(fs.existsSync(mine));
  const b = engines({ planted: false }); E.writeMarker(fs, b.dir, false); assert.deepEqual(E.finish({ root: b.dir, shelf: null, waitMs: 0 }).left, []); assert.ok(!fs.existsSync(path.join(b.dir, 'voices')));
  const c = engines({ planted: false }); for (const e of ['atlas-hearing', 'atlas-voice']) fs.rmSync(path.join(c.dir, e, 'config.json')); E.writeMarker(fs, c.dir, false); assert.deepEqual(E.finish({ root: c.dir, shelf: SHELF, waitMs: 0 }).left, []); assert.ok(fs.existsSync(path.join(c.dir, ...c.base.split('/'), 'model.safetensors'))); assert.deepEqual(fs.readdirSync(path.join(c.dir, 'atlas-voice')), ['venv'], 'and its Python, without a word that it is installed');
});
test('cut off anywhere while it tidies the kept folders: the next start finishes, and keeps the same', () => {
  let stop = 0, more = true;
  for (; more; stop += 3) {
    const { dir, stays } = engines(); E.writeMarker(fs, dir, false); let left = stop; more = false;
    const cut = Object.assign(Object.create(fs), Object.fromEntries(['unlinkSync', 'rmdirSync', 'writeFileSync', 'renameSync'].map((k) => [k, (...a) => { if (left-- <= 0) { more = true; throw Object.assign(new Error('off'), { code: 'EOFF' }); } return fs[k](...a); }])));
    try { E.finish({ fs: cut, root: dir, shelf: SHELF, waitMs: 0 }); } catch {}
    if (E.underWay(fs, dir)) E.finish({ root: dir, shelf: SHELF, waitMs: 0 }); assert.deepEqual(tree(dir), stays, 'stop ' + stop);
  }
  assert.ok(stop > 40);
});
test('something of his in a kept folder that is held: Atlas stays closed and says which, and the next start takes it', () => {
  const { dir, stays } = engines(), note = path.join('atlas-hearing', 'words.json'); E.writeMarker(fs, dir, false);
  const holding = Object.assign(Object.create(fs), { unlinkSync: (p) => { if (path.basename(p) === 'words.json') throw Object.assign(new Error('held'), { code: 'EBUSY' }); return fs.unlinkSync(p); } });
  assert.deepEqual(E.finish({ fs: holding, root: dir, shelf: SHELF, waitMs: 0 }).left, [note]); assert.ok(E.underWay(fs, dir)); assert.deepEqual(E.finish({ root: dir, shelf: SHELF, waitMs: 0 }).left, []); assert.deepEqual(tree(dir), stays);
  // and a config.json that can't be written again: what it says about him is still there
  const c = engines(); E.writeMarker(fs, c.dir, false); const full1 = Object.assign(Object.create(fs), { renameSync: () => { throw Object.assign(new Error('held'), { code: 'EBUSY' }); } });
  assert.deepEqual(E.finish({ fs: full1, root: c.dir, shelf: SHELF, waitMs: 0 }).left.filter((f) => f.endsWith('config.json')).sort(), [path.join('atlas-hearing', 'config.json'), path.join('atlas-voice', 'config.json')]); assert.ok(E.underWay(fs, c.dir)); E.finish({ root: c.dir, shelf: SHELF, waitMs: 0 }); assert.deepEqual(tree(c.dir), c.stays);
});
test('the history of his trades goes with the accounts; his projects have a box of their own', () => {
  for (const [files, projects] of [[false, false], [true, false], [false, true], [true, true]]) {
    const docs = fresh('Documents'); put(docs, 'Atlas Bot/Trading/trading-log.csv', 'BTCUSDT'); put(docs, 'Atlas Bot/Trip/Report.pdf'); put(docs, 'Atlas Projects/app/.git/objects/x'); put(docs, 'thesis.docx'); fs.chmodSync(path.join(docs, 'Atlas Projects/app/.git/objects/x'), 0o444);
    const dir = full(); E.writeMarker(fs, dir, { files, projects }); assert.deepEqual(E.finish({ root: dir, docs, waitMs: 0 }), { left: [], filesLeft: false });
    assert.ok(!fs.existsSync(path.join(docs, 'Atlas Bot/Trading'))); assert.equal(fs.existsSync(path.join(docs, 'Atlas Bot/Trip/Report.pdf')), !files); assert.equal(fs.existsSync(path.join(docs, 'Atlas Projects/app/.git/objects/x')), !projects); assert.ok(fs.existsSync(path.join(docs, 'thesis.docx')));
  }
  const docs = fresh('Documents'); put(docs, 'Atlas Bot/Trading/trading-log.csv'); put(docs, 'Atlas Bot/Trading/my chart.png'); const dir = full(); E.writeMarker(fs, dir, false); E.finish({ root: dir, docs, waitMs: 0 }); assert.deepEqual(fs.readdirSync(path.join(docs, 'Atlas Bot/Trading')), ['my chart.png'], 'only the one file Atlas writes');
});
// ---- his voice, where the tuning tools keep it (R23-R11)

const WAV = (n = 40, rate = 16000, ch = 1) => { const b = Buffer.alloc(44 + n); b.write('RIFF', 0, 'latin1'); b.write('WAVEfmt ', 8, 'latin1'); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(ch, 22); b.writeUInt32LE(rate, 24); b.writeUInt16LE(16, 34); return b; };
/** The folders as tools/hearlab leaves them, with things of other kinds among them. */
function tuning() {
  const docs = fresh('Documents'), home = fresh('user'), his = [], stays = [], h = (up, f, t = 'x') => { put(up, f, t); his.push(path.join(up, f)); }, s = (up, f, t = 'x') => { put(up, f, t); stays.push(path.join(up, f)); };
  h(docs, 'Atlas voice test/yes.wav', WAV()); h(docs, 'Atlas voice test/fix_friday.wav', WAV()); h(docs, 'Atlas voice test/.yes.0a1b2c3d.part'); h(docs, 'Atlas voice training/t1.wav', WAV()); h(docs, 'Atlas voice training/t300.wav', WAV());
  s(docs, 'Atlas voice training/wedding.wav', WAV(40, 44100, 2)); s(docs, 'Atlas voice training/My notes.docx'); s(docs, 'Atlas voice training/more/t2.wav', WAV());
  s(docs, 'Atlas voice clips/K1.wav', WAV()); s(docs, 'Atlas voice clips/t1.wav', WAV()); s(docs, 'Atlas voice test 2/yes.wav', WAV()); s(docs, 'yes.wav', WAV()); s(docs, 'thesis.docx');
  const R = 'atlas-hear-tune/runs/';
  for (const f of ['train.jsonl', 'held.jsonl', 'state.pt', 'log.json', 'sound/t1.as-is.wav', 'sound/none0.wav', 'others/t3.other.wav', 'others/lines.tsv', 'best/adapter.safetensors', 'best/adapter.json', 'model/piece-001.safetensors', 'model/config.json', 'model/atlas-tune.json', 'results/his-tuned.json', 'results/server-tuned.log', 'results/verdict.txt']) h(home, R + 'first/' + f);
  h(home, R + 'first/report.json', JSON.stringify({ name: 'first', clips: 'x', source_sha256: ['ab'] })); h(home, R + 'half/sound/t1.as-is.wav'); h(home, R + 'half/train.part'); s(home, R + 'first/plans.xlsx'); s(home, R + 'readme.txt');
  // trained on public speakers only: it may stay, but not what it wrote down of his test lines
  s(home, R + 'crowd/report.json', JSON.stringify({ name: 'crowd', source_sha256: [], speakers: 40, sources: { slr70: { clips: 9 } } })); for (const f of ['train.jsonl', 'sound/slr70-a1.wav', 'best/adapter.safetensors', 'model/piece-001.safetensors', 'results/general-base.json', 'results/judge-nigerian-tuned.json']) s(home, R + 'crowd/' + f); for (const f of ['results/his-base.json', 'results/verdict.json']) h(home, R + 'crowd/' + f);
  s(home, 'atlas-hear-tune/venv/Lib/site-packages/peft/x.py'); s(home, 'atlas-hear-tune/speech/sound/slr70/a1.wav'); s(home, 'atlas-hear-tune/speech/judge-nigerian/lines.tsv'); s(home, 'atlas-hear-lab/clips/yes.wav', WAV());
  return { docs, home, his, stays };
}
test('his voice: ticked, the recordings and what learned from them go; the tool, public speech, Atlas\'s own clips and anything unknown stay', () => {
  const { docs, home, his, stays } = tuning(), dir = full(); const r = E.look({ root: dir, docs, home }).recordings; assert.equal(r.reduce((a, x) => a + x.files, 0), his.length, 'the page counts exactly what goes');
  assert.deepEqual(r.map((x) => x.label).sort(), ['Documents → Atlas voice test', 'Documents → Atlas voice training', 'atlas-hear-tune → runs → crowd', 'atlas-hear-tune → runs → first', 'atlas-hear-tune → runs → half']); assert.deepEqual(r.find((x) => /training/.test(x.label)).stays.sort(), ['My notes.docx', 'more', 'wedding.wav']); assert.deepEqual(r.find((x) => /first/.test(x.label)).stays, ['plans.xlsx']);
  E.writeMarker(fs, dir, { voice: true }); assert.deepEqual(E.finish({ root: dir, docs, home, waitMs: 0 }), { left: [], filesLeft: false }); for (const f of his) assert.ok(!fs.existsSync(f), f); for (const f of stays) assert.ok(fs.existsSync(f), f);
  assert.ok(!fs.existsSync(path.join(docs, 'Atlas voice test')) && !fs.existsSync(path.join(home, 'atlas-hear-tune/runs/half')), 'a folder left empty goes'); assert.deepEqual(fs.readdirSync(path.join(home, 'atlas-hear-tune/runs/first')), ['plans.xlsx']); assert.deepEqual(fs.readdirSync(path.join(docs, 'Atlas voice clips')).sort(), ['K1.wav', 't1.wav'], 'Atlas\'s designed voices are not his');
});
test('his voice: unticked, or with a damaged marker, nothing of it is touched; a link is never followed', () => {
  for (const mark of [{ voice: false }, { files: true, projects: true }, null]) { const { docs, home, his, stays } = tuning(), dir = full(); E.writeMarker(fs, dir, mark || {}); if (!mark) put(dir, '.erasing', '{"voi'); E.finish({ root: dir, docs, home, waitMs: 0 }); for (const f of [...his, ...stays]) assert.ok(fs.existsSync(f), f); }
  const real = tuning(), docs = fresh('Documents'), home = fresh('user'); link(path.join(real.docs, 'Atlas voice test'), path.join(docs, 'Atlas voice test')); fs.mkdirSync(path.join(home, 'atlas-hear-tune')); link(path.join(real.home, 'atlas-hear-tune/runs'), path.join(home, 'atlas-hear-tune/runs'));
  const deep = fresh('user'); fs.mkdirSync(path.join(deep, 'atlas-hear-tune/runs'), { recursive: true }); link(path.join(real.home, 'atlas-hear-tune/runs/first'), path.join(deep, 'atlas-hear-tune/runs/first')); const whole = fresh('user'); link(path.join(real.home, 'atlas-hear-tune'), path.join(whole, 'atlas-hear-tune'));
  for (const h of [home, deep, whole]) { const dir = full(); assert.deepEqual(E.look({ root: dir, docs, home: h }).recordings, []); E.writeMarker(fs, dir, { voice: true }); E.finish({ root: dir, docs, home: h, waitMs: 0 }); } for (const f of real.his) assert.ok(fs.existsSync(f), f);
  assert.deepEqual(E.look({ root: full() }).recordings, [], 'without his folders there is nothing to say');
});
test('his voice: the box is on the page, ticked at first, with every place by name; and it reaches the marker', () => appOf({ env: { ATLAS_DOCS: null } }, async (x) => {
  const page = read('renderer/erase.js'); assert.match(page, /voice = true, spoken/); assert.match(page, /id="evoice"\$\{voice \? ' checked' : ''\}/); assert.match(page, /Recordings of your voice, and hearing models trained on it/); assert.match(page, /ask\('go', id, word, wide, projects, told\)/); assert.doesNotMatch(read('erasevoice.js').replace(/^\/\/.*$/gm, ''), /voice clips/);
  const { id } = await x.erase('look'); x.wait(800); assert.ok((await x.erase('go', id, 'ERASE ATLAS', false, false, true)).ok); await x.run(10_500, id); assert.deepEqual(JSON.parse(fs.readFileSync(path.join(x.dir, '.erasing'), 'utf8')), { v: 2, files: false, projects: false, voice: true });
}));
test('Atlas\'s laptop hearing: an engine that outlived Atlas is stopped, and is ready to start again; nothing else of his is stopped', { skip: process.platform !== 'win32' && 'Windows only' }, async () => {
  const { spawn } = await import('node:child_process'), { dir, stays } = engines({ planted: false }), py = path.join(dir, 'atlas-hearing', 'venv', 'Scripts', 'python.exe'); fs.rmSync(path.join(dir, 'voices'), { recursive: true }); fs.copyFileSync(process.execPath, py); put(dir, 'voices/incoming/wanted.json');
  const hold = ['-e', 'setInterval(() => {}, 1000)'], engine = spawn(py, hold, { windowsHide: true, stdio: 'ignore' }), his = spawn(process.execPath, hold, { windowsHide: true, stdio: 'ignore' }), ended = new Promise((r) => engine.on('exit', r)); await new Promise((r) => setTimeout(r, 800));
  try {
    E.writeMarker(fs, dir, false); assert.equal(start(dir, { waits: [500, 15000] }), 'opened'); assert.ok(await Promise.race([ended.then(() => true), new Promise((r) => setTimeout(r, 5000, false))]), 'it was stopped, though nothing it held was in the way'); assert.deepEqual(tree(dir), stays.filter((f) => !f.startsWith('voices/')));
    assert.equal(his.exitCode, null); assert.equal(his.signalCode, null, 'the same program, running from elsewhere');
  } finally { engine.kill(); his.kill(); }
});
test('no program of the app or of these tests opens a window on his screen', () => {
  // the app: every start of a program is told to stay hidden (selfhost.js starts an installer he asked for: that one he sees)
  const app = [...SRC, 'voices/index.js'].flatMap((f) => { const t = read(f); return [...t.matchAll(/(?<![.\w])(?:spawn|spawnSync|execFile|execFileSync|launch)\((?!\))/g)].map((m) => [f, t.slice(m.index, m.index + 900)]); }).filter(([f, c]) => !(f === 'selfhost.js' && c.startsWith('spawn(file, []')));
  assert.ok(app.length > 10, 'the scan sees them: ' + app.length); const opts = /const opts = \{[^}]*windowsHide: true/.test(read('projects.js'));
  assert.deepEqual(app.filter(([f, c]) => !(/windowsHide: true/.test(c) || (f === 'projects.js' && /^execFile\(cmd, \['--version'\], opts,/.test(c) && opts) || /^spawn\('\/bin\/sh'/.test(c))).map(([f, c]) => f + ': ' + c.slice(0, 90)), []);
  for (const f of ['test/erase.test.mjs', 'test/erase.guards.mjs', 'test/erase.e2e.mjs']) { const t = read(f).split('no program of the app or of these tests')[0]; assert.equal((t.match(/(?<![.\w])spawn(?:Sync)?\((?!electron,)/g) || []).length, (t.match(/windowsHide: true/g) || []).length, f); }
});

test('only Atlas\'s own folder: anything unexpected refuses', () => {
  const usual = path.join(tmp, 'no', 'Atlas'), ok = full(); fs.rmSync(path.join(ok, 'something-from-an-older-atlas.json'));
  const f = (o) => () => E.ownFolder({ usual, chosen: null, packaged: true, ...o });
  assert.equal(f({ dir: ok, usual: ok })(), ok); assert.equal(f({ dir: ok, chosen: ok, packaged: false })(), ok);
  assert.throws(f({ dir: ok }), /somewhere else/);
  assert.throws(f({ dir: ok, usual: ok, packaged: false }), /runs from its source/); assert.throws(f({ dir: ok, usual: ok, testing: true }), /runs from its source/);
  assert.throws(f({ dir: ok, usual: ok, chosen: ok, packaged: false }), /real Atlas/); assert.throws(f({ dir: ok, usual: path.join(ok, 'x'), chosen: ok, packaged: false }), /real Atlas/);
  const l = path.join(tmp, 'link' + ++n); link(ok, l); assert.throws(f({ dir: l, usual: l }), /link/);
  const empty = fresh(); put(empty, 'thesis.docx'); assert.throws(f({ dir: empty, usual: empty }), /aren't in it/);
  assert.throws(f({ dir: ok, usual: ok, holders: [path.join(ok, 'Documents')] }), /other things/); assert.throws(f({ dir: ok, usual: ok, holders: [ok] }), /other things/);
  put(ok, 'thesis.docx'); assert.throws(f({ dir: ok, chosen: ok, packaged: false }), /thesis/);
  const top = path.parse(tmp).root; assert.throws(f({ dir: top, usual: top }), /drive|holds|aren't/);
  assert.throws(() => E.remove(fs, path.join(ok, '..', 'x'), ok), /outside/); assert.throws(() => E.remove(fs, ok, ok), /outside/);
});

// ------------------------------------------------------------------ the other device

test('it unlinks first: the other device syncs afterwards and loses nothing, and linking again brings it all back', async () => {
  const cloud = new Map(); let rev = 0; const calls = [];
  const rpc = (fn, b) => {
    calls.push(fn);
    if (fn === 'sync_time') return Date.now();
    if (fn === 'sync_pull') return [...cloud.values()].filter((r) => r.owner === b.p_owner && r.rev > b.p_since).sort((x, y) => x.rev - y.rev).slice(0, b.p_limit);
    for (const it of b.p_items) { const k = it.kind + ':' + it.id, was = cloud.get(k); if (!was || was.updated_ms <= it.updated_ms) cloud.set(k, { ...it, deleted: !!it.deleted, owner: b.p_owner, rev: ++rev }); }
    return { now: Date.now(), rejected: [] };
  };
  const device = async (dir) => {   // the app's real store.js and sync.js, on the files of [dir]
    globalThis.window = { addEventListener() {}, atlasHost: { read: async (x) => { try { return fs.readFileSync(path.join(dir, x), 'utf8'); } catch { return null; } }, write: async (x, t) => { fs.writeFileSync(path.join(dir, x), t); return true; }, info: async () => ({ version: '1' }),
      fetch: async (u, o) => ({ ok: true, status: 200, text: JSON.stringify(rpc(u.split('/').pop(), JSON.parse(o.body))) }) } };
    // a copy of its own of both modules: two devices in one process
    const at = fresh('device'); for (const x of ['store.js', 'sync.js', 'rules.js', 'approvalid.js', 'keyecho.js']) if (fs.existsSync(path.join(root, 'renderer', x))) fs.copyFileSync(path.join(root, 'renderer', x), path.join(at, x));
    fs.writeFileSync(path.join(at, 'package.json'), '{"type":"module"}');
    const u = 'file:///' + at.replace(/\\/g, '/'), store = await import(u + '/store.js'), sync = await import(u + '/sync.js'); await store.load();
    return { store, sync, dir, idle: () => new Promise((r) => setTimeout(r, 500)) };
  };
  const pcDir = fresh('Atlas'), a = await device(pcDir), b = await device(fresh('Phone'));
  const code = a.sync.newCode(); await a.sync.link(code); await b.sync.link(code);
  a.store.createTask('Call mum', { startAt: Date.now() + 9e6 }); a.store.remember('My chess goal is 1500'); a.store.db.chat.push({ id: 'c1', user: true, text: 'hello', at: Date.now() }); a.store.saveChat();
  await a.sync.runOnce(); await b.sync.runOnce(); await a.idle();
  const has = (d) => [d.store.db.state.tasks.map((t) => t.title), d.store.db.state.memories.map((m) => m.text), d.store.db.chat.map((m) => m.text)];
  const all = [['Call mum'], ['My chess goal is 1500'], ['hello']]; assert.deepEqual(has(b), all);
  // the PC is erased, and opens again as new
  assert.ok(E.underWay(fs, pcDir) === false && fs.existsSync(path.join(pcDir, 'sync-state.json')));
  E.writeMarker(fs, pcDir, false); assert.deepEqual(E.finish({ root: pcDir, waitMs: 0 }).left, []);
  const a2 = await device(pcDir); assert.equal(a2.sync.code(), null); assert.deepEqual(has(a2), [[], [], []]);
  const sent = calls.length; a2.store.remember('made after the erase'); await a2.sync.runOnce(); assert.equal(calls.length, sent, 'it is unlinked: nothing goes out');
  b.store.remember('from the phone, later'); await b.sync.runOnce();
  assert.deepEqual(has(b), [all[0], [...all[1], 'from the phone, later'], all[2]]); assert.equal([...cloud.values()].filter((r) => r.deleted).length, 0, 'nothing is marked deleted in the cloud');
  // linking again brings it back, and still deletes nothing
  await a2.sync.link(code); await a2.sync.runOnce(); await b.sync.runOnce();
  assert.deepEqual(has(a2)[0], all[0]); assert.deepEqual(has(a2)[2], all[2]); assert.ok(has(a2)[1].includes('My chess goal is 1500')); assert.equal([...cloud.values()].filter((r) => r.deleted).length, 0); assert.deepEqual(has(b)[0], all[0]);
  // and looked at once more, with only this PC ever on the other side: its old self isn't taken for another device (the app's real sync, R23-R8)
  await a2.idle(); const alone = JSON.parse(fs.readFileSync(path.join(pcDir, 'prefs.json'), 'utf8')), st = JSON.parse(fs.readFileSync(path.join(pcDir, 'sync-state.json'), 'utf8')); assert.ok(alone.linkBegan > 0); assert.ok(Object.keys(st.devices).length >= 3, 'the old one is still in the cloud');
  const others = E.linkOf({ root: pcDir, prefs: alone }).others; assert.ok(others.filter((o) => o.old).length >= 1); assert.match((await import('../renderer/erase.js')).linkWords({ ...E.linkOf({ root: pcDir, prefs: alone }), others: others.filter((o) => o.old) }).warn.join(), /No other device has synced/);
  await Promise.all([a.idle(), a2.idle(), b.idle()]);
});

// ------------------------------------------------------------------ the guardrails, each alone

function flowOf(over = {}) {
  let t = 1000; const jobs = [], did = [];
  const d = { look: async () => ({ messages: 1 }), inTheWay: async () => [], can: async () => 'Available', hello: async () => 'Verified', why: H.why, copyOk: () => null, visible: () => true, begin: (files) => did.push(files), ...over };
  const f = E.createFlow(d, { clock: () => t, later: (fn, ms) => { const j = { fn, at: t + ms }; jobs.push(j); return j; } });
  const go = async (ms, beat) => { const end = t + ms; while (t < end) { t += 100; if (beat) beat(); for (const j of jobs.splice(0)) await j.fn(); await null; } };
  return { f, did, go, wait: (ms) => { t += ms; } };
}
const armed = async (x) => { const { id } = await x.f.look(); x.wait(800); assert.deepEqual(await x.f.go(id, 'ERASE ATLAS', false), { ok: true, ms: 10000 }); return id; };
test('all of them passed: it begins after ten seconds, not before', async () => {
  const x = flowOf(), id = await armed(x); await x.go(9800, () => x.f.left(id)); assert.deepEqual(x.did, []); await x.go(600, () => x.f.left(id)); assert.deepEqual(x.did, [false]); assert.ok(x.f.erasing()); assert.ok((await x.f.look()).error);
});
test('no Windows Hello on this PC: the first page says so, and there is no way on', async () => {
  const r = await flowOf({ can: async () => 'NotConfiguredForUser' }).f.look(); assert.match(r.waits[0], /Set up a PIN/); assert.deepEqual((await flowOf().f.look()).waits, []);
});
test('each guardrail stops it alone', async (t) => {
  const refused = async (name, x, word = 'ERASE ATLAS', ms = 800, re = /./) => t.test(name, async () => { const { id } = await x.f.look(); x.wait(ms); const r = await x.f.go(id, word, true); assert.match(r.error, re); await x.go(15000, () => x.f.left(id)); assert.deepEqual(x.did, []); });
  await refused('the wrong word', flowOf(), 'erase atlas', 800, /exactly/); await refused('no word', flowOf(), null, 800, /exactly/);
  await refused('too quick', flowOf(), 'ERASE ATLAS', 600, /too quick/);
  await refused('something at work', flowOf({ inTheWay: async () => ['A bot is still at work.'] }), 'ERASE ATLAS', 800, /bot/);
  await refused('the saved copy is gone', flowOf({ copyOk: () => 'The copy is gone.' }), 'ERASE ATLAS', 800, /copy/);
  await refused('the window is put away', flowOf({ visible: () => false }), 'ERASE ATLAS', 800, /cancelled/);
  for (const w of ['Canceled', 'DeviceNotPresent', 'NotConfiguredForUser', 'Error', 'TimedOut', 'verified', '']) await refused('Windows Hello says ' + (w || 'nothing'), flowOf({ hello: async () => w }), 'ERASE ATLAS', 800, /nothing was erased|erases nothing/);
  const stops = async (name, during, over) => t.test(name, async () => { const x = flowOf(over), id = await armed(x); await x.go(3000, () => x.f.left(id)); during(x, id); await x.go(20000, () => x.f.left(id)); assert.deepEqual(x.did, []); assert.ok(x.f.left(id).stopped); });
  await stops('Cancel in the countdown', (x, id) => x.f.stop(id));
  await stops('the phone taps in the countdown', (x) => x.f.cancel('phone'));
  await stops('looking again starts from the beginning', (x) => { x.f.look(); });
  let away = false; await stops('the window is put away in the countdown', () => { away = true; }, { visible: () => !away });
  let busy = false; await stops('a trade opens in the countdown', () => { busy = true; }, { inTheWay: async () => (busy ? ['A trade is open.'] : []) });
  await t.test('the page is gone in the countdown', async () => { const x = flowOf(); await armed(x); await x.go(20000); assert.deepEqual(x.did, []); });
  await t.test('someone else\'s erase, or an old one', async () => { const x = flowOf(), a = await x.f.look(), b = await x.f.look(); x.wait(800); assert.ok((await x.f.go(a.id, 'ERASE ATLAS')).error); assert.ok((await x.f.go(undefined, 'ERASE ATLAS')).error); assert.notEqual(a.id, b.id); });
  await t.test('cancelled while Windows asks', async () => { let yes; const x = flowOf({ hello: () => new Promise((r) => { yes = r; }) }); const { id } = await x.f.look(); x.wait(800); const p = x.f.go(id, 'ERASE ATLAS'); await new Promise((r) => setTimeout(r, 5)); x.f.stop(id); yes('Verified'); assert.ok((await p).error); await x.go(20000, () => x.f.left(id)); assert.deepEqual(x.did, []); });
});

test('it waits for bots and trades, and for whatever can\'t be checked', async () => {
  const { createTrading } = require('../tradecore.js');
  const say = async (files, { acct, fail, ...more } = {}) => {
    const dir = fresh(); for (const [k, v] of Object.entries(files)) put(dir, k, typeof v === 'string' ? v : JSON.stringify(v));
    let data = files['trading.json'] && typeof files['trading.json'] === 'object' ? files['trading.json'] : { accounts: [] };
    // the real trading code answers, with a stand-in for the broker
    const core = createTrading({ store: { get: () => data, set: (d) => { data = d; } }, secretFor: () => ({ k: 1 }), makeBroker: () => ({ account: async () => { if (fail) throw new Error('offline'); return { equity: 100, positions: [], orders: [], ...acct }; } }), audit() {}, local: () => ({ day: '2026-12-24', minuteOfDay: 1, isoDay: 4 }) });
    return E.inTheWay({ root: dir, trade: (id) => core.run('trade_account', { account: id }), now: () => 1e6, remoteAt: () => -1e9, ...more });
  };
  const acc = { 'trading.json': { accounts: [{ id: 'a1', name: 'Demo', broker: 'bybit', mode: 'paper' }] } };
  assert.deepEqual(await say({}), []); assert.deepEqual(await say({ 'bots.json': [{ id: 1, state: 'completed' }, { id: 2, state: 'paused' }, { id: 3, state: 'cancelled' }, { id: 4, state: 'failed' }], ...acc }), []);
  // coins he owns on Bybit are nobody's to watch (King Anjy, 2026-12-24); an order there, something owed, or any position elsewhere is
  const spot = { 'trading.json': { accounts: [{ id: 'a1', name: 'Spot', broker: 'bybit', mode: 'live' }] } }, firm = { 'trading.json': { accounts: [{ id: 'a1', name: 'Firm', broker: 'projectx', mode: 'live' }] } }, coin = [{ symbol: 'BTCUSDT', size: 0.5, usd: 30000 }, { symbol: 'ETHUSDT', size: 2, usd: 7000 }];
  assert.deepEqual(await say(spot, { acct: { positions: coin } }), []); assert.match((await say(spot, { acct: { positions: coin, orders: [{ id: 9, side: 'sell', qty: 1, symbol: 'BTCUSDT', type: 'limit' }] } }))[0], /Spot has an open order/);
  assert.match((await say(spot, { acct: { positions: [coin[0], { symbol: 'ETHUSDT', size: -2 }] } }))[0], /Spot has an open trade/); assert.match((await say(firm, { acct: { positions: [{ symbol: 'MESH7', size: 1, avgPrice: 5000 }] } }))[0], /Firm has an open trade/); assert.match((await say(spot, { fail: true }))[0], /can't check/);
  for (const state of ['queued', 'running', 'waiting_retry', 'waiting_helpers', 'awaiting_approval', 'awaiting_answer', 'needs_review', 'a state from the future']) assert.match((await say({ 'bots.json': [{ id: 1, state }] }))[0], /bot is still at work/, state);
  assert.match((await say({ 'bots.json': '{"half' }))[0], /can't check whether a bot/);
  assert.match((await say({ 'trading.json': { accounts: [{ id: 'a1', name: 'Demo', broker: 'projectx', mode: 'paper' }] } }, { acct: { positions: [{ symbol: 'MES', size: 1 }] } }))[0], /Demo has an open trade/); assert.match((await say(acc, { acct: { orders: [{ id: 9, side: 'buy', qty: 1, symbol: 'X', type: 'limit' }] } }))[0], /Demo has an open order, and nobody would be watching it/);
  assert.match((await say(acc, { fail: true }))[0], /can't check your trading/); assert.match((await say({ 'trading.json': '{"acc' }))[0], /can't check your trading/); assert.match((await say({ 'trading.json': { accounts: 'x' } }))[0], /can't check your trading/);
  assert.match((await say({}, { voiceInstalling: () => true }))[0], /being installed/); assert.match((await say({}, { hearInstalling: () => true }))[0], /Hearing is being installed/); assert.match((await say({}, { remoteAt: () => 1e6 - 30000 }))[0], /phone is controlling/); assert.match((await say({}, { shielded: () => true }))[0], /typing or clicking/);
});

// ------------------------------------------------------------------ the copy

test('the copy: what he wrote is in it, no key, password or code is, and it is read back', () => {
  const dir = fresh(), KEY = 'AIzaSyFAKEFAKEFAKE1234', CODE = 'ATLS-AAAA-BBBB-CCCC-DDDD-EEEE', PASS = 'hunter2-hunter2', TRADE = 'bybit-secret-000', MAIL = 'app pass word 99', TOKEN = 'ghp_tokentoken';
  const seal = (o) => enc.encryptString(JSON.stringify(o)), envl = (s) => 'enc:' + enc.encryptString(s).toString('base64');
  put(dir, 'state.json', JSON.stringify({ tasks: [{ id: 't', title: 'Call mum' }], memories: [{ id: 'm', text: `my key is ${KEY.toLowerCase()} ok` }], log: [] }));
  put(dir, 'chat.json', JSON.stringify([{ id: 'c', user: true, text: `the code: ${CODE}, also ${CODE.replace(/-/g, '')}; ${PASS}; ${TRADE}; ${MAIL}; ${TOKEN}; "quoted" and fine` }]));
  put(dir, 'vault.bin', seal([{ id: 'v', name: 'Shop', password: PASS }])); put(dir, 'trading-keys.bin', seal({ a1: { apiKey: 'bybit-api-000', apiSecret: TRADE } }));
  put(dir, 'email.json', JSON.stringify({ email: 'a@example.com', pass: envl(MAIL) })); put(dir, 'connections.json', JSON.stringify({ servers: [{ name: 's', secret: envl(JSON.stringify({ TOKEN })) }], apis: [] })); put(dir, 'trading.json', '{"accounts":[]}');
  const prefs = { syncCode: CODE, keys: { gemini: [{ key: KEY }] }, keyshareMeta: { gemini: { seen: [KEY] } }, linkAllowControl: ['x'], voiceSpeed: 1.1, theme: 'dark' };
  const secrets = E.privateTexts({ root: dir, prefs, safeStorage: enc }).texts; for (const s of [KEY, CODE, PASS, TRADE, MAIL, TOKEN]) assert.ok(secrets.includes(s), s);
  const text = E.copyText({ root: dir, prefs, secrets, version: '1' }), o = JSON.parse(text);
  for (const s of [KEY, CODE, CODE.replace(/-/g, ''), PASS, TRADE, MAIL, TOKEN]) assert.ok(!text.toLowerCase().includes(s.toLowerCase()), s);
  assert.equal(o.data.state.tasks[0].title, 'Call mum'); assert.match(o.data.chat[0].text, /"quoted" and fine/); assert.deepEqual(o.data.settings, { voiceSpeed: 1.1, theme: 'dark' }); assert.match(o.what, /cannot load it back/); assert.ok(!('vault' in o.data) && !('email' in o.data) && !('connections' in o.data));
  const f = put(dir, 'copy.json', text), want = E.sha(Buffer.from(text)); E.checkCopy(fs, f, want, secrets);
  fs.appendFileSync(f, ' '); assert.throws(() => E.checkCopy(fs, f, want, secrets)); fs.writeFileSync(f, text.slice(0, -5)); assert.throws(() => E.checkCopy(fs, f, want, secrets)); assert.throws(() => E.checkCopy(fs, f + 'x', want, secrets));
  const bad = JSON.stringify({ format: 'atlas-copy', data: { x: PASS } }); fs.writeFileSync(f, bad); assert.throws(() => E.checkCopy(fs, f, E.sha(Buffer.from(bad)), secrets), /secret/);
  put(dir, 'threads.json', '{"half'); assert.throws(() => E.copyText({ root: dir, prefs, secrets }), 'never a copy with a hole in it');
});

test('the copy: a password written with other spaces or dashes goes too, and what Atlas couldn\'t open is said (R23-R6)', () => {
  const dir = fresh(); put(dir, 'chat.json', JSON.stringify([{ id: 'c', text: 'app password ABCD EFGH IJKL MNOP, or abcd-efgh-ijklmnop; pin 4821' }]));
  const t = E.copyText({ root: dir, secrets: ['abcdefghijklmnop', 'w x y z 1 2', '4821'] }); assert.doesNotMatch(t, /EFGH|efgh/); assert.match(JSON.parse(t).what, /shorter than 6 characters/); assert.doesNotMatch(JSON.parse(t).what, /No keys/);
  assert.deepEqual(E.privateTexts({ root: dir, prefs: {}, safeStorage: enc }).locked, [], 'nothing there is nothing locked');
  put(dir, 'vault.bin', 'broken'); put(dir, 'email.json', JSON.stringify({ email: 'a', pass: 'enc:AAAA' })); put(dir, 'connections.json', '{"half'); assert.deepEqual(E.privateTexts({ root: dir, prefs: {}, safeStorage: enc }).locked, ['saved sign-ins', 'email password', 'connection tokens']);
});

// ------------------------------------------------------------------ what the page says about the other device (R23-R1)

globalThis.window = globalThis.window || { atlasHost: {} };
const PAGE = await import('../renderer/erase.js');
test('the page tells only what this PC knows: no promise about a device that may be gone', () => {
  const now = new Date(2026, 11, 24, 18, 0).getTime(), H1 = 3600e3, D = 24 * H1, dir = fresh('Atlas'), code = { syncCode: 'ATLS-X' };
  const say = (st, prefs = code, more = {}) => { if (st) put(dir, 'sync-state.json', JSON.stringify(st)); else fs.rmSync(path.join(dir, 'sync-state.json'), { force: true }); const l = E.linkOf({ root: dir, prefs, now: () => now, ...more }), w = PAGE.linkWords(l, now); return { l, all: [...w.device, ...w.cloud, ...w.warn].join(' | '), warn: w.warn.join(' | ') }; };
  const st = (said, more = {}) => ({ device: 'me', devices: { me: { platform: 'windows', said: now }, ...(said ? { p: { platform: 'android', said } } : {}) }, dirty: {}, lastAt: now - 60e3, ...more });
  const cases = { alone: say(st(0)), fresh: say(st(now - H1)), stale: say(st(now - 20 * D)), never: say(null), waiting: say(st(now - H1, { dirty: { 'task:a': {}, 'memory:b': {} } })), off: say(st(now - H1), {}), locked: say(st(now - H1), {}, { codeLocked: true }) };
  for (const [k, c] of Object.entries(cases)) assert.doesNotMatch(c.all, /keeps everything|brings the synced things back/, k);
  assert.match(cases.alone.warn, /No other device has synced\. Without your link code nobody can open the cloud copy again, you included/);   // "Start a New Link Here Instead", or the first device was the only one
  assert.match(cases.fresh.all, /last synced today at .*If Atlas there is still linked.*If you erased or unlinked it since, it doesn't/); assert.equal(cases.fresh.warn, '');
  assert.match(cases.stale.warn, /Your phone hasn't synced since 4 December/); assert.match(cases.never.warn, /never finished a sync/); assert.match(cases.never.warn, /No other device/); assert.match(cases.waiting.warn, /2 changes haven't gone up yet/);
  for (const k of ['alone', 'fresh', 'stale', 'never', 'waiting']) assert.match(cases[k].all, /only your link code opens it/, k);
  assert.match(cases.off.all, /isn't linked/); assert.equal(cases.off.warn, ''); assert.match(cases.locked.warn, /can't open the link code/);
  // saved here after the last sync: known from the files themselves, also when sync hasn't noted it yet
  put(dir, 'chat.json', '[]'); fs.utimesSync(path.join(dir, 'chat.json'), now / 1000, now / 1000); assert.match(say(st(now - H1)).warn, /saved here after the last sync and may not have gone up/); fs.utimesSync(path.join(dir, 'chat.json'), (now - 58e3) / 1000, (now - 58e3) / 1000); assert.equal(say(st(now - H1)).warn, '');
  // the cloud's clock is not this PC's; a time still to come is now
  assert.equal(say(st(now - H1 + 5 * H1, { skew: 5 * H1 })).l.others[0].seen, now - H1); assert.equal(say(st(now + D)).l.others[0].seen, now);
  // this PC from before an erase stays in the cloud as a device, and never speaks again: it is not somebody who keeps his things (R23-R8)
  const old = (more = {}, began = now - H1) => say({ ...st(0), devices: { me: { platform: 'windows', said: now }, before: { platform: 'windows', said: now - 2 * H1 }, ...more } }, { ...code, linkBegan: began });
  assert.match(old().warn, /No other device has synced\. Without your link code/); assert.match(old().all, /it may be this PC from before an erase/); assert.doesNotMatch(old().all, /If Atlas there is still linked/); assert.match(old({}, 0).all, /Your other PC/, 'a link from before this was noted');
  const both = old({ p: { platform: 'android', said: now - 60e3 } }); assert.equal(both.warn, ''); assert.match(both.all, /Your phone \| It last synced today/);
  // a phone away for weeks isn't hidden behind another device seen today
  assert.match(say(st(now - 20 * D, { devices: { me: {}, q: { platform: 'windows', said: now - H1 }, p: { platform: 'android', said: now - 20 * D } } })).all, /Your phone last synced on 4 December/);
  assert.match(say(st(now - H1, { tooBig: { 'chat:x': 1, 'log:y': 1 } })).warn, /2 things here are too big for the sync cloud, so they are only on this PC/); assert.match(say(st(now - 500 * D)).warn, /2025/);
  const page = read('renderer/erase.js'), app = read('renderer/app.js'); assert.match(page, /Show the Code/); assert.match(app, /eraseCard\(col, \{[^\n]*code: sync\.code, sync: \(\) => \(sync\.code\(\) \? Promise\.race\(\[sync\.runOnce\(\)/); const syncs = page.indexOf('await kit.sync()'); assert.ok(syncs >= 0 && syncs < page.indexOf("await ask('look')"), 'it syncs first, then says what has gone up');
});

// ------------------------------------------------------------------ nothing else leads here

test('no tool, bot, phone, notification or voice command leads to it; only the page asks, and only a real press counts', () => {
  const uses = SRC.filter((f) => /\berase\b/i.test(read(f).replace(/erased only|\/delete\|remove[^/]*\//g, '')) && !['erase.js', 'eraselist.js', 'hello.js', 'renderer/erase.js'].includes(f));
  assert.deepEqual(uses.filter((f) => /atlasHost\.erase|host\.erase|(?:handle|invoke)\('erase'|eraseCard|erase\.wire/.test(read(f))).sort(), ['main.js', 'preload.js', 'renderer/app.js']);
  for (const f of SRC) assert.doesNotMatch(read(f), /name: '[a-z_]*erase[a-z_]*'/, f + ' names a tool');   // tools are { name: '…', description }
  const app = read('renderer/app.js'); assert.equal(app.match(/eraseCard\(/g).length, 1); assert.match(app, /for Windows<\/p>`\)\)\)\.catch\(\(\) => \{\}\)\.then\(\(\) => eraseCard\(/, 'it is the last thing in Me');
  const page = read('renderer/erase.js');
  for (const m of page.matchAll(/data-k="(\w+)"([^>]*)>/g)) { if (m[1] === 'no') assert.match(m[2], /data-safe/); if (m[1] === 'on' || m[1] === 'go') assert.match(m[2], /data-yes="erase:/); }
  assert.match(page, /data-k="go" data-yes/); assert.equal((page.match(/addEventListener\('click'|\.onclick/g) || []).length, (page.match(/isTrusted/g) || []).length - 1, 'every press asks isTrusted (one mention is the comment)');
  // each of the three lines is there, once, and in time: a missing one is -1, which is not "before" (R23-R3)
  const main = read('main.js'), at = (x) => { assert.equal(main.split(x).length, 2, x + ' is in main.js once'); return main.indexOf(x); };
  assert.ok(at('erase.atStart({ app, dialog });') < main.indexOf('requestSingleInstanceLock()') && at('erase.atStart({ app, dialog });') < main.indexOf('require(\'./secrets\')'), 'before anything of Atlas\'s is opened');
  const first = Math.min(...["ipcMain.handle('", 'ipcMain.handle("', 'require(\'./selfhost\')'].map((x) => main.indexOf(x)).filter((x) => x >= 0)); assert.ok(at('erase.guard(ipcMain);') < first, 'before the first thing that can be asked'); assert.ok(at('erase.wire({') > first);
  assert.match(main, /erase\.wire\([^\n]*hear: \(\) => atlasHear,/); for (const x of ['atlasVoice && atlasVoice.stop()', 'voices && voices.close()', 'atlasHear && atlasHear.stop()']) assert.ok(main.slice(main.indexOf('erase.wire(')).includes('() => ' + x), x + ': a program that holds files is closed first');
  assert.ok(!/^[\w-]/.test(L.MARKER), 'the page can\'t write the marker through store:write (main.js okName)');
});
/** The whole of the main process's side (guard and wire) around a stand-in Electron, on made-up data; the clock is a stand-in too. */
async function appOf(opts, body) {
  const { packaged = false, env = {}, on = {} } = opts;
  const dir = full(); fs.rmSync(path.join(dir, 'something-from-an-older-atlas.json')); if (opts.files) opts.files(dir);
  const was = { ...process.env }; Object.assign(process.env, { ATLAS_DATA: dir, ATLAS_HELLO: 'Verified' }, env); for (const k of Object.keys(env)) if (env[k] == null) delete process.env[k];
  const h = new Map(), ipc = { handle: (c, fn) => h.set(c, fn) }, log = [], x = { dir, log, h, shield: false, visible: true, boxes: [], docs: path.join(tmp, 'no', 'documents') };
  const wc = {}, win = { isDestroyed: () => false, webContents: wc, isVisible: () => x.visible, isMinimized: () => false };
  const app = { isPackaged: packaged, getVersion: () => '1', getPath: (k) => (k === 'userData' ? dir : k === 'documents' ? x.docs : path.join(tmp, 'no', k)), relaunch: () => { log.push('relaunch'); if (on.relaunch) on.relaunch(x); }, exit: () => log.push('exit'), listeners: (n) => (n === 'will-quit' ? [() => log.push('engine closed'), () => { throw new Error('one that fails'); }, () => log.push('another closed')] : []) };
  let t = 1000; const jobs = [];
  const H0 = { ask: H.ask, available: H.available }; H.ask = async () => { log.push('asked Windows'); return x.windows || 'Canceled'; }; H.available = async () => 'Available';
  E.guard(ipc); x.calls = []; for (const c of [...E.HANDS, 'store:write', 'store:read', 'net:fetch', 'remote:input']) ipc.handle(c, () => { x.calls.push(c); return 'did it'; });
  E.wire({ app, ipcMain: ipc, dialog: { showErrorBox: (a, b) => x.boxes.push(a + ' ' + b), showSaveDialog: async () => { log.push('dialog'); return x.pick ? { filePath: x.pick } : { canceled: true }; } }, safeStorage: enc, shield: { active: () => x.shield }, win: () => win, secrets: { readPrefs: () => JSON.stringify(opts.prefs || {}), status: () => ({ unreadable: [] }) },
    trade: () => ({}), voice: () => null, hear: () => ({ status: () => ({ installing: !!x.installing }) }), stopAll: () => log.push('stopped'), timing: { clock: () => t, later: (fn, ms) => { const j = { fn, at: t + ms }; jobs.push(j); return j; } } });
  x.ask = (c, ...a) => h.get(c)({ sender: wc }, ...a); x.erase = (...a) => x.ask('erase', ...a); x.wait = (ms) => { t += ms; };
  x.run = async (ms, id, each) => { const end = t + ms; while (t < end) { t += 100; await x.erase('left', id); for (const j of jobs.splice(0)) if (j.at <= t) { if (each) each(t); await j.fn(); } else jobs.push(j); } };
  x.arm = async () => { const { id } = await x.erase('look'); t += 800; const r = await x.erase('go', id, 'ERASE ATLAS', false); assert.ok(r.ok, r.error); return id; };
  try { await body(x); } finally { Object.assign(H, H0); E.guard({ handle() {} }); await x.erase('stop', 'x').catch(() => {}); for (const k of Object.keys(process.env)) if (!(k in was)) delete process.env[k]; Object.assign(process.env, was); }
}
test('while an erase is under way, the AI, bots and the phone can do nothing', async (t) => {
  await t.test('only looking stops nothing; from the red button on, their hands are refused; a tap from the phone cancels it', () => appOf({}, async (x) => {
    assert.deepEqual(await x.h.get('erase')({ sender: {} }, 'look'), { error: 'not allowed' }, 'another page');
    const one = await x.erase('look'); assert.equal(one.waits.length, 0); assert.equal(await x.ask('pc:run'), 'did it');
    const id = await x.arm(); x.calls.length = 0; for (const c of E.HANDS) assert.match((await x.ask(c)).error, /about to be erased/, c); assert.deepEqual(x.calls, []); for (const c of ['pc:run', 'conn', 'bot:browser', 'voice:install', 'hear:install', 'hear:start']) assert.ok(E.HANDS.has(c), c);
    await x.ask('remote:input', { t: 'tap' }); assert.match((await x.erase('left', id)).why, /phone/); assert.match((await x.erase('look')).waits[0], /phone is controlling/); assert.ok(!E.underWay(fs, x.dir)); assert.deepEqual(x.log, []);
  }));
  await t.test('once it is certain, nothing at all is read, saved or sent; everything that runs is closed first', () => appOf({}, async (x) => {
    const id = await x.arm(); await x.run(10_500, id); assert.ok(E.underWay(fs, x.dir)); assert.deepEqual(x.log, ['relaunch', 'engine closed', 'another closed', 'stopped', 'exit']); x.calls.length = 0;
    for (const c of ['store:write', 'store:read', 'net:fetch', 'pc:run']) assert.throws(() => x.ask(c), /about to be erased/, c); assert.deepEqual(x.calls, []); assert.deepEqual(await x.erase('left', id), { erasing: true });
  }));
  await t.test('Atlas\'s own clicks open nothing and press nothing', () => appOf({}, async (x) => {
    x.shield = true; assert.equal((await x.erase('look')).error, 'Atlas is typing or clicking on this PC.'); x.shield = false; const { id } = await x.erase('look'); x.wait(800); x.shield = true; assert.equal((await x.erase('go', id, 'ERASE ATLAS')).error, 'Atlas is typing or clicking on this PC.'); await x.run(12_000, id); assert.deepEqual(x.log, []);
  }));
  await t.test('while Atlas Hearing is being installed it waits', () => appOf({}, async (x) => { x.installing = true; assert.match((await x.erase('look')).waits[0], /Hearing is being installed/); }));
});
test('put away or changed in the countdown: each check alone', async (t) => {
  await t.test('away for one moment, and back', () => appOf({}, async (x) => { const id = await x.arm(); let n = 0; await x.run(12_000, id, () => { n++; x.visible = n !== 30; }); assert.deepEqual(x.log, []); assert.match((await x.erase('left', id)).why, /put away/); }));
  await t.test('away only during the very last check', async () => { const x = flowOf({ inTheWay: async () => { n++; if (n === 3) seen = false; return []; }, visible: () => seen }); let n = 0, seen = true; const id = await armed(x); await x.go(12_000, () => x.f.left(id)); assert.equal(n, 3); assert.deepEqual(x.did, []); });
  await t.test('the saved copy goes only then', async () => { let n = 0; const x = flowOf({ copyOk: () => (++n >= 2 ? 'gone' : null) }), id = await armed(x); await x.go(12_000, () => x.f.left(id)); assert.deepEqual(x.did, []); assert.equal(x.f.left(id).why, 'gone'); });
  await t.test('the last check itself fails', async () => { let n = 0; const x = flowOf({ inTheWay: async () => { if (++n === 3) throw new Error('x'); return []; } }), id = await armed(x); await x.go(12_000, () => x.f.left(id)); assert.deepEqual(x.did, []); assert.ok(x.f.left(id).stopped); });
});
test('the stand-ins of the tests work in no installed Atlas: Windows Hello is really asked, the Save dialog too', async () => {
  await appOf({ packaged: true }, async (x) => {   // ATLAS_DATA and ATLAS_HELLO=Verified are set, as an outsider could
    const { id } = await x.erase('look'); x.wait(800); assert.match((await x.erase('go', id, 'ERASE ATLAS')).error, /didn't confirm/); assert.deepEqual(x.log, ['asked Windows']); await x.run(12_000, id); assert.ok(!E.underWay(fs, x.dir));
  });
  await appOf({ packaged: true, env: { ATLAS_COPY: path.join(tmp, 'never.json') } }, async (x) => { const { id } = await x.erase('look'); assert.deepEqual(await x.erase('copy', id), { canceled: true }); assert.deepEqual(x.log, ['dialog']); assert.ok(!fs.existsSync(path.join(tmp, 'never.json'))); });
  await appOf({}, async (x) => { await x.arm(); assert.deepEqual(x.log, [], 'only in a source copy with made-up data does the stand-in answer'); });
});
test('after the marker is written, "nothing was erased" is said only when that is certain', async (t) => {
  await t.test('it can\'t start again: the marker goes, and the next start erases nothing', () => appOf({ on: { relaunch: () => { throw new Error('no'); } } }, async (x) => {
    const before = fs.readdirSync(x.dir).sort(), id = await x.arm(); await x.run(10_500, id); assert.match((await x.erase('left', id)).why, /nothing was erased/); assert.ok(!E.underWay(fs, x.dir)); assert.deepEqual(x.log, ['relaunch'], 'nothing was closed'); assert.deepEqual(fs.readdirSync(x.dir).sort(), before);
    assert.equal(start(x.dir), 'opened'); assert.deepEqual(fs.readdirSync(x.dir).sort(), before); assert.equal(await x.ask('pc:run'), 'did it', 'and Atlas works on');
  }));
  await t.test('the marker can\'t be taken away: he is told it erases at the next start, and Atlas closes', () => {
    const said = []; E.commit({ mark: () => said.push('mark'), unmark: () => false, go: () => { throw new Error('no'); }, certain: () => said.push('certain') }); assert.deepEqual(said, ['mark', 'certain']);
    assert.throws(() => E.commit({ mark: () => { throw new Error('full disk'); }, unmark: () => true, go: () => assert.fail('never'), certain: () => assert.fail('never') }), /nothing was erased/);
    const d = full(); E.writeMarker(fs, d, false); assert.equal(E.unmark(Object.assign(Object.create(fs), { unlinkSync: () => { throw Object.assign(new Error('held'), { code: 'EBUSY' }); } }), d), false); assert.equal(E.unmark(fs, d), true); assert.equal(E.unmark(fs, d), true);
    assert.match(read('erase.js'), /certain: \(\) => \{ try \{ dialog\.showErrorBox\('Atlas will be erased', "[^"]*the erase has begun and can't be stopped[^"]*the next time it starts/);
  });
  await t.test('an error nobody foresaw promises nothing', async () => { const x = flowOf({ begin: () => { throw new Error('?'); } }), id = await armed(x); await x.go(10_500, () => x.f.left(id)); assert.doesNotMatch(x.f.left(id).why, /nothing/i); assert.match(x.f.left(id).why, /next time it starts/); });
});
test('a copy is not saved in a folder that can be erased with Atlas', () => appOf({ env: { ATLAS_DOCS: path.join(tmp, 'docs-x') } }, async (x) => {
  const bots = path.join(tmp, 'docs-x', 'Atlas Bot', 'job'); fs.mkdirSync(bots, { recursive: true }); const l = path.join(tmp, 'link' + ++n); link(bots, l); const good = path.join(fresh(), 'copy.json');
  const { id } = await x.erase('look');
  for (const f of [path.join(x.dir, 'copy.json'), path.join(bots, 'copy.json'), path.join(l, 'copy.json')]) { process.env.ATLAS_COPY = f; assert.match((await x.erase('copy', id)).error, /can be erased with Atlas/, f); assert.ok(!fs.existsSync(f)); }
  process.env.ATLAS_COPY = good; const r = await x.erase('copy', id); assert.equal(r.file, good); assert.deepEqual(r.shut, ['saved sign-ins', 'trading keys'], 'made-up vaults that don\'t open: he is told');
}));

// ------------------------------------------------------------------ Windows Hello

test('Windows Hello: only an answer that carries the question\'s own number counts', () => {
  const id = 'a'.repeat(24); assert.equal(H.answer(`${id} Verified\r\n`, id), 'Verified'); for (const o of [`${'b'.repeat(24)} Verified`, 'Verified', `${id} Verified x`, `x ${id} Verified`, '', `${id}`]) assert.equal(H.answer(o, id), 'Error', o);
});
test('Windows Hello: the right call, and on Windows it can be reached (nothing is shown)', async (t) => {
  const b = crypto.createHash('sha1').update(Buffer.from('11f47ad57b7342c0abae878b1e16adee', 'hex')).update('pinterface({9fc2b0bb-e446-44e2-aa61-9cab8f636af2};enum(Windows.Security.Credentials.UI.UserConsentVerificationResult;i4))').digest().subarray(0, 16);
  b[6] = (b[6] & 15) | 0x50; b[8] = (b[8] & 0x3f) | 0x80; assert.equal(b.toString('hex'), H.RESULT_IID.replace(/-/g, ''), 'worked out from the type\'s name, as Windows does');
  if (process.platform !== 'win32') return assert.equal(await H.available(), 'NotWindows');
  assert.equal(await H.reachable(), 'Reachable'); const a = await H.available(); assert.match(a, /^(Available|DeviceNotPresent|NotConfiguredForUser|DisabledByPolicy|DeviceBusy)$/); t.diagnostic('Windows Hello here: ' + a);
});

test('after every answer it waited for, the page looks whether he closed it, and that look is not hidden in a comment', () => {
  const code = read('renderer/erase.js').split(/\r?\n/).map((l) => l.replace(/\s\/\/ .*$/, ''));
  const asks = code.filter((l) => /await ask\('/.test(l));
  assert.ok(asks.length >= 4, 'it still asks the same way');
  for (const l of asks) assert.match(l, /await ask\(.*\); if \(ended\)/, l.trim().slice(0, 90));
});
