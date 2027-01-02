// Writes tools/trade-number-fixtures.json from desktop/traderules.js: how a number from a broker or the AI is read, rounding
// at the edges, the last look before an order goes out, and orders with absurd numbers in them (R26). The phone
// (TradeRules.kt) and the Rust core (trade.rs) must give the same answers. The random cases come from a fixed seed.
// Run after changing traderules.js on purpose: node test/make-trade-number-fixtures.mjs
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { wild, guards } from './tradenumbers.mjs';
const T = createRequire(import.meta.url)('../traderules.js');

const spot = { tickSize: '0.01', qtyStep: '0.000001', minQty: '0.000048', minNotional: '1', pointValue: 1, base: 'BTC', quote: 'USDT' };
const fut = { tickSize: '0.25', qtyStep: '1', minQty: '1', pointValue: 20, futures: true, quote: 'USD' };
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
  ['closing a real position of a very cheap coin', { symbol: 'PEPEUSDT', side: 'sell', qty: 123456789012.34, closing: true }, { tickSize: '0.0000000001', qtyStep: '0.1', minQty: '1', base: 'PEPE', quote: 'USDT' }, { bid: 1.234e-5, ask: 1.235e-5, last: 1.234e-5 }, paper],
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
  // R26-R2: a price in a field the order doesn't use
  ['a stop price on a market order (a stop loss meant)', { ...nq, stopLoss: undefined, stop: 20990 }, fut, futMarket, paper],
  ['a stop price on a LIVE market order inside a plan', { ...buy, stop: 65000 }, spot, market, live, state, plan],
  ['a stop price on a limit order', { ...lim, stopLoss: undefined, stop: 65000 }, spot, market, paper],
  ['a limit price on a market order', { ...buy, type: 'market', limit: 60000 }, spot, market, paper],
  ['a limit price on a stop entry', { ...nq, type: 'stop', stop: 21010, limit: 21000 }, fut, futMarket, paper],
  ['a limit price of 0 without a type', { ...buy, type: 'limit', limit: 0 }, spot, market, paper],
  ['a size and an amount', { ...buy, qty: 0.0005 }, spot, market, paper],
  ['no symbol', { ...buy, symbol: '' }, spot, market, paper], ['a type of 0', { ...buy, type: 0 }, spot, market, paper],
  // R26-R3: the size is judged by the dearest price, and LIVE asks when the prices can't be trusted
  ['a sell limit far below the market is worth what the market pays', { symbol: 'BTCUSDT', side: 'sell', type: 'limit', limit: 50, qty: 1 }, spot, market, live, state, plan],
  ['a small sell limit far below the market asks', { symbol: 'BTCUSDT', side: 'sell', type: 'limit', limit: 50, qty: 0.0005 }, spot, market, live, state, plan],
  ['an asking price far below the last one', buy, spot, { bid: 0.66, ask: 0.67, last: 67000 }, live, state, plan],
  ['the last price far below the others', buy, spot, { bid: 67000, ask: 67001, last: 0.67 }, live, { ...state, standing }, plan],
  ['a buy limit a little below the market counts at its limit', { ...lim, qty: 0.0009, stopLoss: undefined }, spot, market, live, state, plan],
  ['a buy limit far below the market asks', { ...lim, limit: 50000, stopLoss: undefined }, spot, market, live, state, plan],
  ['only one price, inside a plan', buy, spot, { ask: 67000 }, live, state, plan],
  ['a limit order with no market price, inside a plan', lim, spot, {}, live, state, plan],
  ['a bid that can\'t be read, inside a plan', buy, spot, { ...market, bid: 'x' }, live, state, plan],
  ['a limit order inside a plan', lim, spot, market, live, state, plan],
  ['closing a position when the prices are far apart', sell, spot, { ...market, last: 1 }, paper],
  // R26-R4: a contract, a price step and a risk that can't be real
  ['LIVE: a point value that hides a loss of $20,000', { ...nq, stopLoss: 20000 }, { ...fut, pointValue: 4e-9 }, futMarket, live, { ...state, standing }],
  ['a contract worth less than $100', nq, { ...fut, pointValue: 0.001 }, futMarket, paper],
  ['a price step worth less than a cent', nq, { ...fut, tickSize: '0.00001', pointValue: 20 }, futMarket, paper],
  ['closing a contract whose size can\'t be right', { symbol: 'NQZ6', side: 'sell', qty: 1, closing: true }, { ...fut, pointValue: 4e-9 }, futMarket, paper],
  ['a price step that would move the limit', { ...lim, stopLoss: undefined }, { ...spot, tickSize: '100000' }, market, paper],
  ['a price step that would move the stop loss', { ...lim, stopLoss: 64000 }, { ...spot, tickSize: '6600' }, market, paper],
  ['the value is worked out from the price that is sent', { ...lim, limit: 66000.4, qty: 0.001, stopLoss: undefined }, { ...spot, tickSize: '1' }, market, paper],
  ['a risk under a cent is said as that', { ...lim, limit: 0.0002, qty: 10000, stopLoss: 0.0001999 }, { tickSize: '0.0000001', qtyStep: '1', minQty: '1', minNotional: '1', pointValue: 1, base: 'BTC', quote: 'USDT' }, { bid: 0.0002, ask: 0.0002001, last: 0.0002 }, paper],
  // R26-R10: a day that started at 0
  ['LIVE: a day that started at 0 hides today\'s loss', buy, spot, market, live, { ...state, dayStartEquity: 0 }, plan],
  ['pre-approved limits without the time', buy, spot, market, live, { ...state, now: undefined, standing }],
  // what it is priced in (LIVE-R1): only what the broker itself says is priced in dollars can be opened or added to
  ...[...['USDT', 'USDC', 'USD', 'BUSD', 'FDUSD', 'TUSD', 'DAI', 'BTC', 'EUR', 'USDE', 'usdt', '', ' USDT'].map((q) => [`quote "${q}"`, { base: 'ETH', quote: q }, 'ETH' + q]),
    ['no word on the currency', {}, 'ETHUSDT'], ['a currency that is null', { base: 'ETH', quote: null }, 'ETHUSDT'], ['a currency that is a number', { base: 'ETH', quote: 1 }, 'ETHUSDT'], ['a currency that is a list', { base: 'ETH', quote: ['USDT'] }, 'ETHUSDT'],
    ['no word on the coin', { quote: 'USDT' }, 'ETHUSDT'], ['an empty coin', { base: '', quote: 'USDT' }, 'USDT'], ['a name that says another currency', { base: 'ETH', quote: 'USDT' }, 'ETHBTC'], ['a name that says another coin', { base: 'BTC', quote: 'USDT' }, 'ETHUSDT'],
  ].flatMap(([what, of, symbol]) => {
    const pair = { tickSize: '0.01', qtyStep: '0.0001', minQty: '0.0001', minNotional: '0.0001', pointValue: 1, ...of }, mk = { bid: 10, ask: 10, last: 10 }, all = { ...plan, symbols: [] }, eth = { ...standing, symbols: ['ETH'] };
    return [[`${what}: PAPER buy`, { symbol, side: 'buy', qty: 1 }, pair, mk, paper], [`${what}: LIVE buy, a plan for everything`, { symbol, side: 'buy', qty: 1 }, pair, mk, live, state, all],
      [`${what}: LIVE buy, limits for ETH`, { symbol, side: 'buy', qty: 1 }, pair, mk, live, { ...state, standing: eth }], [`${what}: LIVE sell, with a stop`, { symbol, side: 'sell', type: 'limit', limit: 10, qty: 1, stopLoss: 11 }, pair, mk, live, state, all],
      [`${what}: closing, PAPER`, { symbol, side: 'sell', qty: 1, closing: true }, pair, mk, paper], [`${what}: closing, LIVE, a plan for everything`, { symbol, side: 'sell', qty: 1, closing: true }, pair, mk, live, { ...state, standing: eth }, all]];
  }),
  ...[['a contract in no known currency', undefined], ['a contract in yen', 'JPY'], ['a contract in dollars', 'USD']].flatMap(([what, quote]) => { const c = { ...fut, quote }, p = { ...plan, maxContracts: 2 };
    return [[`${what}: PAPER`, nq, c, futMarket, paper], [`${what}: LIVE, a plan`, { ...nq, stopLoss: 20999.5 }, c, futMarket, live, state, p], [`${what}: closing, PAPER`, { symbol: 'NQZ6', side: 'sell', qty: 1, closing: true }, c, futMarket, paper], [`${what}: closing, LIVE, a plan`, { symbol: 'NQZ6', side: 'sell', qty: 1, closing: true }, c, futMarket, live, { ...state, standing }, p]]; }),
].map(([name, order, inst, mk, account, st = state, pl = null]) => ({ name, order, inst, market: mk, account, state: st, plan: pl }));
const written = cases.length;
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
  // what the AI put in trade_order (R26-R2) and trade_plan (R26-R1), and what a day starts from (R26-R10)
  asked: [{ symbol: 'NQ', side: 'buy', qty: 1, stop_loss: 20990 }, { symbol: 'NQ', side: 'buy', qty: 1, stopLoss: 20990 }, { symbol: 'NQ', side: 'buy', qty: 1, sl: 1, StopLoss: 2 }, { symbol: 'NQ', side: 'buy', qty: 1, stopLoss: null, tp: '' }, { symbol: 'NQ', side: 'buy', qty: 1, reduce_only: false },
    { symbol: 'NQ', side: 'buy', qty: 1, limit: 0 }, { symbol: 'NQ', side: 'buy', qty: 1, limit: 20990 }, { symbol: 'NQ', side: 'buy', qty: 1, type: 'market', limit: 20990 }, { symbol: 'NQ', side: 'buy', qty: 1, type: '', stop: 20990 }, { symbol: 'NQ', side: 'buy', type: 0, qty: null, notional: '' },
    { symbol: 'NQ', qty: 1 }, { side: 'buy', qty: 1 }, { symbol: '', side: 'buy', qty: 1 }, { symbol: ' ', side: 'buy' }, { symbol: 5, side: 'buy' }, { symbol: ['NQ'], side: 'buy' }, { account: 'x', symbol: 'BTCUSDT', side: 'sell', type: 'limit', limit: '1', notional: 5, take_profit: 2, stop_loss: '65,000' }, {}]
    .map((args) => ({ args, ...T.askedOrder(args) })),
  closes: [{ symbol: 'NQ' }, { symbol: 'NQ', account: 'x', qty: null }, { symbol: 'NQ', qty: 1 }, { symbol: 'NQ', portion: 'half', all: true }].map((args) => ({ args, error: T.unknownArgs('trade_close', args) })),
  plans: [{}, { sides: ['buy'] }, { sides: ['Buy'] }, { sides: [' SELL ', 'sell'] }, { sides: ['buy', 'sell'] }, { sides: [] }, { sides: null }, { sides: '' }, { sides: 'buy' }, { sides: ['long'] }, { sides: ['buy', 5] }, { sides: ['buy', ''] }, { sides: {} }, { side: 'buy' }, { summary: '' }, { summary: ['x'] },
    { symbols: ['btcusdt', ' ETH '] }, { symbols: ['BTC', 'btc'] }, { symbols: 'BTC' }, { symbols: 'BTC, ETH' }, { symbols: [5] }, { symbols: [null] }, { symbols: true }, { symbols: Array.from({ length: 11 }, (_, i) => 'S' + i) }, { symbol: 'BTC' },
    { max_orders: 2.9, max_contracts: 1.9, max_order_usd: 20.5, hours: 1.25 }, { max_orders: 50, max_contracts: 50, max_order_usd: 5000, hours: 1000 }, { max_orders: 0.5, max_contracts: 0.5, hours: 0.1 }, { max_orders: '2', max_order_usd: '1,000' }, { hours: 'soon' }, { max_order_usd: 0 },
    { account: { ...live, limits: { ...live.limits, maxOrderUsd: 'x' } } }].map(({ account = live, ...more }) => { const args = { summary: 'Buy dips.', ...more }, r = T.planOf(args, account, 1000); return { args, account, ...r, ...(r.plan ? { text: T.planText(r.plan, 'LIVE · Bybit', 1000) } : {}) }; }),
  // which position he means (R26-R13)
  held: [[{ symbol: 'BTCUSDT' }, { symbol: 'WBTCUSDT' }, { symbol: 'ETHUSDT' }], [{ symbol: 'NQH7', contractId: 'CON.F.US.ENQ.H27' }, { symbol: 'MNQH7', contractId: 'CON.F.US.MNQ.H27' }], [{ symbol: 'NQH7', contractId: 'CON.F.US.ENQ.H27' }, { symbol: 'NQZ6', contractId: 'CON.F.US.ENQ.Z26' }, { symbol: 'ESZ26', contractId: 'CON.F.US.EP.Z26' }], []]
    .flatMap((held) => ['BTC', 'btc/usdt', ' BTCUSDT ', 'BTC-USD', 'BTCUSDC', 'BT', 'USDT', 'NQ', '/NQ', 'mnq', 'NQZ6', 'nqh7', 'NQZ', 'ES', 'N', 'con.f.us.enq.z26', 'CON.F.US.ENQ.M27', '', ' ', '/', null].map((asked) => ({ asked, held, out: T.heldMatch(asked, held) }))),
  days: [[{}, 1000], [{}, 0], [{}, null], [{}, -5], [{}, '1e309'], [{}, '950.5'], [{ day: 'd', dayStartEquity: 940, ordersToday: 2 }, 1000], [{ day: 'd', dayStartEquity: 0, ordersToday: 2 }, 1000], [{ day: 'd', dayStartEquity: null, ordersToday: 1 }, 0], [{ day: 'd', dayStartEquity: 1e306 }, 900], [{ day: 'c', dayStartEquity: 940, ordersToday: 2 }, 0], [{ day: 'c', dayStartEquity: 940, ordersToday: 2 }, 930]]
    .map(([s, equity]) => ({ state: s, equity, out: T.rollDay(s, 'd', equity) })),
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
for (const c of out.cases.slice(0, written)) console.log(c.name.padEnd(75), JSON.stringify(c.expect.ok ? { ok: true, qty: c.expect.order.qty, asks: c.expect.needsApproval } : c.expect.codes));
console.log('random:', out.cases.length - written, 'ok', out.cases.slice(written).filter((c) => c.expect.ok).length);
