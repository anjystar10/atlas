// Orders with absurd numbers in any field, from a fixed seed: the same seed always gives the same cases, so a test run can't
// turn red by chance. Used by tradenumbers.test.mjs and make-trade-number-fixtures.mjs (R26).

/** A small seeded random generator (mulberry32). */
export function random(seed) {
  let a = seed >>> 0;
  return () => { a = (a + 0x6D2B79F5) >>> 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}
export const ABSURD = [1e306, -1e306, 1e300, 5e-324, 1e-300, 0, -1, -0.5, '1e309', '-1e309', 'NaN', 'Infinity', '0x10', '1,000', '1 000', '', ' ', 'abc', '--5', '1e400', '5d', true, false, null, [], [5], {}, 1e16, '1e16', 9e14];

export function wild(count, seed) {
  const rnd = random(seed), pick = (a) => a[Math.floor(rnd() * a.length)], out = [];
  for (let i = 0; i < count; i++) {
    const chance = pick([0, 0.03, 0.12, 0.4]);   // from "all real" to "mostly absurd"
    const n = (good) => (rnd() < chance ? pick(ABSURD) : typeof good === 'function' ? good() : good);
    const futures = rnd() < 0.35, live = rnd() < 0.5, closing = rnd() < 0.4;
    const p = futures ? 21000 : 67000, off = (x) => Math.round(p * (1 + x) * 100) / 100, side = pick(['buy', 'sell']), dir = side === 'buy' ? 1 : -1;
    const type = pick(['market', 'market', 'limit', 'stop']);
    const order = { symbol: futures ? 'NQZ6' : 'BTCUSDT', side, type, closing };
    if (!futures && !closing && rnd() < 0.4) order.notional = n(() => pick([50, '40', 900])); else order.qty = n(() => (futures ? pick([1, '1', 2]) : pick([0.0005, '0.001', 0.0123456789, 0.0000001])));
    if (type === 'limit') order.limit = n(() => off(-0.001 * dir)); if (type === 'stop') order.stop = n(() => off(0.001 * dir));
    if (rnd() < 0.5) order.stopLoss = n(() => off(-0.002 * dir)); if (rnd() < 0.3) order.takeProfit = n(() => off(0.004 * dir));
    const inst = futures ? { tickSize: n('0.25'), qtyStep: '1', minQty: n('1'), pointValue: n(() => pick([2, 20])), futures: true, quote: 'USD' }
      : { tickSize: n('0.01'), qtyStep: n('0.000001'), minQty: n('0.000048'), minNotional: n('1'), pointValue: n(1), base: 'BTC', quote: 'USDT' };
    const market = { bid: n(p - 1), ask: n(p + 1), last: n(p) };
    const limits = { maxOrderUsd: n(1000), maxContracts: n(2), maxDailyLossUsd: n(1000), maxOpenPositions: n(5), maxOrdersPerDay: n(20), allowDerivatives: true };
    const account = { id: 'a', name: 'Acct', mode: live ? 'live' : 'paper', limits };
    const state = { killed: false, day: '2026-12-21', dayStartEquity: n(50000), equity: n(49990), ordersToday: n(() => pick([0, 1])), openSymbols: [], minuteOfDay: 600, isoDay: 1, now: 1000 };
    if (rnd() < 0.4) state.standing = { accountId: 'a', enabled: true, symbols: ['BTC', 'NQ'], maxOrderUsd: n(100), maxContracts: n(2), maxDailyLossUsd: n(500), expiresAt: n(5000) };
    const plan = rnd() < 0.4 ? { accountId: 'a', confirmed: true, expiresAt: n(5000), maxOrders: n(5), used: n(0), symbols: [], sides: [], maxOrderUsd: n(100), maxContracts: n(2) } : null;
    out.push({ name: `random ${i}`, order, inst, market, account, state, plan });
  }
  return out;
}

/** Open orders beside positions a broker reported, some of it unreadable: written cases first, then [count] random ones. */
export function guards(count, seed) {
  const rnd = random(seed), pick = (a) => a[Math.floor(rnd() * a.length)];
  const nq = (more = {}) => ({ symbol: 'NQZ6', contractId: 'CON.F.US.ENQ.Z26', size: 1, type: 1, ...more }), order = (side, more = {}) => ({ id: '1', symbol: 'NQZ6', side, type: 'stop', ...more });
  const out = [];
  for (const side of ['sell', 'buy', '']) for (const p of [nq(), nq({ type: 2 }), nq({ size: 0 }), nq({ size: '0' }), nq({ size: 'x' }), nq({ size: '1e309' }), nq({ size: 1e306 }), nq({ size: '1,000' }), nq({ size: null }), nq({ size: undefined }), nq({ size: '' }), nq({ size: 'x', type: 2 }),
    nq({ type: 0 }), nq({ type: 3 }), nq({ type: 'x' }), nq({ type: null }), nq({ size: 'x', type: 'x' }), nq({ size: 0, type: 'x' }), nq({ symbol: 'ESZ6', size: 'x' }), { symbol: 'NQZ6', size: 'x' }]) out.push([order(side), [p]]);
  out.push([order('sell'), [nq({ size: 'x' }), nq()]], [order('sell'), [nq({ size: 0 }), nq({ size: 'x' })]], [order('sell'), []], [order('sell'), null], [order('sell', { symbol: '' }), [nq({ size: 'x' })]], [order('sell', { symbol: ' nqz6 ' }), [nq({ symbol: 'nqz6', size: '2' })]]);
  for (let i = 0; i < count; i++) {
    const n = (good) => (rnd() < 0.3 ? pick(ABSURD) : good);
    out.push([order(pick(['buy', 'sell', 'SELL', '', 'x']), { symbol: pick(['NQZ6', 'ESZ6']) }), Array.from({ length: pick([0, 1, 1, 2]) }, () => (rnd() < 0.15 ? { symbol: 'NQZ6', size: n(1) } : nq({ symbol: pick(['NQZ6', 'ESZ6']), size: n(pick([1, '2', -1])), type: n(pick([1, 2])) })))]);
  }
  return out;
}
