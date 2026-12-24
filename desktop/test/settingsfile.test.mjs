// The PC's trading settings (trading.json: accounts, the user's limits, today's counts, the stop switch) when the file
// can't be read or is damaged (board R13): never written over, no order goes out, and a stop is never lost.
//
// trading.js is loaded for real with Electron, the brokers and the clock's day stood in for. Files are real, in a
// temporary folder; a read error is made by failing fs.readFileSync for one file name. No exchange is ever contacted:
// the stand-in broker only counts what would have been sent.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);

let dir = '';
let answer = async () => ({ response: 1 });   // the native dialog
const electronPath = require.resolve('electron');
require.cache[electronPath] = { id: electronPath, filename: electronPath, loaded: true, exports: {
  app: { getPath: (n) => (n === 'userData' ? dir : path.join(dir, n)) },
  safeStorage: { isEncryptionAvailable: () => true, encryptString: (t) => Buffer.from('x' + t), decryptString: (b) => b.toString().slice(1) },
  dialog: { showMessageBox: (...a) => answer(...a) }, Notification: { isSupported: () => false }, BrowserWindow: {},
} };
const sent = []; let made = 0;
const brokersPath = require.resolve('../brokers.js');
const real = require('../brokers.js');
require.cache[brokersPath].exports = { ...real, make: () => { made++; return {
  inst: async () => ({ symbol: 'BTCUSDT', futures: false, qtyStep: '0.000001', tickSize: '0.01', minQty: '0.000001', minNotional: '1' }),
  quote: async () => ({ symbol: 'BTCUSDT', bid: 50000, ask: 50001, last: 50000 }),
  account: async () => ({ equity: 1000, positions: [], orders: [] }), place: async (o) => { sent.push(o); return { id: 'o1', notes: [] }; }, cancel: async () => {},
}; } };

const F = () => path.join(dir, 'trading.json');
const bytes = () => fs.readFileSync(F());
const parked = () => { try { return fs.readdirSync(path.join(dir, 'unopened')).filter((n) => n.startsWith('trading.json.')); } catch { return []; } };
/** A fresh start of Atlas on the same data folder. */
function restart() { for (const m of ['../trading.js', '../tradecore.js', '../sealedfile.js', '../settingsfile.js']) { try { delete require.cache[require.resolve(m)]; } catch {} } return require('../trading.js'); }
const A = { id: 'acct-1', name: 'Bybit', broker: 'bybit', mode: 'paper', limits: { maxOrderUsd: 20, maxDailyLossUsd: 5, maxOrdersPerDay: 3, symbols: [], hours: null }, updatedAt: 1 };
/** A new data folder holding [settings] (an object, or the file's exact text), and a fresh start. */
function start(settings) {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-settings-')); sent.length = 0; made = 0; answer = async () => ({ response: 1 });
  fs.writeFileSync(F(), typeof settings === 'string' ? settings : JSON.stringify(settings));
  fs.writeFileSync(path.join(dir, 'trading-keys.bin'), 'x' + JSON.stringify({ 'acct-1': { key: 'k', secret: 's' } }));
  return restart();
}
/** Runs [fn] while reading [name] fails, as when Windows or an antivirus holds it. */
async function held(name, fn) {
  const read = fs.readFileSync;
  fs.readFileSync = (p, ...a) => { if (path.basename(String(p)) === name) throw Object.assign(new Error('EBUSY: resource busy'), { code: 'EBUSY' }); return read(p, ...a); };
  try { return await fn(); } finally { fs.readFileSync = read; }
}
const buy = (t, notional = 10) => t.core.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', type: 'market', notional, stop_loss: 49000 });
const newAccount = (t, more = {}) => Promise.resolve().then(() => t.save(null, { name: 'New', broker: 'bybit', mode: 'paper', ...more }, { key: 'k2', secret: 's2' })).catch((e) => ({ error: e.message }));

