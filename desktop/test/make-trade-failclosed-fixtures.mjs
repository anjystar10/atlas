// Writes the "fail closed: …" cases of tools/trade-fixtures.json from desktop/traderules.js: a point value, account
// limit, size, price or order value the risk engine can't read refuses the order (or, for a closing order, never lets
// it go without the user's tap). The phone (TradeRules.kt) and the Rust core (trade.rs) must give the same answers.
// Run after changing traderules.js on purpose: node test/make-trade-failclosed-fixtures.mjs
import fs from 'node:fs';
import { createRequire } from 'node:module';
const T = createRequire(import.meta.url)('../traderules.js');

const spot = { tickSize: '0.01', qtyStep: '0.000001', minQty: '0.000048', minNotional: '1', pointValue: 1, base: 'BTC', quote: 'USDT' };
const fut = { tickSize: '0.25', qtyStep: '1', minQty: '1', pointValue: 20, futures: true, quote: 'USD' };
const market = { bid: 67000.1, ask: 67000.2, last: 67000.15 };
const futMarket = { bid: 21000, ask: 21000.25, last: 21000 };
const live = { id: 'a2', name: 'Bybit', broker: 'bybit', mode: 'live', limits: { maxOrderUsd: 100, maxDailyLossUsd: 30, maxOpenPositions: 2, maxOrdersPerDay: 2, allowDerivatives: true } };
const paper = { id: 'a1', name: 'Bybit demo', broker: 'bybit', mode: 'paper' };
const state = { killed: false, day: '2026-11-12', dayStartEquity: 1000, equity: 1000, ordersToday: 0, openSymbols: [], minuteOfDay: 600, isoDay: 4, now: 1000 };
const plan = { accountId: 'a2', confirmed: true, maxOrders: 3, used: 0, maxOrderUsd: 60, maxContracts: 2, symbols: [], sides: [] };
const standing = { accountId: 'a2', enabled: true, maxOrderUsd: 60, maxContracts: 2, maxDailyLossUsd: 30, symbols: ['BTC', 'NQ'], expiresAt: 5000 };
const buy = { symbol: 'BTCUSDT', side: 'buy', notional: 50 };
const withLimits = (acct, limits) => ({ ...acct, limits: { ...(acct.limits || {}), ...limits } });

const cases = [
  ['a LIVE order a plan would cover, point value a word', buy, { ...spot, pointValue: 'x' }, market, live, state, plan],
  ['a LIVE order a plan would cover, point value negative', buy, { ...spot, pointValue: -1 }, market, live, state, plan],
  ['a LIVE futures order, point value 0', { symbol: 'NQZ6', side: 'buy', qty: 1, stopLoss: 20990 }, { ...fut, pointValue: 0 }, futMarket, live, state, plan],
  ['paper, point value a number as text', buy, { ...spot, pointValue: '1' }, market, paper, state, null],
  ['no point value is spot (1)', buy, { ...spot, pointValue: null }, market, paper, state, null],
  ['a LIVE limit that is a word', buy, spot, market, withLimits(live, { maxOrderUsd: 'abc' }), state, plan],
  ['a LIVE limit that is null', buy, spot, market, withLimits(live, { maxOrderUsd: null, maxOpenPositions: null }), state, plan],
  ['a LIVE futures contract limit below 0', { symbol: 'NQZ6', side: 'buy', qty: 1, stopLoss: 20990 }, fut, futMarket, withLimits(live, { maxContracts: -1 }), state, plan],
  ['a limit as text, even a number', buy, spot, market, withLimits(paper, { maxOpenPositions: '2' }), state, null],
  ['a daily loss limit of 0', buy, spot, market, withLimits(live, { maxDailyLossUsd: 0 }), state, plan],
  ['a trades-per-day limit that is true', { symbol: 'NQZ6', side: 'buy', qty: 1, stopLoss: 20990 }, fut, futMarket, withLimits(paper, { maxOrdersPerDay: true }), state, null],
  ['a LIVE closing order with an unreadable point value is not covered by the plan', { symbol: 'BTCUSDT', side: 'sell', qty: 0.0005, closing: true }, { ...spot, pointValue: 'x' }, market, live, state, plan],
  ['a LIVE closing order with an unreadable point value is not covered by pre-approved limits', { symbol: 'BTCUSDT', side: 'sell', qty: 0.0005, closing: true }, { ...spot, pointValue: 'x' }, market, live, { ...state, standing }, null],
  ['an endless quantity', { symbol: 'BTCUSDT', side: 'buy', qty: '1e400' }, spot, market, paper, state, null],
  ['an endless limit price', { symbol: 'BTCUSDT', side: 'buy', type: 'limit', limit: 'Infinity', qty: 0.001 }, spot, market, paper, state, null],
  ['an order value too big to work out', { symbol: 'NQZ6', side: 'buy', qty: 1e10, stopLoss: 1 }, { ...fut, pointValue: 1e300 }, { bid: 1e300, ask: 1e300, last: 1e300 }, withLimits(paper, { maxContracts: 1e11, maxDailyLossUsd: 1e308 }), state, null],
  ['everything readable: the plan covers it', buy, spot, market, live, state, plan],
];

// recorded to the cent like the other cases; a value that can't be worked out (NaN) is null, as JSON writes it
const cents = (x) => (x == null ? null : Number.isFinite(x) ? Math.round(x * 100) / 100 : null);
const out = cases.map(([name, order, inst, mk, account, st, pl]) => {
  const r = T.check(order, inst, mk, account, st, pl);
  const expect = r.ok
    ? { ok: true, order: r.order, needsApproval: r.needsApproval, worstCaseUsd: cents(r.worstCaseUsd), estUsd: cents(r.estUsd), summary: r.summary }
    : { ok: false, codes: r.reasons.map((x) => x.code) };
  return { name: 'fail closed: ' + name, order, inst, market: mk, account, state: st, plan: pl, expect };
});

const file = new URL('../../tools/trade-fixtures.json', import.meta.url);
const fx = JSON.parse(fs.readFileSync(file, 'utf8'));
fx.cases = fx.cases.filter((c) => !c.name.startsWith('fail closed: ')).concat(out);
fs.writeFileSync(file, JSON.stringify(fx, null, 1) + '\n');
for (const c of out) console.log(c.name.padEnd(100), JSON.stringify(c.expect.ok ? { ok: true, needsApproval: c.expect.needsApproval, estUsd: c.expect.estUsd } : c.expect));
