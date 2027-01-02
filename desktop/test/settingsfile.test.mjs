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
const sent = [], cancelled = []; let made = 0, open = [], onPlace = null, onCancel = null;
const brokersPath = require.resolve('../brokers.js');
const real = require('../brokers.js');
require.cache[brokersPath].exports = { ...real, make: () => { made++; return {
  inst: async () => ({ symbol: 'BTCUSDT', futures: false, qtyStep: '0.000001', tickSize: '0.01', minQty: '0.000001', minNotional: '1' }),
  quote: async () => ({ symbol: 'BTCUSDT', bid: 50000, ask: 50001, last: 50000 }),
  account: async () => ({ equity: 1000, positions: [], orders: open }), place: async (o) => { if (onPlace) onPlace(o); sent.push(o); return { id: 'o1', notes: [] }; }, cancel: async (id) => { if (onCancel) await onCancel(id); if (id === 'stuck') throw new real.BrokerError('busy', 'busy'); cancelled.push(id); },
}; } };

const F = () => path.join(dir, 'trading.json');
const bytes = () => fs.readFileSync(F());
const parked = () => { try { return fs.readdirSync(path.join(dir, 'unopened')).filter((n) => n.startsWith('trading.json.')); } catch { return []; } };
/** A fresh start of Atlas on the same data folder. The Atlas before it is closed: its timers and what it still had to do are gone. */
const every = globalThis.setInterval; let timers = [], life = 0;
globalThis.setInterval = (f, ...a) => { const mine = life; const t = every(() => { if (mine === life) f(); }, ...a); timers.push(t); return t; };
const next = globalThis.setImmediate; globalThis.setImmediate = (f, ...a) => { const mine = life; return next(() => { if (mine === life) f(...a); }); };
function restart() { life++; timers.forEach(clearInterval); timers = []; for (const m of ['../trading.js', '../tradecore.js', '../sealedfile.js', '../settingsfile.js']) { try { delete require.cache[require.resolve(m)]; } catch {} } return require('../trading.js'); }
const A = { id: 'acct-1', name: 'Bybit', broker: 'bybit', mode: 'paper', limits: { maxOrderUsd: 20, maxDailyLossUsd: 5, maxOrdersPerDay: 3, symbols: [], hours: null }, updatedAt: 1 };
/** A new data folder holding [settings] (an object, or the file's exact text), and a fresh start. */
function start(settings) {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-settings-')); sent.length = 0; cancelled.length = 0; open = []; onPlace = onCancel = null; made = 0; answer = async () => ({ response: 1 });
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
  await held('trading.json', async () => { assert.match((await t.resume(null)).error, /couldn't read/); });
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
    assert.match((await t.resume(null)).error, /couldn't read/);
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
  await full(async () => { assert.throws(() => t.setLimits('acct-1', { maxOrderUsd: 5000 }), (e) => /couldn't save/.test(e.message) && !e.message.includes(dir)); assert.match((await t.resume(null)).error, /still stopped/); });
  assert.ok(before.equals(bytes()));
  for (const s of [t, restart()]) { assert.equal(s.list().accounts[0].limits.maxOrderUsd, 20); assert.equal(s.list().killed, true); }
});

test('an order is counted on disk before it goes out: failing the save and restarting gets nothing extra through', async () => {
  let t = start({ accounts: [A] });   // 3 trades a day
  for (let i = 0; i < 8; i++) {
    // the disk fills up at the moment the broker takes the order
    const write = fs.writeFileSync; onPlace = () => { fs.writeFileSync = () => { throw new Error('ENOSPC'); }; };
    try { await buy(t); } finally { fs.writeFileSync = write; onPlace = null; }
    t = restart();
  }
  assert.equal(sent.length, 3); assert.equal(t.list().accounts[0].today.ordersToday, 3);
  // and one that can't be counted isn't sent, in plain words
  t = start({ accounts: [A] }); const r = await full(() => buy(t));
  assert.equal(sent.length, 0); assert.match(r.out, /couldn't save your trading settings/); assert.ok(!r.out.includes(dir) && !/rename|\.tmp/.test(r.out));
});

test('an order the broker refused doesn\'t count; one that may have gone out does', async () => {
  const t = start({ accounts: [A] }); const count = () => t.list().accounts[0].today.ordersToday;
  const fail = (code) => { onPlace = () => { throw new real.BrokerError('no', code); }; };
  for (const code of ['refused', 'auth', 'busy']) { fail(code); assert.match((await buy(t)).out, /^Error/); assert.equal(count(), 0, code); }
  fail('network'); assert.match((await buy(t)).out, /Not sure/); assert.equal(count(), 1);
  fail('unprotected'); assert.match((await buy(t)).out, /^Error/); assert.equal(count(), 2, 'it filled and was closed again');
  assert.equal(JSON.parse(bytes()).days['acct-1'].ordersToday, 2);
});

test('a stop, or the last trade of the day, that comes in while the broker answers stops the order', async () => {
  const t = start({ accounts: [{ ...A, limits: { ...A.limits, maxOrdersPerDay: 1 } }] });
  const [a, b] = await Promise.all([buy(t), buy(t)]);
  assert.equal(sent.length, 1); assert.ok([a, b].some((r) => /used up|Not done/.test(r.out)));
});

test('damaged trading hours mean no order, not "any time"', async () => {
  const day = { start: '00:00', end: '23:59', days: [] };
  for (const hours of [{ ...day, start: 'xx' }, {}, { ...day, start: 9 }, { ...day, end: null }, { ...day, days: 'all' }, { ...day, days: [9] }, { start: '00:00', end: '23:59' }]) {
    const t = start({ accounts: [{ ...A, limits: { ...A.limits, hours } }] });
    assert.match((await buy(t)).out, /damaged/, JSON.stringify(hours)); assert.equal(sent.length, 0);
  }
  const t = start({ accounts: [{ ...A, limits: { ...A.limits, hours: day } }] }); assert.equal(t.list().accounts.length, 1);
});

const soon = () => new Promise((r) => setTimeout(r, 20));
test('a stop while the settings can\'t be read says what it couldn\'t do, then cancels the open orders once they can, once', async () => {
  for (const again of [false, true]) {
    let t = start({ accounts: [A] }); open = [{ id: 'o7', symbol: 'BTCUSDT', side: 'buy', type: 'limit', qty: '1' }, { id: 'stuck', symbol: 'BTCUSDT', side: 'buy', type: 'limit', qty: '1' }];
    const r = await held('trading.json', async () => { const x = await t.stopAll('test'); await t.stopFromOther({ killed: true, stop: 'stop-phone-2', updatedAt: 5 }); return x; });
    assert.match(r.warn, /couldn't be cancelled yet/); assert.deepEqual(cancelled, []);
    if (again) t = restart();
    let told = 0; t.onChange(() => told++);
    t.list(); await soon(); t.list(); await soon();
    assert.deepEqual(cancelled, ['o7']); assert.equal(told, 1);
    assert.match(t.list().stopResult, /o7 cancelled/); assert.match(t.list().stopResult, /stuck was NOT cancelled/);
    t = restart(); t.list(); await soon(); assert.deepEqual(cancelled, ['o7'], 'only once');
  }
  // the other device's stop leaves this device's open orders, as it always did; an ordinary stop with nothing wrong has nothing to add
  const t = start({ accounts: [A] }); open = [{ id: 'o8', symbol: 'BTCUSDT', side: 'buy', type: 'limit', qty: '1' }];
  await held('trading.json', () => t.stopFromOther({ killed: true, stop: 'stop-phone-3', updatedAt: 5 })); t.list(); await soon(); assert.deepEqual(cancelled, []);
  assert.equal((await t.stopAll('again')).warn, undefined); assert.deepEqual(cancelled, ['o8']);
});

/** Runs the page's 5-second clocks once. */
let clocks = [];
{ const set = globalThis.setInterval; globalThis.setInterval = (f, ms, ...a) => { if (ms === 5000) { const mine = life; clocks.push(() => { if (mine === life) f(); }); } return set(f, ms, ...a); }; }
const limit = (id, at) => ({ id, symbol: 'BTCUSDT', side: 'buy', type: 'limit', qty: '1', at });

test('a stop still waiting after a restart looks again by itself, though nobody uses trading (R13-R12)', async () => {
  let t = start({ accounts: [A] }); open = [limit('o1', 5)]; await held('trading.json', async () => { await t.stopAll('test'); clocks = []; t = restart(); t.list(); });
  assert.equal(clocks.length, 1, 'one clock'); clocks[0](); await soon(); assert.deepEqual(cancelled, ['o1']); assert.equal(JSON.parse(bytes()).killed, true);
});

test('a stop that had to wait never cancels an order placed after it, and says it is there', async () => {
  let t = start({ accounts: [A] }); const at = Date.now(); open = [limit('before', at - 5000), limit('byhand', at + 60000)];
  await held('trading.json', async () => { await t.stopAll('test'); await soon(); await t.stopFromOther({ killed: true, stop: 'stop-phone-9', updatedAt: 5 }); });
  t.list(); await soon(); assert.deepEqual(cancelled, ['before']); assert.match(t.list().stopResult, /byhand was placed after the stop, so Atlas left it open/);
  // an order between his stop and the other device's later one is his own too
  t = start({ accounts: [A] }); await held('trading.json', async () => { await t.stopAll('test'); await soon(); open = [limit('between', Date.now())]; await soon(); await t.stopFromOther({ killed: true, stop: 'stop-phone-8', updatedAt: 5 }); });
  t.list(); await soon(); assert.deepEqual(cancelled, []);
});

test('closing Atlas halfway through, or a disk that takes no save, cancels nothing twice and loses nothing', async () => {
  // closed in the middle: the next start finishes, and he is told
  let t = start({ accounts: [A] }); const old = Date.now() - 5000; open = [limit('a', old), limit('b', old)];
  await held('trading.json', () => t.stopAll('test')); let begun = 0; onCancel = () => { begun++; return new Promise(() => {}); };   // Atlas is closed while the broker is being asked
  t.list(); await soon(); assert.equal(begun, 1);
  assert.ok(JSON.parse(bytes()).cancelOrders, 'the mark is still there'); t = restart(); onCancel = null;
  t.list(); await soon(); assert.deepEqual(cancelled, ['a', 'b']); assert.match(t.list().stopResult, /a cancelled/); assert.equal(JSON.parse(bytes()).cancelOrders, undefined);
  // begun before, not known to be finished: an order the broker gives no time for may be his own new one
  t = start({ accounts: [A], killed: true, killedAt: 50, stopId: 's', cancelOrders: 50, cancelTried: true }); open = [limit('undated', null), limit('old', 40), limit('new', 60)];
  t.list(); await soon(); assert.deepEqual(cancelled, ['old']); assert.match(t.list().stopResult, /undated is still open/); t = restart(); t.list(); await soon(); assert.deepEqual(cancelled, ['old']);
  // nothing can be saved: the same care, now and after a restart
  t = start({ accounts: [A] }); open = [limit('undated', null), limit('new', Date.now() + 60000)]; await held('trading.json', () => t.stopAll('test'));
  await full(async () => { for (let i = 0; i < 3; i++) { t.list(); await soon(); t = restart(); } }); assert.deepEqual(cancelled, []);
});

test('whenever the settings can be read again while he presses Stop, it holds, and each open order is cancelled once', async () => {
  const read = fs.readFileSync; let went = new Set();
  for (let n = 1; n <= 12; n++) {
    let t = start({ accounts: [A], standing: { 'acct-1': { enabled: true } } }); open = [limit('o1', 5)]; let seen = 0, r;
    fs.readFileSync = (p, ...a) => { if (path.basename(String(p)) === 'trading.json' && ++seen <= n) throw Object.assign(new Error('EBUSY'), { code: 'EBUSY' }); return read(p, ...a); };
    try { r = await t.stopAll('test'); } finally { fs.readFileSync = read; }
    const waits = /couldn't be cancelled yet/.test(r.warn || ''); went.add(waits); assert.match(r.out, /STOPPED/); if (!waits) assert.deepEqual(cancelled, ['o1'], `${n}: it said nothing was left`);
    assert.equal(t.list().killed, true, String(n)); await soon(); await soon(); assert.deepEqual(cancelled, ['o1'], `${n}: once`);
    t = restart(); assert.equal(t.list().killed, true, `${n}: also after a restart`); await soon(); assert.deepEqual(cancelled, ['o1'], `${n}: and not again`); assert.doesNotMatch((await buy(t)).out, /^Sent/);
    const d = JSON.parse(bytes()); assert.deepEqual(d.standing, {}); assert.equal(d.cancelOrders, undefined);
  }
  assert.equal(went.size, 2, 'both ways were tried');
});

test('trading turned back on while the open orders are still being cancelled isn\'t called stopped afterwards', async () => {
  const t = start({ accounts: [A] }); open = [limit('o1', 5)]; await held('trading.json', () => t.stopAll('test'));
  let go; onCancel = () => new Promise((r) => { go = r; }); t.list(); await soon(); answer = async () => ({ response: 0 }); assert.equal(await t.resume(null), true); go(); await soon();
  assert.equal(t.list().killed, false); assert.equal(t.list().stopResult, null); assert.match((await buy(t)).out, /^Sent/);
});

test('an order that couldn\'t be counted isn\'t sent, also when only that one save fails', async () => {
  const t = start({ accounts: [A] }); const write = fs.writeFileSync; let n = 0;
  fs.writeFileSync = (p, ...a) => { if (path.basename(String(p)) === 'trading.json.tmp' && ++n === 2) throw Object.assign(new Error('ENOSPC'), { code: 'ENOSPC' }); return write(p, ...a); };
  let r; try { r = await buy(t); } finally { fs.writeFileSync = write; }
  assert.equal(n, 2, 'the day\'s numbers, then the count'); assert.equal(sent.length, 0); assert.match(r.out, /couldn't save your trading settings/);
  assert.match((await buy(t)).out, /^Sent/); assert.equal(JSON.parse(bytes()).days['acct-1'].ordersToday, 1);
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
  const p = { d, fails: 0, waits: 0, asks: 0, lost: [], answer: 'again', signals: [] };
  const f = { ...fs, readFileSync: (...a) => { if (p.fails > 0) { p.fails--; throw Object.assign(new Error('EBUSY'), { code: 'EBUSY' }); } return fs.readFileSync(...a); } };
  p.files = createPageFiles({ fs: f, dir: d, wait: async () => { p.waits++; p.during?.(); }, lost: (n, c) => p.lost.push([n, c]), never: ['secrets.json'],
    ask: (n, o) => { p.asks++; p.signals.push(o); return p.answer ? Promise.resolve(p.answer) : new Promise(() => {}); },
    checks: { 'botx.json': checkBots }, fresh: { 'botx.json': (c) => JSON.stringify({ policy: { level: 'careful' }, local: { held: { aside: c } } }) } });
  return p;
}

test('the page\'s files: one that can\'t be read is waited for, never read as nothing, and not written meanwhile', async () => {
  const p = pages({ 'botx.json': BOTS });
  assert.equal(await p.files.read('state.json'), null, 'no file yet');
  p.fails = 3; let refused = 0; p.during = () => { try { p.files.mayWrite('botx.json'); } catch { refused++; } p.files.mayWrite('chat.json'); };
  assert.equal(await p.files.read('botx.json'), BOTS); assert.equal(p.waits, 3); assert.equal(refused, 3); assert.equal(p.asks, 0);
  p.files.mayWrite('botx.json');
  p.fails = 13; assert.equal(await p.files.read('botx.json'), BOTS); assert.ok(p.asks >= 1, 'the user is asked after 2 seconds'); assert.deepEqual(p.lost, []);
  p.fails = 1e9; p.answer = 'quit';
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

test('the page\'s files: it keeps trying behind the question, which closes by itself', async () => {
  const p = pages({ 'botx.json': BOTS }); p.answer = null; p.fails = 15;
  assert.equal(await p.files.read('botx.json'), BOTS); assert.equal(p.asks, 1); assert.equal(p.signals[0].signal.aborted, true); p.files.mayWrite('botx.json');
});

test('the page\'s files: one that never reads can be set aside, by a rename; the saved keys can\'t', async () => {
  const p = pages({ 'botx.json': BOTS, 'secrets.json': '{}', 'sync-state.json': '{"cursor":9,"sent":{"specialist:s":"x"}}' }); p.answer = 'aside'; p.fails = 1e9;
  const t = JSON.parse(await p.files.read('botx.json')); const [name, copy] = p.lost[0];
  assert.equal(name, 'botx.json'); assert.equal(t.policy.level, 'careful'); assert.equal(t.local.held.aside, copy); assert.equal(p.signals[0].canSetAside, true);
  assert.ok(!fs.existsSync(path.join(p.d, 'botx.json'))); assert.equal(fs.readFileSync(path.join(p.d, 'unopened', copy), 'utf8'), BOTS);
  p.fails = 12; assert.equal((await p.files.bytes('secrets.json')).toString(), '{}'); assert.equal(p.signals.at(-1).canSetAside, false);
  assert.ok(fs.existsSync(path.join(p.d, 'secrets.json')));
  // a sync that began before the file was lost can't put its old place back
  p.files.reset('sync-state.json'); assert.equal(p.files.stale('sync-state.json'), true);
  assert.equal(await p.files.read('sync-state.json'), '{}'); assert.equal(p.files.stale('sync-state.json'), false);
});

test('a sync place that can\'t be reset is never used again: not now, not after a restart (R13-R13)', async () => {
  const OLD = '{"cursor":9,"sent":{"specialist:s":"x"}}', p = pages({ 'sync-state.json': OLD, 'botx.json': '{"policy":7}' }), f = path.join(p.d, 'sync-state.json');
  fs.mkdirSync(f + '.tmp');   // it can't be written
  p.files.reset('sync-state.json'); assert.equal(p.files.stale('sync-state.json'), true, 'nor may a sync under way put it back'); assert.equal(fs.readFileSync(f, 'utf8'), OLD);
  for (let i = 0; i < 2; i++) assert.equal(await p.files.read('sync-state.json'), '{}');
  assert.equal(p.files.stale('sync-state.json'), false);
  const after = () => createPageFiles({ fs, dir: p.d, wait: async () => {}, ask: async () => 'again' });
  assert.equal(await after().read('sync-state.json'), '{}', 'after a restart'); assert.equal(fs.readFileSync(f, 'utf8'), OLD);
  // it can be written again
  fs.rmdirSync(f + '.tmp'); assert.equal(await after().read('sync-state.json'), '{}'); assert.equal(fs.readFileSync(f, 'utf8'), '{}');
  fs.writeFileSync(f, '{"cursor":10}'); assert.equal(await after().read('sync-state.json'), '{"cursor":10}', 'a new place is kept');
  // the page saves its new place itself first
  fs.mkdirSync(f + '.tmp'); p.files.reset('sync-state.json'); await p.files.read('sync-state.json'); fs.rmdirSync(f + '.tmp'); fs.writeFileSync(f, '{"cursor":11}'); p.files.written('sync-state.json');
  assert.equal(await p.files.read('sync-state.json'), '{"cursor":11}'); assert.equal(await after().read('sync-state.json'), '{"cursor":11}');
});

test('email: Forget writes over nothing it couldn\'t read', async () => {
  const { createMail } = require('../mail.js'); const text = JSON.stringify({ email: 'me@outlook.com', webmail: 'https://x.example' });
  const f = filed('email.json', text); f.deps.busy = true; const m = createMail(f.deps); assert.match((await m.op('forget')).error, /couldn't read/); assert.equal(f.text(), text);
  const g = filed('email.json', text.slice(0, 9)); assert.equal((await createMail(g.deps).op('forget')).ok, true); assert.deepEqual(g.kept(), [text.slice(0, 9)]);
});

test('connections: that a damaged list was kept aside is still told after a restart, until he has seen it', async () => {
  const f = filed('connections.json', '{"servers":'); await createConnections(f.deps).saveApi({ name: 'new', base: 'https://new.example' });
  const c = createConnections(f.deps); assert.match(c.list().notice, /kept aside/); c.seen();
  assert.equal(c.list().notice, null); assert.equal(createConnections(f.deps).list().notice, null); assert.equal(createConnections(f.deps).list().apis.length, 1);
});

test('what is saved is on the disk before it gets its name', () => {
  const { writeAtomic } = require('../sealedfile.js'); const calls = [];
  writeAtomic({ writeFileSync: (p, d, o) => calls.push(['write', p, o && o.flush]), renameSync: (a, b) => calls.push(['rename', a, b]) }, 'x.json', '{}');
  assert.deepEqual(calls, [['write', 'x.json.tmp', true], ['rename', 'x.json.tmp', 'x.json']]);
});

test('a reset keeps the deletions sync still had to send, also when the file is held at first (SY-R2)', async () => {
  const { keepDeletions } = require('../settingsfile.js'); const PLACE = JSON.stringify({ cursor: 9, skew: 100, dirty: { 'memory:a': { at: 1100, del: true }, 'task:b': { at: 5, fp: 'x' }, 'skill:c': { at: 900, del: true } } });
  assert.deepEqual(JSON.parse(keepDeletions(PLACE, '{"skill:c":5000,"chat:d":1}')), { 'memory:a': 1000, 'skill:c': 5000, 'chat:d': 1 });
  for (const none of ['{}', '{"dirty":{}}', 'half', 'null', '[]', '{"dirty":7}']) assert.equal(keepDeletions(none, '{}'), null, none); assert.deepEqual(JSON.parse(keepDeletions(PLACE, 'half')), { 'memory:a': 1000, 'skill:c': 800 });
  const d = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-page-')), f = path.join(d, 'sync-state.json'), kept = []; let held = true; fs.writeFileSync(f, PLACE);
  const files = createPageFiles({ fs: { ...fs, readFileSync: (...a) => { if (held && a[0] === f) throw Object.assign(new Error('EBUSY'), { code: 'EBUSY' }); return fs.readFileSync(...a); } }, dir: d, wait: async () => {}, ask: async () => 'again', before: (n, t) => kept.push([n, t]) });
  files.reset('sync-state.json'); assert.equal(await files.read('sync-state.json'), '{}'); assert.deepEqual(kept, []); assert.equal(fs.readFileSync(f, 'utf8'), PLACE, 'not dropped before what it says is kept');
  held = false; files.mayWrite('sync-state.json'); assert.deepEqual(kept, [['sync-state.json', PLACE]]); assert.equal(fs.readFileSync(f, 'utf8'), '{}');
});

// What is missing after one of these was lost wasn't deleted: every file the page syncs records from is in main.js's list.
// state.json isn't: a new one has a new device id, and sync starts over by that (freshStart).
test('every file whose records sync starts sync over when it is lost', () => {
  const main = fs.readFileSync(new URL('../main.js', import.meta.url), 'utf8');
  const list = /if \(\[([^\]]+)\]\.includes\(name\)\) pageFiles\.reset\('sync-state\.json'\)/.exec(main);
  assert.ok(list); for (const f of ['botx.json', 'threads.json', 'chat.json', 'bots.json', 'bot-mirror.json']) assert.ok(list[1].includes(`'${f}'`), f);
});

// V127-T5: a file that is gone altogether, though sync has sent records of it, was lost too.
test('a missing file is told about, and only what sync has sent of it makes sync start over', async () => {
  const d = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-absent-')), gone = [];
  const files = createPageFiles({ fs, dir: d, wait: async () => {}, ask: async () => 'again', absent: (n) => gone.push(n) });
  assert.equal(await files.read('threads.json'), null); assert.deepEqual(gone, ['threads.json']);
  fs.writeFileSync(path.join(d, 'threads.json'), '{"threads":[]}'); await files.read('threads.json'); assert.equal(gone.length, 1);
  const { hasSent } = require('../settingsfile.js'), place = JSON.stringify({ cursor: 5, sent: { 'thread:th-1': 'x', 'memory:m1': 'y' } });
  assert.ok(hasSent(place, ['thread'])); assert.ok(!hasSent(place, ['botview'])); for (const odd of ['', '{}', 'null', '{"sent":[]}']) assert.ok(!hasSent(odd, ['thread']), odd);
  const main = fs.readFileSync(new URL('../main.js', import.meta.url), 'utf8'), synced = /const SYNCED = (\{[^\n]+\});/.exec(main);
  assert.ok(synced && /absent: \(name\) => \{[^\n]*hasSent\([^\n]*reset\('sync-state\.json'\)/.test(main)); for (const f of ['botx.json', 'threads.json', 'chat.json', 'bots.json', 'bot-mirror.json']) assert.ok(synced[1].includes(`'${f}'`), f);
  fs.rmSync(d, { recursive: true, force: true });
});
