// Trading end to end: tools → risk engine → broker, against local copies of the Bybit and ProjectX APIs.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
const req = createRequire(import.meta.url);
const { createTrading } = req('../tradecore.js');
const brokers = req('../brokers.js');
const mock = req('./fixtures/brokers.js');

function world(srv, accounts, extra = {}) {
  let data = { accounts, ...extra };
  const audit = [];
  let t = Date.parse('2026-11-12T10:00:00Z');
  const tr = createTrading({
    store: { get: () => data, set: (d) => { data = d; } },
    secretFor: (id) => ({ a1: { key: 'k1', secret: 's1' }, a2: { key: 'k1', secret: 's1' }, a3: { userName: 'jane', apiKey: 'pk1' }, a4: { userName: 'jane', apiKey: 'pk1' } })[id],
    makeBroker: (a, s) => brokers.make({ ...a, base: srv.base }, s, { fetch }),
    audit: (e) => audit.push(e),
    now: () => t,
    local: () => ({ day: '2026-11-12', minuteOfDay: 600, isoDay: 4 }),
  });
  return { tr, audit, data: () => data, tick: (ms) => { t += ms; } };
}
const bybitPaper = { id: 'a1', name: 'Bybit demo', broker: 'bybit', mode: 'paper' };
const bybitLive = { id: 'a2', name: 'Bybit', broker: 'bybit', mode: 'live', limits: { maxOrderUsd: 100, maxDailyLossUsd: 40, maxOrdersPerDay: 2, maxOpenPositions: 2 } };
const pxPaper = { id: 'a3', name: 'TopstepX practice', broker: 'projectx', mode: 'paper', remoteId: 465 };
const pxLive = { id: 'a4', name: 'TopstepX combine', broker: 'projectx', mode: 'live', remoteId: 465, limits: { maxContracts: 1, maxDailyLossUsd: 500, allowDerivatives: true } };

test('PAPER: a dollar-sized market buy goes straight through, rounded to the lot step, signed correctly', async () => {
  const srv = await mock.start(); const w = world(srv, [bybitPaper]);
  try {
    const r = await w.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 50 });
    assert.match(r.out, /^Sent\. PAPER · Bybit demo: BUY 0\.000746 BTCUSDT at market/);
    assert.equal(srv.log.length, 1);
    assert.deepEqual({ cat: srv.log[0].category, side: srv.log[0].side, type: srv.log[0].orderType, qty: srv.log[0].qty, unit: srv.log[0].marketUnit, lev: srv.log[0].isLeverage }, { cat: 'spot', side: 'Buy', type: 'Market', qty: '0.000746', unit: 'baseCoin', lev: 0 });
    assert.equal(w.data().days.a1.ordersToday, 1);
    assert.equal(w.audit[0].result, 'sent');
  } finally { srv.close(); }
});

test('LIVE: nothing reaches the broker until the user approves; the approval is single-use and expires', async () => {
  const srv = await mock.start(); const w = world(srv, [bybitLive]);
  try {
    const r = await w.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 60 });
    assert.ok(r.need && r.ticket, 'asks first');
    assert.match(r.need, /^LIVE · Bybit: BUY 0\.000895 BTCUSDT at market \(about \$59\.97\)\. Worst case: the whole \$59\.97/);
    assert.equal(srv.log.length, 0, 'nothing sent before the OK');
    const ok = await w.tr.run('trade_order', {}, { ticket: r.ticket });
    assert.match(ok.out, /^Sent\. LIVE/); assert.equal(srv.log.length, 1);
    const again = await w.tr.run('trade_order', {}, { ticket: r.ticket });
    assert.match(again.out, /expired or was already used/); assert.equal(srv.log.length, 1, 'a ticket works once');
    const r2 = await w.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 20 });
    w.tick(4 * 60e3);
    const late = await w.tr.run('trade_order', {}, { ticket: r2.ticket });
    assert.match(late.out, /expired/); assert.equal(srv.log.length, 1);
  } finally { srv.close(); }
});

