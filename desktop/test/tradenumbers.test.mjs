// Absurd numbers from a broker or the AI (R26): every number that sizes, prices, counts or limits an order must be finite
// and sensible, or the order is refused; and closing a real position keeps working whatever else can't be read.
// The real traderules.js, tradecore.js and brokers.js run, against a local stand-in for the brokers.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { wild, guards, ABSURD } from './tradenumbers.mjs';
const req = createRequire(import.meta.url);
const T = req('../traderules.js'), brokers = req('../brokers.js'), mock = req('./fixtures/brokers.js');
const { createTrading } = req('../tradecore.js');
const fx = JSON.parse(fs.readFileSync(new URL('../../tools/trade-number-fixtures.json', import.meta.url), 'utf8'));

test('the case a random test found: a close of 1e306 coins is refused, never sized "Infinity"', () => {
  const c = fx.cases[0], r = T.check(c.order, c.inst, c.market, c.account, c.state, c.plan);
  assert.equal(r.ok, false); assert.match(r.reasons[0].text, /still open.*close it in your broker's own app/);
});

test('the shared fixtures (TradeRulesTest.kt and trade.rs check the same)', () => {
  for (const c of fx.numbers) { const x = T.numberOf(c.v); assert.deepEqual([Number.isNaN(x) ? null : x + 0, T.usable(x), T.sane(x)], [c.out, c.usable, c.sane], JSON.stringify(c.v)); }
  for (const c of fx.rounding) assert.deepEqual([T.floorTo(c.value, c.step), T.roundTo(c.value, c.step)], [c.floor, c.round], JSON.stringify(c));
  assert.ok(fx.room.length > 9); for (const c of fx.room) assert.equal(T.room(c.open, c.going, c.symbol, c.most), c.out, JSON.stringify(c));
  for (const c of fx.sendable) assert.equal(T.sendable(c.o), c.out, JSON.stringify(c.o));
  for (const c of fx.guards) assert.deepEqual([T.guardOf(c.order, c.positions), T.protectsPosition(c.order, c.positions)], [c.out, c.out !== 'no'], JSON.stringify(c));
  for (const c of fx.cases) {
    const r = T.check(c.order, c.inst, c.market, c.account, c.state, c.plan);
    if (!c.expect.ok) assert.deepEqual(r.ok ? 'ok' : r.reasons.map((x) => x.code), c.expect.codes, c.name);
    else { assert.equal(r.ok, true, c.name); for (const k of ['order', 'needsApproval', 'coveredByPlan', 'coveredByLimits', 'summary']) assert.deepEqual(r[k], c.expect[k], `${c.name}: ${k}`); }
  }
});

const plain = (v) => typeof v === 'string' && /^\d+(\.\d+)?$/.test(v) && Number(v) >= 1e-12 && Number(v) <= 1e15;
const real = (v) => { const x = typeof v === 'number' ? v : typeof v === 'string' && /^ *[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)? *$/i.test(v) ? Number(v) : NaN; return Number.isFinite(x) && x >= 1e-12 && x <= 1e15; };
const there = (v) => v != null && v !== '';
test('random orders with absurd numbers in any field: what passes is real, all through', () => {
  let ok = 0, closed = 0;
  for (const c of wild(20000, 1)) {
    const r = T.check(c.order, c.inst, c.market, c.account, c.state, c.plan), say = () => JSON.stringify([c, r]);
    // closing a real position at market goes through, whatever else is absurd
    const lot = c.inst.futures ? 1 : c.inst.qtyStep;
    if (c.order.closing && c.order.type === 'market' && !there(c.order.stopLoss) && !there(c.order.takeProfit) && real(c.order.qty) && real(lot) && Number(c.order.qty) / Number(lot) < 1e13 && Number(c.order.qty) >= Math.max(Number(lot), real(c.inst.minQty) ? Number(c.inst.minQty) : 0)
      && !(real(c.inst.minNotional) && !c.inst.futures && Number(c.inst.minNotional) > Number(c.order.qty) * 60000)) { closed++; assert.ok(r.ok, say()); }
    if (!r.ok) { assert.ok(r.reasons.length && r.reasons.every((x) => x.text && !/NaN|Infinity|undefined/.test(x.text.replace(/\(.*?\)/g, ''))), say()); continue; }
    ok++;
    const o = r.order;
    assert.ok(plain(o.qty), say()); assert.ok(real(c.order.qty) || real(c.order.notional), say());
    assert.ok(Number(o.qty) <= (there(c.order.qty) ? Number(c.order.qty) : Infinity) * (1 + 1e-9), say());
    for (const [k, asked] of [['price', o.type === 'limit'], ['stop', o.type === 'stop'], ['stopLoss', there(c.order.stopLoss)], ['takeProfit', there(c.order.takeProfit)]]) assert.ok(asked ? plain(o[k]) : o[k] == null, `${k} ${say()}`);
    assert.ok(!/NaN|Infinity|e\+/.test(r.summary), say());
    const covered = r.coveredByPlan || r.coveredByLimits; if (covered) assert.ok(real(r.estUsd), say());
    if (covered && !o.closing) { const s = r.coveredByPlan ? c.plan : c.state.standing; assert.ok(o.closing || real(c.inst.futures ? s.maxContracts : s.maxOrderUsd), say()); }
    if (o.closing) continue;
    assert.ok(real(r.estUsd), say()); if (r.worstCaseUsd != null) assert.ok(Number.isFinite(r.worstCaseUsd), say());
    assert.ok(c.inst.futures ? Number(o.qty) <= T.limitsFor(c.account).maxContracts : r.estUsd <= T.limitsFor(c.account).maxOrderUsd + 1e-6, say());
    if (c.account.mode === 'live') assert.ok(Math.abs(T.numberOf(c.state.equity)) <= 1e15 && Math.abs(T.numberOf(c.state.dayStartEquity)) <= 1e15, say());
  }
  assert.ok(ok > 4000 && closed > 800, `${ok} passed, ${closed} real closes`);
});

test('a number nobody could read (NaN itself) reaches Rust as that: never as "none"', () => {
  const R = req('../rules.js'), before = R.status().differed, futures = { tickSize: 0.25, qtyStep: '1', minQty: '1', futures: true, pointValue: NaN }, px = { bid: 21000, ask: 21000, last: 21000 };
  const order = { symbol: 'NQZ6', side: 'buy', type: 'market', qty: 1, stopLoss: 20990 }, account = { id: 'a', name: 'P', mode: 'paper' }, state = { dayStartEquity: 50000, equity: 50000, ordersToday: 0, openSymbols: [], minuteOfDay: 600, isoDay: 4, now: 1 };
  assert.equal(T.check(order, futures, px, account, state, null).reasons[0].code, 'bad_instrument');
  for (const mode of ['paper', 'live']) for (const inst of [{ ...futures, pointValue: 20 }, { tickSize: '0.01', qtyStep: '0.000001', minQty: '0.000048', minNotional: '1', pointValue: 1 }]) for (const part of ['order', 'inst', 'market', 'state', 'limits'])
    for (const k of { order: ['qty', 'stopLoss', 'limit', 'takeProfit'], inst: ['tickSize', 'qtyStep', 'minQty', 'minNotional', 'pointValue'], market: ['bid', 'ask', 'last'], state: ['dayStartEquity', 'equity', 'ordersToday', 'minuteOfDay'], limits: ['maxOrderUsd', 'maxContracts', 'maxDailyLossUsd', 'maxOrdersPerDay', 'maxOpenPositions'] }[part]) {
      const x = { order: { ...order }, inst: { ...inst }, market: { ...px }, state: { ...state }, limits: { allowDerivatives: true, maxOrderUsd: 1e9, maxContracts: 5, maxDailyLossUsd: 1e6, maxOrdersPerDay: 9, maxOpenPositions: 9 } }; x[part][k] = NaN;
      T.check(x.order, x.inst, x.market, { ...account, mode, limits: x.limits }, x.state, null);
      assert.equal(R.status().differed, before, `${mode} ${part}.${k}: ${R.status().last}`);
    }
});

/** A trading core on the stand-in brokers, whose answers go through [change](path, json) first. */
async function world(broker, change) {
  const srv = await mock.start(); const a = broker === 'bybit' ? { id: 'a1', name: 'Demo', broker, mode: 'paper' } : { id: 'a3', name: 'Practice', broker, mode: 'paper', remoteId: 465 };
  let data = { accounts: [a] };
  const fetched = async (url, o) => { const r = await fetch(url, o); const j = await r.json(); const t = change(new URL(url).pathname, j) ?? j; return new Response(typeof t === 'string' ? t : JSON.stringify(t), { status: r.status }); };
  const tr = createTrading({ store: { get: () => data, set: (d) => { if (w.full) throw new Error('disk full'); data = d; } }, secretFor: () => (broker === 'bybit' ? { key: 'k1', secret: 's1' } : { userName: 'jane', apiKey: 'pk1' }), makeBroker: (x, s) => brokers.make({ ...x, base: srv.base }, s, { fetch: fetched }),
    audit: () => {}, now: () => Date.parse('2026-11-12T10:00:00Z'), local: () => ({ day: '2026-11-12', minuteOfDay: 600, isoDay: 4 }) });
  const w = { srv, tr, run: (n, args) => tr.run(n, args), data: () => data }; return w;
}
const coin = (f) => (p, j) => { if (p.endsWith('/wallet-balance')) f(j.result.list[0].coin[0], j.result.list[0]); };

test('all the way to the broker: an absurd holding is never sold, and he is told the position is still open', async () => {
  for (const v of ['1e306', '1e309', 'NaN', '0x10', '1,000', '-1', '', 1e306]) {
    const w = await world('bybit', coin((c) => { c.walletBalance = v; c.usdValue = '134'; }));
    try { const r = await w.run('trade_close', { symbol: 'BTCUSDT' }); assert.equal(w.srv.log.length, 0, `${v}: ${r.out}`); assert.match(r.out, /still open|nothing of BTCUSDT free/i, `${v}: ${r.out}`); } finally { w.srv.close(); }
  }
  // even when its value can't be read: it's still a position, not "no open position"
  const w = await world('bybit', coin((c) => { c.usdValue = '1e309'; }));
  try { assert.match((await w.run('trade_close', { symbol: 'BTCUSDT' })).out, /^Sent/); assert.equal(w.srv.log[0].qty, '0.002000'); } finally { w.srv.close(); }
});

test('all the way to the broker: a real position closes although the price and the equity can\'t be read', async () => {
  const w = await world('bybit', (p, j) => { if (p.endsWith('/tickers')) Object.assign(j.result.list[0], { bid1Price: '1e309', ask1Price: 'x', lastPrice: '-1' }); coin((c, a) => { a.totalEquity = '1e309'; })(p, j); });
  try { assert.match((await w.run('trade_close', { symbol: 'BTCUSDT' })).out, /^Sent/); assert.equal(w.srv.log.length, 1);
    const r = await w.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 50 }); assert.match(r.out, /^Not done/); assert.equal(w.srv.log.length, 1); assert.equal(w.data().days.a1.dayStartEquity, null); } finally { w.srv.close(); }
});

