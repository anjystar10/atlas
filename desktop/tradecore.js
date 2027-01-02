// Atlas trading: what each trading tool does, start to finish. Storage, secrets, the clock and the network are passed
// in (trading.js gives the real ones; the tests give fakes), so the whole path is tested without Electron.
//
// The rule that matters: an order is only ever sent from send(), and send() is only reached after check() passed with
// fresh numbers from the broker. LIVE orders also need the user's OK (a ticket the user approved on screen), unless a
// plan the user confirmed covers them. The model never approves anything and can't lift the stop switch.
'use strict';
const R = require('./traderules');
const { BrokerError } = require('./brokers');

/** What a broker's error says when the order certainly wasn't placed. ('unprotected' was: it filled. No broker here says it any more.) */
const REFUSED = new Set(['killed', 'changed', 'refused', 'auth', 'busy', 'unsupported', 'symbol', 'no_price', 'setup']);
const TICKET_MS = 3 * 60e3;   // an approval request is good for 3 minutes

/** What every answer to a close that didn't go through ends with (R26-R5). */
const STILL_OPEN = " The position is still open: try again in a moment, or close it in your broker's own app.";

function createTrading(deps) {
  const { store, secretFor, makeBroker, now = () => Date.now(), local } = deps;
  // (what is written down or shown after an order went out must never make it read as "not sent")
  const audit = (e) => { try { deps.audit(e); } catch {} }, notify = (...x) => { try { if (deps.notify) deps.notify(...x); } catch {} };
  const tickets = new Map();
  const brokers = new Map();

  function accounts() { return store.get().accounts || []; }
  function pick(ref) {
    const list = accounts();
    if (!list.length) throw new BrokerError('No trading account is connected yet. The user can connect one in Me → Trading (Bybit, or a prop firm on ProjectX such as TopstepX).', 'setup');
    if (ref == null || ref === '') { if (list.length === 1) return list[0]; const d = list.find((a) => a.default); if (d) return d; throw new BrokerError(`Say which account: ${list.map((a) => a.name).join(', ')}.`, 'which'); }
    const r = String(ref).toLowerCase();
    const a = list.find((x) => x.id === ref) || list.find((x) => x.name.toLowerCase() === r) || list.filter((x) => x.name.toLowerCase().includes(r)).reduce((m, x, i, all) => (all.length === 1 ? x : m), null);
    if (!a) throw new BrokerError(`There's no trading account called "${ref}". Connected: ${list.map((x) => x.name).join(', ')}.`, 'which');
    return a;
  }
  function broker(a) {
    const key = a.id + ':' + (a.updatedAt || 0);
    if (!brokers.has(key)) {
      const s = secretFor(a.id);
      if (!s) throw new BrokerError(`The keys for ${a.name} are missing; connect it again in Me → Trading.`, 'setup');
      brokers.set(key, makeBroker(a, s));
    }
    return brokers.get(key);
  }
  const label = (a) => `${a.mode === 'live' ? 'LIVE' : 'PAPER'} · ${a.name}`;

  /** Today's state for an account, rolled over to a new day (local time) with the equity just read. */
  function dayState(a, equity, closing = false) {
    const s = store.get(); const day = local().day;
    const per = { ...(s.days || {}) };
    per[a.id] = R.rollDay(per[a.id] || {}, day, equity);
    try { store.set({ ...s, days: per }); } catch (e) { if (!closing) throw e; }   // closing never waits for the disk
    return per[a.id];
  }
  /** Asked right before anything that opens a position goes out: the stop switch, or a change he made meanwhile, stops it (R26-R8). */
  function still(a) {
    const s = store.get(), x = (s.accounts || []).find((y) => y.id === a.id);
    if (s.killed) throw new BrokerError('Trading is stopped (the stop switch is on). Nothing was sent.', 'killed');
    if (!x || (x.updatedAt || 0) !== (a.updatedAt || 0)) throw new BrokerError('This account or its limits were changed while the order was being checked. Nothing was sent. Ask again.', 'changed');
  }
  /**
   * Before an order goes out: it's counted, on disk, against today's trades and its plan. Throws, with nothing sent, when it
   * can't be. Returns how to take that back (for an order that certainly didn't go through). (R13-R7)
   */
  function reserve(a, byPlan, sure, symbol, assessed) {
    const s = store.get(), day = local().day, cur = (s.days || {})[a.id] || {}, plan = keyOf((s.plans || {})[a.id]);
    // the stop switch, or another order, may have come in while the broker was answering
    still(a); sure();
    if (cur.day === day && (cur.ordersToday || 0) >= R.limitsFor(a).maxOrdersPerDay) throw new BrokerError("Today's number of trades is used up. Nothing was sent.", 'orders');
    // orders sent since his positions were read may be positions by now: two at once never pass the most he allows (LIVE-R3)
    const mine = (going.get(a.id) || []).filter((g) => now() - g.at < 600e3), most = R.limitsFor(a).maxOpenPositions;
    if (!R.room(assessed.state.openSymbols, mine.filter((g) => !g.done || g.done > assessed.since).map((g) => g.symbol), symbol, most)) throw new BrokerError(`With the orders sent a moment ago there may already be ${most} open positions, the most this account allows. Nothing was sent.`, 'orders');
    const add = (n) => {
      const x = store.get(), d = R.rollDay((x.days || {})[a.id] || {}, day, null), p = (x.plans || {})[a.id];
      const next = { ...x, days: { ...(x.days || {}), [a.id]: { ...d, ordersToday: Math.max(0, (d.ordersToday || 0) + n) } } };
      if (byPlan && p && keyOf(p) === plan) next.plans = { ...x.plans, [a.id]: { ...p, used: Math.max(0, (p.used || 0) + n) } };
      return next;
    };
    store.set(add(1));
    const g = { symbol, at: now(), done: 0 }; going.set(a.id, [...mine, g]);
    return { sent: () => { g.done = ++turn; }, back: () => { going.set(a.id, going.get(a.id).filter((x) => x !== g)); if (((store.get().days || {})[a.id] || {}).day === day) { try { store.set(add(-1)); } catch {} } } };   // can't be saved: it stays counted
  }
  /** Saves a count of what was already sent. It must never fail the order's answer: that would read as "not sent". */
  function count(s) { if (store.count) return store.count(s); store.set(s); return true; }
  function planFor(a) { const p = (store.get().plans || {})[a.id]; return p && (!p.expiresAt || p.expiresAt > now()) ? p : null; }
  /** Which plan this is: a count goes to, and comes back from, the very plan he confirmed, never the one he made after it (LIVE-R4). */
  const keyOf = (p) => (p ? [p.id, p.confirmedAt, p.expiresAt].join(' ') : '');
  /**
   * A close takes its place in the plan before it goes out, so two never share the last one (LIVE-R2): in memory, as closing never waits for the disk.
   * keep(): saved, now that it was sent. back(): it certainly didn't go through.
   */
  function takePlace(a) {
    const key = keyOf((store.get().plans || {})[a.id]);
    const add = (n) => { const s = store.get(), p = (s.plans || {})[a.id]; return p && keyOf(p) === key ? { ...s, plans: { ...s.plans, [a.id]: { ...p, used: Math.max(0, (p.used || 0) + n) } } } : s; };
    try { if (store.hold) store.hold(add(1)); else store.set(add(1)); } catch {}   // (never keeps him in a position)
    return { keep: () => count(store.get()), back: () => { count(add(-1)); } };
  }
  /** Orders on their way, or sent a moment ago, by account; turn: what came before what. */
  const going = new Map(); let turn = 0;

  // ---------------------------------------------------------------- the check, with fresh numbers

  async function assess(a, order) {
    const b = broker(a), since = ++turn;
    const inst = await b.inst(order.symbol);
    // closing needs neither a price nor the account's numbers: without them its value isn't shown, and a LIVE one asks (R26-R5)
    const closing = !!order.closing, orNone = (none) => (e) => { if (!closing) throw e; return none; };
    const market = await b.quote(inst.symbol).catch(orNone({}));
    const acct = await b.account().catch(orNone({ equity: null, positions: [] }));
    const d = dayState(a, acct.equity, closing);
    const t = local();
    const state = { killed: !!store.get().killed, day: d.day, dayStartEquity: d.dayStartEquity, equity: acct.equity, ordersToday: d.ordersToday || 0,
      openSymbols: (acct.positions || []).map((p) => p.symbol), minuteOfDay: t.minuteOfDay, isoDay: t.isoDay, now: now(), standing: (store.get().standing || {})[a.id] || null };
    const v = R.check({ ...order, symbol: inst.symbol }, inst, market, a, state, planFor(a));
    return { v, inst, market, acct, b, state, since };
  }

  /** [yes]: he approved this very order (its ticket was just taken). */
  async function send(a, verdict, assessed, yes) {
    // LIVE without a question: does the cover still hold, by the settings as they are at this very moment? (PC-R11)
    const sure = () => {
      if (a.mode !== 'live' || yes || R.stillCovers(verdict, a, { ...assessed.state, now: now() }, !!assessed.inst.futures, planFor(a), (store.get().standing || {})[a.id] || null)) return;
      throw new BrokerError('What you had approved for this was used up or changed meanwhile, so nothing was sent.', 'cover');
    };
    // the one place an order leaves Atlas
    // the price it fills at: a stop entry fills at its stop, so its brackets are measured from there (as check() measured the risk)
    const o = { ...verdict.order, refPrice: verdict.order.type === 'limit' ? verdict.order.price : verdict.order.type === 'stop' ? verdict.order.stop : R.numberOf(assessed.market[verdict.order.side === 'buy' ? 'ask' : 'bid'] || assessed.market.last) };
    const tag = 'atlas-' + now().toString(36) + '-' + Math.random().toString(36).slice(2, 6);
    if (!R.sendable(o)) throw new BrokerError(`A number in this order can't be right, so nothing was sent.${o.closing ? " The position is still open: close it in your broker's own app if you need to." : ''}`, 'refused');
    // closing only lowers risk, so it never waits for the disk; it doesn't count as a trade
    if (o.closing) sure();
    const place = o.closing && verdict.coveredByPlan ? takePlace(a) : null;
    const order = o.closing ? null : reserve(a, verdict.coveredByPlan, sure, o.symbol, assessed);
    let res;
    try {
      if (o.closing && o.closeContract && assessed.b.closeContract) { await assessed.b.closeContract(o.closeContract); res = { id: 'close', tag }; }
      else res = await assessed.b.place(o, tag);
    } catch (e) {
      // no (readable) answer after the order went out: it may be at the broker. Counted against today's limits (fail
      // closed) and reported as unknown, so it is checked rather than sent a second time.
      if (!(e instanceof BrokerError && (e.code === 'network' || e.code === 'bad_reply'))) {
        if (e instanceof BrokerError && REFUSED.has(e.code)) { if (order) order.back(); if (place) place.back(); }   // it certainly didn't go through; anything else stays counted
        else { if (order) order.sent(); if (place) place.keep(); }
        throw e;
      }
      if (order) order.sent(); if (place) place.keep();
      audit({ at: now(), account: a.name, mode: a.mode, action: o.closing ? 'close' : 'order', symbol: o.symbol, side: o.side, qty: o.qty, type: o.type, price: o.price || '', stopLoss: o.stopLoss || '', takeProfit: o.takeProfit || '', result: 'unknown', orderId: tag, note: e.message });
      if (a.mode === 'live') notify(`${label(a)}: order may have gone through`, verdict.summary);
      return `Not sure it went through: ${e.message} The order was sent, so it may have been placed. ${verdict.summary}\nDon't send it again: check trade_account (open orders and positions) first.${a.mode === 'live' ? ' This was a LIVE order with real money.' : ''}`;
    }
    if (order) order.sent();
    const saved = place ? place.keep() : true;
    audit({ at: now(), account: a.name, mode: a.mode, action: o.closing ? 'close' : 'order', symbol: o.symbol, side: o.side, qty: o.qty, type: o.type, price: o.price || '', stopLoss: o.stopLoss || '', takeProfit: o.takeProfit || '', result: 'sent', orderId: res.id, note: (res.notes || []).join('; ') || (verdict.needsApproval ? '' : verdict.coveredByPlan ? 'inside the confirmed plan' : verdict.coveredByLimits ? 'inside your pre-approved LIVE limits' : '') });
    if (a.mode === 'live') notify(`${label(a)}: order sent`, verdict.summary);
    return `Sent. ${verdict.summary}\nOrder id: ${res.id}${res.notes && res.notes.length ? '\n' + res.notes.join('\n') : ''}\n${a.mode === 'live' ? 'This was a LIVE order with real money.' : 'PAPER: no real money.'} Check fills with trade_account.${saved ? '' : "\nToday's count couldn't be saved, so it only holds until Atlas closes."}`;
  }

  function ticketFor(kind, a, payload, summary) {
    const id = 't' + now().toString(36) + Math.random().toString(36).slice(2, 8);
    tickets.set(id, { kind, accountId: a.id, payload, summary, expires: now() + TICKET_MS });
    return id;
  }
  function takeTicket(id, kind) {
    const t = tickets.get(id); tickets.delete(id);
    if (!t || t.kind !== kind) throw new BrokerError('That approval has expired or was already used. Ask again.', 'ticket');
    if (t.expires < now()) throw new BrokerError('That approval has expired (3 minutes). Check the price again and ask again.', 'ticket');
    return t;
  }

  const refused = (a, order, v) => {
    audit({ at: now(), account: a.name, mode: a.mode, action: 'refused', symbol: String(order.symbol || '').toUpperCase(), side: order.side || '', qty: order.qty || order.notional || '', type: order.type || 'market', result: 'refused', note: v.reasons.map((r) => r.code).join(' ') });
    const out = `Not done (${label(a)}): ${v.reasons.map((r) => r.text).join(' ')}`;
    return { out: order.closing && !out.includes('still open') ? out + STILL_OPEN : out };
  };

  // ---------------------------------------------------------------- the tools

  /** The account an approval was made for (never whatever the model names now). */
  function ticketAccount(t) { const a = accounts().find((x) => x.id === t.accountId); if (!a) throw new BrokerError('That account was removed.', 'which'); return a; }

  /** Sends it without a question; if the cover it went by is gone by now, nothing was sent and he is asked. */
  async function sendOr(ask, a, as) {
    try { return { out: await send(a, as.v, as, false) }; } catch (e) { if (e instanceof BrokerError && e.code === 'cover') return ask(); throw e; }
  }

  async function order(args, opts) {
    if (opts.ticket) {
      const t = takeTicket(opts.ticket, 'order'); const a = ticketAccount(t);
      const fresh = await assess(a, t.payload);   // fresh numbers: the stop switch, today's loss and limits still decide
      if (!fresh.v.ok) return refused(a, t.payload, fresh.v);
      return { out: await send(a, fresh.v, fresh, true) };
    }
    const a = pick(args.account);
    const { order, error } = R.askedOrder(args);
    if (error) return { out: `Error: ${error}` };
    const as = await assess(a, order);
    if (opts.prepare && !(as.v.ok && as.v.needsApproval)) return { ok: true };   // nothing to ask; the real run checks again
    if (!as.v.ok) return refused(a, order, as.v);
    const ask = () => {
      const frozen = { ...as.v.order, qty: as.v.order.qty, notional: undefined, limit: as.v.order.price, stop: as.v.order.stop };
      const ticket = ticketFor('order', a, frozen, as.v.summary);
      return { need: as.v.summary, ticket, title: a.mode === 'live' ? 'Place This LIVE Order?' : 'Place This PAPER Order?', button: 'Place Order' };
    };
    return as.v.needsApproval ? ask() : sendOr(ask, a, as);
  }

  async function close(args, opts) {
    if (opts.ticket) {
      const t = takeTicket(opts.ticket, 'close'); const a = ticketAccount(t);
      const fresh = await assess(a, t.payload);
      if (!fresh.v.ok) return refused(a, t.payload, fresh.v);
      fresh.v.order.closeContract = t.payload.closeContract;
      return { out: await send(a, fresh.v, fresh, true) };
    }
    const a = pick(args.account), odd = R.unknownArgs('trade_close', args) || (typeof args.symbol === 'string' && args.symbol.trim() ? null : 'Nothing was sent: say which symbol to close.');
    if (odd) return { out: `Error: ${odd}${STILL_OPEN}` };
    const b = broker(a);
    const co = await b.closeOrder(args.symbol);
    if (!co.closing && opts.prepare) return { ok: true };
    if (!co.closing) {
      const name = String(args.symbol).trim().toUpperCase();
      if (co.unsure) return { out: `${label(a)}: Atlas couldn't tell which position ${name} is, so nothing was closed. It may still be open: say its full name, or close it in your broker's own app.` };
      if (co.many) return { out: `${label(a)}: which one do you mean, ${co.many.join(' or ')}? Nothing was closed. Say its full name.` };
      return { out: `${label(a)}: there's no open position in ${name}. ${co.held.length ? `Open: ${co.held.join(', ')}.` : 'Nothing is open.'}` };
    }
    const as = await assess(a, co);
    if (opts.prepare && !(as.v.ok && as.v.needsApproval)) return { ok: true };
    if (!as.v.ok) return refused(a, co, as.v);
    as.v.order.closeContract = co.closeContract;
    const ask = () => ({ need: as.v.summary, ticket: ticketFor('close', a, { ...co }, as.v.summary), title: a.mode === 'live' ? 'Close This LIVE Position?' : 'Close This PAPER Position?', button: 'Close It' });
    return as.v.needsApproval ? ask() : sendOr(ask, a, as);
  }

  async function plan(args, opts) {
    if (opts.ticket) {
      const t = takeTicket(opts.ticket, 'plan'); const a = ticketAccount(t);
      const s = store.get(); store.set({ ...s, plans: { ...(s.plans || {}), [a.id]: { ...t.payload, confirmed: true, confirmedAt: now() } } });
      audit({ at: now(), account: a.name, mode: a.mode, action: 'plan', result: 'confirmed', note: t.payload.summary });
      return { out: `Plan confirmed for ${label(a)}. Orders inside it go ahead without asking until ${new Date(t.payload.expiresAt).toLocaleString()} or ${t.payload.maxOrders} orders; every account limit still applies. Losses are possible.` };
    }
    const a = pick(args.account);
    const { plan: made, error } = R.planOf(args, a, now());
    if (error) return { out: `Error: ${error}` };
    const p = { id: 'p' + now().toString(36), ...made };
    const text = R.planText(p, label(a), now());   // from what will be saved, never from what was asked
    if (opts.prepare && a.mode !== 'live') return { ok: true };
    if (a.mode !== 'live') {
      const s = store.get(); store.set({ ...s, plans: { ...(s.plans || {}), [a.id]: { ...p, confirmed: true, confirmedAt: now() } } });
      return { out: `PAPER plan saved (no OK needed for paper):\n${text}` };
    }
    return { need: text, ticket: ticketFor('plan', a, p, text), title: 'Confirm This Trading Plan?', button: 'Confirm Plan' };
  }

  async function account(args) {
    const a = pick(args.account); const b = broker(a);
    const acct = await b.account();
    const d = dayState(a, acct.equity);
    const L = R.limitsFor(a); const lost = R.lossToday(d, acct.equity);
    const p = planFor(a);
    const lines = [`${label(a)} (${a.broker === 'bybit' ? 'Bybit spot' : 'ProjectX futures'})${store.get().killed ? ' — TRADING STOPPED (stop switch on)' : ''}`,
      `Equity: ${R.money(acct.equity)}${acct.cash != null && acct.cash !== acct.equity ? ` (cash ${R.money(acct.cash)})` : ''}. Today: ${acct.equity >= d.dayStartEquity ? 'up ' + R.money(acct.equity - d.dayStartEquity) : 'down ' + R.money(lost)} since the day started; ${d.ordersToday || 0} of ${L.maxOrdersPerDay} trades used; daily loss limit ${R.money(L.maxDailyLossUsd)}.`,
      `Positions: ${acct.positions.length ? acct.positions.map((x) => `${x.symbol} ${x.size}${x.avgPrice ? ' @ ' + x.avgPrice : ''}${x.usd ? ' (' + R.money(x.usd) + ')' : ''}`).join('; ') : 'none'}.`,
      `Open orders: ${acct.orders.length ? acct.orders.map((o) => `#${o.id} ${o.side} ${o.qty} ${o.symbol} ${o.type}${o.price ? ' ' + o.price : ''}`).join('; ') : 'none'}.`,
      p ? `Confirmed plan: ${p.used || 0} of ${p.maxOrders} orders used, until ${new Date(p.expiresAt).toLocaleString()}.` : 'No confirmed plan (LIVE orders each ask).'];
    return { out: lines.join('\n') };
  }

  async function quote(args) {
    const a = pick(args.account); const b = broker(a);
    const inst = await b.inst(args.symbol); const q = await b.quote(inst.symbol);
    return { out: `${q.symbol} (${a.broker === 'bybit' ? 'Bybit' : 'ProjectX'}${q.note ? ', ' + q.note : ''}): bid ${q.bid}, ask ${q.ask}, last ${q.last}${q.change24h != null && Number.isFinite(q.change24h) ? `, 24h ${(q.change24h * 100).toFixed(2)}%` : ''}.${inst.futures ? ` Tick ${inst.tickSize} = $${inst.tickValue}.` : ''}` };
  }

  async function history(args) {
    const a = pick(args.account); const b = broker(a);
    const h = await b.history(Math.max(1, Math.min(Number(args.days) || 7, 30)));
    if (!h.length) return { out: `${label(a)}: no fills in that time.` };
    return { out: `${label(a)}, recent fills (newest first):\n` + h.slice(0, 40).map((x) => `- ${x.time ? new Date(x.time).toLocaleString() : ''} ${x.side} ${x.qty} ${x.symbol} @ ${x.price}${x.pnl != null ? ` P&L ${x.pnl}` : ''}${x.fee ? ` fee ${x.fee}` : ''}`).join('\n') };
  }

  /** An order that may guard a position Atlas can't read. */
  const unsureGuard = (o) => `Atlas couldn't read your ${o.symbol} position, so it can't be sure this order isn't its stop loss or target. Check it at your broker.`;

  async function cancel(args) {
    const a = pick(args.account); const b = broker(a);
    const acct = await b.account();
    const which = args.order_id ? acct.orders.filter((o) => String(o.id) === String(args.order_id)) : args.all ? acct.orders : [];
    if (!which.length) return { out: args.order_id ? `${label(a)}: no open order #${args.order_id}.` : 'Say which order (order_id), or all: true.' };
    const done = [];
    for (const o of which) {
      // LIVE: the stop loss or target of an open futures position isn't cancelled here (that would leave it unprotected)
      const guard = a.mode === 'live' ? R.guardOf(o, acct.positions) : 'no';
      if (guard === 'yes') { done.push(`#${o.id} (not cancelled: it guards your open ${o.symbol} position; close the position with trade_close instead)`); continue; }
      if (guard === 'unsure') { done.push(`#${o.id} (not cancelled: ${unsureGuard(o)})`); continue; }
      try { await b.cancel(o.id, o.symbol); done.push('#' + o.id); } catch (e) { done.push(`#${o.id} (not cancelled: ${e.message})`); }
    }
    audit({ at: now(), account: a.name, mode: a.mode, action: 'cancel', result: 'sent', note: done.join(' ') });
    return { out: `${label(a)}: cancelled ${done.join(', ')}.` };   // cancelling an entry only lowers risk: no OK needed
  }

  /** The stop switch: no new orders anywhere, open orders cancelled. Only the user can turn trading back on. */
  async function stopAll(args) {
    // a new stop, with its own id: the other device stops too (sync kind "tradestop", traderules.js stopFromOther)
    const stopId = `stop-${now()}-${Math.random().toString(36).slice(2, 10)}`;
    const { saved, waits } = putStop({ killedAt: now(), killReason: String(args.reason || '').slice(0, 200), stopId }, true);
    const warn = [];
    if (!saved) warn.push("The stop couldn't be saved, so it only holds until Atlas closes: press it again after a restart.");
    if (waits) warn.push("Atlas can't read your trading settings, so open orders couldn't be cancelled yet. It cancels them once it can; until then, check them at your broker.");
    const done = waits ? { notes: [], warn: [] } : await cancelOpen(); warn.push(...done.warn);
    audit({ at: now(), account: '*', mode: '', action: 'stop_all', result: 'stopped', note: [args.reason, ...warn, ...done.notes].filter(Boolean).join('; ') });
    notify(warn.length ? 'Trading stopped, but check this' : 'Trading stopped', [...warn, 'No new orders on any account until you turn trading back on in Me → Trading.'].join(' '));
    return { out: `Trading is STOPPED on every account. ${warn.length ? warn.join(' ') + ' ' : ''}${done.notes.length ? done.notes.join('; ') + '. ' : ''}Open positions were left as they are, with their stop losses and targets (close them with trade_close if the user wants). Only the user can turn trading back on, in Me → Trading.`,
      ...(warn.length ? { warn: warn.join(' ') } : {}) };
  }
  let finishing = false;
  /**
   * A stop that came while the settings couldn't be read has just gone into them: the orders that were open when he pressed
   * it are cancelled now. cancelOrders holds that time and stays until it's done, so closing Atlas halfway loses nothing;
   * cancelTried says it was begun, so a second try leaves alone what it can't tell the age of. (R13-R12)
   */
  async function finishStop() {
    const s = store.get(); if (finishing || problem() || !s.cancelOrders) return null;
    finishing = true; let done;
    try {
      const before = Number.isFinite(s.cancelOrders) ? s.cancelOrders : s.killedAt || now();
      const first = !s.cancelTried && count({ ...s, cancelTried: true });
      done = await cancelOpen({ before, undated: first });
      const { cancelOrders, cancelTried, ...rest } = store.get(); if (cancelOrders) count(rest);
    } finally { finishing = false; }
    audit({ at: now(), account: '*', mode: '', action: 'stop_all', result: 'stopped', note: ['the settings could be read again', ...done.warn, ...done.notes].join('; ') });
    const stays = !!store.get().killed; if (!stays && !done.warn.length) return null;   // he has turned it back on meanwhile
    const said = [...done.warn, done.notes.length ? done.notes.join('; ') + '.' : done.warn.length ? '' : 'There were no open orders to cancel.', stays && 'Trading stays stopped until you turn it back on.'].filter(Boolean).join(' ');
    notify(done.warn.length ? 'Trading stopped, but check this' : 'Trading stopped: open orders checked', said);
    return { said, warn: done.warn.join(' ') || null };
  }
  /**
   * Cancels every open order that only adds risk. { notes, warn: what wasn't cancelled }. [before]: only those placed by then;
   * a later one is his own (Atlas sends none while stopped). [undated]: also those whose broker gives no time.
   */
  async function cancelOpen({ before = null, undated = true } = {}) {
    const notes = [], warn = [];
    for (const a of accounts()) {
      try {
        const b = broker(a); const acct = await b.account();
        for (const o of acct.orders) {
          // an open position's stop loss and target stay: stopping must never strip a position of its protection
          const guard = R.guardOf(o, acct.positions);
          if (guard === 'yes') { notes.push(`${a.name} #${o.id} kept (it guards the open ${o.symbol} position)`); continue; }
          if (guard === 'unsure') { warn.push(`${a.name}: order #${o.id} was left open. ${unsureGuard(o)}`); continue; }
          if (before != null && o.at > before) { warn.push(`${a.name}: order #${o.id} was placed after the stop, so Atlas left it open. Cancel it at your broker if you don't want it.`); continue; }
          if (!undated && !(o.at > 0)) { warn.push(`${a.name}: order #${o.id} is still open, and Atlas can't tell whether it's from before the stop. Check it at your broker.`); continue; }
          try { await b.cancel(o.id, o.symbol); notes.push(`${a.name} #${o.id} cancelled`); } catch (e) { warn.push(`${a.name}: order #${o.id} was NOT cancelled (${e.message}) Cancel it at your broker.`); }
        }
      } catch (e) { warn.push(`${a.name}: open orders couldn't be cancelled (${e.message}) Check them at your broker.`); }
    }
    return { notes, warn };
  }

  function accountsList() {
    const list = accounts();
    if (!list.length) return { out: 'No trading accounts are connected. The user can connect one in Me → Trading.' };
    return { out: (store.get().killed ? 'TRADING IS STOPPED (stop switch on).\n' : '') + list.map((a) => { const L = R.limitsFor(a); return `- ${a.name}: ${a.mode === 'live' ? 'LIVE (real money; each order asks unless a confirmed plan or the user\'s pre-approved limits cover it)' + (standing(a.id) ? ' [pre-approved limits on]' : '') : 'PAPER (practice; no OK needed)'}, ${a.broker === 'bybit' ? 'Bybit spot' : 'ProjectX futures'}. Limits: ${a.broker === 'bybit' ? R.money(L.maxOrderUsd) + ' per order' : L.maxContracts + ' contract(s) per order'}, ${R.money(L.maxDailyLossUsd)} daily loss, ${L.maxOrdersPerDay} trades a day, ${L.maxOpenPositions} open positions${L.symbols.length ? ', only ' + L.symbols.join('/') : ''}${L.hours ? `, ${L.hours.start}–${L.hours.end}` : ''}.`; }).join('\n') };
  }

  /** Why the accounts and limits can't be used just now (trading.js), or null. Unreadable limits mean no order. */
  const problem = () => (store.problem ? store.problem() : null);
  /** Puts a stop in the settings, or, when they can't be written, where it still holds (trading.js stop). */
  const putStop = (stop, own = false) => {
    if (store.stop) return store.stop(stop, own);
    const s = store.get(); store.set({ ...s, killed: true, ...stop, plans: {}, standing: {}, stops: R.addStop(s.stops, stop.stopId) }); return { saved: true, waits: false };
  };

  async function run(name, args = {}, opts = {}) {
    try {
      if (opts.prepare && !['trade_order', 'trade_close', 'trade_plan'].includes(name)) return { ok: true };   // only these ever ask
      if (name !== 'trade_stop_all' && problem()) throw new BrokerError(problem(), 'setup');
      switch (name) {
        case 'trade_accounts': return accountsList();
        case 'trade_account': return await account(args);
        case 'trade_quote': return await quote(args);
        case 'trade_history': return await history(args);
        case 'trade_order': return await order(args, opts);
        case 'trade_close': return await close(args, opts);
        case 'trade_cancel': return await cancel(args);
        case 'trade_plan': return await plan(args, opts);
        case 'trade_stop_all': return await stopAll(args);
        default: return { out: `Error: no trading tool called ${name}.` };
      }
    } catch (e) {
      // a file or program error's own words hold paths, and aren't his to read
      const out = `Error: ${e instanceof BrokerError || (e && e.plain) ? e.message : 'something went wrong (' + ((e && (e.code || (e.constructor && e.constructor.name))) || 'Error') + ').'}`;
      return { out: name === 'trade_close' && !out.includes('still open') ? out + STILL_OPEN : out };
    }
  }

  /**
   * The user's pre-approved LIVE limits for an account (set only from their own tap in Me → Trading; no tool can call it).
   * null clears them. Returns the saved limits, or {error}.
   */
  function setStanding(accountId, lim) {
    const s = store.get(); const all = { ...(s.standing || {}) };
    if (!lim) { delete all[accountId]; store.set({ ...s, standing: all }); audit({ at: now(), account: accountId, mode: 'live', action: 'limits', result: 'cleared', note: 'pre-approved LIVE limits turned off by the user' }); return null; }
    const a = (s.accounts || []).find((x) => x.id === accountId);
    const L = a ? R.limitsFor(a) : R.DEFAULT_LIMITS;
    const symbols = (Array.isArray(lim.symbols) ? lim.symbols : String(lim.symbols || '').split(/[\s,]+/)).map((x) => String(x).trim().toUpperCase()).filter(Boolean).slice(0, 10);
    const days = Math.max(1, Math.min(Number(lim.days) || 7, 90));
    const v = { accountId, enabled: true, symbols, setAt: now(), expiresAt: now() + days * 86400e3,
      maxOrderUsd: Math.min(Math.max(0, Number(lim.maxOrderUsd) || 0), L.maxOrderUsd), maxContracts: Math.min(Math.max(0, Number(lim.maxContracts) || 0), L.maxContracts),
      maxDailyLossUsd: Math.min(Math.max(0, Number(lim.maxDailyLossUsd) || 0), L.maxDailyLossUsd) };
    if (!symbols.length) return { error: 'List the instruments these limits cover.' };
    all[accountId] = v; store.set({ ...s, standing: all });
    audit({ at: now(), account: accountId, mode: 'live', action: 'limits', result: 'set', note: `pre-approved: ${symbols.join('/')}, ≤${R.money(v.maxOrderUsd)} or ${v.maxContracts} contract(s) per order, ≤${R.money(v.maxDailyLossUsd)} loss a day, until ${new Date(v.expiresAt).toLocaleDateString()}` });
    return v;
  }
  function standing(accountId) { const v = (store.get().standing || {})[accountId]; return v && v.expiresAt > now() ? v : null; }

  /**
   * The other device's stop switch came on (sync): no new orders here either, plans and pre-approved limits off, until the
   * user turns trading back on here. Open orders on this device's accounts are left as they are. Returns whether it stopped.
   */
  function stopFromOther(rec) {
    const s = store.get(); const id = R.stopFromOther(s, rec); if (!id) return false;
    if (s.killed && !problem()) { store.set({ ...s, stops: R.addStop(s.stops, id) }); return false; }   // already stopped here
    putStop({ killedAt: now(), killReason: 'stopped on your other device', stopId: id });
    audit({ at: now(), account: '*', mode: '', action: 'stop_all', result: 'stopped', note: 'stopped on your other device' });
    notify('Trading stopped', 'The stop switch was turned on on your other device. No new orders here either until you turn trading back on in Me → Trading.');
    return true;
  }

  /** The user (never the model) turns trading back on. */
  function resume() { const s = store.get(); const { aside, cancelOrders, cancelTried, ...rest } = s; store.set({ ...rest, killed: false, resumedAt: now() }); audit({ at: now(), account: '*', mode: '', action: 'resume', result: 'resumed', note: 'by the user' }); }

  return { run, resume, finishStop, stopFromOther, stopRecord: () => R.stopRecord(store.get()), pick, tickets, setStanding, standing };
}

module.exports = { createTrading, TICKET_MS };