test('the stop switch: cancels open orders, refuses new ones even with an approval in hand, and only the user lifts it', async () => {
  const srv = await mock.start(); const w = world(srv, [bybitLive]);
  try {
    const lim = await w.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', qty: 0.001, type: 'limit', limit: 60000 });
    await w.tr.run('trade_order', {}, { ticket: lim.ticket });
    assert.equal(srv.st.bybitOrders.length, 1);
    const pending = await w.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 20 });
    const s = await w.tr.run('trade_stop_all', { reason: 'user said stop' });
    assert.match(s.out, /STOPPED/); assert.equal(srv.st.bybitOrders.length, 0, 'open order cancelled');
    const after = await w.tr.run('trade_order', {}, { ticket: pending.ticket });
    assert.match(after.out, /stop switch is on/); assert.equal(srv.log.filter((x) => x.orderType).length, 1, 'nothing new sent');
    assert.equal(w.data().killed, true);
    w.tr.resume();
    assert.equal(w.data().killed, false);
  } finally { srv.close(); }
});

test('the stop switch crosses devices: a stop on one stops trading on the other; turning it back on stays on each device', async () => {
  const srv = await mock.start(); const phone = world(srv, [bybitLive]); const pc = world(srv, [bybitPaper]);
  try {
    assert.equal(pc.tr.stopRecord(), null, 'never stopped: nothing to tell the other device');
    const pending = await pc.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 20 });
    assert.ok(/^Sent/.test(pending.out), 'PAPER works before the stop');
    await phone.tr.run('trade_stop_all', { reason: 'user said stop' });
    const rec = phone.tr.stopRecord();
    assert.equal(rec.killed, true); assert.match(rec.stop, /^stop-/);
    // the record arrives on the PC (sync kind "tradestop")
    assert.equal(pc.tr.stopFromOther(rec), true);
    assert.equal(pc.data().killed, true); assert.deepEqual(pc.data().plans, {}); assert.deepEqual(pc.data().standing, {});
    const after = await pc.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 20 });
    assert.match(after.out, /stop switch is on/, 'a bot on the PC can\'t trade either');
    // the PC's own record now says the same stop: the phone doesn't take it in again
    assert.equal(phone.tr.stopFromOther(pc.tr.stopRecord()), false);
    // turning it back on on the phone doesn't restart the PC; the phone's record can't lift a stop
    phone.tr.resume();
    assert.equal(pc.tr.stopFromOther(phone.tr.stopRecord()), false); assert.equal(pc.data().killed, true);
    // and the PC's stop (the same one, still on there) doesn't stop the phone again: the user lifted it there
    assert.equal(phone.tr.stopFromOther(pc.tr.stopRecord()), false); assert.equal(phone.data().killed, false);
    pc.tr.resume(); assert.equal(pc.data().killed, false);
    // a later stop on the PC stops the phone again
    await pc.tr.run('trade_stop_all', { reason: 'something looks wrong' });
    assert.equal(phone.tr.stopFromOther(pc.tr.stopRecord()), true); assert.equal(phone.data().killed, true);
    assert.equal(phone.audit.at(-1).note, 'stopped on your other device');
  } finally { srv.close(); }
});

test('limits are enforced in code: size, trades per day, daily loss', async () => {
  const srv = await mock.start(); const w = world(srv, [bybitLive]);
  try {
    const big = await w.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 150 });
    assert.match(big.out, /at most \$100\.00 per order/); assert.equal(srv.log.length, 0);
    for (let i = 0; i < 2; i++) { const r = await w.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 10 }); await w.tr.run('trade_order', {}, { ticket: r.ticket }); }
    const third = await w.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 10 });
    assert.match(third.out, /more than 2 trades today/);
    // a new day: count resets; the price drops so today's equity falls below the day's start
    const w2 = world(srv, [bybitLive], { days: { a2: { day: '2026-11-12', dayStartEquity: 700, ordersToday: 0 } } });
    srv.st.price = 50000;
    const loss = await w2.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 10 });
    assert.match(loss.out, /Today's loss is .* at the daily limit/);
    assert.equal(w2.audit.at(-1).result, 'refused');
  } finally { srv.close(); }
});

