// A plain settings file of the PC's main process, and the rule that what couldn't be read is never written over (board
// R13). Used by trading.js for trading.json (the accounts, the user's limits, today's counts and the stop switch), by
// main.js for connections.json and email.json, and for every file the page keeps (createPageFiles). The phone's half is SettingsFile.kt; the encrypted stores have had the same rule since 0.12.2 (sealedfile.js).
//
// Why: a file that Windows or an antivirus held for a moment, or that was damaged, used to read as empty, and the next
// save wrote that emptiness over it: accounts, limits and the stop switch were gone.
//
// There are two ways to fail, and they need different answers:
// - 'unread': the file is there but can't be read now. There are no bytes to keep, so nothing may be written; it's
//   tried again at every use and usually comes back by itself.
// - 'damaged': the bytes are there but aren't these settings. Trying again won't help, so the user must be able to go
//   on: the bytes are first kept aside (unopened/<name>.<time>), and only then may a new file replace them. A damaged
//   file is never used in part: half a list of limits is worse than none.
//
// Nothing here logs or throws what the file holds: a JSON error quotes the text it was reading, so only its class name
// is used.
'use strict';
const path = require('path');
const { readRaw, writeAtomic, asideCopies, why } = require('./sealedfile');

/** deps: { fs, dir, name, check(value): throws when it isn't these settings, log(line), now() }. */
function createSettingsFile({ fs, dir, name, check, log = () => {}, now = Date.now }) {
  const file = path.join(dir, name);
  const aside = asideCopies({ fs, dir, name, now });
  let last = null;
  const note = (problem, w) => { if (problem !== last) { last = problem; if (problem) log(`${name}: ${problem} (${w}); left as it is`); } };

  /** { value, problem }: value is null when there's no file yet, or with a problem ('unread' | 'damaged'). */
  function read() {
    let raw, err;
    for (let i = 0; i < 2; i++) { try { raw = readRaw(fs, file); err = null; break; } catch (e) { err = e; } }   // a second try, in case it only hiccupped
    if (err) { note('unread', why(err)); return { value: null, problem: 'unread' }; }
    if (raw == null) { note(null); return { value: null, problem: null }; }
    try { const value = JSON.parse(raw.toString('utf8')); check(value); note(null); return { value, problem: null }; }
    catch (e) { note('damaged', why(e)); return { value: null, problem: 'damaged' }; }
  }
  return {
    name,
    read,
    write(value) { writeAtomic(fs, file, JSON.stringify(value)); },
    /** Copies the file as it is now, byte for byte, out of the way. Returns the copy's name; throws when that fails. */
    keepAside() { const n = aside.keep(readRaw(fs, file) || Buffer.alloc(0)); log(`${name}: a damaged file was kept aside`); return n; },
    /** Whether any damaged copy is kept. */
    hasAside: () => aside.list().length > 0,
  };
}

const isObject = (v) => !!v && typeof v === 'object' && !Array.isArray(v);
const need = (ok, what) => { if (!ok) throw new TypeError(what); };
const flag = (v) => v == null || typeof v === 'boolean';
const clock = (v) => typeof v === 'string' && /^\d{1,2}:\d{2}$/.test(v);
const text = (v) => v == null || typeof v === 'string';
const number = (v) => v == null || Number.isFinite(v) || (typeof v === 'string' && v.trim() !== '' && Number.isFinite(Number(v)));

/**
 * Throws unless [d] is trading settings through and through. A limit that isn't a number used to fall back to the
 * default or to no limit at all, so it counts as damage: no order. Same as TradingShape in SettingsFile.kt.
 */
function checkTrading(d) {
  need(isObject(d) && Array.isArray(d.accounts), 'accounts');
  for (const a of d.accounts) {
    need(isObject(a) && typeof a.id === 'string' && a.id !== '', 'account');
    if (a.limits == null) continue;
    need(isObject(a.limits), 'limits');
    for (const k of ['maxOrderUsd', 'maxContracts', 'maxDailyLossUsd', 'maxOpenPositions', 'maxOrdersPerDay']) need(number(a.limits[k]), 'limit');
    need(a.limits.symbols == null || Array.isArray(a.limits.symbols), 'symbols');
    // hours that can't be read would mean "any time" (inHours), so they mean no order. Written like this by both devices.
    const h = a.limits.hours; need(h == null || (isObject(h) && clock(h.start) && clock(h.end) && Array.isArray(h.days) && h.days.every((d) => Number.isInteger(d) && d >= 1 && d <= 7)), 'hours');
    need(flag(a.limits.allowDerivatives), 'allowDerivatives');
  }
  need(d.killed == null || typeof d.killed === 'boolean', 'killed');
  for (const k of ['days', 'plans', 'standing']) if (d[k] != null) { need(isObject(d[k]), k); for (const v of Object.values(d[k])) need(v == null || isObject(v), k); }
  for (const v of Object.values(d.days || {})) need(!v || (number(v.ordersToday) && number(v.dayStartEquity)), 'days');
  for (const k of ['plans', 'standing']) for (const v of Object.values(d[k] || {})) need(!v || ['maxOrders', 'used', 'maxOrderUsd', 'maxContracts', 'maxDailyLossUsd', 'expiresAt'].every((n) => number(v[n])), k);
}

