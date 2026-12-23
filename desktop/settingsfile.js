// A plain settings file of the PC's main process, and the rule that what couldn't be read is never written over (board
// R13). Used by trading.js for trading.json: the accounts, the user's limits, today's counts and the stop switch. The
// phone's half is SettingsFile.kt; the encrypted stores have had the same rule since 0.12.2 (sealedfile.js).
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
  }
  need(d.killed == null || typeof d.killed === 'boolean', 'killed');
  for (const k of ['days', 'plans', 'standing']) if (d[k] != null) { need(isObject(d[k]), k); for (const v of Object.values(d[k])) need(v == null || isObject(v), k); }
  for (const v of Object.values(d.days || {})) need(!v || number(v.ordersToday), 'ordersToday');
}

module.exports = { createSettingsFile, checkTrading };
