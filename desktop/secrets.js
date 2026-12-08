// Secrets at rest on the PC (roadmap M1, Atlas 0.12.1): the AI key pools, the sync code, and Share My AI Keys' own
// bookkeeping (which holds keys too). Until 0.12.1 they sat in plain text in prefs.json; now the main process keeps them
// in secrets.json, each encrypted by Windows for this user (Electron's safeStorage, which is DPAPI on Windows), the
// same way email (mail.js), connections (mcp.js), trading and the vault already are.
//
// How it fits in:
// - The page (renderer) doesn't change how it sees its settings: it still reads and writes one prefs.json through
//   store:read / store:write, and pref('keys'), pref('syncCode') work as before. This module sits behind those two
//   calls in main.js: readPrefs() hands the page prefs.json with the secrets put back in (decrypted once, at the
//   unlock), and writePrefs() splits them out again, so prefs.json on disk never holds one.
// - Which values are secret: syncCode, keyshareMeta, keyshareInbox, and each service's key pool, prefs.keys[<id>], as
//   its own envelope "keys.<id>" (as the phone keeps one per service, keys_<id>). One envelope per service means a value
//   that can't be opened only ever hides that one service's keys.
// - secrets.json is { v: 1, values: { <name>: "enc:" + base64(safeStorage.encryptString(JSON of the value)) } }, the
//   "enc:" half of mail/conns' enc:/raw: convention. The "raw:" half (base64 of plain text) isn't written here: when
//   Windows can't encrypt, the value simply stays where it always was, plain in prefs.json, so there is never a third
//   copy, and the move is tried again at the next start (see docs/decisions, 2026-12-08).
// - The unlock runs once, when the app is ready (safeStorage works only after that) and before the window exists, so
//   the page can never see a half-loaded state: no "no keys" moment that could show the first-run hint or make Share My
//   AI Keys think keys were removed.
// - Moving out of prefs.json is crash-safe, in this order for every secret: encrypt; write secrets.json; read it back
//   from disk and decrypt; compare with the original; only then rewrite prefs.json without the plain copy. Both copies
//   found: the envelope wins if it opens and the plain copy is removed; if it doesn't open, the plain copy is moved
//   afresh.
// - An envelope that won't open later (Windows' key for this user changed, the file damaged): that secret reads as
//   missing, status() says so (Me → Brain tells the user), and the envelope is kept until the user replaces that value.
//   A secrets.json that can't even be parsed is moved aside (secrets.unreadable-<time>.json), never deleted.
//
// Nothing here logs a value: log lines carry counts, milliseconds and error class names only. The rules are tested in
// plain Node with a stand-in safeStorage (test/secrets.test.mjs).
'use strict';

const FILE = 'secrets.json';
const PREFS = 'prefs.json';
const FIELDS = ['syncCode', 'keyshareMeta', 'keyshareInbox'];
const POOL = 'keys.';

/** What went wrong, safe to show and log: the error's class name, never its message (which could quote data). */
const why = (e) => (e && e.constructor && e.constructor.name) || 'Error';

/**
 * file(name) → the absolute path of one of Atlas's files; safeStorage: Electron's (or a stand-in); fs: node's fs (or one
 * that can fail, in tests); log(line): where counts and timings go.
 */
