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
const E = require('../erase.js'), L = require('../eraselist.js'), H = require('../hello.js');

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
  const ro = put(dir, 'atlas-voice/venv/lib/ro.py'); fs.chmodSync(ro, 0o444);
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
  const missing = SRC.filter((f) => !['erase.js', 'eraselist.js', 'renderer/erase.js'].includes(f)).flatMap((f) => namesIn(read(f)).filter((x) => !L.known(x) && !['pctest.txt', 'page.txt', 'package.json'].includes(x)).map((x) => `${x} (${f})`));
  assert.deepEqual(missing, [], 'add these to eraselist.js');
  // the scan really sees the ways the app saves things
  const seen = new Set(SRC.flatMap((f) => namesIn(read(f))));
  for (const s of L.STORES) if (typeof s.name === 'string' && !s.dir) assert.ok(seen.has(s.name), `${s.name} is on the list, but no code names it any more`);
  for (const line of ["host.write('new-store.json', t)", "path.join(app.getPath('userData'), 'new-store.json')", "path.join(dataDir, 'new-store.json')", "createSealedFile({ fs, dir, name: 'new-store.json', safeStorage })", "createSettingsFile({ fs, dir, name: 'new-store.json', check })"]) assert.deepEqual(namesIn(line), ['new-store.json'], line);
  assert.equal(L.known('new-store.json'), null);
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
function start(dir, { packaged = false, env = {}, docs = null } = {}) {
  const was = { ...process.env }; Object.assign(process.env, { ATLAS_DATA: dir, ...(docs ? { ATLAS_DOCS: docs } : {}) }, env); for (const k of Object.keys(env)) if (env[k] == null) delete process.env[k];
  const exit = process.exit; let closed = false; process.exit = () => { closed = true; throw new Error('closed'); };
  const app = { isPackaged: packaged, getPath: (k) => (k === 'userData' ? dir : path.join(tmp, 'no', k)), requestSingleInstanceLock: () => true, exit: () => {}, whenReady: () => new Promise(() => {}), setLoginItemSettings: () => { throw new Error('must not be reached in a test'); } };
  try { E.atStart({ app, dialog: { showErrorBox() {} } }); } catch (e) { if (e.message !== 'closed') throw e; } finally { process.exit = exit; for (const k of Object.keys(process.env)) if (!(k in was)) delete process.env[k]; Object.assign(process.env, was); }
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
    const at = fresh('device'); for (const x of ['store.js', 'sync.js', 'approvalid.js', 'keyecho.js']) if (fs.existsSync(path.join(root, 'renderer', x))) fs.copyFileSync(path.join(root, 'renderer', x), path.join(at, x));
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
  for (const state of ['queued', 'running', 'waiting_retry', 'waiting_helpers', 'awaiting_approval', 'awaiting_answer', 'needs_review', 'a state from the future']) assert.match((await say({ 'bots.json': [{ id: 1, state }] }))[0], /bot is still at work/, state);
  assert.match((await say({ 'bots.json': '{"half' }))[0], /can't check whether a bot/);
  assert.match((await say(acc, { acct: { positions: [{ symbol: 'BTCUSDT', size: 1 }] } }))[0], /Demo has an open trade/); assert.match((await say(acc, { acct: { orders: [{ id: 9, side: 'buy', qty: 1, symbol: 'X', type: 'limit' }] } }))[0], /open trade or order/);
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
  const secrets = E.privateTexts({ root: dir, prefs, safeStorage: enc }); for (const s of [KEY, CODE, PASS, TRADE, MAIL, TOKEN]) assert.ok(secrets.includes(s), s);
  const text = E.copyText({ root: dir, prefs, secrets, version: '1' }), o = JSON.parse(text);
  for (const s of [KEY, CODE, CODE.replace(/-/g, ''), PASS, TRADE, MAIL, TOKEN]) assert.ok(!text.toLowerCase().includes(s.toLowerCase()), s);
  assert.equal(o.data.state.tasks[0].title, 'Call mum'); assert.match(o.data.chat[0].text, /"quoted" and fine/); assert.deepEqual(o.data.settings, { voiceSpeed: 1.1, theme: 'dark' }); assert.match(o.what, /cannot load it back/); assert.ok(!('vault' in o.data) && !('email' in o.data) && !('connections' in o.data));
  const f = put(dir, 'copy.json', text), want = E.sha(Buffer.from(text)); E.checkCopy(fs, f, want, secrets);
  fs.appendFileSync(f, ' '); assert.throws(() => E.checkCopy(fs, f, want, secrets)); fs.writeFileSync(f, text.slice(0, -5)); assert.throws(() => E.checkCopy(fs, f, want, secrets)); assert.throws(() => E.checkCopy(fs, f + 'x', want, secrets));
  const bad = JSON.stringify({ format: 'atlas-copy', data: { x: PASS } }); fs.writeFileSync(f, bad); assert.throws(() => E.checkCopy(fs, f, E.sha(Buffer.from(bad)), secrets), /secret/);
  put(dir, 'threads.json', '{"half'); assert.throws(() => E.copyText({ root: dir, prefs, secrets }), 'never a copy with a hole in it');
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
  const main = read('main.js'); assert.ok(main.indexOf('erase.atStart(') < main.indexOf('requestSingleInstanceLock()') && main.indexOf('erase.guard(ipcMain)') < main.indexOf("ipcMain.handle('"), 'before anything of Atlas\'s is opened');
  assert.match(main, /erase\.wire\([^\n]*hear: \(\) => atlasHear,/); for (const x of ['atlasVoice && atlasVoice.stop()', 'voices && voices.close()', 'atlasHear && atlasHear.stop()']) assert.ok(main.slice(main.indexOf('erase.wire(')).includes('() => ' + x), x + ': a program that holds files is closed first');
  assert.ok(!/^[\w-]/.test(L.MARKER), 'the page can\'t write the marker through store:write (main.js okName)');
});
test('while an erase is under way, the AI, bots and the phone can do nothing', async () => {
  const h = new Map(), ipc = { handle: (c, fn) => h.set(c, fn) }; E.guard(ipc);
  const calls = []; for (const c of [...E.HANDS, 'store:write', 'remote:input']) ipc.handle(c, (_e, ...a) => { calls.push(c); return a; });
  const dir = full(); fs.rmSync(path.join(dir, 'something-from-an-older-atlas.json')); const wc = {}, win = { isDestroyed: () => false, webContents: wc, isVisible: () => true, isMinimized: () => false };
  const was = { ...process.env }; Object.assign(process.env, { ATLAS_DATA: dir, ATLAS_HELLO: 'Verified' });
  const log = []; const app = { isPackaged: false, getVersion: () => '1', getPath: (k) => (k === 'userData' ? dir : path.join(tmp, 'no', k)), relaunch: () => log.push('relaunch'), exit: () => log.push('exit') };
  try {
    E.wire({ app, ipcMain: ipc, dialog: {}, safeStorage: enc, shield: { active: () => false }, win: () => win, secrets: { readPrefs: () => '{}' }, trade: () => ({}), voice: () => null, stopAll: () => log.push('stopped') });
    const erase = (...a) => h.get('erase')({ sender: wc }, ...a), nap = (ms) => new Promise((r) => setTimeout(r, ms));
    assert.deepEqual(await h.get('erase')({ sender: {} }, 'look'), { error: 'not allowed' }, 'another page');
    const one = await erase('look'); assert.equal(one.waits.length, 0); await h.get('pc:run')({}, 'x'); assert.equal(calls.pop(), 'pc:run', 'only looking stops nothing');
    await nap(750); assert.ok((await erase('go', one.id, 'ERASE ATLAS', false)).ok);
    for (const c of E.HANDS) assert.match((await h.get(c)({}, 'x')).error, /about to be erased/, c); assert.deepEqual(calls, []);
    await h.get('remote:input')({}, { t: 'tap' }); assert.match((await erase('left', one.id)).why, /phone/, 'a tap from the phone cancels it');
    assert.match((await erase('look')).waits[0], /phone is controlling/); assert.ok(!fs.existsSync(path.join(dir, '.erasing'))); assert.deepEqual(log, []);
  } finally { for (const k of Object.keys(process.env)) if (!(k in was)) delete process.env[k]; Object.assign(process.env, was); }
});

// ------------------------------------------------------------------ Windows Hello

test('Windows Hello: the right call, and on Windows it can be reached (nothing is shown)', async (t) => {
  const b = crypto.createHash('sha1').update(Buffer.from('11f47ad57b7342c0abae878b1e16adee', 'hex')).update('pinterface({9fc2b0bb-e446-44e2-aa61-9cab8f636af2};enum(Windows.Security.Credentials.UI.UserConsentVerificationResult;i4))').digest().subarray(0, 16);
  b[6] = (b[6] & 15) | 0x50; b[8] = (b[8] & 0x3f) | 0x80; assert.equal(b.toString('hex'), H.RESULT_IID.replace(/-/g, ''), 'worked out from the type\'s name, as Windows does');
  if (process.platform !== 'win32') return assert.equal(await H.available(), 'NotWindows');
  assert.equal(await H.reachable(), 'Reachable'); const a = await H.available(); assert.match(a, /^(Available|DeviceNotPresent|NotConfiguredForUser|DisabledByPolicy|DeviceBusy)$/); t.diagnostic('Windows Hello here: ' + a);
});
