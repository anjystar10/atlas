// Atlas trading: the risk engine. Pure (no network, no Electron), so it is tested on its own and the phone's copy
// (app/src/main/java/com/anjy/atlas/TradeRules.kt) is held to the same answers by tools/trade-fixtures.json.
//
// Every order passes through check() in the main process right before it would be sent. An order it refuses never
// reaches the broker. The model can't change the limits, can't lift the stop switch, and can't approve a LIVE order:
// only the user can, on screen.
'use strict';

const DEFAULT_LIMITS = {
  maxOrderUsd: 50,        // spot: the most one order may cost
  maxContracts: 1,        // futures: the most contracts in one order
  maxDailyLossUsd: 25,    // stop opening new trades after losing this much today (from the day's starting equity)
  maxOpenPositions: 2,
  maxOrdersPerDay: 2,     // the user's own rule: two trades a day
  symbols: [],            // allowed symbols; empty = any
  hours: null,            // { start: 'HH:MM', end: 'HH:MM', days: [1..7] } in the user's local time; null = any time
  allowDerivatives: false // LIVE futures only when the user turns this on for the account
};
const PAPER_LIMITS = { ...DEFAULT_LIMITS, maxOrderUsd: 1000, maxContracts: 2, maxDailyLossUsd: 1000, maxOpenPositions: 5, maxOrdersPerDay: 20 };

function limitsFor(account) {
  const base = account && account.mode === 'live' ? DEFAULT_LIMITS : PAPER_LIMITS;
  return { ...base, ...((account && account.limits) || {}) };
}

// ---------------------------------------------------------------- numbers from a broker or the AI
//
// Every number that sizes, prices, counts or limits an order is read here, the same way on the phone and in the Rust core
// (tools/trade-fixtures.json: numbers), and must be finite and sensible; otherwise the order is refused in plain words.

/** A JSON number, or a plain decimal as text ("0.5", "-3", "1e-8"). Anything else is NaN: "1,000", "0x10", "1e309", "NaN", true, []. */
const NUMBER = /^ *[+-]?([0-9]+(\.[0-9]*)?|\.[0-9]+)([eE][+-]?[0-9]+)? *$/;
function numberOf(v) {
  const x = typeof v === 'number' ? v : typeof v === 'string' && NUMBER.test(v) ? Number(v) : NaN;
  return Number.isFinite(x) ? x : NaN;
}
/** Something is there: not null, "" or NaN (how a number that is missing arrives). */
const given = (v) => v != null && v !== '' && !Number.isNaN(v);
/** Above this a price, a size or an amount of money can't be real (and cents are no longer exact); nor below NUMBER_MIN. */
const NUMBER_MAX = 1e15, NUMBER_MIN = 1e-12;
const sane = (x) => Math.abs(x) <= NUMBER_MAX;                    // (NaN: false)
const usable = (x) => x >= NUMBER_MIN && x <= NUMBER_MAX;         // a price, size, step, point value or limit
/** A limit inside a plan or pre-approval: NaN (which nothing is ever inside) unless it's a real one. */
const limitOf = (v) => (usable(numberOf(v)) ? numberOf(v) : NaN);
/** The most steps a size or price may be: up to here (steps × step) is exact to its last decimal, on every device. */
const STEPS_MAX = 1e13;

// ---------------------------------------------------------------- exact decimals (prices and sizes as strings)