test('a confirmed plan: LIVE orders inside it go ahead without asking; outside it they still ask', async () => {
  const srv = await mock.start(); const w = world(srv, [bybitLive]);
  try {
    const p = await w.tr.run('trade_plan', { summary: 'Buy BTC on dips, small size, stop under the day low.', symbols: ['BTC'], sides: ['buy'], max_orders: 2, max_order_usd: 30, hours: 4 });
    assert.ok(p.need && /Losses are possible/.test(p.need));
    await w.tr.run('trade_plan', {}, { ticket: p.ticket });
    const inside = await w.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 25 });
    assert.match(inside.out, /^Sent\./); assert.equal(srv.log.length, 1);
    const outside = await w.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 50 });
    assert.ok(outside.need, 'bigger than the plan allows: asks');
    const prep = await w.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 25 }, { prepare: true });
    assert.deepEqual(prep, { ok: true }, 'prepare sends nothing'); assert.equal(srv.log.length, 1);
  } finally { srv.close(); }
});

test('ProjectX: sign-in, contract lookup, brackets in ticks, and closing', async () => {
  const srv = await mock.start(); const w = world(srv, [pxPaper, pxLive]);
  try {
    const q = await w.tr.run('trade_quote', { symbol: 'NQ', account: 'practice' });
    assert.match(q.out, /NQZ6 .*last 21000.*Tick 0\.25 = \$5/);
    const p = await w.tr.run('trade_order', { account: 'practice', symbol: 'NQ', side: 'buy', qty: 1, stop_loss: 20990, take_profit: 21020 });
    assert.match(p.out, /^Sent\. PAPER · TopstepX practice: BUY 1 contract NQZ6/);
    assert.deepEqual({ t: srv.log[0].type, s: srv.log[0].side, size: srv.log[0].size, sl: srv.log[0].stopLossBracket, tp: srv.log[0].takeProfitBracket }, { t: 2, s: 0, size: 1, sl: { ticks: 40, type: 4 }, tp: { ticks: 80, type: 1 } });
    const noStop = await w.tr.run('trade_order', { account: 'combine', symbol: 'NQ', side: 'sell', qty: 1 });
    assert.match(noStop.out, /needs a stop loss/);
    srv.st.px.positions = [];
    const live = await w.tr.run('trade_order', { account: 'combine', symbol: 'NQ', side: 'sell', qty: 1, stop_loss: 21010 });
    assert.ok(live.need); const sent = await w.tr.run('trade_order', {}, { ticket: live.ticket });
    assert.match(sent.out, /^Sent/); assert.deepEqual(srv.log.at(-1).stopLossBracket, { ticks: 40, type: 4 });
    const c = await w.tr.run('trade_close', { account: 'combine', symbol: 'NQ' });
    assert.ok(c.need && /closes or reduces/.test(c.need));
    await w.tr.run('trade_close', {}, { ticket: c.ticket });
    assert.equal(srv.log.at(-1).close, 'CON.F.US.ENQ.Z26');
    const acc = await w.tr.run('trade_account', { account: 'combine' });
    assert.match(acc.out, /Equity: \$50,000\.00/);
  } finally { srv.close(); }
});

test('wrong keys and unknown symbols give plain answers, never a crash', async () => {
  const srv = await mock.start({ bybitSecret: 'other' }); const w = world(srv, [bybitPaper]);
  try {
    const r = await w.tr.run('trade_account', {});
    assert.match(r.out, /^Error: Bybit said: error sign!/);
    const q = await w.tr.run('trade_quote', { symbol: 'NOPEUSDT' });
    assert.match(q.out, /^Error: Bybit has no spot market called NOPEUSDT/);
    const none = createTrading({ store: { get: () => ({}), set() {} }, secretFor: () => null, makeBroker: () => null, audit() {}, local: () => ({}) });
    assert.match((await none.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 5 })).out, /No trading account is connected yet/);
  } finally { srv.close(); }
});

test('trading: a day that began without an equity reading still counts its loss once one comes in', async () => {
  const { createRequire } = await import('node:module');
  const R = createRequire(import.meta.url)('../traderules.js');
  let s = R.rollDay({}, '2026-11-24', Number(undefined));   // the first look of the day couldn't read the equity
  assert.equal(s.dayStartEquity, null);
  s = R.rollDay(s, '2026-11-24', 1000);                      // the next reading starts the day
  assert.equal(s.dayStartEquity, 1000);
  s = R.rollDay(s, '2026-11-24', 960);                       // and later readings don't move it
  assert.equal(s.dayStartEquity, 1000);
  assert.equal(R.lossToday(s, 960), 40);
});

