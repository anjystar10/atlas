// Atlas trading: the brokers. Each one turns Atlas's few trading actions into its own API calls.
//  - Bybit (spot only, V5): bybit-exchange.github.io/docs/v5 . PAPER = Bybit's Demo Trading (api-demo.bybit.com).
//  - ProjectX Gateway (TopstepX and other prop firms on ProjectX): gateway.docs.projectx.com . Futures.
// No margin, no leverage, no perpetuals: Bybit orders are always category=spot with isLeverage=0.
// The network is passed in (fetch), so tests run against a local copy of each API.
'use strict';
const crypto = require('crypto');
const { bybitPayload, numberOf, sane, given } = require('./traderules');
const { mask } = require('./keyecho');   // a broker's words reach the chat, the trading log and a notification: never with a key in them

class BrokerError extends Error { constructor(msg, code) { super(msg); this.code = code; } }

// ---------------------------------------------------------------- "no" or "I don't know" (R13-R10)
//
// An error after an order was sent means one of two things: it was refused, or it may exist all the same. Taking the second
// for the first invites a second real order. So only what the broker's own documentation lists as a clear no is 'refused';
// its timeouts and faults, a code that isn't listed, and HTTP 5xx are 'bad_reply' (tradecore.js: counted, "Not sure it went
// through"). Same as OrderAnswer.kt, both held to tools/order-answer-fixtures.json.

/**
 * Bybit's codes that say no. From its list (bybit-exchange.github.io/docs/v5/error, read 2026-12-24: UTA, Spot Trade, Spot
 * Margin Trade), left out because the order may exist: 10000 server timeout, 10014 duplicate request, 10016 server error,
 * 110030, 110072 and 170141 this order's own id is already there, 110079 being processed, 170001 internal error, 170007 no answer
 * from its backend, 170032 network error, 170035 submitted, 170139 filled, 170146 creation timeout, 170234 system error, and
 * the ones about an order that exists.
 */
const BYBIT_NO = ('-2015 429 10001-10010 10017-10018 10024 10027-10029 30035 30133-30136 30208-30209 30228 30256 33004 100028 110003-110007 110009 ' +
  '110011-110029 110031-110034 110036-110071 110073-110078 110080 110082-110083 110085-110090 110092-110109 110118-110121 110123-110125 ' +
  '110131-110132 110134-110137 170005 170010-170011 170019 170031 170033-170034 170036-170037 170105 170115-170117 170121 170124 ' +
  '170130-170134 170136-170137 170140 170145 170148-170149 170151 170157 170159 170192-170194 170197-170204 170206-170207 ' +
  '170209-170210 170215-170224 170226-170230 170241 170312-170313 170341 170344 170346 170348 170355 170358-170359 170371-170372 ' +
  '170381-170382 170709 170810 176002-176013 176015-176020 176022-176031 176034-176040 176132-176139 176201 182011-182012 182021 ' +
  '182100-182108 182110-182112 ').trim().split(' ')
  .map((r) => r.match(/^(-?\d+)(?:-(\d+))?$/)).map((m) => [Number(m[1]), Number(m[2] || m[1])]);
const bybitRefused = (code) => typeof code === 'number' && BYBIT_NO.some(([a, b]) => code >= a && code <= b);
/** ProjectX's PlaceOrder codes that say no (gateway.docs.projectx.com, Place an Order). Not 6 (still being processed) or 7 (unknown). For closing a position none are documented. */
const PX_NO = new Set([1, 2, 3, 4, 5, 8, 9, 10]);
const pxRefused = (path, code) => (path === '/api/Order/place' ? PX_NO.has(code) : path !== '/api/Position/closeContract');

async function readJson(r) {
  let text;
  try { text = await r.text(); } catch (e) { throw new BrokerError(`The broker's answer broke off (${(e && e.name) || 'Error'}).`, 'network'); }
  try { const j = JSON.parse(text); if (j && typeof j === 'object') return j; } catch {}
  throw new BrokerError(`The broker sent back something unreadable (HTTP ${r.status}).`, 'bad_reply');
}
/** A fault on the broker's side: what it did with the request can't be known, whatever the answer says. */
function noFault(r, who) { if (r.status >= 500 || r.status === 408) throw new BrokerError(`${who} had a problem of its own (HTTP ${r.status}).`, 'bad_reply'); }

