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
//   its own value "keys.<id>" (as the phone keeps one per service, keys_<id>). One value per service means a value that
//   can't be opened only ever hides that one service's keys.
// - secrets.json is { v: 1, values: { <name>: "enc:" + base64(safeStorage.encryptString(JSON of the value)) } }: mail
//   and conns' enc:/raw: convention. When Windows can't encrypt, the value is kept as "raw:" + base64(JSON) in its
//   place, in the same single write, so a crash can never leave an older envelope that wins later; it's sealed at the
//   next start. While a raw: value is being sealed, "<name>#next" briefly holds its new envelope.
// - The unlock runs once, when the app is ready (safeStorage works only after that) and before the window exists, so
//   the page can never see a half-loaded state: no "no keys" moment that could show the first-run hint or make Share My
//   AI Keys think keys were removed.
// - Moving out of prefs.json is crash-safe, in this order for every secret: encrypt; write secrets.json; read it back
//   from disk and decrypt; compare with the original; only then rewrite prefs.json without the plain copy. Both copies
//   found: the same value (a crash during the move) → the plain copy is removed; different values → the plain one is
//   newer (only an older Atlas writes secrets to prefs.json: a rollback, then forward again), so it's sealed in place
//   (for a key pool, the keys of both) and then removed; an envelope that won't open this run → neither copy is used or
//   touched, and it's tried again next start.
// - An envelope that won't open later (Windows' key for this user changed, the file damaged): that secret reads as
//   missing, status() says so (Me → Brain tells the user), and the envelope is kept until that value is written again.
//   A secrets.json that can't even be parsed is moved aside (secrets.unreadable-<time>.json), never deleted.
//
// Nothing here logs a value: log lines carry counts, milliseconds and error class names only. The rules are tested in
// plain Node with a stand-in safeStorage (test/secrets.test.mjs, test/secrets-renderer.test.mjs).
'use strict';

const FILE = 'secrets.json';
const PREFS = 'prefs.json';
const FIELDS = ['syncCode', 'keyshareMeta', 'keyshareInbox'];
const POOL = 'keys.';
const NEXT = '#next';

/** What went wrong, safe to show and log: the error's class name, never its message (which could quote data). */
const why = (e) => (e && e.constructor && e.constructor.name) || 'Error';
const CANT = "Windows can't encrypt on this PC right now (safeStorage isn't available)";

/**
 * file(name) → the absolute path of one of Atlas's files; safeStorage: Electron's (or a stand-in); fs: node's fs (or one
 * that can fail, in tests); log(line): where counts and timings go.
 */
