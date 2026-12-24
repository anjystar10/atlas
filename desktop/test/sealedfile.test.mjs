// The PC's encrypted stores besides secrets.js (Atlas 0.12.2): the vault (vault.js, vault.bin), the trading keys
// (trading.js, trading-keys.bin) and the connections' tokens (mcp.js, inside connections.json), plus their shared rule
// (sealedfile.js): what Windows can't decrypt is never written over.
//
// vault.js and trading.js are loaded for real, with Electron stood in for (the same approach as secrets.test.mjs):
// safeStorage is real AES-256-GCM under a per-"user" key, and each value records which "generation" sealed it, so a test
// can make older values fail to decrypt for a while (a passing DPAPI error) and then open again. The file system is the
// real one in a temporary folder, or one that can "crash" (stop the process) before or after any step. Every secret is a
// fake made for the test ("TEST-CANARY-…"), and no assertion message prints one.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);

const PIECES = ['TEST-CANARY', '6d02f1', '91ab3e', '0c55aa', '77e2a9', 'c1b580', '5a7c0e'];
/** Fails (without printing it) if [text] holds a secret or a recognisable piece of one. */
function assertNoSecret(what, text) { const t = String(text); for (const p of PIECES) assert.ok(!t.includes(p), `${what} holds a secret or a piece of one`); }

/** Electron's safeStorage, stood in for. [unreadable]: generations whose values won't decrypt for now. */
function fakeSafeStorage() {
  const key = crypto.randomBytes(32);
  const s = {
    available: true, gen: 0, unreadable: new Set(), failEncrypt: false, leaky: false, brokenNew: false,
    isEncryptionAvailable() { return s.available; },
    encryptString(text) {
      if (s.failEncrypt) throw new Error(s.leaky ? 'refused ' + text : 'refused');
      const iv = crypto.randomBytes(12), c = crypto.createCipheriv('aes-256-gcm', key, iv);
      const ct = Buffer.concat([c.update(text, 'utf8'), c.final()]);
      return Buffer.concat([Buffer.from('v10'), Buffer.from([s.gen]), iv, ct, c.getAuthTag()]);
    },
    decryptString(buf) {
      if (s.unreadable.has(buf[3]) || (s.brokenNew && buf[3] === s.gen)) throw new Error(s.leaky ? "can't " + buf.toString('latin1') : "can't decrypt");
      const iv = buf.subarray(4, 16), tag = buf.subarray(buf.length - 16), ct = buf.subarray(16, buf.length - 16);
      const d = crypto.createDecipheriv('aes-256-gcm', key, iv); d.setAuthTag(tag);
      return Buffer.concat([d.update(ct), d.final()]).toString('utf8');
    },
    /** From now on, values sealed so far won't decrypt (until [pass]); new ones will. */
    failOlder() { s.unreadable.add(s.gen); s.gen++; },
    pass() { s.unreadable.clear(); },
  };
  return s;
}

const tmp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-sealed-'));
const ss = fakeSafeStorage();
let dir = tmp();
// Electron, stood in for, before vault.js and trading.js load it
const electronPath = require.resolve('electron');
require.cache[electronPath] = { id: electronPath, filename: electronPath, loaded: true, exports: {
  app: { getPath: (n) => (n === 'userData' ? dir : path.join(dir, n)) }, safeStorage: ss,
  dialog: { showMessageBox: async () => ({ response: 1 }) }, Notification: { isSupported: () => false }, BrowserWindow: { getFocusedWindow: () => null, fromWebContents: () => null },
} };
/** A fresh start of Atlas on the same data folder: the modules are loaded again (nothing kept in memory). */
function restart() {
  for (const m of ['../vault.js', '../trading.js', '../sealedfile.js']) delete require.cache[require.resolve(m)];
  return { vault: require('../vault.js'), trading: require('../trading.js') };
}
/** A new data folder (and a fresh start), so tests don't share files. */
function fresh() { dir = tmp(); ss.pass(); return restart(); }