// ------------------------------------------------------------------ scan 3: money paths fail closed
test('ProjectX: a stop entry measures its brackets from the stop price (where it fills), as the risk check did', async () => {
  const srv = await mock.start(); const w = world(srv, [pxPaper]);
  try {
    const r = await w.tr.run('trade_order', { symbol: 'NQ', side: 'buy', qty: 1, type: 'stop', stop: 21010, stop_loss: 21000 });
    assert.match(r.out, /^Sent\./, r.out);
    const o = srv.log.at(-1);
    assert.equal(o.type, 4); assert.equal(o.stopPrice, 21010);
    assert.deepEqual(o.stopLossBracket, { ticks: 40, type: 4 }, '10 points under the entry, not 1 tick under the market');
  } finally { srv.close(); }
});

test('ProjectX: with brackets refused, a limit entry is not placed with a stop resting on its own', async () => {
  const srv = await mock.start(); const w = world(srv, [pxPaper]);
  try {
    srv.st.px.bracketsMode = false;
    const r = await w.tr.run('trade_order', { symbol: 'NQ', side: 'buy', qty: 1, type: 'limit', limit: 20990, stop_loss: 20980 });
    assert.match(r.out, /^Error: .*nothing was sent.*Auto OCO Brackets/);
    assert.equal(srv.log.length, 0); assert.equal(srv.st.px.orders.length, 0);
    assert.equal((w.data().days.a3 || {}).ordersToday || 0, 0, 'not counted: nothing went out');
  } finally { srv.close(); }
});

test('the stop switch and LIVE cancels keep the stop loss of an open futures position', async () => {
  const srv = await mock.start(); const w = world(srv, [pxLive]);
  try {
    srv.st.px.positions = [{ id: 1, accountId: 465, contractId: 'CON.F.US.ENQ.Z26', type: 1, size: 1, averagePrice: 21000 }];
    const guard = 7776; srv.st.px.orders = [{ id: guard, accountId: 465, contractId: 'CON.F.US.ENQ.Z26', status: 1, type: 4, side: 1, size: 1, limitPrice: null, stopPrice: 20990 }];   // its stop loss
    await w.tr.run('trade_quote', { symbol: 'NQ' });   // (so the contract has its name)
    srv.st.px.orders.push({ id: 7777, accountId: 465, contractId: 'CON.F.US.ENQ.Z26', status: 1, type: 1, side: 0, size: 1, limitPrice: 20900, stopPrice: null });   // a resting entry
    const c = await w.tr.run('trade_cancel', { all: true });
    assert.match(c.out, new RegExp(`#${guard} \\(not cancelled: it guards your open NQZ6 position`)); assert.match(c.out, /#7777/);
    assert.deepEqual(srv.st.px.orders.map((o) => o.id), [guard], 'the entry went, the guard stayed');
    srv.st.px.orders.push({ id: 7778, accountId: 465, contractId: 'CON.F.US.ENQ.Z26', status: 1, type: 1, side: 0, size: 1, limitPrice: 20900, stopPrice: null });
    const s = await w.tr.run('trade_stop_all', { reason: 'test' });
    assert.match(s.out, new RegExp(`#${guard} kept`)); assert.match(s.out, /#7778 cancelled/);
    assert.deepEqual(srv.st.px.orders.map((o) => o.id), [guard]);
  } finally { srv.close(); }
});

test('no answer after an order went out: counted, reported as unknown, never "Error" (so it is not sent twice)', async () => {
  const srv = await mock.start();
  let data = { accounts: [bybitPaper] }; const audit = [];
  const flaky = async (url, init) => { if (String(url).includes('/v5/order/create')) { await fetch(url, init); throw Object.assign(new Error('timeout'), { name: 'TimeoutError' }); } return fetch(url, init); };
  const tr = createTrading({ store: { get: () => data, set: (d) => { data = d; } }, secretFor: () => ({ key: 'k1', secret: 's1' }),
    makeBroker: (a, s) => brokers.make({ ...a, base: srv.base }, s, { fetch: flaky }), audit: (e) => audit.push(e), local: () => ({ day: '2026-11-12', minuteOfDay: 600, isoDay: 4 }) });
  try {
    const r = await tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 20 });
    assert.match(r.out, /^Not sure it went through: Couldn't reach Bybit .*may have been placed.*Don't send it again/s);
    assert.equal(srv.log.length, 1, 'it did reach the broker');
    assert.equal(data.days.a1.ordersToday, 1, 'counted against the day');
    assert.equal(audit.at(-1).result, 'unknown');
  } finally { srv.close(); }
});