/** A price as a number; one that is there but can't be read stays as it came (the rules refuse it), never NaN, which reads as "none". */
const priceOf = (v) => (v != null && v !== '' && !Number.isFinite(numberOf(v)) ? String(v) : numberOf(v));
/** An account's equity as a number; one that is there but can't be right stays as it came, so the rules refuse it instead of taking it for missing. */
const equityOf = (v) => (v != null && v !== '' && !sane(numberOf(v)) ? String(v) : numberOf(v));

// ================================================================ Bybit (spot)

const BYBIT = { paper: 'https://api-demo.bybit.com', live: 'https://api.bybit.com', testnet: 'https://api-testnet.bybit.com' };

function bybit({ key, secret, base, fetch: f = fetch, now = () => Date.now() }) {
  let offset = 0;   // the server's clock minus ours, learnt when Bybit says our time is off
  let ahead = 0;    // the same, from its last answer: for when an order was placed
  const RECV = '5000';
  async function call(method, path, params = {}, signed = false, retried = false) {
    const ts = String(now() + offset);
    let url = base + path, body;
    const headers = { 'Content-Type': 'application/json' };
    let toSign = '';
    if (method === 'GET') {
      const q = new URLSearchParams(Object.entries(params).filter(([, v]) => v != null && v !== '')).toString();
      if (q) url += '?' + q;
      toSign = q;
    } else { body = JSON.stringify(params); toSign = body; }
    if (signed) {
      headers['X-BAPI-API-KEY'] = key; headers['X-BAPI-TIMESTAMP'] = ts; headers['X-BAPI-RECV-WINDOW'] = RECV;
      headers['X-BAPI-SIGN'] = crypto.createHmac('sha256', secret).update(bybitPayload(ts, key, RECV, toSign)).digest('hex');
    }
    let r;
    try { r = await f(url, { method, headers, body, signal: AbortSignal.timeout(15000) }); }
    catch (e) { throw new BrokerError(`Couldn't reach Bybit (${e.cause && e.cause.code || e.name || e.message}).`, 'network'); }
    if (r.status === 401 || r.status === 403) throw new BrokerError('Bybit turned down the API key (check it, its permissions and its IP restriction).', 'auth');
    noFault(r, 'Bybit');
    const j = await readJson(r);
    if (Number.isFinite(j.time)) ahead = j.time - now();
    if (j.retCode === 10002 && !retried) {   // our clock is off: learn the server's time and try once more
      try { const t = await readJson(await f(base + '/v5/market/time', { signal: AbortSignal.timeout(10000) })); offset = Number(t.time || t.result && t.result.timeNano / 1e6) - now(); } catch {}
      return call(method, path, params, signed, true);
    }
    if (j.retCode !== 0) throw new BrokerError(`Bybit said: ${mask(j.retMsg || 'error', [key, secret])} (code ${j.retCode}).`, [10003, 10004, 10005].includes(j.retCode) ? 'auth' : bybitRefused(j.retCode) ? 'refused' : 'bad_reply');
    return j.result || {};
  }
  const insts = new Map();
  /** What can be sold of a coin: never more than is held. NaN when what is locked can't be read, or is below 0. */
  const freeOf = (c) => { const locked = given(c.locked) ? numberOf(c.locked) : 0; return locked >= 0 ? numberOf(c.walletBalance) - locked : NaN; };
  return {
    name: 'Bybit',
    async inst(symbol) {
      const s = String(symbol).toUpperCase();
      if (insts.has(s)) return insts.get(s);
      const res = await call('GET', '/v5/market/instruments-info', { category: 'spot', symbol: s });
      const i = (res.list || [])[0];
      if (!i) throw new BrokerError(`Bybit has no spot market called ${s}. Use the pair name, like BTCUSDT.`, 'symbol');
      const lot = i.lotSizeFilter || {}, pf = i.priceFilter || {};
      const out = { symbol: s, tickSize: pf.tickSize, qtyStep: lot.basePrecision, minQty: lot.minOrderQty, minNotional: lot.minOrderAmt, pointValue: 1, futures: false, tpslLimitOnly: true, quote: i.quoteCoin, base: i.baseCoin };
      insts.set(s, out); return out;
    },
    async quote(symbol) {
      const res = await call('GET', '/v5/market/tickers', { category: 'spot', symbol: String(symbol).toUpperCase() });
      const t = (res.list || [])[0];
      if (!t) throw new BrokerError(`No price for ${symbol} on Bybit.`, 'symbol');
      return { symbol: t.symbol, bid: priceOf(t.bid1Price), ask: priceOf(t.ask1Price), last: priceOf(t.lastPrice), change24h: Number(t.price24hPcnt) };
    },
    /** equity in USD, the coins held (as positions: anything worth more than $1 other than dollars) and open orders. */
    async account() {
      const w = await call('GET', '/v5/account/wallet-balance', { accountType: 'UNIFIED' }, true);
      const acct = (w.list || [])[0] || {};
      const coins = (acct.coin || []).map((c) => ({ coin: c.coin, amount: numberOf(c.walletBalance), free: freeOf(c), usd: numberOf(c.usdValue), pnl: Number(c.unrealisedPnl || 0) }));
      const stable = new Set(['USDT', 'USDC', 'USD', 'DAI', 'FDUSD']);
      const positions = coins.filter((c) => !stable.has(c.coin) && (c.usd > 1 || (Number.isNaN(c.usd) && c.amount !== 0)))   // (one whose value can't be read is still held)
       .map((c) => ({ symbol: c.coin + 'USDT', size: c.amount, free: c.free, usd: c.usd }));
      const o = await call('GET', '/v5/order/realtime', { category: 'spot' }, true);
      const orders = (o.list || []).map((x) => ({ id: x.orderId, symbol: x.symbol, side: String(x.side).toLowerCase(), type: String(x.orderType).toLowerCase(), qty: x.qty, price: x.price, status: x.orderStatus, at: Number(x.createdTime) > 0 ? Number(x.createdTime) - ahead : null }));   // at: by this PC's clock
      return { equity: equityOf(acct.totalEquity), cash: coins.filter((c) => stable.has(c.coin)).reduce((a, c) => a + c.usd, 0), coins, positions, orders };
    },
    async place(o, tag) {
      if (o.type === 'stop') throw new BrokerError('Stop entry orders aren\'t supported on Bybit spot here. Use a market or limit order with a stop loss.', 'unsupported');
      const p = { category: 'spot', symbol: o.symbol, side: o.side === 'buy' ? 'Buy' : 'Sell', orderType: o.type === 'limit' ? 'Limit' : 'Market', qty: String(o.qty), isLeverage: 0, orderLinkId: tag };
      if (o.type === 'market') p.marketUnit = 'baseCoin';
      if (o.type === 'limit') { p.price = String(o.price); p.timeInForce = 'GTC'; }
      if (o.stopLoss) p.stopLoss = String(o.stopLoss);
      if (o.takeProfit) p.takeProfit = String(o.takeProfit);
      const r = await call('POST', '/v5/order/create', p, true);
      return { id: r.orderId, tag: r.orderLinkId || tag };
    },
    async cancel(id, symbol) { await call('POST', '/v5/order/cancel', { category: 'spot', symbol: String(symbol).toUpperCase(), orderId: String(id) }, true); return true; },
    /** A closing order for everything held of [symbol] (sell the free balance). */
    async closeOrder(symbol) {
      const a = await this.account(); const s = String(symbol).toUpperCase();
      const pos = a.coins.find((c) => c.coin + 'USDT' === s);   // (also one its broker values at 0, which the positions leave out)
      if (!pos || pos.amount === 0) return null;
      return { symbol: s, side: 'sell', qty: pos.free, type: 'market', closing: true };
    },
    async history(days = 7) {
      const r = await call('GET', '/v5/execution/list', { category: 'spot', limit: 50, startTime: now() - Math.min(days, 7) * 86400000 }, true);
      return (r.list || []).map((x) => ({ time: Number(x.execTime), symbol: x.symbol, side: String(x.side).toLowerCase(), qty: x.execQty, price: x.execPrice, fee: x.execFee, orderId: x.orderId }));
    },
  };
}

