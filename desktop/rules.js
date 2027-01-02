// The shared rules in Rust (rust/crates/atlas-rules), for the app's main process and, through preload.js, for its page.
//
// The same rules run on the phone. Here they are a native part, rulecore/build/atlas_rules.node (rust/crates/atlas-node), which Node loads
// like any other: no extra program, nothing to install, no setting of the page loosened (WebAssembly would have needed the page's
// security policy to allow it). Rust decides; the JavaScript copy of each rule stays and answers when Rust can't, and that is counted.
// Where most answers that approve, limit or move money are given, both are asked and the stricter one holds ([strict]).
'use strict';

/** Why it didn't load, in a few words and without this PC's folders: self_status shows it. */
const reason = (e) => String((e && e.message) || e).split(/[\r\n]/)[0].replace(/(?:\\\\\?\\)?[A-Za-z]:\\[^'"]*\\/g, '').slice(0, 200);
let native, why = '', loadMs = 0;   // native: undefined = not tried yet, null = not here
function load() {
  if (native !== undefined) return native;
  const t = process.hrtime.bigint();
  try {
    // (for the tests that hold the JavaScript to the cases by itself; it can only take Rust away)
    if (process.env.ATLAS_RULES === 'js') throw new Error('switched off for a test');
    const part = require('./rulecore/build/atlas_rules.node');
    if (JSON.parse(part.call('consent.userSaid', '{"text":"no"}')) !== 'no') throw new Error("it doesn't answer");   // it loads, and it works
    native = part;
  } catch (e) { native = null; why = reason(e); }
  loadMs = Number(process.hrtime.bigint() - t) / 1e6;
  return native;
}
const engine = () => { const n = load(); return n && n.call; };
// >>> core (the same words in desktop/rules.js and desktop/renderer/rules.js: test/rustrules.test.mjs compares them)
const counts = { rust: 0, js: 0, fallbacks: 0, differed: 0, last: '' };
/** JSON has no NaN and no Infinity: they go as words, which every rule reads as "not a number" (the phone does the same). */
const odd = (_k, v) => (typeof v === 'number' && !Number.isFinite(v) ? String(v) : v);
/** For the trading rules, where NaN means "not given", as null does; an Infinity stays something that can't be read. */
const noNaN = (x) => JSON.parse(JSON.stringify(x, (_k, v) => (v === Infinity || v === -Infinity ? String(v) : v)));
/** A time in whole milliseconds. What isn't a time is no question for Rust: it throws, and the JavaScript answers. */
const whole = (v) => { const n = Math.floor(Number(v)); if (!Number.isFinite(n)) throw new Error('not a time'); return n; };
/** This device's time zone, by name ("Africa/Lagos"). */
const zone = () => Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';

function fell(name, e) { counts.fallbacks++; counts.last = `${name}: ${String((e && e.message) || e).slice(0, 160)}`; }
/** Rust's answer, as { out }; null when Rust isn't here or couldn't answer (counted). */
function ask(name, args, read) {
  const call = engine(); if (!call) { counts.js++; return null; }
  try { const out = JSON.parse(call(name, JSON.stringify(args(), odd))), got = { out: read ? read(out) : out }; counts.rust++; return got; } catch (e) { fell(name, e); return null; }
}
/** Rule [name] in Rust. [args]() gives what it is asked with, [js]() is the JavaScript copy, which answers when Rust can't; [read] turns Rust's JSON into what the callers expect. */
function rule(name, args, js, read) { const got = ask(name, args, read); return got ? got.out : js(); }
/**
 * For most of what approves, limits or moves money (docs/rewrite/pc-rules.md lists which, and what Rust answers alone): both answer, always. When they say
 * the same, that's it. When they don't, which should never happen, it's counted and [safer](rust, own) decides: never looser than [own], whatever [rust] is;
 * and without Rust, the JavaScript alone answers as it always did. Every call needs a case in test/rustrules.test.mjs, which fails without one.
 */
function strict(name, args, js, safer, read) {
  const own = js(), got = ask(name, args, read);
  if (!got || same(got.out, own)) return own;
  counts.differed++; counts.last = `${name}: the two copies didn't agree (${apart(got.out, own)})`;
  try { return safer(got.out, own); } catch { return own; }   // an answer that isn't one changes nothing
}
/** For what has no JavaScript copy: Rust alone answers, and when it can't, [no]() does, which never allows anything (renderer/yes.js). */
function only(name, args, no, read) { const got = ask(name, args, read); return got ? got.out : no(); }
/** Where two answers differ: '' when they don't, else the name of the field (never what's in it). A field that is missing, undefined or null, and a number that is
 *  NaN ("not known"), count as the same thing: JSON can't tell them apart. */
function apart(a, b, at = 'the answer') {
  const none = (v) => v == null || v !== v;
  if (none(a) || none(b)) return none(a) && none(b) ? '' : at;
  if (typeof a !== 'object' || typeof b !== 'object') return a === b ? '' : at;
  if (Array.isArray(a) !== Array.isArray(b)) return at;
  for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) { const d = apart(a[k], b[k], String(k)); if (d) return d; }
  return '';
}
const same = (a, b) => !apart(a, b);
/** Asks every case of [text] (one JSON line each: {rule, args, out}, out being what the JavaScript says) through the same door as the app, and counts. */
function check(text) {
  const cases = text.split('\n').filter(Boolean).map((l) => JSON.parse(l)), wrong = [], before = counts.rust, t = performance.now();
  for (const c of cases) { const got = ask(c.rule, () => c.args); if (!got || !same(got.out, c.out)) wrong.push(c.rule); }
  return { cases: cases.length, answered: counts.rust - before, wrong: wrong.length, rules: [...new Set(wrong)].slice(0, 10), usEach: Math.round(((performance.now() - t) * 1000) / Math.max(1, cases.length)) };
}
// <<< core

/** What answered here so far, for self_status and the checks. */
const status = () => ({ loaded: !!load(), why, loadMs, ...counts });
/** Other apps' windows, and when Windows last saw any input (atlas-node's windows.rs): for the main process alone, never in [page]. null: not here. */
const windows = () => { const n = load(); return n && n.windows ? (what, args = {}) => JSON.parse(n.windows(what, JSON.stringify(args))) : null; };
/** For the page (preload.js): is Rust here, and one rule call, JSON in and out. Nothing else. */
const page = { ready: () => !!load(), call: (name, args) => { const n = load(); if (!n) throw new Error('the Rust rules are not here'); return n.call(String(name), String(args)); }, about: () => ({ why, loadMs }) };

module.exports = { rule, strict, only, same, noNaN, whole, zone, status, check, reason, page, windows };
