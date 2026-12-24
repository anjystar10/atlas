// Writes tools/trade-number-fixtures.json from desktop/traderules.js: how a number from a broker or the AI is read, rounding
// at the edges, the last look before an order goes out, and orders with absurd numbers in them (R26). The phone
// (TradeRules.kt) and the Rust core (trade.rs) must give the same answers. The random cases come from a fixed seed.
// Run after changing traderules.js on purpose: node test/make-trade-number-fixtures.mjs
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { wild, guards } from './tradenumbers.mjs';
const T = createRequire(import.meta.url)('../traderules.js');

const spot = { tickSize: '0.01', qtyStep: '0.000001', minQty: '0.000048', minNotional: '1', pointValue: 1 };
const fut = { tickSize: '0.25', qtyStep: '1', minQty: '1', pointValue: 20, futures: true };
const market = { bid: 67000.1, ask: 67000.2, last: 67000.15 }, futMarket = { bid: 21000, ask: 21000.25, last: 21000 };
const live = { id: 'a2', name: 'Bybit', broker: 'bybit', mode: 'live', limits: { maxOrderUsd: 100, maxDailyLossUsd: 30, maxOpenPositions: 2, maxOrdersPerDay: 2, allowDerivatives: true } };
const paper = { id: 'a1', name: 'Bybit demo', broker: 'bybit', mode: 'paper' };
const state = { killed: false, day: '2026-11-12', dayStartEquity: 1000, equity: 1000, ordersToday: 0, openSymbols: [], minuteOfDay: 600, isoDay: 4, now: 1000 };
const plan = { accountId: 'a2', confirmed: true, maxOrders: 3, used: 0, maxOrderUsd: 60, maxContracts: 2, symbols: [], sides: [], expiresAt: 5000 };
const standing = { accountId: 'a2', enabled: true, maxOrderUsd: 60, maxContracts: 2, maxDailyLossUsd: 60, symbols: ['BTC', 'NQ'], expiresAt: 5000 };
const buy = { symbol: 'BTCUSDT', side: 'buy', notional: 50 }, sell = { symbol: 'BTCUSDT', side: 'sell', qty: 0.002, closing: true };
const lim = { symbol: 'BTCUSDT', side: 'buy', type: 'limit', limit: 66000, qty: 0.0005, stopLoss: 65000 };
const nq = { symbol: 'NQZ6', side: 'buy', qty: 1, stopLoss: 20990 };