test('all the way to the broker: absurd prices, equity, lot sizes and point values open nothing', async () => {
  const bybit = [(p, j) => { if (p.endsWith('/tickers')) j.result.list[0].ask1Price = '1e309'; }, coin((c, a) => { a.totalEquity = '1e306'; }),
    ...['basePrecision', 'minOrderQty', 'minOrderAmt'].map((k) => (p, j) => { if (p.endsWith('/instruments-info')) j.result.list[0].lotSizeFilter[k] = '1e309'; })];
  for (const f of bybit) { const w = await world('bybit', f); try { const r = await w.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 50 }); assert.equal(w.srv.log.length, 0, r.out); assert.match(r.out, /^Not done/); } finally { w.srv.close(); } }
  for (const [k, v] of [['tickValue', '1e309'], ['tickValue', 1e-300], ['tickSize', 0], ['tickSize', '0x1']]) {
    const w = await world('projectx', (p, j) => { if (p.endsWith('/Contract/search')) for (const c of j.contracts) c[k] = v; });
    try { const r = await w.run('trade_order', { symbol: 'NQ', side: 'buy', qty: 1, stop_loss: 20990 }); assert.equal(w.srv.log.length, 0, `${k} ${v}: ${r.out}`); assert.match(r.out, /^Not done/); } finally { w.srv.close(); }
  }
});