// ================================================================ ProjectX Gateway (prop-firm futures)

const PX_TYPE = { limit: 1, market: 2, stop: 4 };
const PX_SIDE = { buy: 0, sell: 1 };

function projectx({ userName, apiKey, base = 'https://api.topstepx.com', accountId, fetch: f = fetch, now = () => Date.now() }) {
  let token = null, tokenAt = 0;
  async function login() {
    let r;
    try { r = await f(base + '/api/Auth/loginKey', { method: 'POST', headers: { 'Content-Type': 'application/json', accept: 'text/plain' }, body: JSON.stringify({ userName, apiKey }), signal: AbortSignal.timeout(15000) }); }
    catch (e) { throw new BrokerError(`Couldn't reach ${base} (${e.cause && e.cause.code || e.name || e.message}).`, 'network'); }
    const j = await readJson(r);
    if (!j.success || !j.token) throw new BrokerError(`The prop firm turned down the sign-in: ${mask(j.errorMessage, [apiKey, j.token]) || 'check the username (not the email) and the API key'}.`, 'auth');
    token = j.token; tokenAt = now();
  }
  async function call(path, body, retried = false) {
    if (!token || now() - tokenAt > 23 * 3600e3) await login();   // a token lasts 24 hours
    let r;
    try { r = await f(base + path, { method: 'POST', headers: { 'Content-Type': 'application/json', accept: 'text/plain', Authorization: 'Bearer ' + token }, body: JSON.stringify(body), signal: AbortSignal.timeout(15000) }); }
    catch (e) { throw new BrokerError(`Couldn't reach ${base} (${e.cause && e.cause.code || e.name || e.message}).`, 'network'); }
    if (r.status === 401 && !retried) { token = null; return call(path, body, true); }
    if (r.status === 429) throw new BrokerError('The prop firm says too many requests; wait a little and try again.', 'busy');
    if (r.status === 401) throw new BrokerError('The prop firm turned down the sign-in.', 'auth');
    noFault(r, 'The prop firm');
    const j = await readJson(r);
    const sends = path === '/api/Order/place' || path === '/api/Position/closeContract';
    if (j.success === false || j.errorCode || (sends && j.success !== true)) { const e = new BrokerError(`The prop firm said: ${mask(j.errorMessage || 'error', [apiKey, token])} (code ${j.errorCode}).`, pxRefused(path, j.errorCode) ? 'refused' : 'bad_reply'); e.pxCode = j.errorCode; throw e; }
    return j;
  }
  const contracts = new Map();
  const acct = () => { if (accountId == null || accountId === '') throw new BrokerError('No trading account is chosen for this connection yet (Me → Trading).', 'setup'); return Number(accountId); };
  async function contract(symbol) {
    const s = String(symbol).toUpperCase();
    if (contracts.has(s)) return contracts.get(s);
    let c;
    if (s.startsWith('CON.')) {
      const j = await call('/api/Contract/searchById', { contractId: s });
      c = j.contract;
    } else {
      const j = await call('/api/Contract/search', { searchText: s, live: false });
      const list = j.contracts || [];
      c = list.find((x) => String(x.name).toUpperCase() === s) || list.find((x) => x.activeContract && String(x.name).toUpperCase().startsWith(s)) || list.find((x) => x.activeContract);
    }
    if (!c) throw new BrokerError(`No contract called ${s} found. Try the root (NQ, ES, GC, MNQ) or the full name (NQZ6).`, 'symbol');
    const out = { id: c.id, name: String(c.name).toUpperCase(), description: c.description, tickSize: String(c.tickSize), tickValue: numberOf(c.tickValue), pointValue: numberOf(c.tickValue) / numberOf(c.tickSize), futures: true, qtyStep: '1', minQty: '1' };
    contracts.set(s, out); contracts.set(out.name, out); return out;
  }
  return {
    name: 'ProjectX',
    async accounts() { const j = await call('/api/Account/search', { onlyActiveAccounts: true }); return (j.accounts || []).map((a) => ({ id: a.id, name: a.name, balance: a.balance, canTrade: a.canTrade })); },
    async inst(symbol) { const c = await contract(symbol); return { ...c, symbol: c.name }; },
    async quote(symbol) {
      const c = await contract(symbol);
      const end = new Date(now()), start = new Date(now() - 20 * 60e3);
      const j = await call('/api/History/retrieveBars', { contractId: c.id, live: false, startTime: start.toISOString(), endTime: end.toISOString(), unit: 2, unitNumber: 1, limit: 20, includePartialBar: true });
      const bars = j.bars || [];
      const b = bars.reduce((a, x) => (!a || String(x.t) > String(a.t) ? x : a), null);
      if (!b) throw new BrokerError(`No recent price for ${c.name} (the market may be closed).`, 'no_price');
      return { symbol: c.name, bid: priceOf(b.c), ask: priceOf(b.c), last: priceOf(b.c), at: b.t, note: 'last 1-minute close' };
    },
    async account() {
      const id = acct();
      const accts = await call('/api/Account/search', { onlyActiveAccounts: true });
      const a = (accts.accounts || []).find((x) => Number(x.id) === id);
      if (!a) throw new BrokerError(`Account ${id} isn't active at the prop firm any more.`, 'setup');
      const pos = await call('/api/Position/searchOpen', { accountId: id });
      const ord = await call('/api/Order/searchOpen', { accountId: id });
      const byId = new Map(); for (const c of contracts.values()) byId.set(c.id, c.name);
      const nameOf = (cid) => byId.get(cid) || String(cid);
      return {
        equity: equityOf(a.balance), cash: numberOf(a.balance), canTrade: a.canTrade,
        positions: (pos.positions || []).map((p) => ({ symbol: nameOf(p.contractId), contractId: p.contractId, size: p.size, avgPrice: p.averagePrice, type: p.type })),
        orders: (ord.orders || []).map((o) => ({ id: o.id, symbol: nameOf(o.contractId), contractId: o.contractId, side: o.side === 0 ? 'buy' : o.side === 1 ? 'sell' : '', type: Object.keys(PX_TYPE).find((k) => PX_TYPE[k] === o.type) || String(o.type), qty: o.size, price: o.limitPrice ?? o.stopPrice, status: o.status, at: Date.parse(o.creationTimestamp) || null })),
      };
    },
    /** Entry plus its protection. Brackets (stop loss / take profit in ticks) only work in the account's Auto OCO mode;
     *  otherwise a separate stop order guards the position, and if even that fails the position is closed at once. */
    async place(o, tag, still) {
      const id = acct(), c = await contract(o.symbol), tick = Number(c.tickSize);
      const body = { accountId: id, contractId: c.id, type: PX_TYPE[o.type], side: PX_SIDE[o.side], size: Number(o.qty), limitPrice: o.type === 'limit' ? Number(o.price) : null, stopPrice: o.type === 'stop' ? Number(o.stop) : null, trailPrice: null, customTag: tag };
      const ref = numberOf(o.refPrice);
      const ticks = (p) => Math.max(1, Math.round(Math.abs(ref - Number(p)) / tick));
      if (o.stopLoss) body.stopLossBracket = { ticks: ticks(o.stopLoss), type: PX_TYPE.stop };
      if (o.takeProfit) body.takeProfitBracket = { ticks: ticks(o.takeProfit), type: PX_TYPE.limit };
      try { const j = await call('/api/Order/place', body); return { id: j.orderId, tag }; }
      catch (e) {
        if (!(e.pxCode === 2 && (body.stopLossBracket || body.takeProfitBracket))) throw e;
        // the stop and target can only go as their own orders. That is safe once a market entry has filled; a limit or stop
        // entry may not fill for a while, and a stop or target resting without its position would open one the other way
        if (o.type !== 'market') throw new BrokerError("This prop firm account doesn't take a stop loss or target attached to an order (it's in Position Brackets mode), so a limit or stop entry can't carry its protection. Nothing was placed. Use a market order, or turn on Auto OCO Brackets in the platform's Risk Settings.", 'refused');
      }
      // brackets refused (Position Brackets mode): entry, then a protective stop (and the target) as their own orders
      delete body.stopLossBracket; delete body.takeProfitBracket;
      // a tag of its own: they must be unique across the account, and whether the refused order's still counts isn't documented
      body.customTag = tag + '-2';
      let entry;
      if (still) still();   // he may have pressed Stop while the first try was being turned down
      try { entry = await call('/api/Order/place', body); }
      catch (e) { if (o.stopLoss && (e.code === 'network' || e.code === 'bad_reply')) e.message += ' If it did go through, its stop loss is NOT in place.'; throw e; }
      const notes = [];
      const opp = o.side === 'buy' ? PX_SIDE.sell : PX_SIDE.buy;
      if (o.stopLoss) {
        try { await call('/api/Order/place', { accountId: id, contractId: c.id, type: PX_TYPE.stop, side: opp, size: Number(o.qty), limitPrice: null, stopPrice: Number(o.stopLoss), trailPrice: null, customTag: tag + '-sl' }); notes.push('stop placed as its own order'); }
        catch (e) {
          let closed = true; try { await call('/api/Position/closeContract', { accountId: id, contractId: c.id }); } catch { closed = false; }
          throw new BrokerError(`The entry filled but the protective stop wasn't confirmed (${e.message}), ${closed ? 'so Atlas closed the position straight away. Check that no stop order is left open.' : "and Atlas couldn't confirm closing the position either. It may be open with no stop loss: check it at your broker now."}`, 'unprotected');
        }
      }
      if (o.takeProfit) { try { await call('/api/Order/place', { accountId: id, contractId: c.id, type: PX_TYPE.limit, side: opp, size: Number(o.qty), limitPrice: Number(o.takeProfit), stopPrice: null, trailPrice: null, customTag: tag + '-tp' }); notes.push('take profit placed as its own order'); } catch (e) { notes.push('take profit could not be placed: ' + e.message); } }
      return { id: entry.orderId, tag: body.customTag, notes };
    },
    async cancel(orderId) { await call('/api/Order/cancel', { accountId: acct(), orderId: Number(orderId) }); return true; },
    async closeOrder(symbol) {
      const a = await this.account(); const c = await contract(symbol);
      const p = a.positions.find((x) => x.contractId === c.id);
      if (!p) return null;
      return { symbol: c.name, side: p.type === 2 ? 'buy' : 'sell', qty: String(p.size), type: 'market', closing: true, closeContract: c.id };
    },
    async closeContract(contractId) { await call('/api/Position/closeContract', { accountId: acct(), contractId }); return true; },
    async history(days = 7) {
      const j = await call('/api/Trade/search', { accountId: acct(), startTimestamp: new Date(now() - days * 86400e3).toISOString(), endTimestamp: null });
      return (j.trades || []).filter((t) => !t.voided).map((t) => ({ time: Date.parse(t.creationTimestamp) || null, symbol: String(t.contractId), side: t.side === 0 ? 'buy' : 'sell', qty: t.size, price: t.price, pnl: t.profitAndLoss, fee: (Number(t.fees) || 0) + (Number(t.commissions) || 0), orderId: t.orderId }));
    },
  };
}

function make(account, secret, deps = {}) {
  if (account.broker === 'bybit') return bybit({ key: secret.key, secret: secret.secret, base: account.base || (account.mode === 'live' ? BYBIT.live : BYBIT.paper), ...deps });
  if (account.broker === 'projectx') return projectx({ userName: secret.userName, apiKey: secret.apiKey, base: account.base || 'https://api.topstepx.com', accountId: account.remoteId, ...deps });
  throw new BrokerError(`Atlas doesn't know the broker "${account.broker}".`, 'setup');
}

module.exports = { make, bybit, projectx, BYBIT, BrokerError, bybitRefused, pxRefused };
