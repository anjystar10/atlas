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
/**
 * What is priced in one of these is priced in dollars; everything else isn't, or nobody can say. Every limit, plan and worst case is in
 * dollars, so an order that opens or adds needs one of them (LIVE-R1). Same list on the phone and in the Rust core.
 */
const DOLLARS = new Set(['USD', 'USDT', 'USDC', 'BUSD', 'FDUSD', 'TUSD', 'DAI']);
/** Is this instrument surely priced in dollars, by the broker's own word for it (quote)? A pair's name has to say the same: base and quote, and nothing else. */
const inDollars = (inst, sym) => typeof inst.quote === 'string' && DOLLARS.has(inst.quote) && (!!inst.futures || (typeof inst.base === 'string' && inst.base !== '' && sym === inst.base + inst.quote));
// Whether sym is covered by an allowed-list entry: the same symbol, the entry plus a dollar currency (BTC → BTCUSDT),
// or a futures month of it (NQ → NQZ6). A bare prefix isn't enough: "ETH" must not let ETHFIUSDT through. Same as the phone.
function symbolAllowed(sym, entry) {
  const s = String(sym || '').trim().toUpperCase(), e = String(entry || '').trim().toUpperCase();
  if (!e || !s.startsWith(e)) return false;
  const rest = s.slice(e.length);
  return rest === '' || DOLLARS.has(rest) || /^[FGHJKMNQUVXZ]\d{1,2}$/.test(rest);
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
/** An equity a day can start from: one of 0 (a broker that didn't answer properly) would make today's loss look like 0 all day. */
const starts = (x) => known(x) && numberOf(x) > 0;
/** (No equity could be read when the day began: the first real reading that day starts it, so the loss limit still counts.) */
function rollDay(state, day, equity) {
  if (state.day === day) return starts(state.dayStartEquity) || !starts(equity) ? { ...state } : { ...state, dayStartEquity: Number(equity) };
  return { ...state, day, dayStartEquity: starts(equity) ? Number(equity) : null, ordersToday: 0 };
}
function lossToday(state, equity) {
  if (state.dayStartEquity == null || equity == null) return 0;
  return Math.max(0, numberOf(state.dayStartEquity) - numberOf(equity));
}

// ---------------------------------------------------------------- what the AI asked for (R26-R1, R26-R2)
//
// What the AI puts in a field Atlas doesn't know, or can't read, must never be dropped without a word: that is how an order
// goes out without its stop loss, and how a plan covers more than he was shown. Same on the phone and in the Rust core.

const ARGS = {
  trade_order: ['account', 'symbol', 'side', 'qty', 'notional', 'type', 'limit', 'stop', 'stop_loss', 'take_profit'],
  trade_close: ['account', 'symbol'],
  trade_plan: ['account', 'summary', 'symbols', 'sides', 'max_orders', 'max_order_usd', 'max_contracts', 'hours'],
};
/** Fields [tool] doesn't have, said so the AI can ask again; or null. */
function unknownArgs(tool, args) {
  const odd = Object.keys(args || {}).filter((k) => !ARGS[tool].includes(k) && given(args[k])).sort();
  return odd.length ? `Nothing was sent: ${tool} has no field called ${odd.join(', ')}. Its fields are ${ARGS[tool].join(', ')}. Ask again with the right one.` : null;
}
/** The order in trade_order's fields, as check() takes it: { order } or { error }. */
function askedOrder(args) {
  const x = args || {}, error = unknownArgs('trade_order', x) || (typeof x.symbol === 'string' && x.symbol.trim() ? null : 'Nothing was sent: say which symbol.');
  if (error) return { error };
  const order = { symbol: x.symbol, side: given(x.side) ? x.side : '', type: given(x.type) ? x.type : given(x.limit) ? 'limit' : 'market' };
  for (const [from, to] of [['qty', 'qty'], ['notional', 'notional'], ['limit', 'limit'], ['stop', 'stop'], ['stop_loss', 'stopLoss'], ['take_profit', 'takeProfit']]) if (given(x[from])) order[to] = x[from];
  return { order };
}
/** A list of words the AI gave ([] when it gave none), or null when it can't be read: read as "none" it would mean "any". */
function wordsOf(v) {
  if (!given(v)) return [];
  return Array.isArray(v) && v.every((x) => typeof x === 'string' && x.trim()) ? [...new Set(v.map((x) => x.trim().toUpperCase()))] : null;
}
/** The plan in trade_plan's fields, exactly as it would be saved: { plan } or { error }. planText() says it from there. */
function planOf(args, account, now) {
  const x = args || {}, L = limitsFor(account), odd = unknownArgs('trade_plan', x);
  if (odd) return { error: odd };
  if (typeof x.summary !== 'string' || !x.summary.trim()) return { error: 'Describe the plan (strategy, entries and exits, risk per trade) in summary.' };
  // a number that can't be read would fall back to the most the account allows
  for (const k of ['max_orders', 'max_order_usd', 'max_contracts', 'hours']) if (given(x[k]) && !usable(numberOf(x[k]))) return { error: `${k} isn't a number that can be used.` };
  const symbols = wordsOf(x.symbols), sides = wordsOf(x.sides);
  if (!symbols || symbols.length > 10) return { error: 'symbols must be a list of up to 10 symbols, like ["BTCUSDT"].' };
  if (!sides || sides.some((s) => s !== 'BUY' && s !== 'SELL')) return { error: 'sides must be a list with "buy", "sell" or both.' };
  const bad = [...new Set([...badLimits(L, false), ...badLimits(L, true)])];
  if (bad.length) return { error: `This account's limits can't be read (${bad.join(', ')}). The user can set them again in Me → Trading.` };
  const asked = (k, most) => Math.min(given(x[k]) ? numberOf(x[k]) : most, most);
  const hours = Math.max(1, Math.min(given(x.hours) ? numberOf(x.hours) : 24, 24 * 7));
  return { plan: { accountId: account.id, summary: x.summary.slice(0, 1200), symbols, sides: sides.map((s) => s.toLowerCase()),
    maxOrders: Math.max(1, Math.floor(Math.min(given(x.max_orders) ? numberOf(x.max_orders) : 1, L.maxOrdersPerDay))), maxOrderUsd: asked('max_order_usd', L.maxOrderUsd), maxContracts: Math.floor(asked('max_contracts', L.maxContracts)),
    expiresAt: now + Math.floor(hours * 3600e3), used: 0, confirmed: false } };
}
/** What he approves, in words: made from the plan as it is saved and nothing else, so what he reads is what holds. */
function planText(p, label, now) {
  const each = `${money(p.maxOrderUsd)} (spot) or ${p.maxContracts} contract(s) (futures)`;
  const where = p.symbols.length ? `only in ${p.symbols.join(', ')}` : 'in any symbol the account allows', which = p.sides.length === 1 ? `${p.sides[0]} only` : 'buy or sell';
  return `Covers up to ${p.maxOrders} LIVE order(s), each up to ${each}.\n\n${label}\n${p.summary}\n\nWhat Atlas will hold it to: up to ${p.maxOrders} order(s) ${where} (${which}), each at most ${each}, for ${Math.round((p.expiresAt - now) / 360e3) / 10} hours. Every account limit still applies. Losses are possible; nothing is guaranteed.`;
}

// ---------------------------------------------------------------- the check

/**
 * order:  { symbol, side: 'buy'|'sell', qty?, notional?, type: 'market'|'limit'|'stop', limit?, stop?, stopLoss?, takeProfit?, closing? }
 * inst:   { tickSize, qtyStep, minQty, minNotional, pointValue (1 for spot), integerQty, futures, base, quote (what it is priced in, from the broker) }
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

/** A futures contract worth less than this, or whose price step is worth less than a cent, can't be real: its risk would read as nothing. */
const CONTRACT_MIN_USD = 100, TICK_MIN_USD = 0.01;
/** Prices further apart than this (the dearest over the cheapest) can't all be right, so LIVE asks. */
const APART = 1.2;

function check(order, inst, market, account, state, plan) {
  const L = limitsFor(account), live = account.mode === 'live';
  const reasons = [], no = (code, text) => { if (code !== 'bad_instrument' || !reasons.some((r) => r.code === code)) reasons.push({ code, text }); };   // (one unreadable step can be behind several prices: said once)
  const side = String(order.side || '').toLowerCase();
  const type = String(given(order.type) ? order.type : 'market').toLowerCase();
  const sym = String(order.symbol || '').toUpperCase();
  const closing = !!order.closing;
  const futures = !!inst.futures;
  const pv = inst.pointValue == null ? 1 : positive(inst.pointValue) ? inst.pointValue : NaN;   // none: spot (1)

  const dollars = inDollars(inst, sym), usd = dollars ? pv : NaN;   // usd: what one unit is worth in dollars, per point of its price; not known, so never shown or covered, in any other currency

  if (side !== 'buy' && side !== 'sell') no('side', 'Say buy or sell.');
  if (!['market', 'limit', 'stop'].includes(type)) no('type', 'The order type must be market, limit or stop.');
  else {
    // a price in a field this order doesn't use was meant for something: never dropped without a word (R26-R2)
    if (given(order.limit) && type !== 'limit') no('unused_price', `A limit price was given, but this is a ${type} order. Use type limit, or leave limit out.`);
    if (given(order.stop) && type !== 'stop') no('unused_price', `A stop price was given, but this is a ${type} order. For a stop loss use stop_loss; to enter at a stop price use type stop.`);
  }
  if (given(order.qty) && given(order.notional)) no('two_sizes', 'Give a quantity or an amount in dollars, not both.');
  if (!sym.trim()) no('no_symbol', 'Say which symbol.');
  if (state.killed && !closing) no('killed', 'Trading is stopped (the stop switch is on). Only the user can turn it back on, in Me → Trading.');
  if (live && futures && !L.allowDerivatives && !closing) no('derivatives_off', 'This is a LIVE futures account and futures trading is off for it. The user can turn it on in Me → Trading.');
  if (!closing && L.symbols && L.symbols.length && !L.symbols.some((s) => symbolAllowed(sym, s))) no('symbol', `${sym} isn't on this account's allowed list (${L.symbols.join(', ')}).`);
  if (!closing && !inHours(L.hours, state.minuteOfDay, state.isoDay)) no('hours', `It's outside the trading hours set for this account (${L.hours.start}–${L.hours.end}).`);
  if (!closing && !(pv > 0)) no('bad_instrument', "This instrument's point value (its contract size) isn't a readable number, so the order can't be sized or checked.");
  if (!closing && !dollars) no('currency', futures ? `Atlas opens a contract only when it knows for certain what its price is worth in dollars, and ${sym} isn't on that list. Your limits couldn't be checked for it, so nothing was sent. Closing a position you already have in it still works.` : !(typeof inst.quote === 'string' && inst.quote) ? "Atlas couldn't read what this pair is priced in, so what the order is worth can't be checked against this account's limits. Try again in a moment." : "Atlas can't be sure that this pair is priced in dollars, so what the order is worth can't be checked against this account's limits. Use the coin's pair in USDT, USDC or USD.");
  // a Treasury is quoted in 32nds of a point: 110'16 is 110.5, and a price written 110.16 by mistake isn't one of its steps
  if (inst.thirtySeconds === true) for (const k of ['limit', 'stop', 'stopLoss', 'takeProfit']) { const p = numberOf(order[k]); if (Number.isFinite(p) && !onStep(p, numberOf(inst.tickSize))) { no('fraction', `${sym} is quoted in 32nds of a point, and ${p} isn't one of its prices. Written as a decimal, 110'16 is 110.5. Give the price as a decimal that fits its step of ${inst.tickSize}.`); break; } }

  // the price this order will (roughly) fill at
  const first = side === 'buy' ? market.ask : market.bid;   // none (or 0): the last price; one that can't be read is never replaced
  let ref = type === 'limit' ? numberOf(order.limit) : type === 'stop' ? numberOf(order.stop) : numberOf(given(first) && numberOf(first) !== 0 ? first : market.last);
  if (type === 'limit' && !usable(ref)) no('price_needed', 'A limit order needs a limit price.');
  if (type === 'stop' && !usable(ref)) no('price_needed', 'A stop order needs a stop price.');
  // (closing at market needs no price: it goes through without a value shown, and a LIVE one still asks)
  if (!reasons.some((r) => r.code === 'price_needed') && !usable(ref) && !(closing && type === 'market')) no('no_price', "There's no current price for this symbol, so the order can't be sized or checked.");
  if (reasons.length) return { ok: false, reasons };
  if (!usable(ref)) ref = NaN;   // (closing at market: its value is shown as unknown)
  // the price that is sent, so the value and the risk are worked out from it
  if (type !== 'market' && usable(numberOf(roundTo(ref, inst.tickSize)))) ref = numberOf(roundTo(ref, inst.tickSize));
  // The price its size is judged by: the dearest of its own and the market's, whichever is wrong. A buy limit can't cost
  // more than its limit, so that one counts as it is.
  const quotes = [market.bid, market.ask, market.last], seen = quotes.map(numberOf).filter(usable);
  const at = type === 'limit' && side === 'buy' ? ref : usable(ref) ? Math.max(ref, ...seen) : NaN;
  // LIVE asks when that can't be trusted: a price is missing or unreadable, or they are far apart
  const doubt = !closing && (seen.length < 2 || quotes.some((x) => given(x) && numberOf(x) !== 0 && !usable(numberOf(x))) || Math.max(ref, ...seen) > Math.min(ref, ...seen) * APART);

  // size
  let qty;
  if (given(order.qty)) qty = numberOf(order.qty);
  else if (given(order.notional)) qty = futures ? NaN : numberOf(order.notional) / at;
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
  const estUsd = qn * at * usd;
  const least = (v) => (!given(v) ? 0 : known(v) ? numberOf(v) : NaN);
  const minQty = least(inst.minQty), minNotional = futures ? 0 : least(inst.minNotional);
  // (closing: a smallest size that can't be right is left to the broker, so it never keeps him in a position)
  if (!closing && !(minQty >= 0 && minNotional >= 0)) no('bad_instrument', "This instrument's smallest order isn't a readable number, so the order can't be checked.");
  else if (!(qn > 0) || qn < minQty - 1e-12) no('too_small', `That's below the smallest order for ${sym} (${inst.minQty || step}).`);
  else if (estUsd < minNotional - 1e-9) no('too_small', `That's below the smallest order value for ${sym} (${money(minNotional)}).`);
  else if (!closing && !usable(estUsd)) no('unknown_size', "The order's value can't be worked out, so it can't be checked against this account's limits.");
  if (!closing && futures && (at * pv < CONTRACT_MIN_USD || numberOf(inst.tickSize) * pv < TICK_MIN_USD)) no('bad_instrument', "This contract's size can't be right (a contract would be worth almost nothing), so what the order can lose can't be known.");
  // a price that was asked for and can't be read refuses the order: it must never go out without its stop loss or its limit
  const px = (wanted, v, what) => {
    if (!wanted) return null;
    const p = usable(numberOf(v)) ? roundTo(v, inst.tickSize) : null;
    if (p != null && usable(Number(p))) {
      if (Math.abs(Number(p) - numberOf(v)) <= numberOf(v) * 0.01) return p;
      no('bad_instrument', `This instrument's price step can't be right: it would move the ${what} to ${p}.`);
      return null;
    }
    if (usable(numberOf(v)) && !usable(numberOf(inst.tickSize))) no('bad_instrument', "This instrument's price step isn't a readable number, so the order's prices can't be set.");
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
  if (sl != null) worst = Math.abs(ref - Number(sl)) * qn * usd;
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
    if (unread(state.dayStartEquity) || unread(state.equity) || (live && !starts(state.dayStartEquity))) no('no_equity', "Couldn't read this account's equity, so today's loss can't be checked against the daily limit. Try again in a moment.");
    else if (lost >= L.maxDailyLossUsd - 1e-9) no('daily_loss', `Today's loss is ${money(lost)}, at the daily limit of ${money(L.maxDailyLossUsd)}. No new trades until tomorrow.`);
    else if (stopRisk != null && lost + stopRisk > L.maxDailyLossUsd + 1e-9) no('risk_exceeds', `If this goes wrong it could lose ${money(worst)}; with ${money(lost)} lost today that passes the daily limit of ${money(L.maxDailyLossUsd)}. Use a smaller size or a tighter stop.`);
  }
  if (reasons.length) return { ok: false, reasons };

  const norm = { symbol: sym, side, type, qty: q, price, stop: stopPx, stopLoss: sl, takeProfit: tp, closing };
  const byPlan = live && !doubt && planCovers(plan, account, norm, estUsd, futures, state);
  const byLimits = live && !doubt && !byPlan && standingCovers(state.standing, account, norm, estUsd, worst, futures, state);
  const needsApproval = (live && !byPlan && !byLimits) || (closing && !dollars);   // closing what isn't surely priced in dollars always asks, PAPER too
  return { ok: true, order: norm, needsApproval, coveredByPlan: byPlan, coveredByLimits: byLimits, estUsd, worstCaseUsd: worst, summary: summary(account, norm, estUsd, worst, futures) + (inst.thirtySeconds === true ? inThirtySeconds(norm) : '') + (live && doubt ? " Atlas couldn't confirm the current price, so check it before you approve." : '') };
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

/** Does the cover an order goes by (v: check()'s answer) still hold, by his plan and his limits as they are at this moment? Asked again as it is counted (PC-R11). */
function stillCovers(v, account, state, futures, plan, standing) {
  return (v.coveredByPlan === true && planCovers(plan, account, v.order, v.estUsd, futures, state)) || (v.coveredByLimits === true && standingCovers(standing, account, v.order, v.estUsd, v.worstCaseUsd, futures, state));
}

/** An amount he decides on: one that is there but under a cent never reads "$0.00". */
const shown = (x) => (x > 0 && x < 0.005 ? 'less than $0.01' : money(x));
function summary(account, o, estUsd, worst, futures) {
  const mode = account.mode === 'live' ? 'LIVE' : 'PAPER';
  const what = `${o.side.toUpperCase()} ${o.qty}${futures ? (Number(o.qty) === 1 ? ' contract' : ' contracts') : ''} ${o.symbol}`;
  const at = o.type === 'limit' ? `limit ${o.price}` : o.type === 'stop' ? `stop ${o.stop}` : 'at market';
  const parts = [`${mode} · ${account.name}: ${what} ${at} (about ${futures ? shown(estUsd) + ' of contract value' : shown(estUsd)}).`];
  if (o.stopLoss) parts.push(`Stop loss ${o.stopLoss}.`);
  if (o.takeProfit) parts.push(`Take profit ${o.takeProfit}.`);
  parts.push(o.closing ? 'This closes or reduces a position.' : worst == null ? 'Worst case: no stop, so the loss isn\'t capped.' : o.stopLoss ? `Worst case: about ${shown(worst)} lost if the stop is hit (more if the price jumps past it).` : `Worst case: the whole ${shown(worst)} if the price went to zero; there's no stop.`);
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

// ---------------------------------------------------------------- which position he means (R26-R13)
/**
 * The position asked for by [asked], among those held ([{symbol, contractId?}]): { at } (its place), { many: [symbols] } when
 * more than one fits, or { none: true }. A coin goes by its own name or its dollar pair ("BTC", "BTC/USDT"), a future by its
 * root in any month held ("NQ" finds NQH6, never MNQH6) or by its contract id.
 */
function heldMatch(asked, held) {
  const list = Array.isArray(held) ? held : [], id = String(asked == null ? '' : asked).trim().toUpperCase(), plain = (x) => x.toUpperCase().replace(/[^A-Z0-9]/g, ''), key = plain(id);
  if (!key) return { none: true };
  const exact = list.findIndex((p) => plain(String(p.symbol)) === key || (given(p.contractId) && String(p.contractId).toUpperCase() === id));
  if (exact >= 0) return { at: exact };
  const fits = list.map((p, i) => i).filter((i) => {
    const sym = plain(String(list[i].symbol));
    return given(list[i].contractId) ? sym.startsWith(key) && /^[FGHJKMNQUVXZ][0-9]{1,2}$/.test(sym.slice(key.length)) : sym === key + 'USDT' || (key.endsWith('USD') && sym === key + 'T');
  });
  return fits.length === 1 ? { at: fits[0] } : fits.length ? { many: fits.map((i) => String(list[i].symbol)) } : { none: true };
}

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

// ------------------------------------------------------------------ Rust decides (rules.js)
//
// The functions above are the JavaScript copies; what the rest of the app gets is below: Rust first, the copy when Rust can't.
// These rules hold his money: both copies answer every time, and if they ever differ the stricter answer holds, or nothing is sent (rules.js, strict).
const { strict, same, noNaN } = require('./rules');
const DIFFER = "Nothing was sent: Atlas's two checks of this didn't agree. Try again, or do it in your broker's own app.";
const ASKED = " Atlas's two checks of this order didn't agree on everything, so it asks you. Look at it closely before you approve.";
/** What the check looks at in an account: never its connection. */
const acct = (a) => (a ? { id: a.id, name: a.name, mode: a.mode, limits: a.limits } : a);
/** A contract size that is there but couldn't be read (NaN) must reach Rust as that, not as "none", which means 1: then an order of a contract worth $420,000 would count as $21,000. */
const instOf = (i) => (i && Number.isNaN(i.pointValue) ? { ...i, pointValue: 'unreadable' } : i);
/**
 * Two answers about one order that aren't the same. Only asked when something in them differs or is missing, whatever it is, so there is no list of fields to
 * keep complete: the order is refused, or he is asked. Never "it may go".
 * - A yes needs both, and the very same order in both. Anything else sends nothing, unless it closes a position: then he is asked.
 * - Both yes, but anything at all differs (what covers it, whether he's asked, its value, its words, a field left out or a new one): he is asked.
 * - It counts against his plan if either copy says the plan covers it, so a plan never covers more orders than he approved.
 */
const stricterCheck = (r, own) => {
  if (own.ok !== true) return own;
  // closing: refusing would leave him in the position, so he is asked, with the app's own order (PC-R12)
  if (own.order.closing) return { ...own, needsApproval: true, coveredByPlan: own.coveredByPlan === true || !!(r && r.coveredByPlan === true), coveredByLimits: own.coveredByLimits === true && !!(r && r.coveredByLimits === true), summary: own.summary + ASKED };
  const x = r && typeof r === 'object' ? r : {}, why = x.ok === false && Array.isArray(x.reasons) ? x.reasons.filter((q) => q && typeof q.code === 'string' && typeof q.text === 'string' && q.text) : [];
  if (why.length) return { ok: false, reasons: why };
  if (x.ok !== true || !same(x.order, own.order)) return { ok: false, reasons: [{ code: 'differ', text: DIFFER }] };
  return { ...own, needsApproval: true, coveredByPlan: own.coveredByPlan === true || x.coveredByPlan === true, coveredByLimits: own.coveredByLimits === true && x.coveredByLimits === true, summary: own.summary + ASKED };
};
// ---- futures: the same as rust/crates/atlas-rules/src/futures.rs, which says so too or it isn't (LIVE-R7). The sources: docs/rewrite/futures-dollars.md.
/** 'name code-in-the-id dollars-per-point step...': '-' where ProjectX's documentation doesn't give the code. */
const CONTRACTS = ('ES EP 50 0.25, MES MES 5 0.25, NQ ENQ 20 0.25, MNQ MNQ 2 0.25, RTY RTY 50 0.1, M2K M2K 5 0.1, EMD EMD 100 0.1, YM - 5 1, MYM - 0.5 1, NKD NKD 5 5, MBT MBT 0.1 5, ' +
  'MET GMET 0.1 0.5, 6A DA6 100000 0.00005, M6A M6A 10000 0.0001, 6B BP6 62500 0.0001, M6B M6B 6250 0.0001, 6C CA6 100000 0.00005, 6E EU6 125000 0.00005, ' +
  'M6E M6E 12500 0.0001, E7 EEU 62500 0.0001, 6J JY6 12500000 0.0000005, 6S SF6 125000 0.00005, 6M MX6 500000 0.00001, 6N NE6 100000 0.00005, HE HE 400 0.025, ' +
  'LE GLE 400 0.025, GF GF 500 0.025, CL - 1000 0.01, MCL - 100 0.01, QM NQM 500 0.025, NG - 10000 0.001, MNG - 1000 0.001, QG NQG 2500 0.005, RB - 42000 0.0001, ' +
  'HO - 42000 0.0001, GC - 100 0.1, MGC - 10 0.1, SI - 5000 0.005, SIL - 1000 0.005 0.01, HG - 25000 0.0005, MHG - 2500 0.0005, PL - 50 0.1, ZC - 50 0.25, ZW - 50 0.25, ' +
  'ZS - 50 0.25, ZM - 100 0.1, ZL - 600 0.01 0.005, ZT - 2000 0.00390625, ZF - 1000 0.0078125, ZN - 1000 0.015625, TN - 1000 0.015625, ZB - 1000 0.03125, UB - 1000 0.03125, ' +
  'SR3 SR3 2500 0.005 0.0025').split(', ').map((l) => l.split(' '));
const THIRTY_SECONDS = new Set('ZT ZF ZN TN ZB UB'.split(' '));
const NAMED = /^([A-Z0-9]+?)([FGHJKMNQUVXZ])([0-9]{1,2})$/, CONTRACT_ID = /^CON\.F\.US\.([A-Z0-9]+)\.([FGHJKMNQUVXZ])([0-9]{2})$/;
/** Is this contract surely worth dollars, and quoted in 32nds? Its name, step, worth of a step, month and id must all be those of one contract on the list. */
function contractOf(id, name, tick, value) {
  const i = CONTRACT_ID.exec(String(id)), n = NAMED.exec(String(name).toUpperCase()), near = (a, b) => Math.abs(a - b) <= b * 1e-6; if (!i || !n) return { dollars: false, thirtySeconds: false };
  const known = CONTRACTS.some((c) => c[1] === i[1]);
  const fits = CONTRACTS.some(([a, code, worth, ...steps]) => a === n[1] && steps.some((t) => near(tick, Number(t)) && near(value, Number(t) * Number(worth))) && (code === '-' ? !known : code === i[1]));
  const dollars = fits && i[2] === n[2] && i[3].endsWith(n[3]); return { dollars, thirtySeconds: dollars && THIRTY_SECONDS.has(n[1]) };
}
/** Which contract of the prop firm's search he means: { at }, or { error }, the words for him. SI is never SIL. */
function pickContract(asked, list) {
  const s = String(asked || '').trim().toUpperCase(), name = (c) => String(c.name || '').toUpperCase(), all = list.map((_c, i) => i);
  const whole = all.filter((i) => s && name(list[i]) === s), fits = whole.length ? whole : all.filter((i) => list[i].activeContract === true && (NAMED.exec(name(list[i])) || [])[1] === s);
  if (fits.length && new Set(fits.map((i) => String(list[i].id || '').split('.')[3] || '')).size === 1) return { at: fits[0] };
  const names = [...new Set((fits.length ? fits : all).map((i) => list[i]).filter((c) => c.name).map((c) => (c.description ? `${c.name} (${c.description})` : c.name)))].slice(0, 10);
  return { error: names.length ? `${s} isn't the name of one contract, so nothing was done. These were found: ${names.join('; ')}. Say which one, by its name.` : `No contract called ${s} found. Try the root (NQ, ES, GC, MNQ) or the full name (NQZ6).` };
}
const onStep = (p, tick) => tick > 0 && Math.abs(p / tick - Math.round(p / tick)) < 1e-6;
/** A price as Treasuries are quoted: 110.515625 is 110'16.5. */
const quoted = (p) => { const n = (p - Math.floor(p)) * 32; return `${Math.floor(p)}'${String(Math.floor(n)).padStart(2, '0')}${String(n - Math.floor(n)).slice(1)}`; };
const inThirtySeconds = (o) => { const l = [['price', 'limit'], ['stop', 'stop'], ['stopLoss', 'stop loss'], ['takeProfit', 'take profit']].filter(([k]) => o[k] != null && Number.isFinite(numberOf(o[k]))).map(([k, w]) => `${w} ${quoted(numberOf(o[k]))}`); return l.length ? ` In 32nds: ${l.join(', ')}.` : ''; };
const contractOfR = (id, name, tick, value) => strict('trade.contract', () => noNaN({ id: String(id), name: String(name), tickSize: tick, tickValue: value }), () => contractOf(id, name, tick, value), (r, own) => ({ dollars: r.dollars === true && own.dollars, thirtySeconds: own.thirtySeconds || r.thirtySeconds === true }));
const pickContractR = (asked, list) => strict('trade.pickContract', () => ({ asked: String(asked), list: list.map((c) => ({ id: String(c.id || ''), name: String(c.name || ''), description: String(c.description || ''), activeContract: c.activeContract === true })) }), () => pickContract(asked, list), () => ({ error: `Atlas can't be sure which contract ${asked} is, so nothing was done. Say its full name (NQZ6).` }));
const checkR = (order, inst, market, account, state, plan) => strict('trade.check', () => noNaN({ order, inst: instOf(inst), market, account: acct(account), state, plan: plan || null }), () => check(order, inst, market, account, state, plan), stricterCheck);
const floorToR = (value, step) => strict('trade.round', () => noNaN({ value, step }), () => floorTo(value, step), () => null, (o) => o.floor);
const roundToR = (value, step) => strict('trade.round', () => noNaN({ value, step }), () => roundTo(value, step), () => null, (o) => o.round);
const moneyR = (x) => strict('trade.money', () => ({ x: Number(x) }), () => money(x), (_r, own) => own);
const symbolAllowedR = (sym, entry) => strict('trade.symbol', () => ({ sym: String(sym || ''), entry: String(entry || '') }), () => symbolAllowed(sym, entry), () => false);
const inHoursR = (hours, minuteOfDay, isoDay) => strict('trade.inHours', () => ({ hours: hours || null, minuteOfDay, isoDay }), () => inHours(hours, minuteOfDay, isoDay), () => false);
const unknownArgsR = (tool, args) => strict('trade.unknownArgs', () => ({ tool, args: noNaN(args || {}) }), () => unknownArgs(tool, args), (r, own) => own || r);
const askedOrderR = (args) => strict('trade.asked', () => ({ args: noNaN(args || {}) }), () => askedOrder(args), (r, own) => (own.error ? own : r.error ? r : { error: DIFFER }));
const planOfR = (args, account, now) => strict('trade.plan', () => noNaN({ args: args || {}, account: acct(account), now }), () => planOf(args, account, now), (r, own) => (own.error ? own : r.error ? r : { error: DIFFER }));
const planTextR = (p, label, now) => strict('trade.planText', () => noNaN({ plan: p, label: String(label), now }), () => planText(p, label, now), (_r, own) => own);
const rollDayR = (state, day, equity) => strict('trade.rollDay', () => noNaN({ state, day, equity }), () => rollDay(state, day, equity),
  (r, own) => ({ ...own, dayStartEquity: own.dayStartEquity == null || r.dayStartEquity == null ? null : Math.max(own.dayStartEquity, r.dayStartEquity), ordersToday: Math.max(Number(own.ordersToday) || 0, Number(r.ordersToday) || 0) }));
const heldMatchR = (asked, held) => strict('trade.held', () => ({ asked: asked == null ? null : String(asked), held: (Array.isArray(held) ? held : []).map((p) => ({ symbol: p.symbol, contractId: p.contractId })) }), () => heldMatch(asked, held), () => ({ none: true }));
const positionsOf = (ps) => noNaN((Array.isArray(ps) ? ps : []).map((p) => p && { symbol: p.symbol, size: p.size, type: p.type, contractId: p.contractId }));
const orderOf = (o) => (o ? { symbol: o.symbol, side: o.side } : null);
/** An order that may protect a position is kept: 'yes' over 'unsure' over 'no'. */
const guardOfR = (order, positions) => strict('trade.guard', () => ({ order: orderOf(order), positions: positionsOf(positions) }), () => guardOf(order, positions), (r, own) => (r === 'yes' || own === 'yes' ? 'yes' : 'unsure'));
const protectsPositionR = (order, positions) => strict('trade.protects', () => ({ order: orderOf(order), positions: positionsOf(positions) }), () => protectsPosition(order, positions), () => true);
const stops = (state, rec) => noNaN({ state: state ? { killed: state.killed, killedAt: state.killedAt, resumedAt: state.resumedAt, stopId: state.stopId, stops: state.stops } : {}, rec: rec ?? null });
const stopIdOfR = (state) => strict('trade.stop', () => stops(state, null), () => stopIdOf(state), (r, own) => own || r, (o) => o.stopId);
const stopRecordR = (state) => strict('trade.stop', () => stops(state, null), () => stopRecord(state), (r, own) => (r && r.killed && !(own && own.killed) ? r : own), (o) => o.record);
/** (Taking a stop in only ever stops trading, so a stop either copy sees is taken.) */
const stopFromOtherR = (state, rec) => strict('trade.stop', () => stops(state, rec), () => stopFromOther(state, rec), (r, own) => own || r, (o) => o.fromOther);
/** (the list that surely holds this stop) */
const addStopR = (stopsHad, id) => strict('trade.addStop', () => ({ stops: stopsHad || [], id: String(id) }), () => addStop(stopsHad, id), (_r, own) => own);

module.exports = { contractOf: contractOfR, pickContract: pickContractR, given, unknownArgs: unknownArgsR, askedOrder: askedOrderR, planOf: planOfR, planText: planTextR, numberOf, sane, usable, sendable, heldMatch: heldMatchR, guardOf: guardOfR, protectsPosition: protectsPositionR, stopIdOf: stopIdOfR, stopRecord: stopRecordR, stopFromOther: stopFromOtherR, addStop: addStopR, symbolAllowed: symbolAllowedR, DEFAULT_LIMITS, PAPER_LIMITS, limitsFor, floorTo: floorToR, roundTo: roundToR, decimalsOf, inHours: inHoursR, starts, rollDay: rollDayR, lossToday, check: checkR, planCovers, standingCovers, stillCovers, summary, bybitPayload, money: moneyR };