/** The decimals a step is written with ("0.001" → 3, "5e-7" → 7). */
function decimalsOf(step) { const m = /^ *\+?[0-9]*\.?([0-9]*)(?:[eE]([+-]?[0-9]+))? *$/.exec(String(step)); return m ? Math.max(0, m[1].length - Number(m[2] || 0)) : 0; }
/** value rounded DOWN to a multiple of step (sizes: never more than asked), as a plain decimal string. */
function floorTo(value, step) {
  const d = decimalsOf(step), st = numberOf(step), v = numberOf(value);
  if (!usable(st) || !sane(v) || d > 100) return null;
  const n = Math.floor(v / st + 1e-9);
  if (!(Math.abs(n) <= STEPS_MAX)) return null;
  return (n * st).toFixed(d);
}
/** value rounded to the NEAREST multiple of step (prices), as a plain decimal string. */
function roundTo(value, step) {
  const d = decimalsOf(step), st = numberOf(step), v = numberOf(value);
  if (!usable(st) || !sane(v) || d > 100) return null;
  const n = Math.round(v / st);
  if (!(Math.abs(n) <= STEPS_MAX)) return null;
  return (n * st).toFixed(d);
}
const money = (x) => (Number.isFinite(Number(x)) ? '$' + (Math.round(Number(x) * 100) / 100).toFixed(2).replace(/\B(?=(\d{3})+(?!\d))/g, ',') : 'an unknown amount');

// ---------------------------------------------------------------- time

function minutesOf(hhmm) { const m = /^(\d{1,2}):(\d{2})$/.exec(String(hhmm || '').trim()); return m ? Number(m[1]) * 60 + Number(m[2]) : null; }
/** Is local time (minute of day, ISO weekday 1..7) inside the trading hours? Windows that cross midnight work too. */
const QUOTES = new Set(['USDT', 'USDC', 'USD', 'BUSD', 'FDUSD', 'TUSD', 'DAI', 'EUR', 'BTC']);
// Whether sym is covered by an allowed-list entry: the same symbol, the entry plus a quote currency (BTC → BTCUSDT),
// or a futures month of it (NQ → NQZ6). A bare prefix isn't enough: "ETH" must not let ETHFIUSDT through. Same as the phone.
function symbolAllowed(sym, entry) {
  const s = String(sym || '').trim().toUpperCase(), e = String(entry || '').trim().toUpperCase();
  if (!e || !s.startsWith(e)) return false;
  const rest = s.slice(e.length);
  return rest === '' || QUOTES.has(rest) || /^[FGHJKMNQUVXZ]\d{1,2}$/.test(rest);
}

function inHours(hours, minuteOfDay, isoDay) {
  if (!hours) return true;
  if (Array.isArray(hours.days) && hours.days.length && !hours.days.includes(isoDay)) return false;
  const s = minutesOf(hours.start), e = minutesOf(hours.end);
  if (s == null || e == null) return true;
  return s <= e ? minuteOfDay >= s && minuteOfDay < e : minuteOfDay >= s || minuteOfDay < e;
}

/** A new day: start equity is now, order count back to 0. [day] is the user's local date 'YYYY-MM-DD'. */
const known = (x) => sane(numberOf(x));
/** (No equity could be read when the day began: the first real reading that day starts it, so the loss limit still counts.) */
function rollDay(state, day, equity) {
  if (state.day === day) return known(state.dayStartEquity) || !known(equity) ? { ...state } : { ...state, dayStartEquity: Number(equity) };
  return { ...state, day, dayStartEquity: known(equity) ? Number(equity) : null, ordersToday: 0 };
}
function lossToday(state, equity) {
  if (state.dayStartEquity == null || equity == null) return 0;
  return Math.max(0, numberOf(state.dayStartEquity) - numberOf(equity));
}

// ---------------------------------------------------------------- the check

/**
 * order:  { symbol, side: 'buy'|'sell', qty?, notional?, type: 'market'|'limit'|'stop', limit?, stop?, stopLoss?, takeProfit?, closing? }
 * inst:   { tickSize, qtyStep, minQty, minNotional, pointValue (1 for spot), integerQty, futures }
 * market: { bid, ask, last }
 * account:{ id, name, broker, mode: 'paper'|'live', limits }
 * state:  { killed, day, dayStartEquity, equity, ordersToday, openSymbols: [], minuteOfDay, isoDay }
 * plan:   the user's confirmed plan for this account, or null
 * →  { ok: false, reasons: [{code, text}] }  or  { ok: true, order: {...normalised}, needsApproval, summary, worstCaseUsd, estUsd }
 */