const cases = [
  ['the case a random test found: closing an absurd holding', { ...sell, qty: 1e306 }, spot, market, paper],
  ['closing an absurd holding, LIVE, pre-approved', { ...sell, qty: 1e306 }, spot, market, live, { ...state, standing }],
  ['closing an absurd number of contracts', { symbol: 'NQZ6', side: 'sell', qty: 1e306, closing: true }, fut, futMarket, paper],
  ['closing more lots than can be counted', { ...sell, qty: 9e14 }, spot, market, paper],
  ['closing a holding that is text', { ...sell, qty: '1,000' }, spot, market, paper],
  ['closing a holding that is missing', { ...sell, qty: null }, spot, market, paper],
  ['closing a holding below 0', { ...sell, qty: -1 }, spot, market, paper],
  ['closing when everything is held by open orders', { ...sell, qty: 0 }, spot, market, paper],
  ['closing with a lot size that can\'t be read', sell, { ...spot, qtyStep: 'x' }, market, paper],
  ['closing a real position', sell, spot, market, paper],
  ['closing a real position of a very cheap coin', { symbol: 'PEPEUSDT', side: 'sell', qty: 123456789012.34, closing: true }, { tickSize: '0.0000000001', qtyStep: '0.1', minQty: '1' }, { bid: 1.234e-5, ask: 1.235e-5, last: 1.234e-5 }, paper],
  ['closing a real position with everything else unreadable', sell, { tickSize: 'x', qtyStep: '0.000001', minQty: '1e309', minNotional: 'NaN', pointValue: 1e306 }, { bid: '1e309', ask: 'x', last: -1 }, { ...live, limits: { maxOrderUsd: 'x', maxOpenPositions: null } }, { ...state, equity: '1e309', dayStartEquity: 1e306, ordersToday: 'x' }],
  ['closing a real position when the smallest order is absurd', sell, { ...spot, minQty: 1e300, minNotional: '1e306' }, market, paper],
  ['a buy when the smallest order is absurd', buy, { ...spot, minQty: 1e300 }, market, paper],
  ['closing a real position without a price: LIVE still asks', sell, spot, {}, live, { ...state, standing }, plan],
  ['a buy when the price is absurd', { ...buy, notional: undefined, qty: 0.001 }, spot, { ask: '1e309', last: 67000 }, paper],
  ['a buy when the asking price is below 0', buy, spot, { ask: -5, last: 67000 }, paper],
  ['a buy with no asking price uses the last one', buy, spot, { ask: 0, last: 67000 }, paper],
  ['a buy at an almost-zero price', buy, spot, { ask: 5e-324, last: 5e-324 }, paper],
  ['dollars as text with a comma', { ...buy, notional: '1,000' }, spot, market, paper],
  ['a size in hexadecimal', { ...buy, notional: undefined, qty: '0x10' }, spot, market, paper],
  ['a size that is true', { ...buy, notional: undefined, qty: true }, spot, market, paper],
  ['a size that is a list', { ...buy, notional: undefined, qty: [1] }, spot, market, paper],
  ['a lot size of 0', buy, { ...spot, qtyStep: '0' }, market, paper],
  ['no lot size', buy, { ...spot, qtyStep: undefined }, market, paper],
  ['a smallest order that can\'t be read', buy, { ...spot, minQty: 'NaN' }, market, paper],
  ['a smallest value that can\'t be read', buy, { ...spot, minNotional: '1e309' }, market, paper],
  ['a stop loss that can\'t be read never goes out without it', { ...lim, stopLoss: '65,000' }, spot, market, paper],
  ['a stop loss below 0', { ...lim, stopLoss: -1 }, spot, market, paper],
  ['a stop loss that rounds to 0', { ...lim, stopLoss: 0.001 }, spot, market, paper],
  ['a take profit that can\'t be read', { ...lim, takeProfit: '0x20000' }, spot, market, paper],
  ['a limit order whose price step can\'t be read', lim, { ...spot, tickSize: 'x' }, market, paper],
  ['a limit order whose price step is absurd', lim, { ...spot, tickSize: '1e306' }, market, paper],
  ['a price step written with an exponent', { symbol: '6JZ6', side: 'buy', type: 'limit', limit: 0.0067123, qty: 1, stopLoss: 0.0067 }, { ...fut, tickSize: '5e-7', pointValue: 12500000 }, { ask: 0.0068, last: 0.0068 }, paper],
  ['a point value so small that no loss would count', nq, { ...fut, pointValue: 1e-300 }, futMarket, paper],
  ['a point value that is absurd', nq, { ...fut, pointValue: 1e300 }, futMarket, paper],
  ['an account limit that is absurd', buy, spot, market, { ...paper, limits: { maxOrderUsd: 1e300 } }],
  ['LIVE: an equity that is absurd would hide today\'s loss', buy, spot, market, live, { ...state, equity: 1e306 }, plan],
  ['PAPER: an equity that is absurd', buy, spot, market, paper, { ...state, equity: '1e309' }],
  ['PAPER: no equity', buy, spot, market, paper, { ...state, equity: null }],
  ['a debt is a real equity', buy, spot, market, paper, { ...state, dayStartEquity: -100, equity: -120 }],
  ['today\'s number of trades can\'t be read', buy, spot, market, paper, { ...state, ordersToday: 'x' }],
  ['today\'s number of trades is below 0', buy, spot, market, paper, { ...state, ordersToday: -5 }],
  ['a plan whose size can\'t be read covers nothing', buy, spot, market, live, state, { ...plan, maxOrderUsd: 'x' }],
  ['a plan whose count can\'t be read covers nothing', buy, spot, market, live, state, { ...plan, used: 'x' }],
  ['a plan whose end can\'t be read covers nothing', buy, spot, market, live, state, { ...plan, expiresAt: 'soon' }],
  ['a plan whose size is in hexadecimal covers nothing', buy, spot, market, live, state, { ...plan, maxOrderUsd: '0x64' }],
  ['pre-approved limits', buy, spot, market, live, { ...state, dayStartEquity: 1000, standing }],
  ['pre-approved limits that can\'t be read cover nothing', buy, spot, market, live, { ...state, standing: { ...standing, maxDailyLossUsd: '1e309' } }],
].map(([name, order, inst, mk, account, st = state, pl = null]) => ({ name, order, inst, market: mk, account, state: st, plan: pl }));
for (const c of wild(300, 20261224)) cases.push(c);

