// The shared rules in Rust, as the page uses them: the other half of desktop/rules.js, which says what this is and why. The page can't load a
// native part itself (and must not be able to): preload.js hands it one function that takes a rule's name and JSON, and gives JSON back.

/** Rust's one function, or null. (Tests without the app's window put it on globalThis.atlasRules: test/rust.mjs.) */
let host;
function engine() {
  if (host === undefined) {
    const h = globalThis.atlasRules || (globalThis.window && globalThis.window.atlasHost && globalThis.window.atlasHost.rules);
    if (!h) return null;   // (the window's part may come later, in a test)
    host = h.ready() ? { call: h.call, about: h.about } : { call: null, about: h.about };
  }
  return host.call;
}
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
export const status = () => { const on = !!engine(), a = (host && host.about && host.about()) || {}; return { loaded: on, why: a.why || '', loadMs: a.loadMs || 0, ...counts }; };
/** One plain line of it: "Rust, 5,210 answers; the old code hasn't had to step in". */
export const line = (s) => (!s.loaded ? `the old JavaScript answers (Rust didn't load${s.why ? ': ' + s.why : ''}). Nothing but Rust checks a written or spoken yes, so those don't count until Atlas is installed again; cards still work`
  : `Rust, ${s.rust} answers; ${s.fallbacks ? `the old JavaScript stepped in ${s.fallbacks === 1 ? 'once' : s.fallbacks + ' times'}` : "the old JavaScript hasn't had to step in"}${s.differed ? `; the two copies differed ${s.differed === 1 ? 'once' : s.differed + ' times'}, and the stricter answer was used` : ''}${s.last ? ` (last: ${s.last})` : ''}`);

export { rule, strict, only, same, noNaN, whole, zone, check };