test('Bybit spot: a stop loss on a market order is refused before anything is asked or sent; on a limit order it goes', async () => {
  const srv = await mock.start(); const w = world(srv, [bybitPaper]);
  try {
    const m = await w.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', qty: 0.001, stop_loss: 60000 });
    assert.match(m.out, /^Not done .*only goes with a limit order/); assert.equal(srv.log.length, 0);
    const l = await w.tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', qty: 0.001, type: 'limit', limit: 66000, stop_loss: 60000 });
    assert.match(l.out, /^Sent\./); assert.equal(srv.log.at(-1).stopLoss, '60000.00');
  } finally { srv.close(); }
});

test('ProjectX: an account that doesn\'t take an attached stop loss: nothing is opened or left resting, it isn\'t counted, and he is told what to turn on (R26-R11, R12)', async () => {
  const srv = await mock.start(); const w = world(srv, [pxPaper, pxLive]);
  try {
    srv.st.px.bracketsMode = false;
    const r = await w.tr.run('trade_order', { account: 'practice', symbol: 'NQ', side: 'buy', qty: 1, stop_loss: 20990, take_profit: 21020 });
    assert.match(r.out, /nothing was sent\. Turn on "Auto OCO Brackets".*Settings, then Risk Settings/);
    const live = await w.tr.run('trade_order', { account: 'combine', symbol: 'NQ', side: 'sell', qty: 1, stop_loss: 21010 });
    assert.match((await w.tr.run('trade_order', {}, { ticket: live.ticket })).out, /Auto OCO Brackets/);
    assert.deepEqual([srv.st.px.tags.length, srv.log.length, srv.st.px.orders.length, srv.st.px.positions.length], [2, 0, 0, 0], 'one try each, and nothing at the broker');
    assert.deepEqual([w.data().days.a3.ordersToday, w.data().days.a4.ordersToday], [0, 0]);
  } finally { srv.close(); }
});

test('R26-R13: a position is found by the name he uses, he is asked which one when there are two, and an incomplete answer is never "no position"', async () => {
  const NQH = { id: 'CON.F.US.ENQ.H27', name: 'NQH7', description: 'E-mini', tickSize: 0.25, tickValue: 5, activeContract: false };
  for (const name of ['BTC', 'BTC/USDT', 'BTC-USDT', ' btcusdt ', 'btc/usd']) {
    const srv = await mock.start(), w = world(srv, [bybitPaper]);
    try { srv.st.btc = 0.002; const r = await w.tr.run('trade_close', { symbol: name }); assert.match(r.out, /^Sent.*SELL 0\.002000 BTCUSDT/, name); } finally { srv.close(); }
  }
  const srv = await mock.start(), w = world(srv, [pxPaper]);
  try {
    srv.st.px.more = [NQH];
    srv.st.px.positions = [{ id: 1, accountId: 465, contractId: NQH.id, type: 1, size: 1 }];
    for (const x of ['ES', 'MNQ', 'N', 'NQZ6']) assert.match((await w.tr.run('trade_close', { symbol: x })).out, new RegExp(`there's no open position in ${x}\\. Open: NQH7\\.`));
    assert.match((await w.tr.run('trade_close', { symbol: '' })).out, /say which symbol/);
    srv.st.px.positions.push({ id: 2, accountId: 465, contractId: 'CON.F.US.ENQ.Z26', type: 2, size: 1 });
    assert.match((await w.tr.run('trade_close', { symbol: 'NQ' })).out, /which one do you mean, NQH7 or NQZ6\? Nothing was closed/); assert.equal(srv.log.length, 0);
    assert.match((await w.tr.run('trade_close', { symbol: 'nqz6' })).out, /^Sent.*BUY 1 contract NQZ6/); assert.equal(srv.log.at(-1).close, 'CON.F.US.ENQ.Z26');
    assert.match((await w.tr.run('trade_close', { symbol: 'NQ' })).out, /^Sent.*SELL 1 contract NQH7/, 'the month that is left'); assert.equal(srv.log.at(-1).close, NQH.id);
    assert.match((await w.tr.run('trade_close', { symbol: 'NQ' })).out, /no open position in NQ\. Nothing is open/);
  } finally { srv.close(); }
});