// What the risk engine relies on must be a real number, finite and above 0: a point value or an account limit that
// isn't one refuses the order instead of switching that check off (NaN would make every "is it over?" false).
const positive = (v) => typeof v === 'number' && usable(v);
/** The account limits an opening order is checked against that aren't readable numbers (their names). */
function badLimits(L, futures) {
  return [futures ? 'maxContracts' : 'maxOrderUsd', 'maxOpenPositions', 'maxOrdersPerDay', 'maxDailyLossUsd'].filter((k) => !positive(L[k]));
}

/** What he sees when a position can't be closed from here, and what he can do: he must never be left thinking it's closed. */
const CLOSE_YOURSELF = "Nothing was sent, so the position is still open. Try again in a moment; if it stays like this, close it in your broker's own app.";

function check(order, inst, market, account, state, plan) {
  const L = limitsFor(account), live = account.mode === 'live';
  const reasons = [], no = (code, text) => reasons.push({ code, text });
  const side = String(order.side || '').toLowerCase();
  const type = String(order.type || 'market').toLowerCase();
  const sym = String(order.symbol || '').toUpperCase();
  const closing = !!order.closing;
  const futures = !!inst.futures;
  const pv = inst.pointValue == null ? 1 : positive(inst.pointValue) ? inst.pointValue : NaN;   // none: spot (1)

  if (side !== 'buy' && side !== 'sell') no('side', 'Say buy or sell.');
  if (!['market', 'limit', 'stop'].includes(type)) no('type', 'The order type must be market, limit or stop.');
  if (state.killed && !closing) no('killed', 'Trading is stopped (the stop switch is on). Only the user can turn it back on, in Me → Trading.');
  if (live && futures && !L.allowDerivatives && !closing) no('derivatives_off', 'This is a LIVE futures account and futures trading is off for it. The user can turn it on in Me → Trading.');
  if (!closing && L.symbols && L.symbols.length && !L.symbols.some((s) => symbolAllowed(sym, s))) no('symbol', `${sym} isn't on this account's allowed list (${L.symbols.join(', ')}).`);
  if (!closing && !inHours(L.hours, state.minuteOfDay, state.isoDay)) no('hours', `It's outside the trading hours set for this account (${L.hours.start}–${L.hours.end}).`);
  if (!closing && !(pv > 0)) no('bad_instrument', "This instrument's point value (its contract size) isn't a readable number, so the order can't be sized or checked.");

  // the price this order will (roughly) fill at
  const first = side === 'buy' ? market.ask : market.bid;   // none (or 0): the last price; one that can't be read is never replaced
  let ref = type === 'limit' ? numberOf(order.limit) : type === 'stop' ? numberOf(order.stop) : numberOf(given(first) && numberOf(first) !== 0 ? first : market.last);
  if (type === 'limit' && !usable(ref)) no('price_needed', 'A limit order needs a limit price.');
  if (type === 'stop' && !usable(ref)) no('price_needed', 'A stop order needs a stop price.');
  // (closing at market needs no price: it goes through without a value shown, and a LIVE one still asks)
  if (!reasons.some((r) => r.code === 'price_needed') && !usable(ref) && !(closing && type === 'market')) no('no_price', "There's no current price for this symbol, so the order can't be sized or checked.");
  if (reasons.length) return { ok: false, reasons };
  if (!usable(ref)) ref = NaN;   // (closing at market: its value is shown as unknown)

  // size
  let qty;
  if (given(order.qty)) qty = numberOf(order.qty);
  else if (given(order.notional)) qty = futures ? NaN : numberOf(order.notional) / ref;
  if (closing && qty >= 0 && qty < NUMBER_MIN) { no('nothing_free', `There's nothing of ${sym} free to close: it may all be held by your open orders. Cancel those first, then close it.`); return { ok: false, reasons }; }
  if (closing && !usable(qty)) { no('bad_holding', `The size of your ${sym} position can't be read, or can't be right. ${CLOSE_YOURSELF}`); return { ok: false, reasons }; }
  if (!usable(qty)) { no('size', futures ? 'Say how many contracts.' : 'Say how much: a quantity, or an amount in dollars.'); return { ok: false, reasons }; }
  const step = futures || inst.integerQty ? 1 : inst.qtyStep;
  const q = floorTo(qty, step);
  if (q == null) {   // the lot size can't be read, or the size is more lots than can be counted exactly
    if (closing) no('bad_holding', `The size of your ${sym} position, or its lot size, can't be right. ${CLOSE_YOURSELF}`);
    else if (!usable(numberOf(step))) no('bad_instrument', "This instrument's lot size isn't a readable number, so the order can't be sized.");
    else no('size', "That size can't be right, so nothing was sent.");
    return { ok: false, reasons };
  }
  const qn = Number(q);
  const estUsd = qn * ref * pv;
  const least = (v) => (!given(v) ? 0 : known(v) ? numberOf(v) : NaN);
  const minQty = least(inst.minQty), minNotional = futures ? 0 : least(inst.minNotional);
  // (closing: a smallest size that can't be right is left to the broker, so it never keeps him in a position)
  if (!closing && !(minQty >= 0 && minNotional >= 0)) no('bad_instrument', "This instrument's smallest order isn't a readable number, so the order can't be checked.");
  else if (!(qn > 0) || qn < minQty - 1e-12) no('too_small', `That's below the smallest order for ${sym} (${inst.minQty || step}).`);
  else if (estUsd < minNotional - 1e-9) no('too_small', `That's below the smallest order value for ${sym} (${money(minNotional)}).`);
  else if (!closing && !usable(estUsd)) no('unknown_size', "The order's value can't be worked out, so it can't be checked against this account's limits.");
  // a price that was asked for and can't be read refuses the order: it must never go out without its stop loss or its limit
  const px = (wanted, v, what) => {
    if (!wanted) return null;
    const p = usable(numberOf(v)) ? roundTo(v, inst.tickSize) : null;
    if (p != null && usable(Number(p))) return p;
    if (usable(numberOf(v)) && !usable(numberOf(inst.tickSize))) { if (!reasons.some((r) => r.code === 'bad_instrument')) no('bad_instrument', "This instrument's price step isn't a readable number, so the order's prices can't be set."); }
    else no('bad_price', `The ${what} isn't a price that can be used, so nothing was sent.`);
    return null;
  };
  const price = px(type === 'limit', order.limit, 'limit price');
  const stopPx = px(type === 'stop', order.stop, 'stop price');
  const sl = px(given(order.stopLoss), order.stopLoss, 'stop loss');
  const tp = px(given(order.takeProfit), order.takeProfit, 'take profit');
  if (sl != null && ((side === 'buy' && Number(sl) >= ref) || (side === 'sell' && Number(sl) <= ref))) no('stop_side', `The stop loss (${sl}) is on the wrong side of the price (${ref}).`);
  if (tp != null && ((side === 'buy' && Number(tp) <= ref) || (side === 'sell' && Number(tp) >= ref))) no('tp_side', `The take profit (${tp}) is on the wrong side of the price (${ref}).`);
  // Bybit spot takes a stop loss / take profit only with a limit order (its docs): on a market order it would not protect anything
  if (inst.tpslLimitOnly && type !== 'limit' && (sl != null || tp != null)) no('tpsl_needs_limit', `On ${sym} a stop loss or take profit only goes with a limit order. Use a limit order, or leave them out.`);

  // worst case: what this order can lose if it goes wrong. With a stop: the distance to it. Spot bought with no stop:
  // at worst it goes to zero (shown to the user; the per-order size limit is what bounds it). Futures with no stop: no cap.
  let worst = null;
  if (sl != null) worst = Math.abs(ref - Number(sl)) * qn * pv;
  else if (!futures && side === 'buy') worst = estUsd;
  const stopRisk = sl != null ? worst : null;   // the risk counted against today's loss limit
  const bad = closing ? [] : badLimits(L, futures);
  if (bad.length) no('bad_limits', `This account's limits can't be read (${bad.join(', ')}), so the order can't be checked. The user can set them again in Me → Trading.`);
  else if (!closing) {
    if (futures && qn > L.maxContracts) no('contracts', `That's ${qn} contracts; this account allows at most ${L.maxContracts} per order.`);
    if (!futures && estUsd > L.maxOrderUsd + 1e-9) no('order_size', `That's about ${money(estUsd)}; this account allows at most ${money(L.maxOrderUsd)} per order.`);
    if (live && futures && sl == null) no('needs_stop', 'A LIVE futures order needs a stop loss, so the most it can lose is known.');
    const open = (state.openSymbols || []).map((s) => String(s).toUpperCase());
    if (!open.includes(sym) && open.length >= L.maxOpenPositions) no('positions', `There are already ${open.length} open positions; this account allows ${L.maxOpenPositions}.`);
    const today = given(state.ordersToday) ? numberOf(state.ordersToday) : 0;
    if (!(today >= 0 && today < L.maxOrdersPerDay)) no('orders_today', `That would be more than ${L.maxOrdersPerDay} trades today, the daily limit for this account.`);
    // LIVE: an equity that couldn't be read would make today's loss look like 0, so the loss limit would never stop it
    const lost = lossToday(state, state.equity);
    // (PAPER may go without one, but not with one that can't be right)
    const unread = (x) => (live || given(x)) && !known(x);
    if (unread(state.dayStartEquity) || unread(state.equity)) no('no_equity', "Couldn't read this account's equity, so today's loss can't be checked against the daily limit. Try again in a moment.");
    else if (lost >= L.maxDailyLossUsd - 1e-9) no('daily_loss', `Today's loss is ${money(lost)}, at the daily limit of ${money(L.maxDailyLossUsd)}. No new trades until tomorrow.`);
    else if (stopRisk != null && lost + stopRisk > L.maxDailyLossUsd + 1e-9) no('risk_exceeds', `If this goes wrong it could lose ${money(worst)}; with ${money(lost)} lost today that passes the daily limit of ${money(L.maxDailyLossUsd)}. Use a smaller size or a tighter stop.`);
  }
  if (reasons.length) return { ok: false, reasons };

  const norm = { symbol: sym, side, type, qty: q, price, stop: stopPx, stopLoss: sl, takeProfit: tp, closing };
  const byPlan = live && planCovers(plan, account, norm, estUsd, futures, state);
  const byLimits = live && !byPlan && standingCovers(state.standing, account, norm, estUsd, worst, futures, state);
  const needsApproval = live && !byPlan && !byLimits;
  return { ok: true, order: norm, needsApproval, coveredByPlan: byPlan, coveredByLimits: byLimits, estUsd, worstCaseUsd: worst, summary: summary(account, norm, ref, estUsd, worst, futures) };
}

