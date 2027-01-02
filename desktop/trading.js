// Atlas trading on the PC: the app's side (main process). Accounts and today's numbers in Atlas's data folder;
// the API keys encrypted by Windows for this user (Electron safeStorage = DPAPI), never synced and never shown to the
// page or the model; every action written to Documents/Atlas Bot/Trading/trading-log.csv (it shows in the Library).
// What each tool does is in tradecore.js; the risk engine in traderules.js; the brokers in brokers.js.
'use strict';
const { app, safeStorage, dialog, Notification, BrowserWindow } = require('electron');
const path = require('path');
const fs = require('fs');
const crypto = require('crypto');
const brokers = require('./brokers');
const { createSealedFile, mergeByName, namedBook } = require('./sealedfile');
const { createSettingsFile, checkTrading } = require('./settingsfile');
const R = require('./traderules');
const { createTrading } = require('./tradecore');

const FILE = () => path.join(app.getPath('userData'), 'trading.json');
const SECRETS = () => path.join(app.getPath('userData'), 'trading-keys.bin');
const LOG_DIR = () => path.join(app.getPath('documents'), 'Atlas Bot', 'Trading');

// trading.json (settingsfile.js): what couldn't be read is never written over, and while it can't be, everything here is
// CLOSED: no accounts, trading stopped, nothing sent. A stop that comes then can't be written into the file, so it's
// kept in memory and in trading-stop.json, and goes into the settings as soon as they can be read.
const settings = createSettingsFile({ fs, dir: path.dirname(FILE()), name: path.basename(FILE()), check: checkTrading, log: (l) => console.log('[trading] ' + l) });
const stopNote = createSettingsFile({ fs, dir: path.dirname(FILE()), name: 'trading-stop.json', check: (s) => { if (!s || typeof s !== 'object') throw new TypeError('stop'); }, log: (l) => console.log('[trading] ' + l) });
const CLOSED = Symbol('closed');   // marks what get() answers while the settings can't be read (a copy keeps it; JSON doesn't)
const WHY = {
  unread: "Atlas couldn't read your trading settings (accounts and limits) just now, so no order goes out and nothing was changed. The file is kept as it is and tried again each time.",
  damaged: "Your trading settings file (accounts and limits) is damaged, so no order goes out. Atlas keeps the damaged file. To go on, connect your account again in Me → Trading and set its limits.",
};
let data = null;
let problem = null;       // why the settings can't be used: null | 'unread' | 'damaged'
let pendingStop = null;   // a stop that isn't in trading.json yet
let looking = null;       // looks again by itself while a stop waits to go in
/** Saves the settings; an error says so in plain words (its own hold paths). */
function save1(d) { try { settings.write(d); } catch (e) { throw Object.assign(new Error(`Atlas couldn't save your trading settings just now (${e.code || e.constructor.name}), so nothing was changed or sent. Try again in a moment.`), { plain: true }); } }
const stopped = (s, stop) => ({ ...s, killed: true, killedAt: stop.killedAt || Date.now(), killReason: stop.killReason || '', plans: {}, standing: {},
  ...(stop.cancel ? { cancelOrders: stop.cancel, cancelTried: false } : {}), ...(stop.stopId ? { stopId: stop.stopId, stops: R.addStop(s.stops, stop.stopId) } : {}) });
