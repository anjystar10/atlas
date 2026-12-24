// One encrypted file of the PC's main process, and the rule that what can't be opened is never written over (Atlas
// 0.12.2). Used by vault.js (vault.bin: the sign-ins) and trading.js (trading-keys.bin: the exchange keys). No Electron
// in here: safeStorage and fs are passed in, so the node tests (test/sealedfile.test.mjs) run these rules with
// stand-ins.
//
// Why: before 0.12.2 both stores read a file that Windows couldn't decrypt (DPAPI refusing, or this Windows user's
// protection changed) as empty, and the next save replaced it with just the new entry, so every sign-in or every other
// account's keys were gone. The phone had the same flaw plus a Keystore one (SealedFile.kt); this is its PC half.
//
// - The files keep their names and format (safeStorage.encryptString of the JSON text), so what any earlier Atlas saved
//   opens, and an earlier Atlas opens what this one saves.
// - read(): the file is decrypted (a second try first, in case Windows only hiccupped). If it won't open, the store
//   shows what it can and says why (problem), and the file is left exactly as it is.
// - update(change): while the file won't open, it's first copied aside byte for byte to unopened/<name>.<time> (a
//   "parked" copy), then the new file is written. If even that copy can't be made, or the file couldn't be read at all,
//   nothing is written.
// - Every read also tries the parked copies; what opens is merged in by the store's rule (the main file wins). A parked
//   copy is deleted only after a write has put that merge on disk; that write merges and nothing else (the change comes
//   in a second write), so a crash between them can't bring back what the change removed.
// - Every write is encrypted, decrypted again and compared before anything on disk changes.
// - Nothing here logs or throws a value: messages carry counts and error class names (a JSON error quotes its text).
'use strict';
const path = require('path');

/** What went wrong, safe to show and log: the error's class name, never its message. */
const why = (e) => (e && e.constructor && e.constructor.name) || 'Error';
/** A write that didn't happen; nothing on disk changed. The message is safe to show. */
const refused = (msg) => Object.assign(new Error(msg), { refused: true });
/** An error a store throws from inside change() on purpose (a missing field): its message reaches the user as it is. */
const plain = (msg) => Object.assign(new Error(msg), { plain: true });
const own = (o, k) => Object.prototype.hasOwnProperty.call(o, k);

/** The bytes, or null when there's no such file; throws when it's there but can't be read. */
const readRaw = (fs, p) => { try { return fs.readFileSync(p); } catch (e) { if (e && e.code === 'ENOENT') return null; throw e; } };
/** A temporary file, on the disk for real before it's renamed into place (or a power cut could leave the new name on empty bytes). */
const writeAtomic = (fs, p, data) => { const tmp = p + '.tmp'; fs.writeFileSync(tmp, data, { flush: true }); fs.renameSync(tmp, p); };
/** Copies kept aside in unopened/<name>.<time>, byte for byte (also used by settingsfile.js). */
function asideCopies({ fs, dir, name, now }) {
  const folder = path.join(dir, 'unopened');
  const re = new RegExp('^' + name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + '\\.(\\d+)$');
  /** Their paths, newest first. */
  const list = () => {
    let names; try { names = fs.readdirSync(folder); } catch { return []; }
    return names.map((n) => [n, re.exec(n)]).filter(([, m]) => m).sort((a, b) => Number(b[1][1]) - Number(a[1][1])).map(([n]) => path.join(folder, n));
  };
  /** Keeps [raw] (once, however often it's asked) and returns the copy's name. Throws when it can't. */
  const keep = (raw) => {
    const existing = list();
    for (const p of existing) { try { const b = readRaw(fs, p); if (b && Buffer.compare(b, raw) === 0) return path.basename(p); } catch {} }   // already kept
    fs.mkdirSync(folder, { recursive: true });
    let t = now(); while (existing.includes(path.join(folder, `${name}.${t}`))) t++;
    writeAtomic(fs, path.join(folder, `${name}.${t}`), raw);
    return `${name}.${t}`;
  };
  return { list, keep };
}

/**
 * deps: { fs, dir, name, safeStorage, merge(mainText|null, parkedTexts[]) → text|null, log(line), now() }.
 * Returns { read() → { text|null, problem|null }, update(change(text|null) → text) }.
 */