// ---- LIVE-R1: every limit is in dollars, so only what the broker itself says is priced in dollars can be opened
test('a pair not surely priced in dollars is never opened, whatever limits and plans cover; USDT, USDC and USD go as before', async () => {
  const srv = await mock.start(), at = Date.parse('2026-11-12T10:00:00Z') + 86400e3;
  const yes = { standing: { a2: { accountId: 'a2', enabled: true, symbols: ['ETH'], maxOrderUsd: 50, maxContracts: 1, maxDailyLossUsd: 40, expiresAt: at } } };
  const all = { plans: { a2: { accountId: 'a2', confirmed: true, maxOrders: 5, used: 0, symbols: [], sides: [], maxOrderUsd: 50, maxContracts: 1, expiresAt: at } } };
  const eth = (quoteCoin, more = {}) => ({ baseCoin: 'ETH', quoteCoin, ...more });
  srv.st.pairs = { ETHBTC: eth('BTC'), ETHEUR: eth('EUR'), ETHUSDT: eth(undefined), ETHUSDC: eth('BTC'), ETHUSD: eth('USD', { symbol: 'ETHBTC' }), ETHDAI: eth('DAI', { baseCoin: 'WETH' }) };
  try {
    for (const [acct, extra] of [[bybitLive, yes], [bybitLive, all], [bybitPaper, {}]]) for (const symbol of Object.keys(srv.st.pairs)) for (const o of [{ side: 'buy', qty: 1 }, { side: 'sell', qty: 1 }, { side: 'buy', type: 'limit', limit: 10, qty: 1, stop_loss: 9 }]) {
      const r = await world(srv, [acct], extra).tr.run('trade_order', { symbol, ...o }), say = JSON.stringify([acct.mode, symbol, o, r]);
      assert.ok(!r.need && (['ETHUSDT', 'ETHUSD'].includes(symbol) ? /couldn't read what this pair is priced in.*Try again in a moment/ : /can't be sure that this pair is priced in dollars/).test(r.out), say);   // (no word on the currency: another try may bring it, LIVE-R8)
    }
    assert.equal(srv.log.length, 0, 'nothing reached the broker');
    srv.st.pairs = { ETHUSDT: eth('USDT'), ETHUSDC: eth('USDC'), ETHUSD: eth('USD') };
    for (const [acct, extra] of [[bybitLive, yes], [bybitLive, all], [bybitPaper, {}]]) for (const symbol of Object.keys(srv.st.pairs)) {
      const r = await world(srv, [acct], extra).tr.run('trade_order', { symbol, side: 'buy', qty: 1 }); assert.match(r.out || JSON.stringify(r), /^Sent/, symbol);
    }
  } finally { srv.close(); }
});

test('what he holds can still be closed when its currency is unknown, and that always asks', async () => {
  const srv = await mock.start(), all = { accountId: 'a2', confirmed: true, maxOrders: 5, used: 0, symbols: [], sides: [], maxOrderUsd: 50, maxContracts: 1 };
  srv.st.pairs = { BTCUSDT: {} };   // no word on the currency
  try {
    for (const acct of [bybitLive, bybitPaper]) {
      const w = world(srv, [acct], { plans: { a2: all } }), n = srv.log.length, r = await w.tr.run('trade_close', { symbol: 'BTC' });
      assert.ok(r.need && r.ticket && !r.need.includes('$'), JSON.stringify(r)); assert.equal(r.title, `Close This ${acct.mode.toUpperCase()} Position?`); assert.equal(srv.log.length, n, 'nothing before his answer');
      assert.match((await w.tr.run('trade_close', {}, { ticket: r.ticket })).out, /^Sent/); assert.equal(srv.log.length, n + 1); srv.st.btc = 0.002;
    }
  } finally { srv.close(); }
});