test('what the AI asks for: an unreadable size, price or plan number sends nothing', async () => {
  const w = await world('bybit', () => {});
  try {
    for (const v of ABSURD.filter((x) => x != null && x !== '' && x !== 5e-324)) for (const k of ['qty', 'stop_loss', 'limit']) {
      const r = await w.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', type: 'limit', limit: 66000, qty: 0.0005, stop_loss: 65000, [k]: v }); assert.match(r.out, /^Not done/, `${k} ${JSON.stringify(v)}: ${r.out}`);
    }
    for (const k of ['max_orders', 'max_order_usd', 'max_contracts', 'hours']) assert.match((await w.run('trade_plan', { summary: 's', [k]: '1,000' })).out, /isn't a number/);
    assert.equal(w.srv.log.length, 0);
  } finally { w.srv.close(); }
});

test('a stop never cancels an order that may guard a position it can\'t read, and says it couldn\'t be sure', async () => {
  const real = { id: 1, accountId: 465, contractId: 'CON.F.US.ENQ.Z26', type: 1, size: 1, averagePrice: 21000 };
  const orders = [{ id: 71, contractId: real.contractId, side: 1, type: 4, size: 1, stopPrice: 20900 }, { id: 72, contractId: real.contractId, side: 0, type: 1, size: 1, limitPrice: 20800 }];
  const stop = async (p, o = orders) => {
    const w = await world('projectx', (path, j) => { if (path.endsWith('/Position/searchOpen')) j.positions = [p]; });
    try { w.srv.st.px.orders = structuredClone(o); const r = await w.run('trade_stop_all', { reason: 'test' }); return { ...r, cancelled: w.srv.log.map((x) => x.cancel).filter(Boolean) }; } finally { w.srv.close(); }
  };
  let r = await stop(real); assert.deepEqual(r.cancelled, [72]); assert.equal(r.warn, undefined); assert.match(r.out, /#71 kept/);
  for (const size of ['1e309', 'x', null, 1e306, '1,000']) {
    r = await stop({ ...real, size }); assert.deepEqual(r.cancelled, [72], `${size}: the entry goes, the stop loss stays`); assert.match(r.warn, /#71 was left open\. Atlas couldn't read your .* position, so it can't be sure/);
  }
  for (const type of [0, 'x', null]) { r = await stop({ ...real, type }); assert.deepEqual(r.cancelled, [], `direction ${type}: either may be the stop loss`); assert.match(r.warn, /#71.*#72/); }
  r = await stop(real, [{ ...orders[0], side: null }]); assert.deepEqual(r.cancelled, []); assert.match(r.warn, /can't be sure/);
  r = await stop({ ...real, size: 0 }); assert.deepEqual(r.cancelled, [71, 72], 'a position that was read as closed needs no protection');
});

test('random orders and positions: none is cancelled while a position it may guard is open or unreadable', () => {
  const n = { yes: 0, no: 0, unsure: 0 };
  for (const [o, ps] of guards(20000, 3)) {
    const g = T.guardOf(o, ps); n[g]++;
    const mine = (ps || []).filter((p) => p && o.symbol && String(p.symbol).trim().toUpperCase() === o.symbol.trim().toUpperCase() && ('contractId' in p) && T.numberOf(p.size) !== 0);
    const may = mine.some((p) => !((T.numberOf(p.type) === 1 && o.side.toLowerCase() === 'buy') || (T.numberOf(p.type) === 2 && o.side.toLowerCase() === 'sell')));
    assert.equal(g !== 'no', may, JSON.stringify([o, ps, g]));
  }
  assert.ok(n.yes > 1000 && n.no > 1000 && n.unsure > 1000, JSON.stringify(n));
});

// ---------------------------------------------------------------- the review of R26: what is asked, shown and sent must be the same

test('what the AI asked for, plans and days: the shared cases (the phone and the Rust core give the same)', () => {
  for (const c of fx.asked) { const { args, ...want } = c; assert.deepEqual(T.askedOrder(args), want, JSON.stringify(args)); }
  for (const c of fx.closes) assert.equal(T.unknownArgs('trade_close', c.args), c.error);
  for (const c of fx.plans) { const r = T.planOf(c.args, c.account, 1000); assert.deepEqual([r.plan, r.error], [c.plan, c.error], JSON.stringify(c.args)); if (r.plan) assert.equal(T.planText(r.plan, 'LIVE · Bybit', 1000), c.text); }
  for (const c of fx.held) assert.deepEqual(T.heldMatch(c.asked, c.held), c.out, JSON.stringify(c));
  for (const c of fx.days) assert.deepEqual(T.rollDay(c.state, 'd', c.equity), c.out, JSON.stringify(c));
});

const liveBybit = { mode: 'live', limits: { maxOrderUsd: 100, maxDailyLossUsd: 40, maxOrdersPerDay: 9, maxOpenPositions: 5 } };
/** world(), on a LIVE account with [plan] confirmed. Nothing here is real: the "broker" is a server on this machine. */
async function liveWorld(plan, change = () => {}) {
  const w = await world('bybit', change); Object.assign(w.data().accounts[0], liveBybit);
  if (plan) w.data().plans = { a1: { accountId: 'a1', confirmed: true, maxOrders: 9, used: 0, maxOrderUsd: 100, maxContracts: 1, symbols: [], sides: [], ...plan } };
  return w;
}

test('R26-R1: a plan holds him to what the sheet said, and one that can\'t be read is refused', async () => {
  const w = await liveWorld();
  try {
    const r = await w.run('trade_plan', { summary: 'Buy dips.', sides: ['Buy'], symbols: ['btcusdt'], max_orders: 3 });
    assert.match(r.need, /only in BTCUSDT \(buy only\)/);
    await w.tr.run('trade_plan', {}, { ticket: r.ticket });
    assert.deepEqual([w.data().plans.a1.sides, w.data().plans.a1.symbols], [['buy'], ['BTCUSDT']]);
    assert.ok((await w.run('trade_order', { symbol: 'BTCUSDT', side: 'sell', qty: 0.0005 })).need, 'a sell still asks'); assert.equal(w.srv.log.length, 0);
    assert.match((await w.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 20 })).out, /^Sent/);
    for (const more of [{ sides: 'buy' }, { sides: ['long'] }, { side: 'buy' }, { symbols: 'BTC' }, { symbols: [5] }]) { const x = await w.run('trade_plan', { summary: 's', ...more }); assert.match(x.out, /^Error: .*(symbols|side)/, JSON.stringify(more)); assert.equal(x.ticket, undefined); }
    assert.match((await w.run('trade_plan', { summary: 's' })).need, /in any symbol the account allows \(buy or sell\)/);
  } finally { w.srv.close(); }
});

test('R26-R2: a price in the wrong field, or under a name Atlas doesn\'t know, sends nothing and is named', async () => {
  const w = await liveWorld({}), px = await world('projectx', () => {});
  try {
    for (const [more, says] of [[{ stop: 65000 }, /stop_loss/], [{ type: 'limit', limit: 66000, stop: 65000 }, /stop_loss/], [{ type: 'market', limit: 60000 }, /type limit/], [{ stopLoss: 65000 }, /no field called stopLoss/], [{ take_profits: 70000 }, /no field called take_profits/], [{ limit: 0 }, /limit price/], [{ qty: 0.0001 }, /not both/]])
      assert.match((await w.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 50, ...more })).out, says, JSON.stringify(more));
    assert.equal(w.srv.log.length, 0);
    assert.match((await px.run('trade_order', { symbol: 'NQ', side: 'buy', qty: 1, stop: 20990 })).out, /stop_loss/); assert.equal(px.srv.log.length, 0);
    assert.match((await w.run('trade_close', { symbol: 'BTCUSDT', qty: 0.001 })).out, /no field called qty.*still open/); assert.equal(w.srv.log.length, 0);
  } finally { w.srv.close(); px.srv.close(); }
});

test('R26-R3: an order far over its limit doesn\'t pass on one wrong price', async () => {
  const w = await liveWorld({});
  try {
    assert.match((await w.run('trade_order', { symbol: 'BTCUSDT', side: 'sell', type: 'limit', limit: 50, qty: 1 })).out, /at most \$100/);
    assert.match((await w.run('trade_order', { symbol: 'BTCUSDT', side: 'sell', type: 'limit', limit: 50, qty: 0.0005 })).need, /couldn't confirm the current price/);
  } finally { w.srv.close(); }
  const o = await liveWorld({}, (p, j) => { if (p.endsWith('/tickers')) j.result.list[0].ask1Price = '0.67'; });
  try { const r = await o.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 50 }); assert.match(r.need, /BUY 0\.0007/); assert.equal(o.srv.log.length, 0); } finally { o.srv.close(); }
});

test('R26-R5: a close goes through without a price, without the account\'s numbers and without the disk; and if it can\'t, he is told', async () => {
  const noPrice = (p, j) => { if (p.endsWith('/tickers')) j.result.list = []; };
  let w = await world('bybit', noPrice);
  try { assert.match((await w.run('trade_close', { symbol: 'BTCUSDT' })).out, /^Sent/); assert.equal(w.srv.log.length, 1); assert.match((await w.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 50 })).out, /No price/); assert.equal(w.srv.log.length, 1); } finally { w.srv.close(); }
  const px = await world('projectx', (p, j) => { if (p.endsWith('/retrieveBars')) j.bars = []; if (p.endsWith('/Position/searchOpen')) j.positions = [{ id: 1, accountId: 465, contractId: 'CON.F.US.ENQ.Z26', type: 1, size: 1 }]; });
  try { assert.match((await px.run('trade_close', { symbol: 'NQ' })).out, /^Sent/); assert.equal(px.srv.log.at(-1).close, 'CON.F.US.ENQ.Z26'); } finally { px.srv.close(); }
  w = await liveWorld(null, noPrice);
  try { const r = await w.run('trade_close', { symbol: 'BTCUSDT' }); assert.match(r.need, /an unknown amount/); assert.equal(w.srv.log.length, 0, 'LIVE asks'); assert.match((await w.tr.run('trade_close', {}, { ticket: r.ticket })).out, /^Sent/); } finally { w.srv.close(); }
  w = await world('bybit', () => {}); w.full = true;
  try { assert.match((await w.run('trade_close', { symbol: 'BTCUSDT' })).out, /^Sent/); assert.equal(w.srv.log.length, 1); assert.match((await w.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 50 })).out, /^Error/); assert.equal(w.srv.log.length, 1); } finally { w.srv.close(); }
  for (const f of [(p, j) => { if (p.endsWith('/wallet-balance')) j.retCode = 10016; }, (p, j) => { if (p.endsWith('/order/create')) j.retCode = 170131; }, coin((c) => { c.walletBalance = '0.0000001'; })]) {
    w = await world('bybit', f); try { const r = (await w.run('trade_close', { symbol: 'BTCUSDT' })).out; assert.match(r, /still open/, r); assert.equal(r.match(/still open/g).length, 1); } finally { w.srv.close(); }
  }
});