const sealed = (v) => ss.encryptString(JSON.stringify(v));
const opened = (f) => JSON.parse(ss.decryptString(fs.readFileSync(path.join(dir, f))));
const parked = () => { try { return fs.readdirSync(path.join(dir, 'unopened')); } catch { return []; } };
const GMAIL = { id: 'v1', name: 'gmail', site: 'gmail.example', username: 'king', password: 'TEST-CANARY-PW-gmail-6d02f1', notes: '', trusted: false, updated: 1 };
const SHOP = { id: 'v2', name: 'shop', site: 'shop.example', username: 'king', password: 'TEST-CANARY-PW-shop-91ab3e', notes: '', trusted: false, updated: 1 };
const BYBIT = { key: 'TEST-CANARY-BYBIT-KEY-0f3d', secret: 'TEST-CANARY-BYBIT-SECRET-77e2a9' };
const PX = { userName: 'king', apiKey: 'TEST-CANARY-PX-KEY-c1b580' };
const ACCOUNTS = { accounts: [{ id: 'acct-bybit00001', name: 'Bybit', broker: 'bybit', mode: 'paper', updatedAt: 1 }, { id: 'acct-px00000001', name: 'Topstep', broker: 'projectx', base: 'https://api.topstepx.com', mode: 'paper', updatedAt: 1 }] };
const names = (list) => list.map((e) => e.name).sort().join(',');

// ------------------------------------------------------------------ the vault (vault.js)

test('vault: a vault Windows cannot decrypt is never replaced by the next save, and comes back when it opens', () => {
  let { vault } = fresh();
  fs.writeFileSync(path.join(dir, 'vault.bin'), sealed([GMAIL, SHOP]));   // as every earlier Atlas saved it
  assert.equal(names(vault.list()), 'gmail,shop');
  // a passing DPAPI error: what was saved won't decrypt for a while; new values still encrypt
  ss.failOlder();
  ({ vault } = restart());
  assert.equal(vault.list().length, 0);
  assert.ok(vault.notice(), 'Me → Vault says some sign-ins couldn\'t be unlocked');
  vault.save({ name: 'bank', site: 'bank.example', username: 'king', password: 'TEST-CANARY-PW-bank-0c55aa' });
  assert.equal(names(vault.list()), 'bank');
  // the error passes: every sign-in is there, and the next save folds the kept copy back in
  ss.pass();
  ({ vault } = restart());
  assert.equal(names(vault.list()), 'bank,gmail,shop');
  assert.equal(vault.notice(), null);
  vault.remove('v2');
  assert.equal(parked().length, 0, 'the kept copy is deleted once its merge is on disk');
  ({ vault } = restart());
  assert.equal(names(vault.list()), 'bank,gmail', 'a removed sign-in stays removed');
});

test('vault: an entry edited while the vault can\'t be decrypted keeps its id, so the edit wins when it opens (R12-R1)', () => {
  let { vault } = fresh();
  fs.writeFileSync(path.join(dir, 'vault.bin'), sealed([GMAIL, SHOP]));
  ss.failOlder();
  ({ vault } = restart());
  // the page still shows gmail from before the error; the user changes its password
  vault.save({ id: 'v1', name: 'gmail', site: 'gmail.example', username: 'king', password: 'TEST-CANARY-PW-gmail-NEW' });
  ss.pass();
  ({ vault } = restart());
  const list = vault.list();
  assert.equal(names(list), 'gmail,shop', 'one gmail, not two');
  assert.equal(list.find((x) => x.name === 'gmail').id, 'v1');
  assert.ok(vault.find(list, 'gmail.example'), 'filling by site still finds exactly one');
});

test('vault: a remove while it can\'t be decrypted never empties it', () => {
  let { vault } = fresh();
  fs.writeFileSync(path.join(dir, 'vault.bin'), sealed([GMAIL, SHOP]));
  ss.failOlder();
  ({ vault } = restart());
  try { vault.remove('v1'); } catch {}
  ss.pass();
  ({ vault } = restart());
  assert.ok(names(vault.list()).includes('shop'), 'the other sign-ins are still there');
});

test('vault: what earlier Atlas saved opens, and what this one saves an earlier Atlas opens (same file, same format)', () => {
  const { vault } = fresh();
  fs.writeFileSync(path.join(dir, 'vault.bin'), sealed([GMAIL]));
  vault.save({ name: 'shop', site: 'shop.example', username: 'king', password: 'TEST-CANARY-PW-shop-91ab3e' });
  // the 0.12.1 code: JSON.parse(safeStorage.decryptString(fs.readFileSync(vault.bin)))
  assert.equal(names(opened('vault.bin')), 'gmail,shop');
  assert.equal(parked().length, 0);
});