test('a contract that may not be worth dollars is never opened', async () => {
  const at = (c) => brokers.projectx({ userName: 'u', apiKey: 'k', accountId: 1, base: 'https://px.test', fetch: async (u) => new Response(JSON.stringify(u.endsWith('/loginKey') ? { success: true, token: 't' } : { success: true, contracts: [{ tickSize: 0.25, tickValue: 5, activeContract: true, ...c }] })) }).inst(c.name);
  // the id, the name and the broker's own dollars per point must be those of one contract on the list (LIVE-R7)
  for (const [id, name, tickSize, tickValue, quote] of [['CON.F.US.ENQ.Z26', 'NQZ6', 0.25, 5, 'USD'], ['CON.F.US.EP.H27', 'ESH27', 0.25, 12.5, 'USD'], ['CON.F.US.JY6.Z26', '6JZ6', 0.0000005, 6.25, 'USD'], ['CON.F.US.GMET.F27', 'METF7', 0.5, 0.05, 'USD'], ['CON.F.US.M6B.Z26', 'M6BZ6', 0.0001, 0.625, 'USD'],
    ['CON.F.US.EP.H27', 'ESH27', 0.25, 5, null], ['CON.F.US.ENQ.Z26', 'ESZ6', 0.25, 12.5, null], ['CON.F.US.EP.Z26', 'NQZ6', 0.25, 5, null], ['CON.F.US.CLE.F27', 'CLF7', 0.01, 10, null], ['CON.F.EU.FDAX.Z26', 'FDAXZ6', 0.25, 5, null], ['CON.F.US.RP.Z26', 'RPZ6', 0.25, 5, null], ['CON.F.US.NIY.Z26', 'NIYZ26', 5, 2500, null],
    [undefined, 'NQZ6', 0.25, 5, null], ['x CON.F.US.ENQ.Z26', 'NQZ6', 0.25, 5, null]]) assert.equal((await at({ id, name, tickSize, tickValue })).quote, quote, `${id} ${name} ${tickValue}`);
  // what he reads: its name, why, and that closing works. And it does, and asks
  const rules = createRequire(import.meta.url)('../traderules.js'), inst = { tickSize: '0.01', qtyStep: '1', minQty: '1', pointValue: 1000, futures: true }, acct = { id: 'a', name: 'Prop', mode: 'paper' }, state = { minuteOfDay: 600, isoDay: 1, now: 1 };
  const no = rules.check({ symbol: 'CLF7', side: 'buy', qty: 1, stopLoss: 69 }, inst, { ask: 70, bid: 70, last: 70 }, acct, state, null); assert.deepEqual(no.reasons.map((r) => r.code), ['currency']); assert.match(no.reasons[0].text, /CLF7 isn't on that list\..*nothing was sent\. Closing a position you already have in it still works\.$/);
  const close = rules.check({ symbol: 'CLF7', side: 'sell', qty: 1, type: 'market', closing: true }, inst, { ask: 70, bid: 70, last: 70 }, acct, state, null); assert.ok(close.ok && close.needsApproval && !close.summary.includes('$'), JSON.stringify(close));
});

test('a price counts only when it is for the pair that was asked for (LIVE-R8)', async () => {
  const at = (symbol) => brokers.bybit({ key: 'k', secret: 's', base: 'https://by.test', fetch: async () => new Response(JSON.stringify({ retCode: 0, result: { list: [{ symbol, bid1Price: '10', ask1Price: '10', lastPrice: '10' }] } })) }).quote('ethusdt');
  assert.equal((await at('ETHUSDT')).ask, 10); for (const other of ['ETHBTC', undefined, '']) await assert.rejects(at(other), /No price for ethusdt/);
});