function createSecrets({ file, fs, safeStorage, log = () => {}, clock = () => Date.now() }) {
  let unlocked = false, unlockMs = -1, moved = 0, opened = 0, damaged = false;
  let values = {};                 // what secrets.json holds: name → "enc:…" | "raw:…"
  const mem = new Map();           // name → JSON text of the value, for every secret the page can see
  const unreadable = new Map();    // name → why its envelope didn't open
  const inPlain = new Map();       // name → why it's kept as raw: (plain text)
  const stuck = new Map();         // name → prefs.json's plain copy, left beside an envelope that won't open this run

  const can = () => { try { return !!safeStorage.isEncryptionAvailable(); } catch { return false; } };
  const seal = (text) => 'enc:' + safeStorage.encryptString(text).toString('base64');
  const raw = (text) => 'raw:' + Buffer.from(text, 'utf8').toString('base64');
  /** The JSON text inside a stored value (enc: decrypted, raw: decoded); throws if it can't be opened. */
  function open(v) {
    if (typeof v === 'string' && v.startsWith('enc:')) return safeStorage.decryptString(Buffer.from(v.slice(4), 'base64'));
    if (typeof v === 'string' && v.startsWith('raw:')) return Buffer.from(v.slice(4), 'base64').toString('utf8');
    throw new TypeError('not a stored value');
  }
  const tryOpen = (v) => { try { return { text: open(v) }; } catch (e) { return { why: why(e) }; } };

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
  function withoutSecrets(p) { const o = { ...p }; for (const f of FIELDS) delete o[f]; delete o.keys; return o; }
  /** Puts secrets (pairs of name, JSON text) into a prefs object. */
  function putInto(p, pairs) {
    for (const [name, text] of pairs) {
      let v; try { v = JSON.parse(text); } catch { continue; }
      if (name.startsWith(POOL)) { if (!p.keys || typeof p.keys !== 'object' || Array.isArray(p.keys)) p.keys = {}; p.keys[name.slice(POOL.length)] = v; } else p[name] = v;
    }
    return p;
  }
  const problem = () => (inPlain.size ? [...inPlain.values()][0] : null);
  /** Two key pools (JSON text) as one: every entry of [first], then those of [second] whose key isn't in it. */
  function unionPools(first, second) {
    let a = [], b = []; try { a = JSON.parse(first); } catch {} try { b = JSON.parse(second); } catch {}
    if (!Array.isArray(a)) a = []; if (!Array.isArray(b)) b = [];
    const have = new Set(a.map((e) => e && e.key));
    return JSON.stringify([...a, ...b.filter((e) => e && !have.has(e.key))]);
  }

  /**
   * Stores [staged] (name → JSON text) in secrets.json in one write: sealed (enc:) when Windows can encrypt, else kept
   * as raw:. Then reads the file back from disk and checks each one opens to what was stored; a sealed one that doesn't
   * is kept as raw: instead (a second write, checked again). Returns { reasons: name → why it's kept in plain text,
   * failed: names that didn't read back at all (their earlier copy, wherever it is, must stay) }.
   */
  function store(staged) {
    const reasons = {}, failed = [];
    const names = Object.keys(staged);
    if (!names.length) return { reasons, failed };
    const ok = can();
    for (const n of names) {
      if (!ok) { values[n] = raw(staged[n]); reasons[n] = CANT; continue; }
      try { values[n] = seal(staged[n]); } catch (e) { values[n] = raw(staged[n]); reasons[n] = `Windows couldn't encrypt it (${why(e)})`; }
    }
    writeStore();
    let back = diskValues(), again = false;
    for (const n of names) {
      if (tryOpen(back[n]).text === staged[n]) continue;
      if (!reasons[n]) { values[n] = raw(staged[n]); reasons[n] = "the encrypted copy didn't read back the same"; again = true; } else failed.push(n);
    }
    if (again) { writeStore(); back = diskValues(); for (const n of names) if (!failed.includes(n) && tryOpen(back[n]).text !== staged[n]) failed.push(n); }
    return { reasons, failed };
  }

  /** Once per run, before the window exists: open every stored value, and move any secret still in prefs.json. */
  function unlock() {
    if (unlocked) return status();
    unlocked = true;
    try { unlockSteps(); } catch (e) {
      // never expected (every step handles its own failures), but an unlock must never stop Atlas or lose a key: any
      // secret still in prefs.json is used as it is and stays there (as a stuck copy), and the next start tries again
      try {
        let p = null; try { p = JSON.parse(readText(PREFS) || 'null'); } catch {}
        for (const [n, t] of Object.entries(secretsOf(p))) if (!mem.has(n) && !unreadable.has(n)) { mem.set(n, t); stuck.set(n, t); inPlain.set(n, `an unexpected error (${why(e)})`); }
      } catch {}
      try { log(`the unlock stopped early (${why(e)}); plain-text values used as they are`); } catch {}
    }
    return status();
  }

  function unlockSteps() {
    const t0 = clock();
    // a prefs.json.tmp left by a write that never finished (it may hold plain-text keys from before 0.12.1)
    try { fs.unlinkSync(file(PREFS) + '.tmp'); } catch {}
    const text = readText(FILE);
    if (text != null) {
      try { values = JSON.parse(text).values || {}; if (typeof values !== 'object' || Array.isArray(values)) throw new TypeError('bad values'); }
      catch {
        // a damaged file is kept aside, never deleted; the page is told a saved key couldn't be unlocked
        values = {}; damaged = true;
        try { fs.renameSync(file(FILE), file(`secrets.unreadable-${clock()}.json`)); } catch {}
      }
    }
    // 0. a "#next" left by a sealing a crash interrupted: its value is still there as raw:, so it's done again
    for (const n of Object.keys(values)) if (n.endsWith(NEXT)) delete values[n];
    // 1. every stored value: envelopes opened once (a second try first, in case of a passing error); raw: taken as is
    const raws = [];
    for (const [name, v] of Object.entries(values)) {
      if (String(v).startsWith('raw:')) { const r = tryOpen(v); if (r.text !== undefined) { mem.set(name, r.text); inPlain.set(name, "Windows couldn't encrypt it when it was saved"); raws.push(name); continue; } }
      let r = tryOpen(v); if (r.text === undefined) r = tryOpen(v);
      if (r.text !== undefined) { mem.set(name, r.text); opened++; } else unreadable.set(name, r.why);
    }
    // 2. secrets still in prefs.json (from before 0.12.1)
    const ptext = readText(PREFS);
    let prefs = null; try { prefs = ptext ? JSON.parse(ptext) : null; } catch {}
    const plain = secretsOf(prefs);
    const staged = {}, gone = [];
    let newer = 0;
    for (const [name, t] of Object.entries(plain)) {
      if (mem.has(name) && mem.get(name) === t) { gone.push(name); continue; }   // the same value twice (a crash during the move): the plain copy goes
      if (mem.has(name)) {
        // both copies, and they differ. 0.12.1 never writes a secret to prefs.json, so only an older Atlas did, after
        // the move: the user went back to 0.12.0 (the installer keeps the data) and came forward again. Its value is
        // the newer one (review R13), so it's sealed in place of the envelope; for a key pool, the keys of both.
        staged[name] = name.startsWith(POOL) ? unionPools(t, mem.get(name)) : t; newer++; continue;
      }
      else if (unreadable.has(name)) stuck.set(name, t);  // its envelope won't open this run: neither copy is used or touched
      else staged[name] = t;
    }
    let reasons = {}, failed = Object.keys(staged);
    try { ({ reasons, failed } = store(staged)); } catch (e) { log(`the move couldn't be saved (${why(e)}); tried again at the next start`); }
    for (const [n, t] of Object.entries(staged)) {
      mem.set(n, t);
      if (failed.includes(n)) { inPlain.set(n, "the copy in secrets.json couldn't be saved"); stuck.set(n, t); }   // stays in prefs.json, works
      else { if (reasons[n]) inPlain.set(n, reasons[n]); gone.push(n); }
    }
    if (gone.length && prefs) {
      // 5. only now: prefs.json without the plain copies (a stuck one stays beside its envelope)
      try { writeAtomic(PREFS, JSON.stringify(putInto(withoutSecrets(prefs), [...stuck]))); moved = Object.keys(staged).filter((n) => !reasons[n] && !failed.includes(n)).length; }
      catch (e) { log(`plain-text copies couldn't be removed yet (${why(e)}); tried again at the next start`); }
    }
    // 3. values kept as raw: when they were saved: sealed now, if Windows can encrypt again
    if (raws.length && can()) {
      try {
        const next = {};
        for (const n of raws) next[n] = seal(mem.get(n));
        for (const [n, env] of Object.entries(next)) values[n + NEXT] = env;
        writeStore();                                                  // the new envelopes wait beside the raw: values
        const back = diskValues(), done = [];
        for (const n of raws) if (tryOpen(back[n + NEXT]).text === mem.get(n)) done.push(n);
        for (const n of raws) delete values[n + NEXT];
        for (const n of done) { values[n] = next[n]; inPlain.delete(n); }
        writeStore();                                                  // and replace them only once checked
        moved += done.length;
      } catch (e) { for (const n of raws) delete values[n + NEXT]; log(`couldn't seal the values kept in plain text yet (${why(e)})`); }
    }
    unlockMs = clock() - t0;
    log(`unlocked: ${opened} envelopes opened in ${unlockMs} ms` + (moved ? `; moved ${moved} out of plain text` : '') +
      (newer ? `; ${newer} newer plain values from an older Atlas taken in` : '') +
      (inPlain.size ? `; ${inPlain.size} kept in plain text (${problem()})` : '') +
      (unreadable.size || damaged ? `; ${unreadable.size + (damaged ? 1 : 0)} couldn't be opened (${[...new Set([...unreadable.values(), ...(damaged ? ['damaged file'] : [])])].join(', ')})` : ''));
  }
  /** prefs.json for the page: as on disk, with every secret it may see put back in. */
  function readPrefs() {
    if (!unlocked) unlock();
    const ptext = readText(PREFS);
    let p = null; try { p = ptext ? JSON.parse(ptext) : null; } catch {}
    if (!p || typeof p !== 'object' || Array.isArray(p)) { if (!mem.size) return ptext; p = {}; }
    // a plain secret still in prefs.json that this run doesn't hold (prefs.json couldn't be read at the unlock) is
    // shown as it is, never hidden: the page's next save moves it into secrets.json. One beside an envelope that
    // won't open stays hidden (it may be older).
    const extra = Object.entries(secretsOf(p)).filter(([n]) => !mem.has(n) && !unreadable.has(n));
    return JSON.stringify(putInto(withoutSecrets(p), [...extra, ...mem]));
  }

  /** prefs.json from the page: the secrets go to secrets.json (encrypted when Windows can), the rest to prefs.json. */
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
    for (const n of removed) delete values[n];
    const staged = {}; for (const n of changed) staged[n] = incoming[n];
    let reasons = {}, failed = [];
    if (changed.length) ({ reasons, failed } = store(staged));   // one write (two if a check fails): sealed, or raw: in its place
    else if (removed.length) writeStore();
    // a value written now replaces a stuck plain copy; the rest stay beside their envelopes
    for (const n of [...changed, ...removed]) if (!failed.includes(n)) stuck.delete(n);
    writeAtomic(PREFS, JSON.stringify(putInto(withoutSecrets(p), [...stuck])));
    // one that didn't read back at all (a disk error) isn't counted as saved: the page's next write tries it again
    for (const n of changed) { if (failed.includes(n)) continue; mem.set(n, incoming[n]); unreadable.delete(n); if (reasons[n]) inPlain.set(n, reasons[n]); else inPlain.delete(n); }
    for (const n of removed) { mem.delete(n); unreadable.delete(n); inPlain.delete(n); }
    if (Object.keys(reasons).length) log(`${Object.keys(reasons).length} secrets kept in plain text (${problem()})`);
    return true;
  }

  /** For the page (Me → Brain, Share My AI Keys): names only, never values. */
  function status() {
    return { unreadable: [...unreadable.keys(), ...(damaged ? [FILE] : [])], plain: [...inPlain.keys()], notEncrypted: problem(), unlockMs, opened, moved };
  }

  /** secrets.json and the copies kept beside it: never read or written by the page. */
  const isOwnFile = (name) => typeof name === 'string' && /^secrets(\.|$)/.test(name);

  /** The AI keys this run holds, for taking them out of saved words (keyecho.js cleanSaved). Never for the page. */
  function aiKeys() {
    if (!unlocked) unlock();
    const out = [];
    for (const [n, v] of mem) if (n.startsWith(POOL)) try { for (const e of JSON.parse(v)) if (e && typeof e.key === 'string') out.push(e.key); } catch {}
    return out;
  }

  return { unlock, readPrefs, writePrefs, status, aiKeys, isOwnFile, FILE };
}

module.exports = { createSecrets, FIELDS, why };