test('the stand-ins work: a small order goes out, one over the user\'s limit doesn\'t', async () => {
  const t = start({ accounts: [A] });
  assert.match((await buy(t, 500)).out, /Not done/); assert.equal(sent.length, 0);
  assert.match((await buy(t)).out, /^Sent/); assert.equal(sent.length, 1);
});

test('a trading.json that can\'t be read is never written over, and comes back without a restart', async () => {
  const t = start({ accounts: [A] }); const before = bytes();
  const [l, r, rec] = await held('trading.json', async () => [t.list(), await newAccount(t), t.stopRecord()]);
  assert.ok(before.equals(bytes()), 'the file is byte for byte what it was');
  assert.equal(l.accounts.length, 0); assert.match(l.notice || '', /couldn't read/i);
  assert.match(r.error || '', /couldn't read/i, 'saving an account says why it can\'t');
  assert.equal(rec, null, 'a read error is not a stop for the other device');
  assert.deepEqual(t.list().accounts.map((a) => [a.id, a.limits.maxOrderUsd]), [['acct-1', 20]]);
  assert.equal(t.list().killed, false); assert.equal(t.list().notice, null);
  assert.equal((await newAccount(t)).error, undefined);
  assert.equal(JSON.parse(bytes()).accounts.length, 2);
});

test('limits that can\'t be read mean no order, with an honest reason; then the user\'s own limits hold again', async () => {
  const t = start({ accounts: [A] });
  await held('trading.json', async () => {
    for (const r of [await buy(t), await t.core.run('trade_accounts', {}), await t.core.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 10 }, { prepare: true })])
      assert.match(r.out || '', /couldn't read your trading settings/i);
    assert.equal(made, 0, 'no broker was even made');
  });
  assert.match((await buy(t, 500)).out, /Not done/, 'over his limit of $20');
  assert.equal(sent.length, 0);
});

const DAMAGED = { 'cut off': '{"accounts":[{"id":"acct-1","na', 'empty': '', 'zeroed by a power cut': '\0'.repeat(300), 'null': 'null', 'a list': '[]',
  'accounts not a list': '{"accounts":"x"}', 'no accounts list': '{"killed":true}', 'an account that is not one': '{"accounts":[7]}',
  'limits that are not limits': JSON.stringify({ accounts: [{ ...A, limits: 'lots' }] }), 'a limit that is not a number': JSON.stringify({ accounts: [{ ...A, limits: { maxOrderUsd: 'lots' } }] }),
  'a stop switch that is not one': JSON.stringify({ accounts: [A], killed: {} }), 'today\'s count that is not a number': JSON.stringify({ accounts: [A], days: { 'acct-1': { day: 'x', ordersToday: 'many' } } }) };
for (const [what, text] of Object.entries(DAMAGED)) test(`a damaged trading.json (${what}): no order, and it's kept aside before anything replaces it`, async () => {
  const t = start(text);
  assert.doesNotMatch((await buy(t)).out, /^Sent/); assert.equal(made, 0, 'no broker was even made');
  const notice = t.list().notice;
  assert.equal(bytes().toString(), text, 'reading changes nothing');
  assert.equal((await newAccount(t)).error, undefined, 'the user can connect an account again');
  assert.equal(parked().length, 1);
  assert.equal(fs.readFileSync(path.join(dir, 'unopened', parked()[0]), 'utf8'), text, 'kept byte for byte');
  assert.match(notice || '', /damaged/i);
  for (const s of [t, restart()]) {
    assert.equal(s.list().killed, true, 'trading stays stopped until the user turns it on: the old limits and stop switch are unknown');
    assert.match(s.list().notice || '', /kept aside/i);
    assert.doesNotMatch((await buy(s)).out, /^Sent/);
    assert.equal(s.stopRecord(), null, 'and it isn\'t passed to the other device as a stop');
  }
  assert.equal(sent.length, 0);
});