/** The stop that couldn't go into trading.json, or null. One that can't be read counts as a stop. */
function waitingStop() {
  if (pendingStop) return pendingStop;
  const r = stopNote.read();
  return r.problem ? { killReason: "a stop that couldn't be read" } : r.value;
}
/** Cancels the open orders a waiting stop couldn't, now that the accounts can be seen; what came of it is shown. */
const finish = () => setImmediate(() => core.finishStop().then((r) => { if (r) { said = r; tell(); } }).catch(() => {}));
/** Looks again by itself while a stop waits to go in: from when it's pressed, and from when one is found after a restart (R13-R12). */
function lookAgain() {
  if (looking) return;
  looking = setInterval(() => { try { store.get(); } catch {} if (data) { clearInterval(looking); looking = null; } }, 5000); if (looking.unref) looking.unref();
}
function forgetStop() { pendingStop = null; clearInterval(looking); looking = null; try { fs.unlinkSync(path.join(path.dirname(FILE()), stopNote.name)); } catch {} }
const store = {
  get() {
    if (data) return data;
    const r = settings.read(); problem = r.problem;
    const stop = waitingStop();
    if (problem) { const s = { accounts: [], killed: true, killReason: 'the trading settings could not be read' }; if (stop) lookAgain(); return { ...(stop ? stopped(s, stop) : s), [CLOSED]: true }; }
    data = r.value || { accounts: [] };
    // (one already taken in, whose note couldn't be deleted, doesn't stop trading a second time)
    if (stop && !(stop.stopId && (data.stops || []).includes(stop.stopId))) { data = stopped(data, stop); try { settings.write(data); } catch { pendingStop = stop; if (data.cancelOrders) finish(); return data; } }
    if (stop) forgetStop();
    if (data.cancelOrders) finish();
    return data;
  },
  set(d) {
    // made from what a closed get() answered: it must never replace settings that are there
    if (d[CLOSED]) throw new Error(WHY[problem] || 'Your trading settings can be read again. Try once more.');
    save1(d); data = d;   // saved first: a change that couldn't be saved doesn't hold (a higher limit, or trading turned back on)
  },
  /** Counts what was already sent: it holds in this run even when it can't be saved. Returns false when it couldn't be. */
  count(d) {
    if (d[CLOSED]) return false;
    data = d; try { settings.write(d); return true; } catch { return false; }
  },
  /** In memory only, without waiting for the disk: a close that is on its way. count() saves it. */
  hold(d) { if (!d[CLOSED]) data = d; },
  /** Why the settings can't be used just now (a sentence), or null. */
  problem() { this.get(); return problem ? WHY[problem] : null; },
  /**
   * The stop switch: always takes hold. { saved: false when it couldn't be saved anywhere (it then holds until Atlas closes),
   * waits: the settings can't be read, so it goes in later }. own: he pressed it here, so the open orders go too: by the
   * caller, or, if it waits, once it goes in. Decided here, at once: the settings may be readable again a moment later.
   */
  stop(stop, own = false) {
    this.get(); if (own && !data) stop = { ...stop, cancel: stop.killedAt };
    const before = data ? null : waitingStop(); if (before && before.cancel) stop = { ...stop, cancel: stop.cancel || before.cancel };
    if (data) { data = stopped(data, stop); try { settings.write(data); return { saved: true, waits: false }; } catch {} }
    pendingStop = stop;
    lookAgain();
    let saved = true; try { stopNote.write(stop); } catch { saved = false; }
    return { saved, waits: !data };
  },
  /**
   * The user connects an account while the settings are damaged: the damaged file is kept aside first, and new settings
   * start with trading STOPPED, because whether the stop switch was on, and his limits, can't be known.
   */
  startAgain(accounts) {
    if (problem !== 'damaged' || settings.read().problem !== 'damaged') throw new Error(WHY[problem] || 'Your trading settings can be read again. Try once more.');
    const stop = waitingStop(); let aside;
    try { aside = settings.keepAside(); } catch (e) { throw new Error(`Atlas couldn't keep a copy of the damaged trading settings (${e.constructor.name}), so nothing was changed.`); }
    const d = { ...stopped({ accounts }, stop || { killReason: 'the trading settings were damaged' }), aside };
    save1(d); data = d; problem = null; forgetStop();
    if (d.cancelOrders) finish();
  },
};
// The keys (trading-keys.bin, account id → keys) keep their name and format. Since 0.12.2 a keys file Windows can't
// decrypt is never written over: it's kept aside and merged back when it opens (sealedfile.js); before, the next account
// saved replaced it, and every other account's keys were gone. Keys that can't be unlocked mean no order (fails closed).
let keysBook = null;
function keys() {
  if (!keysBook) keysBook = namedBook(createSealedFile({ fs, dir: path.dirname(SECRETS()), name: path.basename(SECRETS()), safeStorage,
    merge: (main, parked) => mergeByName(main, parked, (id) => !!store.problem() || settings.hasAside() || store.get().accounts.some((a) => a.id === id)), log: (l) => console.log('[trading] ' + l) }));
  return keysBook;
}
const LOCKED = "Atlas couldn't unlock this account's keys just now (they're kept), so nothing was sent. Try again in a moment.";