/** connections.json: the servers and web APIs, what each may do, and their sealed tokens. */
function checkConnections(d) {
  need(isObject(d) && Array.isArray(d.servers) && (d.apis == null || Array.isArray(d.apis)), 'connections');
  for (const c of [...d.servers, ...(d.apis || [])]) {
    need(isObject(c) && typeof c.name === 'string' && c.name !== '', 'name');
    for (const k of ['url', 'base', 'trust', 'description', 'command', 'secret']) need(text(c[k]), k);
    for (const k of ['chat', 'bots', 'on']) need(flag(c[k]), k);
  }
}
/** botx.json: what bots may do without asking (policy), the bots with their budgets, skills and routines. */
function checkBots(d) {
  need(isObject(d), 'bots');
  for (const k of ['skills', 'routines', 'specialists']) need(d[k] == null || Array.isArray(d[k]), k);
  const p = d.policy; if (p == null) return;
  need(isObject(p) && text(p.level), 'policy');
  for (const k of ['modes', 'botLevels']) need(p[k] == null || isObject(p[k]), k);
  for (const k of ['rules', 'grants', 'recipients']) need(p[k] == null || Array.isArray(p[k]), k);
}
/** email.json: the account (or null, after Forget). */
function checkEmail(a) {
  need(a === null || (isObject(a) && typeof a.email === 'string' && a.email !== ''), 'email');
  if (a) for (const k of ['imap', 'smtp']) need(a[k] == null || (isObject(a[k]) && typeof a[k].host === 'string'), k);
}

/**
 * The files the page keeps in Atlas's data folder (state.json, botx.json, …). The page reads each once when it opens and
 * writes its own copy from then on, so it must never start from "nothing" because of a read error: read() waits for the
 * file. After 2 seconds the user is asked, and it keeps trying behind the question, which closes once the file reads. A
 * damaged one is kept aside first, then reads as none.
 *
 * deps: fs, dir, log(line); wait(ms); lost(name, copy): a file was kept aside. absent(name): there is none. before(name, text): what [reset] is about to drop. checks: name → check(value).
 * ask(name, { signal, canSetAside, failed }): 'again', 'aside' (his own choice: the file is moved, never deleted, and Atlas
 * starts without it) or 'quit'; signal aborts when the file reads after all. never: files that may not be set aside.
 * fresh: name → (copy) => the text a lost file reads as instead of nothing (bots' permissions: ask before everything).
 */