function createSealedFile({ fs, dir, name, safeStorage, merge, log = () => {}, now = Date.now }) {
  const file = path.join(dir, name);
  const aside = asideCopies({ fs, dir, name, now });
  const available = () => { try { return !!safeStorage.isEncryptionAvailable(); } catch { return false; } };
  let lastProblem = null;

  function open(buf) {
    let w = 'Error';
    for (let i = 0; i < 2; i++) {
      if (!available()) { w = 'unavailable'; continue; }
      try { return { text: safeStorage.decryptString(buf) }; } catch (e) { w = why(e); }
    }
    return { why: w };
  }
  function main() {
    let raw;
    try { raw = readRaw(fs, file); } catch (e) { return { raw: null, text: null, why: `the file couldn't be read (${why(e)})` }; }
    if (!raw || !raw.length) return { raw, text: null, why: null };   // nothing saved (an empty file holds nothing either)
    const r = open(raw);
    return r.why ? { raw, text: null, why: `it couldn't be unlocked (${r.why})` } : { raw, text: r.text, why: null };
  }
  function openParked() {
    const opened = []; let locked = 0;
    for (const p of aside.list()) {
      let raw = null; try { raw = readRaw(fs, p); } catch {}
      const r = raw && raw.length ? open(raw) : { why: 'empty' };
      if (r.why) locked++; else opened.push({ p, text: r.text });
    }
    return { opened, locked };
  }

  function read() {
    const m = main();
    const { opened, locked } = openParked();
    let problem = m.why || (locked ? `${locked} older ${locked === 1 ? 'copy' : 'copies'} couldn't be unlocked yet` : null);
    let text = m.text;
    if (opened.length) {
      try { text = merge(m.text, opened.map((o) => o.text)); } catch (e) { problem = problem || `an older copy couldn't be merged (${why(e)})`; }
    }
    if (problem !== lastProblem) { lastProblem = problem; if (problem) log(`${name}: ${problem}; kept as it is`); }
    return { text, problem };
  }

  function put(text) {
    if (!available()) throw refused("Windows can't encrypt on this PC right now, so nothing was changed. Try again in a moment.");
    let sealed;
    try { sealed = safeStorage.encryptString(text); } catch (e) { throw refused(`Windows refused to encrypt it (${why(e)}), so nothing was changed.`); }
    let back = null; try { back = safeStorage.decryptString(sealed); } catch {}
    if (back !== text) throw refused("The encrypted copy didn't read back the same, so nothing was changed.");
    try { writeAtomic(fs, file, sealed); } catch (e) { throw refused(`It couldn't be saved (${why(e)}).`); }
  }

  function park(raw) {
    try { aside.keep(raw); } catch (e) { throw refused(`Atlas couldn't keep a copy of what it couldn't unlock (${why(e)}), so nothing was changed.`); }
    log(`${name}: a file that couldn't be unlocked was kept aside`);
  }

  function update(change) {
    const m = main();
    if (m.why) {
      if (!m.raw) throw refused("Atlas couldn't read the saved file just now, so nothing was changed. Try again in a moment.");
      park(m.raw);   // the file that won't open is kept, byte for byte, before anything replaces it
    }
    let base = m.text;
    const { opened } = openParked();
    if (opened.length) {
      // first a write that only merges, then the parked copies go, then the change
      let folded;
      try { folded = merge(base, opened.map((o) => o.text)); } catch (e) { throw refused(`An older copy couldn't be merged (${why(e)}), so nothing was changed.`); }
      if (folded != null) put(folded);
      for (const o of opened) { try { fs.unlinkSync(o.p); } catch {} }
      log(`${name}: ${opened.length} parked ${opened.length === 1 ? 'copy' : 'copies'} merged back`);
      base = folded;
    }
    let next;
    try { next = change(base); } catch (e) { if (e && e.plain) throw e; throw refused(`The saved data couldn't be changed (${why(e)}).`); }
    put(next);
  }

  return { read, update, name };
}

/** vault.bin: a JSON list of entries with an id. The main file's entry wins, then the newest parked copy's. */
function mergeById(main, parked) {
  if (main == null && !parked.length) return null;
  const out = new Map();
  for (const src of [main, ...parked]) {
    if (src == null) continue;
    const a = JSON.parse(src);
    if (!Array.isArray(a)) throw new TypeError('not a list');
    for (const e of a) if (e && typeof e.id === 'string' && e.id && !out.has(e.id)) out.set(e.id, e);
  }
  return JSON.stringify([...out.values()]);
}

/**
 * trading-keys.bin: a JSON object of account id → keys. The main file's ids win; a parked id comes back only if [keep]
 * says that account still exists (a removed account's keys stay removed).
 */
function mergeByName(main, parked, keep) {
  if (main == null && !parked.length) return null;
  const out = main == null ? {} : JSON.parse(main);
  if (!out || typeof out !== 'object' || Array.isArray(out)) throw new TypeError('not an object');
  for (const p of parked) {
    const o = JSON.parse(p);
    if (!o || typeof o !== 'object' || Array.isArray(o)) throw new TypeError('not an object');
    for (const k of Object.keys(o)) if (!own(out, k) && keep(k)) out[k] = o[k];
  }
  return JSON.stringify(out);
}

/** A list of entries in a sealed file: { all(), problem(), update(fn(list) → list) }. all() is [] while nothing opens. */
function listBook(sealed) {
  let problem = null;
  const parse = (t) => { if (t == null) return []; const a = JSON.parse(t); if (!Array.isArray(a)) throw new TypeError('not a list'); return a; };
  return {
    all() { const v = sealed.read(); try { const a = parse(v.text); problem = v.problem; return a; } catch (e) { problem = `what was saved couldn't be read (${why(e)})`; return []; } },
    problem: () => problem,
    update(fn) { sealed.update((t) => JSON.stringify(fn(parse(t)))); },
  };
}

/** A JSON object of name → value in a sealed file, kept in memory once it reads cleanly: { all(), get(n), put(n, v), remove(n), problem() }. */
function namedBook(sealed) {
  let cache = null; let problem = null;
  const parse = (t) => { if (t == null) return {}; const o = JSON.parse(t); if (!o || typeof o !== 'object' || Array.isArray(o)) throw new TypeError('not an object'); return o; };
  const all = () => {
    if (cache) return cache;
    const v = sealed.read();
    let o; try { o = parse(v.text); } catch (e) { problem = `what was saved couldn't be read (${why(e)})`; return {}; }
    problem = v.problem;
    if (!v.problem) cache = o;
    return o;
  };
  return {
    all,
    get: (n) => { const o = all(); return own(o, n) ? o[n] : null; },
    put(n, v) { cache = null; sealed.update((t) => { const o = parse(t); o[n] = v; return JSON.stringify(o); }); },
    remove(n) { cache = null; sealed.update((t) => { const o = parse(t); delete o[n]; return JSON.stringify(o); }); },
    problem: () => problem,
  };
}

module.exports = { createSealedFile, mergeById, mergeByName, listBook, namedBook, why, plain, readRaw, writeAtomic, asideCopies };