const csv = (v) => { const s = String(v == null ? '' : v); return /[",\n]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s; };
const COLS = ['at', 'account', 'mode', 'action', 'symbol', 'side', 'qty', 'type', 'price', 'stopLoss', 'takeProfit', 'result', 'orderId', 'note'];
function audit(e) {
  try {
    fs.mkdirSync(LOG_DIR(), { recursive: true });
    const f = path.join(LOG_DIR(), 'trading-log.csv');
    if (!fs.existsSync(f)) fs.writeFileSync(f, COLS.join(',') + '\n');
    fs.appendFileSync(f, COLS.map((k) => csv(k === 'at' ? new Date(e.at).toISOString() : e[k])).join(',') + '\n');
  } catch {}
}
function local() {
  const d = new Date();
  const pad = (n) => String(n).padStart(2, '0');
  return { day: `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`, minuteOfDay: d.getHours() * 60 + d.getMinutes(), isoDay: d.getDay() === 0 ? 7 : d.getDay() };
}
let said = null;                 // what came of the open orders after a waiting stop, until he has seen it
let tell = () => {};             // main.js: redraw the page
function notify(title, body) { try { if (Notification.isSupported()) new Notification({ title, body: String(body || '').slice(0, 400) }).show(); } catch {} }

const core = createTrading({ store, secretFor: (id) => { const s = keys().get(id); if (!s && keys().problem()) throw new brokers.BrokerError(LOCKED, 'setup'); return s || null; }, makeBroker: (a, s) => brokers.make(a, s), audit, local, notify });

// ---------------------------------------------------------------- what the app's page may see and do

/** Accounts without secrets, for Me → Trading and the brief. */
function list() {
  const d = store.get();
  if ((d.accounts || []).length) keys().all();   // what the notice below is about (kept in memory once it opens)
  return { killed: !!d.killed, unread: !!problem, accounts: (d.accounts || []).map((a) => ({ ...a, limits: R.limitsFor(a), today: (d.days || {})[a.id] || null, plan: (d.plans || {})[a.id] || null })),
    stopResult: said ? said.said : null,
    notice: problem ? WHY[problem] : d.aside ? `Your earlier trading settings were damaged and are kept aside (${d.aside}). Trading is stopped: check each account's limits before you turn it back on.`
      : keys().problem() ? "Atlas couldn't unlock some accounts' keys just now. They're kept and tried again each time; no order goes out without them." : null };
}
/** Add or change an account. A secret is only replaced when a new one is given. Changing mode to LIVE asks on screen. */
async function save(win, acc, secret) {
  if (store.problem() && problem === 'unread') return { error: WHY.unread };
  const was = store.get().accounts.find((x) => x.id === acc.id);
  const a = { id: was ? was.id : 'acct-' + crypto.randomBytes(5).toString('hex'), name: String(acc.name || '').trim().slice(0, 60) || 'Trading account',
    broker: acc.broker === 'projectx' ? 'projectx' : 'bybit', mode: acc.mode === 'live' ? 'live' : 'paper',
    base: acc.broker === 'projectx' ? (String(acc.base || '').trim() || 'https://api.topstepx.com') : undefined,
    remoteId: acc.remoteId != null && acc.remoteId !== '' ? Number(acc.remoteId) : undefined,
    // limits are only ever set in Limits (setLimits). The page sends back the limits it was shown, defaults included, so
    // they are not taken from it: an edit must not turn PAPER's practice-sized defaults into this account's own limits.
    // Becoming LIVE starts from the LIVE defaults: limits set for practice don't carry over to real money.
    limits: becomesLive(acc, was) ? undefined : (was && was.limits) || undefined, default: !!acc.default, updatedAt: Date.now() };
  if (a.broker === 'projectx' && !/^https:\/\/[a-z0-9.-]+(:\d+)?$/i.test(a.base)) return { error: 'The prop firm address must look like https://api.topstepx.com' };
  if (a.mode === 'live' && (!was || was.mode !== 'live')) {
    const r = await dialog.showMessageBox(win, { type: 'warning', buttons: ['Make It LIVE', 'Keep It Paper'], defaultId: 1, cancelId: 1, title: 'Real money',
      message: `Make “${a.name}” a LIVE account?`, detail: `Orders will use real money. Each LIVE order shows you what it is and its worst case, and waits for your OK (or a plan you confirmed). Its limits start at the LIVE defaults (${R.money(R.DEFAULT_LIMITS.maxOrderUsd)} or ${R.DEFAULT_LIMITS.maxContracts} contract an order, ${R.money(R.DEFAULT_LIMITS.maxDailyLossUsd)} loss a day, ${R.DEFAULT_LIMITS.maxOrdersPerDay} trades a day); change them in Limits. Losses are possible.` });
    if (r.response !== 0) return { error: 'Kept as paper.' };
  }
  if (secret && Object.values(secret).some((v) => v)) { try { keys().put(a.id, secret); } catch (e) { return { error: "The keys couldn't be saved: " + e.message }; } }
  else if (!was) return { error: 'The keys are needed.' };
  // read again only now: a stop may have come in while the question above was open, and must not be undone here
  const d = store.get();
  const accounts = [...d.accounts];
  const i = accounts.findIndex((x) => x.id === a.id); if (i >= 0) accounts[i] = a; else accounts.push(a);
  try { if (problem === 'damaged') store.startAgain(accounts); else store.set({ ...d, accounts }); } catch (e) { return { error: e.message }; }
  return { ok: a.id };
}
/** An account that becomes LIVE now (new, or PAPER until now). */
function becomesLive(acc, was) { return acc.mode === 'live' && (!was || was.mode !== 'live'); }
function remove(id) {
  if (store.problem()) return { error: WHY[problem] };
  // the keys go first: if they can't be removed now (Windows refused), nothing changes and the user is told
  const k = keys();
  if (k.get(id) || k.problem()) { try { k.remove(id); } catch (e) { return { error: "The account wasn't removed: " + e.message }; } }
  const d = store.get();
  store.set({ ...d, accounts: (d.accounts || []).filter((a) => a.id !== id) });
  return true;
}
/** Limits are the user's alone (the page, never the model). */
function setLimits(id, limits) {
  const d = store.get(); const accounts = (d.accounts || []).map((a) => a.id === id ? { ...a, limits: cleanLimits(limits), updatedAt: Date.now() } : a);
  store.set({ ...d, accounts }); return true;
}
function cleanLimits(l = {}) {
  const n = (v, lo, hi) => { const x = Number(v); return Number.isFinite(x) ? Math.max(lo, Math.min(hi, x)) : undefined; };
  const out = { maxOrderUsd: n(l.maxOrderUsd, 1, 1e7), maxContracts: n(l.maxContracts, 1, 100), maxDailyLossUsd: n(l.maxDailyLossUsd, 1, 1e7),
    maxOpenPositions: n(l.maxOpenPositions, 1, 50), maxOrdersPerDay: n(l.maxOrdersPerDay, 1, 200),
    symbols: Array.isArray(l.symbols) ? l.symbols.map((s) => String(s).trim().toUpperCase()).filter(Boolean).slice(0, 30) : undefined,
    hours: l.hours && /^\d{1,2}:\d{2}$/.test(l.hours.start || '') && /^\d{1,2}:\d{2}$/.test(l.hours.end || '') ? { start: l.hours.start, end: l.hours.end, days: (l.hours.days || []).filter((x) => x >= 1 && x <= 7) } : null,
    allowDerivatives: !!l.allowDerivatives };
  Object.keys(out).forEach((k) => out[k] === undefined && delete out[k]);
  return out;
}
/** Checks a connection works; for ProjectX also lists the firm's accounts so the user can pick one. */
async function test(acc, secret) {
  try {
    const s = secret && Object.values(secret).some((v) => v) ? secret : keys().get(acc.id);
    if (!s) return { error: keys().problem() && acc.id ? LOCKED : 'The keys are needed.' };
    // the same account save() would store: Bybit's address comes from the mode alone (the form also carries the prop firm
    // field, which must never send a Bybit key elsewhere), and a prop firm's address must be https
    const broker = acc.broker === 'projectx' ? 'projectx' : 'bybit';
    const base = broker === 'projectx' ? (String(acc.base || '').trim() || 'https://api.topstepx.com') : undefined;
    if (broker === 'projectx' && !/^https:\/\/[a-z0-9.-]+(:\d+)?$/i.test(base)) return { error: 'The prop firm address must look like https://api.topstepx.com' };
    const b = brokers.make({ broker, mode: acc.mode === 'live' ? 'live' : 'paper', base, remoteId: acc.remoteId || undefined }, s);
    if (broker === 'projectx') { const list = await b.accounts(); return { ok: true, accounts: list }; }
    const a = await b.account();
    return { ok: true, equity: a.equity };
  } catch (e) { return { error: e.message }; }
}
async function resume(win) {
  if (store.problem()) return { error: WHY[problem] };   // it can't be known what would be turned on
  const r = await dialog.showMessageBox(win, { type: 'question', buttons: ['Turn Trading Back On', 'Keep It Stopped'], defaultId: 1, cancelId: 1, title: 'Trading', message: 'Turn trading back on?', detail: 'Atlas will be able to place orders again, inside each account\'s limits (LIVE orders still ask you).' });
  if (r.response !== 0) return false;
  try { core.resume(); } catch (e) { return { error: `Trading is still stopped. ${e.message}` }; }
  said = null;
  return true;
}

/**
 * Pre-approved LIVE limits: LIVE orders inside them go without a tap. Only from Me → Trading, and only after the user
 * confirms in a native dialog (the page and the model can't answer it). lim null turns them off (no dialog needed).
 */
async function setStanding(win, id, lim) {
  if (!lim) { core.setStanding(id, null); return { ok: true }; }
  const a = (store.get().accounts || []).find((x) => x.id === id); if (!a) return { error: 'No such account.' };
  const syms = (Array.isArray(lim.symbols) ? lim.symbols : String(lim.symbols || '').split(/[\s,]+/)).map((x) => String(x).trim().toUpperCase()).filter(Boolean);
  if (!syms.length) return { error: 'List the instruments these limits cover.' };
  const r = await dialog.showMessageBox(win, { type: 'warning', buttons: ['Pre-approve These Trades', 'Cancel'], defaultId: 1, cancelId: 1, title: 'LIVE trading without a tap',
    message: `Let Atlas place LIVE orders on ${a.name} without asking you each time?`,
    detail: `Only ${syms.join(', ')}; at most $${Number(lim.maxOrderUsd) || 0} (spot) or ${Number(lim.maxContracts) || 0} contract(s) per order; at most $${Number(lim.maxDailyLossUsd) || 0} lost in a day; for ${Math.max(1, Math.min(Number(lim.days) || 7, 90))} days. Every account limit still applies, and anything outside these still asks. This is real money: losses are possible.` });
  if (r.response !== 0) return { ok: false };
  const v = core.setStanding(id, lim);
  return v && v.error ? v : { ok: true, standing: v };
}

/**
 * This PC's stop for the other device, or null. Trading that is closed only because the settings couldn't be read here is
 * not a stop the user made, so it isn't passed on.
 */
function stopRecord() { const d = store.get(); return (d[CLOSED] || d.aside) && !d.stopId ? null : core.stopRecord(); }

module.exports = { core, onChange: (f) => { tell = f; },  list, save, remove, setLimits, setStanding, test, resume, stopRecord, stopFromOther: (rec) => core.stopFromOther(rec), stopAll: (reason) => core.run('trade_stop_all', { reason: reason || 'from the tray' }) };
