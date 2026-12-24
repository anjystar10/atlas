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
    need(a.limits.hours == null || isObject(a.limits.hours), 'hours');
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
 * file (2 seconds, then the user is asked to try again or quit). A damaged one is kept aside first, then reads as none.
 *
 * deps: fs, dir, log(line); wait(ms); ask(name): resolves to true to try again, false when Atlas is closing;
 * lost(name, copy): a damaged file was kept aside. checks: name → check(value). fresh: name → the text a damaged file
 * reads as instead of nothing (bots' permissions: ask before everything).
 */
function createPageFiles({ fs, dir, log = () => {}, wait, ask, lost = () => {}, checks = {}, fresh = {}, now = Date.now }) {
  const never = new Promise(() => {});
  const waiting = new Set();
  async function until(name, step) {
    for (let i = 1; ; i++) {
      try { const r = step(); waiting.delete(name); return r; } catch (e) {
        waiting.add(name);
        if (i % 10) { await wait(200); continue; }
        log(`${name}: can't be read (${why(e)}); left as it is`);
        if (!(await ask(name))) return never;   // closing: the page must not go on without it
      }
    }
  }
  /** Waits until [name] can be read (or isn't there). Its bytes, or null. */
  const bytes = (name) => until(name, () => readRaw(fs, path.join(dir, name)));
  /** Its text, or null when there's none. */
  async function read(name) {
    const raw = await bytes(name); if (raw == null) return null;
    const t = raw.toString('utf8');
    try { const v = JSON.parse(t); if (checks[name]) checks[name](v); return t; } catch {}
    const copy = await until(name, () => asideCopies({ fs, dir, name, now }).keep(raw));
    log(`${name}: damaged; kept aside`); lost(name, copy);
    return fresh[name] ?? null;
  }
  /** Throws while [name] is waited for: the page doesn't know yet what's in it, so it may not write it. */
  const mayWrite = (name) => { if (waiting.has(name)) throw new Error(`${name} can't be read yet, so it isn't written over`); };
  return { read, bytes, mayWrite };
}

module.exports = { createSettingsFile, createPageFiles, checkTrading, checkConnections, checkBots, checkEmail };