/**
 * The user's pre-approved LIVE limits (set by their own tap in Me → Trading, never by the model): orders inside them go
 * without a tap. Off unless set; they need an expiry date and a list of instruments, and the worst case must be known.
 * standing: { accountId, enabled, maxOrderUsd, maxContracts, maxDailyLossUsd, symbols: [...], expiresAt }
 */
function standingCovers(standing, account, o, estUsd, worst, futures, state) {
  const s = standing;
  if (!s || !s.enabled || s.accountId !== account.id) return false;
  if (!usable(estUsd)) return false;   // a value that can't be worked out is never pre-approved
  if (!(numberOf(s.expiresAt) > 0) || !(numberOf(state.now) <= numberOf(s.expiresAt))) return false;
  const syms = Array.isArray(s.symbols) ? s.symbols.map((x) => String(x).toUpperCase()).filter(Boolean) : [];
  if (!syms.length || !syms.some((x) => symbolAllowed(o.symbol, x))) return false;
  if (o.closing) return true;   // closing or reducing a position on an allowed instrument only lowers the risk
  if (futures ? !(Number(o.qty) <= limitOf(s.maxContracts)) : !(estUsd <= limitOf(s.maxOrderUsd) + 1e-9)) return false;
  if (worst == null) return false;   // a loss with no cap is never pre-approved
  const lost = lossToday(state, state.equity);
  return lost + worst <= limitOf(s.maxDailyLossUsd) + 1e-9;
}