test('R26-R7: closing never sells more than is held, and finds a holding its broker values at 0', async () => {
  for (const locked of ['-5', 'x', '1,000']) { const w = await world('bybit', coin((c) => { c.locked = locked; })); try { assert.match((await w.run('trade_close', { symbol: 'BTCUSDT' })).out, /can't be read.*still open/); assert.equal(w.srv.log.length, 0); } finally { w.srv.close(); } }
  const w = await world('bybit', coin((c) => { c.usdValue = '0'; }));
  try { assert.match((await w.run('trade_close', { symbol: 'BTCUSDT' })).out, /^Sent/); assert.equal(w.srv.log[0].qty, '0.002000'); } finally { w.srv.close(); }
});

test('R26-R8: what he changes while the broker is answering counts', async () => {
  const buy = { symbol: 'BTCUSDT', side: 'buy', notional: 50 };
  for (const [change, says] of [[(d) => { d.accounts[0] = { ...d.accounts[0], limits: { maxOrderUsd: 10 }, updatedAt: 2 }; }, /were changed/], [(d) => { d.accounts = []; }, /were changed/], [(d) => { d.killed = true; }, /stopped/]]) {
    let w; w = await world('bybit', (p) => { if (p.endsWith('/wallet-balance')) change(w.data()); });
    try { assert.match((await w.run('trade_order', buy)).out, says); assert.equal(w.srv.log.length, 0); } finally { w.srv.close(); }
  }
});

test('R26-R9: the last look before sending: a number the rules let through by mistake never reaches a broker', async () => {
  const real = T.check, w = await world('bybit', () => {});
  try {
    for (const bad of [{ qty: 'Infinity' }, { qty: '1e+21' }, { qty: '0' }, { type: 'limit', price: null }, { stopLoss: 'NaN' }]) {
      T.check = (...x) => { const v = real(...x); return { ...v, order: { ...v.order, ...bad } }; };
      const r = await w.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 50 }); assert.match(r.out, /nothing was sent/, JSON.stringify(bad)); assert.equal(w.srv.log.length, 0);
    }
  } finally { T.check = real; w.srv.close(); }
});

test('R26-R9, R10: an equity that is absurd or 0 never starts the day, nor stays as its start', async () => {
  let v = '1e306'; const w = await world('bybit', coin((c, a) => { a.totalEquity = v; })), day = () => w.data().days.a1.dayStartEquity;
  try { for (v of ['1e306', '0', '-3']) { await w.run('trade_account', {}); assert.equal(day(), null, v); } v = '900'; await w.run('trade_account', {}); assert.equal(day(), 900);
    w.data().days.a1.dayStartEquity = 1e306; await w.run('trade_account', {}); assert.equal(day(), 900); } finally { w.srv.close(); }
});

test('R26-R13: an answer without its list is said to be incomplete, for closing, stopping and new orders alike', async () => {
  const gone = [['bybit', '/wallet-balance', (j) => { delete j.result.list; }], ['bybit', '/wallet-balance', (j) => { delete j.result.list[0].coin; }], ['projectx', '/Position/searchOpen', (j) => { delete j.positions; }], ['projectx', '/Order/searchOpen', (j) => { j.orders = null; }]];
  for (const [broker, path, f] of gone) {
    const w = await world(broker, (p, j) => { if (p.endsWith(path)) f(j); }), symbol = broker === 'bybit' ? 'BTCUSDT' : 'NQ';
    try {
      const c = (await w.run('trade_close', { symbol })).out; assert.match(c, /incomplete answer.*still open/, c); assert.doesNotMatch(c, /no open position/);
      assert.match((await w.run('trade_order', { symbol, side: 'buy', ...(broker === 'bybit' ? { notional: 50 } : { qty: 1, stop_loss: 20990 }) })).out, /incomplete answer/);
      assert.match((await w.run('trade_stop_all', {})).warn, /couldn't be cancelled.*incomplete/); assert.equal(w.srv.log.length, 0);
    } finally { w.srv.close(); }
  }
});