test('if the damaged file can\'t be kept aside, nothing is changed', async () => {
  const t = start('{"accounts":[{"id'); fs.writeFileSync(path.join(dir, 'unopened'), 'a file where the folder should be');
  assert.match((await newAccount(t)).error || '', /nothing was changed/i);
  assert.equal(bytes().toString(), '{"accounts":[{"id');
});

for (const [who, stop] of [['pressed here', (t) => t.stopAll('test')], ['from the other device', (t) => t.stopFromOther({ killed: true, stop: 'stop-phone-1', updatedAt: 5 })]])
  test(`a stop ${who} while trading.json can't be read holds once it can, also after a restart`, async () => {
    for (const again of [false, true]) {
      let t = start({ accounts: [A] });
      const r = await held('trading.json', () => stop(t));
      if (again) t = restart();
      assert.equal(t.list().killed, true);
      assert.doesNotMatch((await buy(t)).out, /^Sent/); assert.equal(sent.length, 0);
      const d = JSON.parse(bytes());
      assert.equal(d.killed, true); assert.equal(d.accounts[0].limits.maxOrderUsd, 20, 'the limits are still there');
      assert.ok(t.stopRecord().stop, 'the other device hears of it');
      if (r.out) { assert.match(r.out, /STOPPED/); assert.match(r.out, /couldn't be cancelled/i, 'it says so about the open orders'); }
      answer = async () => ({ response: 0 });
      assert.equal(await t.resume(null), true);
      assert.equal(restart().list().killed, false, 'the user\'s own tap lifts it, once');
    }
  });

test('a stop that comes while the LIVE question is open isn\'t undone by the save', async () => {
  const t = start({ accounts: [A] });
  answer = async () => { await t.stopAll('test'); return { response: 0 }; };
  assert.equal((await newAccount(t, { mode: 'live' })).error, undefined);
  assert.equal(t.list().killed, true); assert.equal(JSON.parse(bytes()).killed, true);
});

test('turning trading back on is refused while the settings can\'t be read', async () => {
  const t = start({ accounts: [A], killed: true, killedAt: 1, stopId: 's1' }); const before = bytes(); answer = async () => ({ response: 0 });
  await held('trading.json', async () => { assert.ok(!(await Promise.resolve().then(() => t.resume(null)).catch(() => false))); });
  assert.ok(before.equals(bytes())); assert.equal(t.list().killed, true);
});

test('a stop that can\'t be saved anywhere still holds in this run, and says so', async () => {
  const t = start({ accounts: [A] }); fs.mkdirSync(path.join(dir, 'trading-stop.json.tmp'));   // the note can't be written either
  const r = await held('trading.json', () => t.stopAll('test'));
  assert.match(r.out, /only holds until Atlas closes/);
  assert.equal(t.list().killed, true); assert.doesNotMatch((await buy(t)).out, /^Sent/); assert.equal(JSON.parse(bytes()).killed, true);
});

test('settings made while the file couldn\'t be read never replace it, even when it reads again a moment later', async () => {
  const t = start({ accounts: [A] }); const before = bytes();
  answer = async () => { throw new Error('not asked'); };
  // the read works again between the check and the save: the save must start from what is really there
  const read = fs.readFileSync; let n = 0;
  fs.readFileSync = (p, ...a) => { if (path.basename(String(p)) === 'trading.json' && n++ < 2) throw Object.assign(new Error('EBUSY'), { code: 'EBUSY' }); return read(p, ...a); };
  let r; try { r = await newAccount(t); } finally { fs.readFileSync = read; }
  assert.match(r.error, /couldn't read/i); assert.ok(before.equals(bytes()));
  assert.equal((await newAccount(t)).error, undefined);
  assert.deepEqual(JSON.parse(bytes()).accounts.map((a) => a.name), ['Bybit', 'New']);
});

test('no log line or message holds what the settings say', async () => {
  const lines = []; const log = console.log; console.log = (...a) => lines.push(a.join(' '));
  try {
    const t = start('{"accounts":[{"id":"TEST-CANARY-77e2a9"'); lines.push(t.list().notice, (await buy(t)).out, JSON.stringify(await newAccount(t)));
  } finally { console.log = log; }
  assert.ok(lines.length > 3); assert.ok(!lines.join('\n').includes('CANARY') && !lines.join('\n').includes('77e2a9'));
});

test('limits, pre-approvals, removing and turning trading back on can\'t write over settings that can\'t be read', async () => {
  const t = start({ accounts: [A], killed: true, killedAt: 1, stopId: 's1' }); const before = bytes(); answer = async () => ({ response: 0 });
  await held('trading.json', async () => {
    assert.throws(() => t.setLimits('acct-1', { maxOrderUsd: 5000 }), /couldn't read/);
    await assert.rejects(t.setStanding(null, 'acct-1', null), /couldn't read/);
    assert.match(t.remove('acct-1').error, /couldn't read/);
    assert.equal(await t.resume(null), false);
  });
  assert.ok(before.equals(bytes())); assert.ok(fs.existsSync(path.join(dir, 'trading-keys.bin')));
});

/** Runs [fn] while nothing can be saved: a write stops halfway, as when the disk is full. */
async function full(fn) {
  const write = fs.writeFileSync;
  fs.writeFileSync = (p, data, o) => { if (!String(p).endsWith('.tmp')) return write(p, data, o); write(p, String(data).slice(0, 20), o); throw Object.assign(new Error('ENOSPC'), { code: 'ENOSPC' }); };
  try { return await fn(); } finally { fs.writeFileSync = write; }
}

test('a write that stops halfway leaves the old settings, and the change that wasn\'t saved doesn\'t hold', async () => {
  const t = start({ accounts: [A], killed: true, killedAt: 1, stopId: 's1' }); const before = bytes(); answer = async () => ({ response: 0 }); t.list();
  await full(async () => { assert.throws(() => t.setLimits('acct-1', { maxOrderUsd: 5000 })); assert.equal(await t.resume(null), false); });
  assert.ok(before.equals(bytes()));
  for (const s of [t, restart()]) { assert.equal(s.list().accounts[0].limits.maxOrderUsd, 20); assert.equal(s.list().killed, true); }
});

test('an order that went out is reported as sent and counted, even when the count can\'t be saved', async () => {
  const t = start({ accounts: [A] }); await buy(t); const n = sent.length;
  const push = sent.push; let r;
  // the disk fills up at the moment the broker takes the order
  const write = fs.writeFileSync; sent.push = (o) => { fs.writeFileSync = () => { throw new Error('ENOSPC'); }; return push.call(sent, o); };
  try { r = await buy(t); } finally { fs.writeFileSync = write; sent.push = push; }
  assert.equal(sent.length, n + 1); assert.match(r.out, /^Sent/); assert.match(r.out, /couldn't be saved/);
  assert.equal(t.list().accounts[0].today.ordersToday, 2);
});

test('two changes at once both stay', async () => {
  const t = start({ accounts: [A] }); answer = () => new Promise((r) => setTimeout(() => r({ response: 0 }), 5));
  await Promise.all([newAccount(t, { name: 'One', mode: 'live' }), newAccount(t, { name: 'Two' }), newAccount(t, { name: 'Three', mode: 'live' }), Promise.resolve().then(() => t.setLimits('acct-1', { maxOrderUsd: 7 }))]);
  const d = JSON.parse(bytes());
  assert.deepEqual(d.accounts.map((a) => a.name).sort(), ['Bybit', 'One', 'Three', 'Two']);
  assert.equal(d.accounts.find((a) => a.id === 'acct-1').limits.maxOrderUsd, 7);
});

// ------------------------------------------------------------------ connections.json and email.json

const { createConnections } = require('../mcp.js');
const { asideCopies } = require('../sealedfile.js');
const { createPageFiles, checkBots } = require('../settingsfile.js');
/** main.js's load, save and keepAside for [name] on real files, with a sealing that only marks the text. */
function filed(name, text) {
  const d = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-conns-')); const f = path.join(d, name); if (text != null) fs.writeFileSync(f, text);
  const deps = { busy: false, load: () => { if (deps.busy) throw Object.assign(new Error('EBUSY'), { code: 'EBUSY' }); try { return fs.readFileSync(f, 'utf8'); } catch (e) { if (e.code === 'ENOENT') return null; throw e; } },
    save: (t) => { if (deps.full) throw new Error('ENOSPC'); fs.writeFileSync(f, t); }, keepAside: () => asideCopies({ fs, dir: d, name, now: Date.now }).keep(fs.readFileSync(f)),
    encrypt: (t) => 'enc:' + t, decrypt: (t) => t.slice(4), attachmentsDir: () => d };
  return { deps, text: () => fs.readFileSync(f, 'utf8'), kept: () => { try { return fs.readdirSync(path.join(d, 'unopened')).map((n) => fs.readFileSync(path.join(d, 'unopened', n), 'utf8')); } catch { return []; } } };
}
const LISTED = JSON.stringify({ servers: [{ name: 'notes', kind: 'http', url: 'https://notes.example', trust: 'ask', on: false }], apis: [{ name: 'weather', base: 'https://weather.example' }] });

test('connections: a damaged list is used by nobody, and kept aside before a new one replaces it', async () => {
  for (const text of [LISTED.slice(0, -20), '', '\0'.repeat(40), 'null', '[]', '{"servers":{}}', '{"servers":[{"url":"x"}]}', '{"servers":[{"name":"n","chat":"no"}]}']) {
    const f = filed('connections.json', text); const c = createConnections(f.deps);
    assert.equal(c.list().servers.length, 0, text); assert.match(c.list().notice, /damaged/);
    assert.throws(() => c.setServer('notes', { trust: 'all' })); await assert.rejects(c.removeServer('notes'), /damaged/);
    assert.equal(f.text(), text, 'nothing written yet'); assert.deepEqual(f.kept(), []);
    await c.saveApi({ name: 'new', base: 'https://new.example' });
    assert.deepEqual(f.kept(), [text]); assert.deepEqual(JSON.parse(f.text()).apis.map((a) => a.name), ['new']); assert.match(c.list().notice, /kept aside/);
  }
});

test('connections: two saves at once both stay, and one that couldn\'t be saved isn\'t there', async () => {
  const f = filed('connections.json', LISTED); const c = createConnections(f.deps);
  await Promise.all([c.saveServer({ name: 'a', url: 'https://a.example', on: false }), c.saveServer({ name: 'b', url: 'https://b.example', on: false }), c.saveServer({ name: 'a', url: 'https://a2.example', on: false }), c.saveServer({ name: 'notes', url: 'https://n1.example', on: false }), c.saveServer({ name: 'notes', url: 'https://n2.example', on: false })]);
  assert.deepEqual(JSON.parse(f.text()).servers.map((s) => s.name).sort(), ['a', 'b', 'notes']);
  const before = f.text(); f.deps.full = true;
  assert.throws(() => c.setServer('notes', { trust: 'all' })); await assert.rejects(c.saveServer({ name: 'x', url: 'https://x.example' }));
  assert.equal(f.text(), before); assert.equal(c.list().servers.find((s) => s.name === 'notes').trust, 'ask'); assert.equal(c.list().servers.length, 3);
});

test('email: an account that can\'t be read comes back by itself; a damaged one is kept aside before a new one', async () => {
  const { createMail } = require('../mail.js');
  const saved = JSON.stringify({ email: 'me@outlook.com', name: '', provider: 'outlook', providerName: 'Outlook', webmail: 'https://outlook.live.com' });
  const f = filed('email.json', saved); f.deps.busy = true; const m = createMail(f.deps);
  assert.match((await m.op('status')).notice, /couldn't read/); assert.match((await m.op('list')).error, /couldn't read/);
  assert.match((await m.op('setup', { email: 'new@outlook.com' })).error, /couldn't read/); assert.equal(f.text(), saved);
  f.deps.busy = false; const s = await m.op('status'); assert.equal(s.account.email, 'me@outlook.com'); assert.equal(s.notice, null);
  const g = filed('email.json', saved.slice(0, 30)); const n = createMail(g.deps);
  assert.match((await n.op('status')).notice, /damaged/); assert.equal((await n.op('setup', { email: 'new@outlook.com' })).ok, true);
  assert.deepEqual(g.kept(), [saved.slice(0, 30)]); assert.equal(JSON.parse(g.text()).email, 'new@outlook.com'); assert.equal((await n.op('status')).notice, null);
});

// ------------------------------------------------------------------ the page's own files (main.js store:read)

const BOTS = JSON.stringify({ policy: { level: 'careful', modes: { send: 'deny' } }, specialists: [{ id: 's', budget: { calls: 5 } }] });
function pages(files) {
  const d = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-page-')); for (const [n, t] of Object.entries(files)) fs.writeFileSync(path.join(d, n), t);
  const p = { d, fails: 0, waits: 0, asks: 0, lost: [], again: true };
  const f = { ...fs, readFileSync: (...a) => { if (p.fails > 0) { p.fails--; throw Object.assign(new Error('EBUSY'), { code: 'EBUSY' }); } return fs.readFileSync(...a); } };
  p.files = createPageFiles({ fs: f, dir: d, wait: async () => { p.waits++; p.during?.(); }, ask: async () => { p.asks++; return p.again; }, lost: (n, c) => p.lost.push([n, c]),
    checks: { 'botx.json': checkBots }, fresh: { 'botx.json': '{"policy":{"level":"careful"}}' } });
  return p;
}

test('the page\'s files: one that can\'t be read is waited for, never read as nothing, and not written meanwhile', async () => {
  const p = pages({ 'botx.json': BOTS });
  assert.equal(await p.files.read('state.json'), null, 'no file yet');
  p.fails = 3; let refused = 0; p.during = () => { try { p.files.mayWrite('botx.json'); } catch { refused++; } p.files.mayWrite('chat.json'); };
  assert.equal(await p.files.read('botx.json'), BOTS); assert.equal(p.waits, 3); assert.equal(refused, 3); assert.equal(p.asks, 0);
  p.files.mayWrite('botx.json');
  p.fails = 25; assert.equal(await p.files.read('botx.json'), BOTS); assert.equal(p.asks, 2, 'the user is asked every 2 seconds'); assert.deepEqual(p.lost, []);
  p.fails = 1e9; p.again = false;
  assert.equal(await Promise.race([p.files.read('botx.json'), new Promise((r) => setTimeout(() => r('still waiting'), 30))]), 'still waiting', 'quitting: the page never goes on with nothing');
});

test('the page\'s files: a damaged one is kept aside, and damaged permissions mean Atlas asks before everything', async () => {
  for (const text of [BOTS.slice(0, -9), '', '{"policy":7}', '{"policy":{"modes":[]}}']) {
    const p = pages({ 'botx.json': text, 'chat.json': '[{' });
    assert.equal(JSON.parse(await p.files.read('botx.json')).policy.level, 'careful'); assert.equal(await p.files.read('chat.json'), null);
    assert.deepEqual(p.lost.map((x) => x[0]), ['botx.json', 'chat.json']);
    assert.equal(fs.readFileSync(path.join(p.d, 'unopened', p.lost[0][1]), 'utf8'), text);
    assert.equal(fs.readFileSync(path.join(p.d, 'botx.json'), 'utf8'), text, 'reading changes nothing');
  }
});