/** The user confirmed a plan: LIVE orders inside it don't ask again (still inside every account limit). */
function planCovers(plan, account, o, estUsd, futures, state) {
  if (!plan || plan.accountId !== account.id || !plan.confirmed) return false;
  if (!usable(estUsd)) return false;   // nor covered by a plan
  // (what can't be read in a plan never covers anything: each test asks "is it inside?", which NaN never is)
  if (given(state.now) && given(plan.expiresAt) && numberOf(plan.expiresAt) !== 0 && !(numberOf(state.now) <= numberOf(plan.expiresAt))) return false;
  const used = given(plan.used) ? numberOf(plan.used) : 0;
  if (!(used >= 0 && used < limitOf(plan.maxOrders))) return false;
  if (Array.isArray(plan.symbols) && plan.symbols.length && !plan.symbols.some((s) => symbolAllowed(o.symbol, s))) return false;
  if (Array.isArray(plan.sides) && plan.sides.length && !plan.sides.includes(o.side)) return false;
  return futures ? Number(o.qty) <= limitOf(plan.maxContracts) : estUsd <= limitOf(plan.maxOrderUsd) + 1e-9;
}

function summary(account, o, ref, estUsd, worst, futures) {
  const mode = account.mode === 'live' ? 'LIVE' : 'PAPER';
  const what = `${o.side.toUpperCase()} ${o.qty}${futures ? (Number(o.qty) === 1 ? ' contract' : ' contracts') : ''} ${o.symbol}`;
  const at = o.type === 'limit' ? `limit ${o.price}` : o.type === 'stop' ? `stop ${o.stop}` : 'at market';
  const parts = [`${mode} · ${account.name}: ${what} ${at} (about ${futures ? money(estUsd) + ' of contract value' : money(estUsd)}).`];
  if (o.stopLoss) parts.push(`Stop loss ${o.stopLoss}.`);
  if (o.takeProfit) parts.push(`Take profit ${o.takeProfit}.`);
  parts.push(o.closing ? 'This closes or reduces a position.' : worst == null ? 'Worst case: no stop, so the loss isn\'t capped.' : o.stopLoss ? `Worst case: about ${money(worst)} lost if the stop is hit (more if the price jumps past it).` : `Worst case: the whole ${money(worst)} if the price went to zero; there's no stop.`);
  return parts.join(' ');
}