function createPageFiles({ fs, dir, log = () => {}, wait, ask, lost = () => {}, absent = () => {}, before = () => {}, checks = {}, fresh = {}, never: fixed = [], now = Date.now }) {
  const never = new Promise(() => {});
  const waiting = new Set();
  async function until(name, step) {
    for (let i = 1; ; i++) {
      try { const r = step(); waiting.delete(name); return r; } catch (e) {
        waiting.add(name);
        if (i % 10) { await wait(200); continue; }
        log(`${name}: can't be read (${why(e)}); left as it is`);
        const r = await asked(name, step);
        if (r.quit) return never;   // closing: the page must not go on without it
        waiting.delete(name); return r.value;
      }
    }
  }
  /** Asks, and keeps trying meanwhile. { value } (of step, or null once it's set aside) or { quit }. */
  async function asked(name, step) {
    for (let failed = false; ;) {
      const ctrl = new AbortController(); let answer = null;
      const said = ask(name, { signal: ctrl.signal, canSetAside: !fixed.includes(name), failed }).then((a) => { answer = a; }, () => { answer = 'again'; });
      while (!answer) {
        await Promise.race([said, wait(1000)]);
        if (answer) break;
        try { const value = step(); ctrl.abort(); return { value }; } catch {}
      }
      if (answer === 'quit') return { quit: true };
      try { return { value: step() }; } catch {}
      failed = false;
      if (answer === 'aside' && !fixed.includes(name)) {
        try { const copy = setAside(name); log(`${name}: set aside by the user`); gone.set(name, copy); return { value: null }; } catch (e) { failed = true; log(`${name}: couldn't be set aside (${why(e)})`); }
      }
    }
  }
  /** Moves the file, whatever it holds, into unopened/. A rename: it works on many files that can't be read. */
  function setAside(name) {
    fs.mkdirSync(path.join(dir, 'unopened'), { recursive: true });
    let t = now(); while (fs.existsSync(path.join(dir, 'unopened', `${name}.${t}`))) t++;
    fs.renameSync(path.join(dir, name), path.join(dir, 'unopened', `${name}.${t}`)); return `${name}.${t}`;
  }
  const gone = new Map();   // set aside just now: name → its new name
  const lose = (name, copy) => { lost(name, copy); return fresh[name] ? fresh[name](copy) : null; };
  /** Waits until [name] can be read (or isn't there). Its bytes, or null. */
  const bytes = (name) => until(name, () => readRaw(fs, path.join(dir, name)));
  /** Its text, or null when there's none. */
  async function read(name) {
    resets.delete(name);
    if (unwritten(name)) { reset(name); resets.delete(name); return '{}'; }   // its reset hasn't reached the disk: what's there is out of date (R13-R13)
    const raw = await bytes(name);
    if (raw == null) { const copy = gone.get(name); gone.delete(name); if (copy) return lose(name, copy); absent(name); return null; }
    const t = raw.toString('utf8');
    try { const v = JSON.parse(t); if (checks[name]) checks[name](v); return t; } catch {}
    const copy = await until(name, () => asideCopies({ fs, dir, name, now }).keep(raw)); if (copy == null) return null;
    log(`${name}: damaged; kept aside`);
    return lose(name, copy);
  }
  /** Throws while [name] is waited for: the page doesn't know yet what's in it, so it may not write it. */
  const mayWrite = (name) => { if (unwritten(name)) empty(name); if (waiting.has(name)) throw new Error(`${name} can't be read yet, so it isn't written over`); };
  const resets = new Set();
  // resets that couldn't be written yet, here and as <name>.reset beside it, so they also hold after a restart
  const owed = new Set();
  const markOf = (name) => path.join(dir, name + '.reset');
  const unwritten = (name) => owed.has(name) || fs.existsSync(markOf(name));
  /** The page saved [name] itself since: nothing is owed any more. */
  function written(name) { if (!unwritten(name)) return; owed.delete(name); try { fs.unlinkSync(markOf(name)); } catch {} }
  /**
   * Starts [name] afresh as "{}". What the page still writes from before is dropped until it has read this. When it can't be
   * written now (another program holds it), it reads as "{}" all the same, and is tried again at each read. Never throws.
   */
  function reset(name) {
    resets.add(name); owed.add(name);   // first: from here on the old one is never used
    empty(name);
  }
  function empty(name) {
    const f = path.join(dir, name);
    try { const old = readRaw(fs, f); if (old) before(name, old.toString('utf8')); writeAtomic(fs, f, '{}'); written(name); }
    catch (e) { log(`${name}: couldn't be reset (${why(e)}); what it holds isn't used`); try { fs.writeFileSync(markOf(name), '{}'); } catch {} }
  }
  return { read, bytes, mayWrite, reset, written, stale: (name) => resets.has(name) };
}

/** Does sync's place ([place], sync-state.json) say that it has sent records of one of [kinds]? */
function hasSent(place, kinds) {
  let p; try { p = JSON.parse(place); } catch { return false; }
  return isObject(p) && isObject(p.sent) && Object.keys(p.sent).some((k) => kinds.includes(k.split(':')[0]));
}

/**
 * sync-gone.json with the deletions added that sync's place ([place], sync-state.json) still had to send: without its place,
 * nothing else says that he deleted them, and they'd come back from the cloud (SY-R2). Its times are the cloud's; gone's are this PC's.
 */
function keepDeletions(place, gone) {
  let p, g; try { p = JSON.parse(place); } catch { return null; } try { g = JSON.parse(gone || '{}'); } catch { g = {}; }
  if (!isObject(p) || !isObject(p.dirty)) return null; if (!isObject(g)) g = {};
  let n = 0; for (const [k, d] of Object.entries(p.dirty)) if (d && d.del) { g[k] = Math.max(Number(g[k]) || 0, (Number(d.at) || 0) - (Number(p.skew) || 0)); n++; }
  return n ? JSON.stringify(g) : null;
}

module.exports = { createSettingsFile, createPageFiles, keepDeletions, hasSent, checkTrading, checkConnections, checkBots, checkEmail };
