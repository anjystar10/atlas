// What a broker's answer to an order means: refused, or "it may exist" (R13-R10). The real brokers.js and tradecore.js,
// with a pretend network: no exchange is contacted. The cases are shared with the phone (tools/order-answer-fixtures.json).
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const brokers = require('../brokers.js');
const { createTrading } = require('../tradecore.js');
const F = JSON.parse(fs.readFileSync(new URL('../../tools/order-answer-fixtures.json', import.meta.url), 'utf8'));

const NQ = { id: 'CON.F.US.ENQ.Z26', name: 'NQZ6', tickSize: 0.25, tickValue: 5, activeContract: true };
const reply = (body, status = 200) => ({ status, text: async () => (typeof body === 'string' ? body : JSON.stringify(body)) });
/** A pretend exchange; [answers](path, n) gives the answer to the nth order or close, or undefined for a good one. */
function net(answers, sent = []) {
  return async (url, o) => {
    const p = new URL(url).pathname, ok = (result) => reply({ retCode: 0, result }), px = (x) => reply({ ...x, success: true, errorCode: 0 });
    if (['/v5/order/create', '/api/Order/place', '/api/Position/closeContract'].includes(p)) { sent.push([p, JSON.parse(o.body)]); const r = answers(p, sent.length); if (r) return r; return p[1] === 'v' ? ok({ orderId: 'o1' }) : px({ orderId: 1 }); }
    return p === '/v5/market/instruments-info' ? ok({ list: [{ symbol: 'BTCUSDT', baseCoin: 'BTC', quoteCoin: 'USDT', lotSizeFilter: { basePrecision: '0.000001', minOrderQty: '0.000001', minOrderAmt: '1' }, priceFilter: { tickSize: '0.01' } }] })
      : p === '/v5/market/tickers' ? ok({ list: [{ symbol: 'BTCUSDT', bid1Price: '50000', ask1Price: '50001', lastPrice: '50000' }] })
        : p === '/v5/account/wallet-balance' ? ok({ list: [{ totalEquity: '1000', coin: [] }] }) : p === '/v5/order/realtime' ? ok({ list: [] })
          : p === '/api/Auth/loginKey' ? px({ token: 't' }) : p === '/api/Contract/search' ? px({ contracts: [NQ] }) : reply({}, 404);
  };
}
/** One real order through the whole path; what the user is told, and today's count. */
async function order(answer, onSent = () => {}) {
  let s = { accounts: [{ id: 'a', name: 'Demo', broker: 'bybit', mode: 'paper', limits: { maxOrderUsd: 20, maxDailyLossUsd: 5, maxOrdersPerDay: 3 } }] }; const sent = [];
  const t = createTrading({ store: { get: () => s, set: (d) => { s = d; } }, secretFor: () => ({ key: 'k', secret: 's' }), makeBroker: (a, k) => brokers.make(a, k, { fetch: net(answer, sent) }), audit: onSent, local: () => ({ day: '2026-12-24', minuteOfDay: 600, isoDay: 4 }) });
  const r = await t.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', type: 'market', notional: 10 });
  assert.equal(sent.length, 1); return { out: r.out, count: s.days.a.ordersToday };
}

test('Bybit: an answer that means "I don\'t know" stays counted and says "Not sure, don\'t send it again"', async () => {
  for (const code of F.bybitUnsure) { const r = await order(() => reply({ retCode: code, retMsg: 'm' })); assert.match(r.out, /^Not sure it went through[^]*Don't send it again/, String(code)); assert.equal(r.count, 1, String(code)); }
  for (const code of F.bybitRefused) { const r = await order(() => reply({ retCode: code, retMsg: 'm' })); assert.match(r.out, /^Error: Bybit said/, String(code)); assert.equal(r.count, 0, String(code)); }
});

test('HTTP 5xx, half an answer and none at all are unsure; a clear no isn\'t', async () => {
  for (const c of F.answers.filter((x) => x.broker === 'bybit')) { const r = await order(() => reply(c.body, c.http)); assert.equal(/^Not sure/.test(r.out), c.unsure, JSON.stringify(c) + r.out); assert.equal(r.count, c.unsure ? 1 : 0); }
  const cut = await order(() => ({ status: 200, text: async () => { throw new DOMException('late', 'TimeoutError'); } })); assert.match(cut.out, /^Not sure/); assert.equal(cut.count, 1);
  const late = await order(() => { throw new DOMException('late', 'TimeoutError'); }); assert.match(late.out, /^Not sure/); assert.equal(late.count, 1);
});

const px = (answers, sent) => brokers.projectx({ userName: 'u', apiKey: 'k', accountId: 1, base: 'https://px.test', fetch: net(answers, sent) });
const ENTRY = { symbol: 'NQZ6', side: 'buy', type: 'market', qty: '1', refPrice: 21000 };
test('ProjectX: the same, by its own codes; a close that got no clear answer isn\'t called refused either', async () => {
  const code = async (r) => { try { await px(() => r).place(ENTRY, 'tag'); } catch (e) { return e.code; } };
  for (const c of F.projectxUnsure) assert.equal(await code(reply({ success: false, errorCode: c })), 'bad_reply', String(c));
  for (const c of F.projectxRefused) assert.equal(await code(reply({ success: false, errorCode: c })), 'refused', String(c));
  for (const c of F.answers.filter((x) => x.broker === 'projectx')) assert.equal(['bad_reply', 'network'].includes(await code(reply(c.body, c.http))), c.unsure, JSON.stringify(c));
  for (const r of [reply({ success: false, errorCode: 5 }), reply({}), reply('', 502)]) await assert.rejects(px(() => r).closeContract('CON.F.US.ENQ.Z26'), (e) => e.code === 'bad_reply');
});

test('ProjectX: an order whose stop loss isn\'t taken is sent once, never again without it', async () => {
  const o = { ...ENTRY, stopLoss: 20990, takeProfit: 21020 }, no = (errorMessage) => reply({ orderId: 777, success: false, errorCode: 2, errorMessage });
  let sent = []; await assert.rejects(px(() => no('Brackets cannot be used with Position Brackets. You must enable Auto OCO Brackets.'), sent).place(o, 't'), (e) => e.code === 'refused' && /nothing was sent.*"Auto OCO Brackets".*Risk Settings/.test(e.message));
  assert.equal(sent.filter(([p]) => p !== '/api/Auth/loginKey' && !p.startsWith('/api/Contract/')).length, 1);
  sent = []; await assert.rejects(px(() => no('Invalid size'), sent).place(o, 't'), (e) => e.code === 'refused' && /Invalid size/.test(e.message) && !/Auto OCO/.test(e.message));
  assert.equal(sent.filter(([p]) => p === '/api/Order/place').length, 1);
  await assert.rejects(px(() => reply('', 504)).place(o, 't'), (e) => e.code === 'bad_reply');
});

test('when an open order was placed is given by this PC\'s clock', async () => {
  const now = 1_800_000_000_000, by = brokers.bybit({ key: 'k', secret: 's', base: 'https://by.test', now: () => now, fetch: async (u) => reply({ retCode: 0, time: now + 60_000, result: { list: u.includes('realtime') ? [{ orderId: 'x', side: 'Buy', orderType: 'Limit', createdTime: String(now + 59_000) }, { orderId: 'y' }] : [{ coin: [] }] } }) });
  assert.deepEqual((await by.account()).orders.map((o) => o.at), [now - 1000, null], 'Bybit\'s clock is a minute ahead of this PC');
});