/** The last look before a checked order goes to a broker: every number in it is a plain decimal above 0. */
function sendable(o) {
  const ok = (v) => typeof v === 'string' && /^[0-9]+(\.[0-9]+)?$/.test(v) && usable(Number(v));
  return ok(o.qty) && [[o.type === 'limit', o.price], [o.type === 'stop', o.stop], [false, o.stopLoss], [false, o.takeProfit]].every(([must, v]) => (v == null ? !must : ok(v))) &&
    ((o.stopLoss == null && o.takeProfit == null) || usable(numberOf(o.refPrice)));
}

// ---------------------------------------------------------------- Bybit request signing (bybit-exchange.github.io/docs/v5/guide)

/** The string Bybit signs: timestamp + api key + recv window + (query string for GET | JSON body for POST). */
function bybitPayload(ts, apiKey, recvWindow, queryOrBody) { return String(ts) + apiKey + String(recvWindow) + (queryOrBody || ''); }

// ---------------------------------------------------------------- the stop switch across devices (sync kind "tradestop")
//
// A stop on one device stops trading on the other too; turning trading back on is only ever done on the device itself
// (the user's own tap there). Each device shares its own record { killed, stop, updatedAt }: [stop] is the id of the latest
// stop it made or took in. A device takes in another's stop while that one is still on, unless it has already had that
// stop (and maybe lifted it here). A record never lifts a stop. Same as TradeRules.kt (tools/trade-fixtures.json: stopSync).