function createSecrets({ file, fs, safeStorage, log = () => {}, clock = () => Date.now() }) {
  let unlocked = false, unlockMs = -1, moved = 0, damaged = false;
  let values = {};          // what secrets.json holds: name → envelope
  const mem = new Map();    // name → JSON text of the value, for every secret the page can see
  const unreadable = new Map();   // name → why its envelope didn't open
  const inPlain = new Map();      // name → why it is still in prefs.json in plain text
  let problem = null;

  const can = () => { try { return !!safeStorage.isEncryptionAvailable(); } catch { return false; } };
  const seal = (text) => 'enc:' + safeStorage.encryptString(text).toString('base64');
  function open(env) {
    if (typeof env !== 'string' || !env.startsWith('enc:')) throw new TypeError('not an envelope');
    return safeStorage.decryptString(Buffer.from(env.slice(4), 'base64'));
  }
  const tryOpen = (env) => { try { return { text: open(env) }; } catch (e) { return { why: why(e) }; } };

  function readText(name) { try { return fs.readFileSync(file(name), 'utf8'); } catch { return null; } }
  function writeAtomic(name, text) {
    const f = file(name), tmp = f + '.tmp';
    fs.writeFileSync(tmp, text, 'utf8');
    fs.renameSync(tmp, f);
  }
  const writeStore = () => writeAtomic(FILE, JSON.stringify({ v: 1, values }));
  /** secrets.json as it is on disk now (for the read-back check). */
  function diskValues() { try { return JSON.parse(fs.readFileSync(file(FILE), 'utf8')).values || {}; } catch { return {}; } }

  /** The secrets inside a prefs object: name → JSON text. */
  function secretsOf(p) {
    const out = {};
    if (!p || typeof p !== 'object') return out;
    for (const f of FIELDS) if (p[f] !== undefined) out[f] = JSON.stringify(p[f]);
    if (p.keys && typeof p.keys === 'object' && !Array.isArray(p.keys)) for (const [id, list] of Object.entries(p.keys)) if (list !== undefined) out[POOL + id] = JSON.stringify(list);
    return out;
  }
  /** A prefs object without its secrets (a copy). */
  function withoutSecrets(p) {
    const o = { ...p };
    for (const f of FIELDS) delete o[f];
    delete o.keys;
    return o;
  }
  /** Puts secrets (name → JSON text) into a prefs object. */
  function putInto(p, secrets) {
    for (const [name, text] of secrets) {
      let v; try { v = JSON.parse(text); } catch { continue; }
      if (name.startsWith(POOL)) { if (!p.keys || typeof p.keys !== 'object' || Array.isArray(p.keys)) p.keys = {}; p.keys[name.slice(POOL.length)] = v; } else p[name] = v;
    }
    return p;
  }
  const setProblem = () => { problem = inPlain.size ? [...inPlain.values()][0] : null; };

  /**
   * Seals [staged] (name → JSON text) into secrets.json, then reads the file back from disk and checks each one opens
   * to what was sealed. Returns the names that failed (their envelopes are taken back out, the previous ones restored).
   */
  function sealAndCheck(staged, reasons) {
    const previous = {}, failed = [];
    const names = Object.keys(staged);
    if (!names.length) return failed;
    for (const name of names) {
      previous[name] = values[name];
      try { values[name] = seal(staged[name]); }                                    // 1. encrypt
      catch (e) { reasons[name] = `Windows couldn't encrypt it (${why(e)})`; failed.push(name); }
    }
    if (failed.length === names.length) return failed;
    writeStore();                                                                      // 2. write the encrypted copy
    const back = diskValues();                                                         // 3. read it back from disk
    for (const name of names) {
      if (failed.includes(name)) continue;
      const r = tryOpen(back[name]);                                                   //    and decrypt
      if (r.text !== staged[name]) { reasons[name] = "the encrypted copy didn't read back the same"; failed.push(name); }   // 4. compare
    }
    if (failed.length) {
      for (const name of failed) { if (previous[name] === undefined) delete values[name]; else values[name] = previous[name]; }
      writeStore();
    }
    return failed;
  }

  /** Once per run, before the window exists: open every envelope, and move any secret still in prefs.json. */
  function unlock() {
    if (unlocked) return status();
    const t0 = clock();
    unlocked = true;
    // a prefs.json.tmp left by a write that never finished (it may hold plain-text keys from before 0.12.1)
    try { fs.unlinkSync(file(PREFS) + '.tmp'); } catch {}
    // 1. every envelope, opened once (a second try first, in case of a passing error)
    const text = readText(FILE);
    if (text != null) {
      try { values = JSON.parse(text).values || {}; if (typeof values !== 'object' || Array.isArray(values)) throw new TypeError('bad values'); }
      catch {
        // a damaged file is kept aside, never deleted; the page is told a saved key couldn't be unlocked
        values = {}; damaged = true;
        try { fs.renameSync(file(FILE), file(`secrets.unreadable-${clock()}.json`)); } catch {}
      }
    }
    for (const [name, env] of Object.entries(values)) {
      let r = tryOpen(env); if (r.text === undefined) r = tryOpen(env);
      if (r.text !== undefined) mem.set(name, r.text); else unreadable.set(name, r.why);
    }
    // 2. secrets still in prefs.json (from before 0.12.1, or kept there because Windows couldn't encrypt)
    const ptext = readText(PREFS);
    let prefs = null; try { prefs = ptext ? JSON.parse(ptext) : null; } catch {}
    const plain = secretsOf(prefs);
    const drop = [], staged = {}, reasons = {};
    for (const [name, t] of Object.entries(plain)) {
      if (mem.has(name)) { drop.push(name); continue; }           // both copies: the envelope opened, so it wins; the plain one goes
      mem.set(name, t); unreadable.delete(name);                   // the plain copy is the working value (moved afresh if an envelope didn't open)
      if (can()) staged[name] = t; else reasons[name] = "Windows can't encrypt on this PC right now (safeStorage isn't available)";
    }
    let failed = [];
    try { failed = sealAndCheck(staged, reasons); } catch (e) { failed = Object.keys(staged); for (const n of failed) reasons[n] = `the encrypted copy couldn't be saved (${why(e)})`; }
    for (const name of Object.keys(plain)) if (reasons[name]) inPlain.set(name, reasons[name]);
    const verified = Object.keys(staged).filter((n) => !failed.includes(n));
    const gone = [...drop, ...verified];
    if (gone.length && prefs) {
      // 5. only now: prefs.json without the plain copies
      const keep = withoutSecrets(prefs);
      const rest = Object.entries(plain).filter(([n]) => !gone.includes(n));
      try { writeAtomic(PREFS, JSON.stringify(putInto(keep, rest))); moved = verified.length; }
      catch (e) { log(`plain-text copies couldn't be removed yet (${why(e)}); tried again at the next start`); }
    }
    setProblem();
    unlockMs = clock() - t0;
    log(`unlocked ${mem.size - inPlain.size} secrets in ${unlockMs} ms` + (moved ? `; moved ${moved} out of prefs.json` : '') +
      (inPlain.size ? `; ${inPlain.size} kept in plain text (${problem})` : '') +
      (unreadable.size || damaged ? `; ${unreadable.size + (damaged ? 1 : 0)} couldn't be opened (${[...new Set([...unreadable.values(), ...(damaged ? ['damaged file'] : [])])].join(', ')})` : ''));
    return status();
  }

  /** prefs.json for the page: as on disk, with every secret it may see put back in. */
  function readPrefs() {
    if (!unlocked) unlock();
    const ptext = readText(PREFS);
    let p = null; try { p = ptext ? JSON.parse(ptext) : null; } catch {}
    if (p === null && ptext != null && !mem.size) return ptext;   // a damaged prefs.json and nothing to add: as before
    if (!p || typeof p !== 'object' || Array.isArray(p)) { if (!mem.size) return ptext; p = {}; }
    return JSON.stringify(putInto(withoutSecrets(p), mem));
  }

  /** prefs.json from the page: the secrets go to secrets.json (encrypted), the rest to prefs.json. */
  function writePrefs(text) {
    if (!unlocked) unlock();
    let p; try { p = JSON.parse(text); } catch { throw new TypeError('prefs.json must be JSON'); }
    if (!p || typeof p !== 'object' || Array.isArray(p)) throw new TypeError('prefs.json must be an object');
    const incoming = secretsOf(p);
    const custom = new Set((Array.isArray(p.custom_services) ? p.custom_services : []).map((o) => o && o.id));
    const changed = Object.keys(incoming).filter((n) => mem.get(n) !== incoming[n] || unreadable.has(n));
    // gone from the page's copy: deleted. A value the page never saw (it couldn't be opened) is kept, unless it was
    // the pool of a service the user removed.
    const removed = [...mem.keys()].filter((n) => !(n in incoming));
    for (const n of unreadable.keys()) if (n.startsWith(POOL + 'c_') && !custom.has(n.slice(POOL.length)) && !(n in incoming)) removed.push(n);
    const staged = {}, reasons = {};
    for (const n of changed) { if (can()) staged[n] = incoming[n]; else reasons[n] = "Windows can't encrypt on this PC right now (safeStorage isn't available)"; }
    for (const n of removed) delete values[n];
    let failed = [];
    if (Object.keys(staged).length) {
      try { failed = sealAndCheck(staged, reasons); } catch (e) { failed = Object.keys(staged); for (const n of failed) reasons[n] = `the encrypted copy couldn't be saved (${why(e)})`; }
    } else if (removed.length) writeStore();
    // what stays (or goes) in plain text: refused now, or still plain and unchanged since the start
    const plainNow = new Map();
    for (const n of changed) if (reasons[n]) plainNow.set(n, reasons[n]);
    for (const [n, r] of inPlain) if (!changed.includes(n) && n in incoming) plainNow.set(n, r);
    writeAtomic(PREFS, JSON.stringify(putInto(withoutSecrets(p), [...plainNow.keys()].map((n) => [n, incoming[n]]))));
    // a value now kept in plain text: its older envelope must not win at the next start
    const stale = [...plainNow.keys()].filter((n) => values[n] !== undefined);
    if (stale.length) { for (const n of stale) delete values[n]; writeStore(); }
    for (const n of changed) { mem.set(n, incoming[n]); unreadable.delete(n); }
    for (const n of removed) { mem.delete(n); unreadable.delete(n); }
    inPlain.clear(); for (const [n, r] of plainNow) inPlain.set(n, r);
    setProblem();
    if (changed.some((n) => reasons[n])) log(`${changed.filter((n) => reasons[n]).length} secrets kept in plain text (${problem})`);
    return true;
  }

  /** For the page (Me → Brain, Share My AI Keys): names only, never values. */
  function status() {
    return { unreadable: [...unreadable.keys(), ...(damaged ? [FILE] : [])], plain: [...inPlain.keys()], notEncrypted: problem, unlockMs, moved };
  }

  /** secrets.json and the copies kept beside it: never read or written by the page. */
  const isOwnFile = (name) => typeof name === 'string' && /^secrets(\.|$)/.test(name);

  return { unlock, readPrefs, writePrefs, status, isOwnFile, FILE };
}

module.exports = { createSecrets, FIELDS, why };