const cents = (x) => (x == null || !Number.isFinite(x) ? null : Math.round(x * 100) / 100);
const clean = (x) => JSON.parse(JSON.stringify(x));
const out = {
  note: 'Made from desktop/traderules.js by desktop/test/make-trade-number-fixtures.mjs. The phone (TradeRules.kt) and the Rust core (trade.rs) must give the same answers. null in "numbers": it is not a number that can be used.',
  numbers: ['0.5', '5', ' 5 ', '+5', '-3', '5.', '.5', '1e-8', '5E+3', '007', '1e309', '-1e309', '1e99999999999', '1e-400', 'NaN', 'Infinity', 'inf', '0x10', '0b1', '0o7', '1,000', '1 000', '1_000', '1.2.3', '--5', '.', '', ' ', 'e5', '5e', '5d', '5f', '0x1p3', '٣', '５', '\t5', '5\n', 0, -0.5, 1e306, true, false, null, [], [5], {}]
    .map((v) => { const x = T.numberOf(v); return { v, out: Number.isNaN(x) ? null : Object.is(x, -0) ? 0 : x, usable: T.usable(x), sane: T.sane(x) }; }),
  rounding: [['1e306', '0.001'], [1e306, '1'], ['0.3', '0'], ['0.3', '-1'], ['0.3', 'x'], ['0.3', '0x1'], ['0.3', '1e309'], ['0.3', '1e-300'], ['0.0067123', '5e-7'], ['1.5', '5E-1'], ['12.5', '1e1'], ['9e14', '0.001'], ['1e13', '1'], ['10000000000001', '1'], ['123456789012.34', '0.1'], ['NaN', '1'], ['1,000', '1'], ['5', ' 0.5 '], [1e-300, '0.01'], ['-2.5', '1']]
    .map(([value, step]) => ({ value, step, floor: T.floorTo(value, step), round: T.roundTo(value, step) })),
  guards: guards(150, 7).map(([order, positions]) => ({ order: clean(order), positions: clean(positions), out: T.guardOf(clean(order), clean(positions)) })),
  sendable: [{ type: 'market', qty: '0.5' }, { type: 'market', qty: 'Infinity' }, { type: 'market', qty: '1e+21' }, { type: 'market', qty: '0' }, { type: 'market', qty: '0.000' }, { type: 'market', qty: '-1' }, { type: 'market', qty: 1 }, { type: 'market' }, { type: 'market', qty: '9999999999999999' },
    { type: 'limit', qty: '1', price: '5.25' }, { type: 'limit', qty: '1', price: null }, { type: 'limit', qty: '1', price: 'NaN' }, { type: 'stop', qty: '1', stop: '5' }, { type: 'stop', qty: '1' }, { type: 'market', qty: '1', stopLoss: '4', refPrice: 5 }, { type: 'market', qty: '1', stopLoss: '4' },
    { type: 'market', qty: '1', stopLoss: '4', refPrice: 1e306 }, { type: 'market', qty: '1', takeProfit: 'x', refPrice: 5 }, { type: 'market', qty: '1', takeProfit: '9', refPrice: '5' }].map((o) => ({ o, out: T.sendable(o) })),
  cases: cases.map((c) => {
    const r = T.check(clean(c.order), clean(c.inst), clean(c.market), clean(c.account), clean(c.state), clean(c.plan));
    return { ...c, expect: r.ok ? { ok: true, order: r.order, needsApproval: r.needsApproval, coveredByPlan: r.coveredByPlan, coveredByLimits: r.coveredByLimits, estUsd: cents(r.estUsd), worstCaseUsd: cents(r.worstCaseUsd), summary: r.summary } : { ok: false, codes: r.reasons.map((x) => x.code) } };
  }),
};
const rows = (a) => '[\n' + a.map((x) => '  ' + JSON.stringify(x)).join(',\n') + '\n ]';
fs.writeFileSync(new URL('../../tools/trade-number-fixtures.json', import.meta.url), '{\n' + Object.entries(out).map(([k, v]) => ` ${JSON.stringify(k)}: ${Array.isArray(v) ? rows(v) : JSON.stringify(v)}`).join(',\n') + '\n}\n');
for (const c of out.cases.slice(0, 49)) console.log(c.name.padEnd(75), JSON.stringify(c.expect.ok ? { ok: true, qty: c.expect.order.qty, asks: c.expect.needsApproval } : c.expect.codes));
console.log('random:', out.cases.length - 49, 'ok', out.cases.slice(49).filter((c) => c.expect.ok).length);