const STOPS_KEPT = 20;
/** The id of the stop this device is under or last had ('' for none). A stop from before 0.11.4 has no id: only while it's on. */
function stopIdOf(state) {
  const s = state || {};
  if (typeof s.stopId === 'string' && s.stopId) return s.stopId;
  return s.killed ? `legacy-${Number(s.killedAt) || 0}` : '';
}
/** This device's record for the other device, or null (never stopped here: nothing to say). */
function stopRecord(state) {
  const s = state || {}; const stop = stopIdOf(s); if (!stop) return null;
  const k = Number(s.killedAt) || 0, r = Number(s.resumedAt) || 0;
  return { killed: !!s.killed, stop, updatedAt: s.killed ? k : Math.max(k, r) };
}
/** The stop to take in from the other device's record ([rec]), or null: only a stop that is still on there and is new here. */
function stopFromOther(state, rec) {
  if (!rec || typeof rec !== 'object' || rec.killed !== true || typeof rec.stop !== 'string') return null;
  const stop = rec.stop.trim().slice(0, 100); if (!stop) return null;
  const s = state || {};
  if (stop === stopIdOf(s) || (Array.isArray(s.stops) && s.stops.includes(stop))) return null;
  return stop;
}
/** The stops this device has had, with [id] added (the last few). */
function addStop(stops, id) { return [...(Array.isArray(stops) ? stops : []).filter((x) => x !== id), id].slice(-STOPS_KEPT); }

// ---------------------------------------------------------------- orders that guard an open position
/**
 * Whether an open order guards an open futures position: in the same contract, on the other side of it (its stop loss or
 * its target). Cancelling it would leave the position without its protection, so the stop switch keeps it and a LIVE
 * cancel refuses it. positions: [{symbol, size, type: 1 long | 2 short}] (spot holdings have no type: never guarded here).
 *
 * 'yes', 'no', or 'unsure': a futures position is there in that contract, but its size or direction, or the order's side,
 * can't be read, so the order may be its protection. It's kept then too, and he's told (R26): an order left open can be
 * cancelled later, a position that lost its stop loss can't be helped.
 */
function guardOf(order, positions) {
  const sym = String((order && order.symbol) || '').trim().toUpperCase(), side = String((order && order.side) || '').toLowerCase();
  if (!sym) return 'no';
  let unsure = false;
  for (const p of Array.isArray(positions) ? positions : []) {
    if (!p || String(p.symbol || '').trim().toUpperCase() !== sym || !(given(p.type) || given(p.contractId))) continue;
    const size = numberOf(p.size), t = numberOf(p.type);
    if (size === 0) continue;   // read, and closed
    const guard = t === 1 ? 'sell' : t === 2 ? 'buy' : null, sided = side === 'buy' || side === 'sell';
    if (guard && sided && side !== guard) continue;   // on the position's own side: it adds to it
    if (guard && sided && sane(size)) return 'yes';
    unsure = true;
  }
  return unsure ? 'unsure' : 'no';
}
/** Whether an order must be left alone: it guards a position, or may. */
function protectsPosition(order, positions) { return guardOf(order, positions) !== 'no'; }

module.exports = { numberOf, sane, usable, sendable, guardOf, protectsPosition, stopIdOf, stopRecord, stopFromOther, addStop, symbolAllowed, DEFAULT_LIMITS, PAPER_LIMITS, limitsFor, floorTo, roundTo, decimalsOf, inHours, rollDay, lossToday, check, planCovers, standingCovers, summary, bybitPayload, money };