test('vault: what Windows encrypts but can\'t decrypt again never replaces a working vault', () => {
  const { vault } = fresh();
  fs.writeFileSync(path.join(dir, 'vault.bin'), sealed([GMAIL]));
  ss.failOlder();                       // the vault is from an older generation...
  ss.pass(); ss.brokenNew = true;       // ...which opens; but what's encrypted now won't decrypt
  try { assert.throws(() => vault.save({ name: 'bank', site: 'bank.example', password: 'TEST-CANARY-PW-bank-0c55aa' }), /didn't read back/); }
  finally { ss.brokenNew = false; }
  assert.equal(names(opened('vault.bin')), 'gmail');
});

test('vault: Windows refusing to encrypt changes nothing and says why', () => {
  const { vault } = fresh();
  const before = sealed([GMAIL]); fs.writeFileSync(path.join(dir, 'vault.bin'), before);
  ss.failEncrypt = true; ss.leaky = true;
  try {
    assert.throws(() => vault.save({ name: 'bank', site: 'bank.example', password: 'TEST-CANARY-PW-bank-0c55aa' }), (e) => { assertNoSecret('the error', e.message); return /nothing was changed/.test(e.message); });
    ss.available = false;
    assert.throws(() => vault.remove('v1'), /nothing was changed/);
  } finally { ss.failEncrypt = false; ss.leaky = false; ss.available = true; }
  assert.ok(Buffer.compare(fs.readFileSync(path.join(dir, 'vault.bin')), before) === 0);
});

// ------------------------------------------------------------------ the trading keys (trading.js)

test('trading: keys Windows cannot decrypt are never replaced when another account is saved, and come back', async () => {
  let { trading } = fresh();
  fs.writeFileSync(path.join(dir, 'trading.json'), JSON.stringify(ACCOUNTS));
  fs.writeFileSync(path.join(dir, 'trading-keys.bin'), sealed({ 'acct-bybit00001': BYBIT, 'acct-px00000001': PX }));
  ss.failOlder();
  ({ trading } = restart());
  assert.ok(trading.list().notice, 'Me → Trading says some keys couldn\'t be unlocked');
  const r = await trading.save(null, { name: 'Second Bybit', broker: 'bybit', mode: 'paper' }, { key: 'TEST-CANARY-NEW', secret: 'TEST-CANARY-NEW2' });
  assert.ok(r.ok, 'saving another account still works');
  ss.pass();
  ({ trading } = restart());
  assert.equal(trading.list().notice, null);
  // the next save folds the kept copy back in; then trading-keys.bin (the 0.12.1 format) holds every account's keys
  await trading.save(null, { id: r.ok, name: 'Second Bybit (renamed)', broker: 'bybit', mode: 'paper' }, { key: 'TEST-CANARY-NEW', secret: 'TEST-CANARY-NEW3' });
  const keys = opened('trading-keys.bin');
  assert.deepEqual(Object.keys(keys).sort(), ['acct-bybit00001', 'acct-px00000001', r.ok].sort());
  assert.ok(keys['acct-bybit00001'].secret === BYBIT.secret && keys['acct-px00000001'].apiKey === PX.apiKey, 'the first two accounts\' keys survived');
  assert.equal(parked().length, 0);
});

test('trading: an account removed while its keys were locked stays removed, keys and all', async () => {
  let { trading } = fresh();
  fs.writeFileSync(path.join(dir, 'trading.json'), JSON.stringify(ACCOUNTS));
  fs.writeFileSync(path.join(dir, 'trading-keys.bin'), sealed({ 'acct-bybit00001': BYBIT, 'acct-px00000001': PX }));
  ss.failOlder();
  ({ trading } = restart());
  assert.equal(trading.remove('acct-px00000001'), true);
  ss.pass();
  ({ trading } = restart());
  await trading.save(null, { id: 'acct-bybit00001', name: 'Bybit', broker: 'bybit', mode: 'paper' }, { ...BYBIT });
  assert.deepEqual(Object.keys(opened('trading-keys.bin')), ['acct-bybit00001'], 'the prop firm\'s keys are gone with its account');
});

test('trading: no keys that open, no order: the broker is never made, and the reason is honest', async () => {
  let { trading } = fresh();
  fs.writeFileSync(path.join(dir, 'trading.json'), JSON.stringify(ACCOUNTS));
  fs.writeFileSync(path.join(dir, 'trading-keys.bin'), sealed({ 'acct-bybit00001': BYBIT }));
  ss.failOlder();
  ({ trading } = restart());
  const r = await trading.core.run('trade_quote', { account: 'Bybit', symbol: 'BTCUSDT' }, {});
  assert.match(r.out, /couldn't unlock/);
  assertNoSecret('the tool\'s answer', r.out);
  ss.pass();
});

// ------------------------------------------------------------------ the connections' tokens (mcp.js)

function connections(stored) {
  const disk = { text: stored == null ? null : JSON.stringify(stored), readFails: false };
  const state = { locked: false, fetches: 0 };
  const enc = (t) => 'enc:' + ss.encryptString(t).toString('base64');
  const deps = {
    load: () => { if (disk.readFails) { const e = new Error('busy'); e.code = 'EBUSY'; throw e; } return disk.text; },
    save: (t) => { disk.text = t; },
    encrypt: enc,
    decrypt: (v) => { if (state.locked) throw new Error("can't decrypt"); return ss.decryptString(Buffer.from(String(v).slice(4), 'base64')); },
    fetch: async () => { state.fetches++; return { status: 200, text: async () => 'ok' }; },
  };
  return { disk, state, deps, enc };
}

test('connections: a token Windows cannot decrypt is kept exactly as it is when the connection is edited', async () => {
  dir = tmp();
  const { createConnections } = require('../mcp.js');
  const tok = 'enc:' + ss.encryptString(JSON.stringify({ env: {}, headers: { Authorization: 'Bearer TEST-CANARY-TOKEN-gh-5a7c0e' } })).toString('base64');
  const apiTok = 'enc:' + ss.encryptString(JSON.stringify({ headers: { 'X-Key': 'TEST-CANARY-TOKEN-api-5a7c0e' } })).toString('base64');
  const c = connections({ servers: [{ name: 'gh', kind: 'http', url: 'https://gh.example/mcp', trust: 'reads', secret: tok }], apis: [{ name: 'weather', base: 'https://w.example', secret: apiTok }] });
  let conns = createConnections(c.deps);
  c.state.locked = true;
  // the user changes only who may use it, or its address: the token isn't given again
  await conns.saveServer({ name: 'gh', url: 'https://gh.example/mcp2', trust: 'ask' });
  await conns.saveApi({ name: 'weather', base: 'https://w2.example', description: 'forecasts' });
  assert.equal(JSON.parse(c.disk.text).servers[0].secret, tok, 'the server\'s sealed token is untouched');
  assert.equal(JSON.parse(c.disk.text).apis[0].secret, apiTok, 'the API\'s sealed token is untouched');
  assert.ok(conns.list().servers[0].locked && conns.list().apis[0].locked, 'the page can say so');
  // while locked, a call isn't sent without the token
  const r = await conns.callApi('weather', 'GET', '/today');
  assert.match(r.error, /couldn't unlock/);
  assert.equal(c.state.fetches, 0);
  // the error passes: the token is still there
  c.state.locked = false;
  conns = createConnections(c.deps);
  assert.deepEqual(conns.list().servers[0].headerKeys, ['Authorization']);
  assert.deepEqual(conns.list().apis[0].headerKeys, ['X-Key']);
  assert.equal(conns.list().servers[0].trust, 'ask');
  await conns.callApi('weather', 'GET', '/today');
  assert.equal(c.state.fetches, 1);
  conns.close && await conns.close();
});

test('connections: a token given again replaces one that can\'t be decrypted, and the old one is kept until it decrypts again', async () => {
  const { createConnections } = require('../mcp.js');
  const tok = 'enc:' + ss.encryptString(JSON.stringify({ env: {}, headers: { Authorization: 'Bearer OLD' } })).toString('base64');
  const c = connections({ servers: [{ name: 'gh', kind: 'http', url: 'https://gh.example/mcp', secret: tok }], apis: [] });
  const conns = createConnections(c.deps);
  c.state.locked = true;
  await conns.saveServer({ name: 'gh', url: 'https://gh.example/mcp', headers: { Authorization: 'Bearer TEST-CANARY-NEW' } });
  assert.deepEqual(JSON.parse(c.disk.text).servers[0].held, [tok], 'the old sealed token is kept, not deleted the moment it failed to decrypt');
  conns.setServer('gh', { trust: 'ask' });
  assert.deepEqual(JSON.parse(c.disk.text).servers[0].held, [tok], 'and kept while it still won\'t decrypt');
  c.state.locked = false;
  const again = createConnections(c.deps);
  assert.equal(again.list().servers[0].headerKeys[0], 'Authorization');
  assert.notEqual(JSON.parse(c.disk.text).servers[0].secret, tok);
  again.setServer('gh', { trust: 'reads' });
  assert.equal(JSON.parse(c.disk.text).servers[0].held, undefined, 'once it decrypts again it goes: the newer token stands');
});

test('connections: a list that couldn\'t be read at start is never written over', async () => {
  const { createConnections } = require('../mcp.js');
  const tok = 'enc:' + ss.encryptString(JSON.stringify({ headers: { Authorization: 'Bearer TEST-CANARY-TOKEN-gh-5a7c0e' } })).toString('base64');
  const c = connections({ servers: [{ name: 'gh', kind: 'http', url: 'https://gh.example/mcp', secret: tok }], apis: [] });
  const before = c.disk.text;
  c.disk.readFails = true;
  const conns = createConnections(c.deps);
  await assert.rejects(conns.saveServer({ name: 'other', url: 'https://o.example/mcp' }), /couldn't read your saved connections/);
  assert.throws(() => conns.removeApi('x'), /couldn't read your saved connections/);
  assert.match(conns.list().notice, /couldn't read/); assert.equal(c.disk.text, before);
  // since R13 it comes back by itself: what is saved next starts from what was really there
  c.disk.readFails = false;
  await conns.saveServer({ name: 'other', url: 'https://o.example/mcp', on: false });
  const now = JSON.parse(c.disk.text).servers; await conns.close();
  assert.deepEqual(now.map((s) => s.name), ['gh', 'other']); assert.equal(now[0].secret, tok); assert.equal(conns.list().notice, null);
});

// ------------------------------------------------------------------ sealedfile.js itself

const { createSealedFile, mergeById, mergeByName, listBook, namedBook } = require('../sealedfile.js');

/** The real file system in [d], except that once [crashAt] steps have happened the "process is dead". */
function crashableFs(crashAt) {
  const f = { steps: 0, dead: false, crashed: false };
  const step = () => { if (f.dead) throw new Error('dead'); if (f.steps++ === crashAt) { f.dead = true; f.crashed = true; throw new Error('crash'); } };
  const wrap = (fn) => (...a) => { step(); const r = fn(...a); step(); return r; };
  return Object.assign(f, {
    readFileSync: (...a) => { if (f.dead) throw new Error('dead'); return fs.readFileSync(...a); },
    readdirSync: (...a) => { if (f.dead) throw new Error('dead'); return fs.readdirSync(...a); },
    writeFileSync: wrap(fs.writeFileSync), renameSync: wrap(fs.renameSync), unlinkSync: wrap(fs.unlinkSync), mkdirSync: wrap(fs.mkdirSync),
  });
}

test('sealedfile: a crash at any step of a write loses nothing and never brings back what was deleted', () => {
  let point = 0;
  for (;;) {
    const d = tmp(); ss.pass();
    const book = (fsys) => listBook(createSealedFile({ fs: fsys, dir: d, name: 'vault.bin', safeStorage: ss, merge: mergeById }));
    fs.writeFileSync(path.join(d, 'vault.bin'), sealed([GMAIL, SHOP]));
    ss.failOlder();
    book(fs).update((list) => [...list, { id: 'v3', name: 'bank' }]);   // v1, v2 kept aside; v3 in vault.bin
    ss.pass();
    const cfs = crashableFs(point);
    try { book(cfs).update((list) => list.filter((e) => e.id !== 'v2')); } catch {}
    const after = book(fs).all().map((e) => e.id).sort();
    assert.ok(['v1', 'v3'].every((x) => after.includes(x)), `crash point ${point}: nothing that wasn't deleted is lost`);
    const onDisk = JSON.parse(ss.decryptString(fs.readFileSync(path.join(d, 'vault.bin')))).map((e) => e.id);
    if (onDisk.includes('v1') && !onDisk.includes('v2')) assert.ok(!after.includes('v2'), `crash point ${point}: a deleted entry came back`);
    book(fs).update((list) => list.filter((e) => e.id !== 'v2'));
    assert.deepEqual(book(fs).all().map((e) => e.id).sort(), ['v1', 'v3'], `crash point ${point}`);
    if (!cfs.crashed) break;
    point++;
  }
  assert.ok(point >= 6, 'the sweep covered the merging write, the parked delete and the change\'s write');
});

test('sealedfile: a file that can\'t be read at all is never replaced; an unreadable one is kept once', () => {
  const d = tmp(); ss.pass();
  const before = sealed([GMAIL]); fs.writeFileSync(path.join(d, 'vault.bin'), before);
  const failing = { ...fs, readFileSync: (p, ...a) => { if (p.endsWith('vault.bin')) { const e = new Error('busy'); e.code = 'EBUSY'; throw e; } return fs.readFileSync(p, ...a); }, readdirSync: fs.readdirSync, writeFileSync: fs.writeFileSync, renameSync: fs.renameSync, unlinkSync: fs.unlinkSync, mkdirSync: fs.mkdirSync };
  const b = listBook(createSealedFile({ fs: failing, dir: d, name: 'vault.bin', safeStorage: ss, merge: mergeById }));
  assert.equal(b.all().length, 0); assert.ok(b.problem());
  assert.throws(() => b.update((l) => [...l, SHOP]), /nothing was changed/);
  assert.ok(Buffer.compare(fs.readFileSync(path.join(d, 'vault.bin')), before) === 0);
  ss.failOlder();
  const b2 = listBook(createSealedFile({ fs, dir: d, name: 'vault.bin', safeStorage: ss, merge: mergeById }));
  ss.available = false;
  for (let i = 0; i < 3; i++) assert.throws(() => b2.update((l) => [...l, SHOP]));
  ss.available = true;
  assert.equal(fs.readdirSync(path.join(d, 'unopened')).length, 1, 'kept once, however many writes failed');
  ss.pass();
});

test('sealedfile: the main file wins; a parked name comes back only if it still exists', () => {
  const m = JSON.stringify({ a: { v: 'new' } });
  const p = [JSON.stringify({ a: { v: 'old' }, b: { v: 1 }, gone: { v: 2 }, __proto__x: { v: 3 } })];
  assert.deepEqual(JSON.parse(mergeByName(m, p, (k) => k !== 'gone')), { a: { v: 'new' }, b: { v: 1 }, __proto__x: { v: 3 } });
  assert.deepEqual(JSON.parse(mergeById(JSON.stringify([{ id: 'x', n: 2 }]), [JSON.stringify([{ id: 'x', n: 1 }, { id: 'y' }])])), [{ id: 'x', n: 2 }, { id: 'y' }]);
  assert.equal(mergeById(null, []), null);
  assert.throws(() => mergeById('{"not":"a list"}', []), 'a main file that isn\'t a list is never merged away');
});

test('sealedfile: no secret in any log line or error, even when the cipher quotes data', () => {
  const d = tmp(); ss.pass();
  const logs = [];
  fs.writeFileSync(path.join(d, 'trading-keys.bin'), sealed({ a: BYBIT }));
  ss.failOlder(); ss.leaky = true;
  const nb = namedBook(createSealedFile({ fs, dir: d, name: 'trading-keys.bin', safeStorage: ss, merge: (mm, pp) => mergeByName(mm, pp, () => true), log: (l) => logs.push(l) }));
  const errors = [];
  nb.all(); errors.push(nb.problem());
  nb.put('b', PX);
  ss.failEncrypt = true;
  try { nb.put('c', BYBIT); } catch (e) { errors.push(e.message, String(e)); }
  ss.failEncrypt = false; ss.pass();
  // V8's JSON errors quote the first few characters of the text: a canary right at the start would show
  fs.writeFileSync(path.join(d, 'odd.bin'), ss.encryptString('[c1b580-not-json'));
  const odd = listBook(createSealedFile({ fs, dir: d, name: 'odd.bin', safeStorage: ss, merge: mergeById, log: (l) => logs.push(l) }));
  odd.all(); errors.push(odd.problem());
  try { odd.update((l) => l); } catch (e) { errors.push(e.message); }
  ss.leaky = false;
  assert.ok(errors.filter(Boolean).length >= 4);
  for (const e of errors) assertNoSecret('an error', e);
  for (const l of logs) assertNoSecret('a log line', l);
});
