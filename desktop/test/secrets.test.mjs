// secrets.js (the PC's encrypted store for the AI keys and the sync code) in plain Node: Electron's safeStorage is
// replaced by a stand-in with the same calls (real AES-256-GCM underneath, so a wrong key or a damaged value really
// fails), and the file system by one that can "crash" (stop the process) before or after any write. Every secret here
// is a fake made for the test ("TEST-CANARY-…"), and no assertion message prints one.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { createSecrets, why } = require('../secrets.js');

const KEY = 'TEST-CANARY-KEY-9c4e1b7a03d5f826';
const KEY2 = 'TEST-CANARY-KEY-groq-41aa0f93be27';
const CODE = 'ATLS-TQ7M-CANR-Y2K9-XW4P-HB3D';
const PIECES = ['9c4e1b7a03d5f826', 'groq-41aa0f93be27', 'TQ7M-CANR-Y2K9'];
const entry = (key) => ({ key, restUntil: 0, bad: false, fails: 0, problem: '' });
// prefs.json as Atlas 0.12.0 left it: secrets in plain text next to ordinary settings
const OLD = {
  provider: 'gemini', pcLook: 'hud', speakReplies: false, shareKeys: true,
  keys: { gemini: [entry(KEY)], groq: [entry(KEY2)] },
  syncCode: CODE,
  keyshareMeta: { gemini: { added: { [KEY]: 5 }, removed: {}, seen: [KEY] } },
};
const SECRET_NAMES = ['keys.gemini', 'keys.groq', 'syncCode', 'keyshareMeta'];

/** JSON with sorted keys, so two values compare whatever order their fields are in. */
const canon = (v) => JSON.stringify(v, (k, x) => (x && typeof x === 'object' && !Array.isArray(x) ? Object.fromEntries(Object.keys(x).sort().map((q) => [q, x[q]])) : x));
/** Equal values, compared without printing them (assert.deepEqual would print the secrets in its diff). */
const same = (a, b, msg) => assert.ok(canon(a) === canon(b), msg);

/** Fails (without printing it) if [text] holds a secret or a recognisable piece of one. */
function assertNoSecret(what, text) {
  const t = String(text);
  for (const v of [KEY, KEY2, CODE]) assert.ok(!t.includes(v), `${what} holds a whole secret`);
  for (const p of PIECES) assert.ok(!t.includes(p), `${what} holds part of a secret`);
}

/** Electron's safeStorage, stood in for: AES-256-GCM under a per-"user" key. */
function fakeSafeStorage() {
  let key = crypto.randomBytes(32);
  const s = {
    available: true, failEncrypt: false, failDecrypt: false, leaky: false, encrypts: 0,
    isEncryptionAvailable() { return s.available; },
    encryptString(text) {
      s.encrypts++;
      if (s.failEncrypt) throw new Error(s.leaky ? 'refused ' + text : 'refused');
      const iv = crypto.randomBytes(12), c = crypto.createCipheriv('aes-256-gcm', key, iv);
      const ct = Buffer.concat([c.update(text, 'utf8'), c.final()]);
      return Buffer.concat([Buffer.from('v10'), iv, ct, c.getAuthTag()]);
    },
    decryptString(buf) {
      if (s.failDecrypt) throw new Error(s.leaky ? "can't " + buf.toString('latin1') : "can't");
      const iv = buf.subarray(3, 15), tag = buf.subarray(buf.length - 16), ct = buf.subarray(15, buf.length - 16);
      const d = crypto.createDecipheriv('aes-256-gcm', key, iv); d.setAuthTag(tag);
      return Buffer.concat([d.update(ct), d.final()]).toString('utf8');
    },
    /** Windows' key for this user changed (a password reset by an admin, a new profile): old values can't be opened. */
    wipe() { key = crypto.randomBytes(32); },
  };
  return s;
}

/** The real file system, except that once [crashAt] write steps have happened the "process is dead": nothing more reaches the disk. */
function crashableFs() {
  const f = { steps: [], crashAt: -1, dead: false };
  const step = (what) => {
    if (f.dead) throw new Error('dead');
    f.steps.push(what);
    if (f.steps.length - 1 === f.crashAt) { f.dead = true; throw new Error('crash'); }
  };
  f.readFileSync = (p, enc) => { if (f.dead) throw new Error('dead'); return fs.readFileSync(p, enc); };
  f.writeFileSync = (p, t, enc) => { step('before write ' + path.basename(p)); fs.writeFileSync(p, t, enc); step('after write ' + path.basename(p)); };
  f.renameSync = (a, b) => { step('before rename ' + path.basename(b)); fs.renameSync(a, b); step('after rename ' + path.basename(b)); };
  f.unlinkSync = (p) => { step('before unlink ' + path.basename(p)); fs.unlinkSync(p); step('after unlink ' + path.basename(p)); };
  return f;
}

function setup(prefs = OLD) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-secrets-'));
  if (prefs) fs.writeFileSync(path.join(dir, 'prefs.json'), JSON.stringify(prefs));
  const file = (n) => path.join(dir, n);
  const logs = [];
  const make = (safeStorage, ffs = fs) => createSecrets({ file, fs: ffs, safeStorage, log: (l) => logs.push(l) });
  const disk = (n) => { try { return fs.readFileSync(file(n), 'utf8'); } catch { return null; } };
  return { dir, file, logs, make, disk };
}

function assertNoSecretOnDisk(t, ss) {
  assertNoSecret('prefs.json', t.disk('prefs.json'));
  const st = JSON.parse(t.disk('secrets.json'));
  for (const [n, env] of Object.entries(st.values)) {
    assert.ok(env.startsWith('enc:'), `${n} is an envelope`);
    assertNoSecret(`envelope ${n}`, env);
    assertNoSecret(`envelope ${n}'s bytes`, Buffer.from(env.slice(4), 'base64').toString('latin1'));
    assert.ok(ss.decryptString(Buffer.from(env.slice(4), 'base64')).length > 0);
  }
}

// ------------------------------------------------------------------ plain → encrypted

test('the secrets move out of prefs.json into envelopes; the page still sees exactly what it saw', () => {
  const t = setup(), ss = fakeSafeStorage(), s = t.make(ss);
  const st = s.unlock();
  same(JSON.parse(s.readPrefs()), OLD, 'the page sees what it saw before');
  const onDisk = JSON.parse(t.disk('prefs.json'));
  same(onDisk, { provider: 'gemini', pcLook: 'hud', speakReplies: false, shareKeys: true }, 'only the ordinary settings stay in prefs.json');
  assert.deepEqual(Object.keys(JSON.parse(t.disk('secrets.json')).values).sort(), [...SECRET_NAMES].sort());
  assertNoSecretOnDisk(t, ss);
  assert.equal(st.moved, 4); assert.equal(st.notEncrypted, null); assert.deepEqual(st.unreadable, []);
  // the next start moves nothing and reads the envelopes
  const again = t.make(ss); assert.equal(again.unlock().moved, 0);
  same(JSON.parse(again.readPrefs()), OLD, 'the same after a restart');
});

test('a prefs.json.tmp left by an interrupted write (plain-text keys) is removed at the unlock', () => {
  const t = setup(); fs.writeFileSync(t.file('prefs.json.tmp'), JSON.stringify(OLD));
  t.make(fakeSafeStorage()).unlock();
  assert.ok(t.disk('prefs.json.tmp') === null, 'the leftover is gone');
});

// ------------------------------------------------------------------ a crash between any two steps

test('a crash before or after any write of the move leaves a working copy, and the next start finishes', () => {
  // how many write steps a clean move takes
  const probe = setup(), pf = crashableFs(); probe.make(fakeSafeStorage(), pf).unlock();
  assert.ok(pf.steps.length >= 8, 'the move writes secrets.json and then prefs.json');
  for (let n = 0; n < pf.steps.length; n++) {
    const t = setup(), ss = fakeSafeStorage(), f = crashableFs(); f.crashAt = n;
    try { t.make(ss, f).unlock(); } catch {}
    // at the moment of the crash every secret still has a working copy: plain in prefs.json, or an envelope that opens
    let plain = {}; try { plain = JSON.parse(t.disk('prefs.json')); } catch {}
    let env = {}; try { env = JSON.parse(t.disk('secrets.json')).values; } catch {}
    const opens = (n2) => { try { return JSON.parse(ss.decryptString(Buffer.from(env[n2].slice(4), 'base64'))); } catch { return undefined; } };
    for (const [name, want] of [['keys.gemini', OLD.keys.gemini], ['keys.groq', OLD.keys.groq], ['syncCode', OLD.syncCode], ['keyshareMeta', OLD.keyshareMeta]]) {
      const p = name.startsWith('keys.') ? (plain.keys || {})[name.slice(5)] : plain[name];
      assert.ok(canon(p) === canon(want) || canon(opens(name)) === canon(want), `crash at step ${n} (${pf.steps[n]}): ${name} has no working copy`);
    }
    const next = t.make(ss); next.unlock();
    same(JSON.parse(next.readPrefs()), OLD, `after a crash at step ${n} everything reads back`);
    assertNoSecretOnDisk(t, ss);
  }
});

// ------------------------------------------------------------------ both copies present

test('both copies, the same value (a crash during the move): the envelope is kept and the plain copy goes', () => {
  const t = setup(), ss = fakeSafeStorage(); t.make(ss).unlock();
  const env = JSON.parse(t.disk('secrets.json')).values.syncCode;
  fs.writeFileSync(t.file('prefs.json'), JSON.stringify({ ...JSON.parse(t.disk('prefs.json')), syncCode: CODE }));
  const s = t.make(ss); s.unlock();
  assert.ok(JSON.parse(s.readPrefs()).syncCode === CODE);
  assert.ok(JSON.parse(t.disk('prefs.json')).syncCode === undefined, 'the plain copy goes');
  assert.ok(JSON.parse(t.disk('secrets.json')).values.syncCode === env, 'the envelope is untouched');
});

test('rollback then forward: what 0.12.0 wrote after the move is newer and wins; a pool keeps the keys of both (review R13)', () => {
  const t = setup(), ss = fakeSafeStorage(); t.make(ss).unlock();
  // the user went back to 0.12.0 (the installer keeps the data), added a key and linked with a new code there
  const NEWKEY = 'TEST-CANARY-KEY-rollback-3fd1', NEWCODE = 'ATLS-NEW0-NEW0-NEW0-NEW0-NEW0';
  fs.writeFileSync(t.file('prefs.json'), JSON.stringify({ ...JSON.parse(t.disk('prefs.json')), keys: { gemini: [entry(NEWKEY)] }, syncCode: NEWCODE }));
  const s = t.make(ss); s.unlock();
  const view = JSON.parse(s.readPrefs());
  assert.ok(view.syncCode === NEWCODE, 'the newer code wins: the PC stays on the link the user made last');
  same(view.keys.gemini.map((e) => e.key), [NEWKEY, KEY], 'the pool keeps the new key and the old one');
  assert.ok(view.keys.groq[0].key === KEY2, 'untouched pools stay');
  assertNoSecret('prefs.json', t.disk('prefs.json'));
  assert.ok(!t.disk('prefs.json').includes(NEWKEY) && !t.disk('prefs.json').includes(NEWCODE));
  const next = t.make(ss); next.unlock();
  assert.ok(JSON.parse(next.readPrefs()).syncCode === NEWCODE, 'sealed: it survives a restart');
});

test("both copies: an envelope that won't open this run is neither overwritten nor replaced by the plain copy", () => {
  // review R3: with the envelope unreadable, there's no telling which copy is newer, so neither is used or touched
  const t = setup(), ss = fakeSafeStorage(); t.make(ss).unlock();
  fs.writeFileSync(t.file('prefs.json'), JSON.stringify({ ...JSON.parse(t.disk('prefs.json')), syncCode: CODE }));   // a crash during the move left it
  const env = JSON.parse(t.disk('secrets.json')).values.syncCode;
  ss.failDecrypt = true;
  const s = t.make(ss), st = s.unlock();
  assert.ok(st.unreadable.includes('syncCode'));
  assert.ok(JSON.parse(s.readPrefs()).syncCode === undefined, 'neither copy is used this run');
  s.writePrefs(JSON.stringify({ ...JSON.parse(s.readPrefs()), pcLook: 'classic' }));   // the page saves something else
  assert.ok(JSON.parse(t.disk('secrets.json')).values.syncCode === env, 'the envelope is untouched');
  assert.ok(JSON.parse(t.disk('prefs.json')).syncCode === CODE, 'the plain copy is untouched');
  ss.failDecrypt = false;
  const next = t.make(ss); next.unlock();
  assert.ok(JSON.parse(next.readPrefs()).syncCode === CODE, 'it opens at the next start');
  assert.ok(JSON.parse(t.disk('prefs.json')).syncCode === undefined, 'and the plain copy goes');
});

// ------------------------------------------------------------------ encryption unavailable

test("Windows can't encrypt: the values are kept as raw: in secrets.json and work, the reason is shown, they're sealed at the next start", () => {
  const t = setup(), ss = fakeSafeStorage(); ss.available = false;
  const s = t.make(ss), st = s.unlock();
  same(JSON.parse(s.readPrefs()), OLD, 'the values work');
  const vals = JSON.parse(t.disk('secrets.json')).values;
  for (const n of SECRET_NAMES) assert.ok(vals[n].startsWith('raw:'), `${n} kept as raw:`);
  assertNoSecret('prefs.json', t.disk('prefs.json'));
  assert.ok(st.notEncrypted && st.notEncrypted.length > 0);
  assert.deepEqual([...st.plain].sort(), [...SECRET_NAMES].sort());
  // the page saves a new key meanwhile: kept as raw: too, still working
  s.writePrefs(JSON.stringify({ ...OLD, keys: { ...OLD.keys, openai: [entry('TEST-CANARY-KEY-openai-77')] } }));
  assert.ok(JSON.parse(t.disk('secrets.json')).values['keys.openai'].startsWith('raw:'));
  ss.available = true;
  const next = t.make(ss), st2 = next.unlock();
  assert.equal(st2.notEncrypted, null);
  assert.ok(JSON.parse(next.readPrefs()).keys.openai[0].key === 'TEST-CANARY-KEY-openai-77', 'and works after sealing');
  assertNoSecretOnDisk(t, ss);
});

test('a write Windows refuses mid-run replaces its envelope with raw: in one write (no older envelope can win later)', () => {
  const t = setup(), ss = fakeSafeStorage(), s = t.make(ss); s.unlock();
  ss.failEncrypt = true;
  const view = JSON.parse(s.readPrefs());
  s.writePrefs(JSON.stringify({ ...view, syncCode: 'ATLS-NEW0-NEW0-NEW0-NEW0-NEW0' }));
  assert.ok(JSON.parse(t.disk('secrets.json')).values.syncCode.startsWith('raw:'), 'kept as raw: in place of the envelope');
  assert.ok(JSON.parse(t.disk('prefs.json')).syncCode === undefined, 'never in prefs.json');
  assert.ok(s.status().notEncrypted);
  ss.failEncrypt = false;
  const next = t.make(ss); next.unlock();
  assert.ok(JSON.parse(next.readPrefs()).syncCode === 'ATLS-NEW0-NEW0-NEW0-NEW0-NEW0', 'the newer code wins');
  assertNoSecretOnDisk(t, ss);
});

test('a crash before or after any write of a page save keeps the newest value that reached the disk (review R2)', () => {
  const NEW = 'ATLS-NEW0-NEW0-NEW0-NEW0-NEW0';
  for (const refused of [false, true]) {
    const run = (crashAt) => {
      const t = setup(), ss = fakeSafeStorage(), f = crashableFs();
      const s = t.make(ss, f); s.unlock();
      const view = JSON.parse(s.readPrefs());
      ss.failEncrypt = refused; f.steps.length = 0; f.crashAt = crashAt;
      try { s.writePrefs(JSON.stringify({ ...view, syncCode: NEW })); } catch {}
      ss.failEncrypt = false;
      return { t, ss, steps: [...f.steps] };
    };
    const { steps } = run(-1);
    assert.ok(steps.length >= 4);
    for (let n = 0; n < steps.length; n++) {
      const { t, ss } = run(n);
      let v; try { v = JSON.parse(t.disk('secrets.json')).values.syncCode; } catch {}
      let onDisk; try { onDisk = JSON.parse(v.startsWith('raw:') ? Buffer.from(v.slice(4), 'base64').toString() : ss.decryptString(Buffer.from(v.slice(4), 'base64'))); } catch {}
      const next = t.make(ss); next.unlock();
      const got = JSON.parse(next.readPrefs()).syncCode;
      assert.ok(got === (onDisk === NEW ? NEW : CODE), `refused=${refused}, a crash at step ${n} (${steps[n]}): the newest value on disk must win`);
    }
  }
});

test('a crash while sealing values kept as raw: leaves them readable', () => {
  const make = () => { const t = setup(), ss = fakeSafeStorage(); ss.available = false; t.make(ss).unlock(); ss.available = true; return { t, ss }; };
  const probe = make(), pf = crashableFs(); probe.t.make(probe.ss, pf).unlock();
  assert.ok(pf.steps.some((x) => x.includes('secrets.json')));
  for (let n = 0; n < pf.steps.length; n++) {
    const { t, ss } = make(), f = crashableFs(); f.crashAt = n;
    try { t.make(ss, f).unlock(); } catch {}
    const next = t.make(ss); next.unlock();
    same(JSON.parse(next.readPrefs()), OLD, `a crash at step ${n} (${pf.steps[n]}): everything reads back`);
    assertNoSecretOnDisk(t, ss);
  }
});

// ------------------------------------------------------------------ an envelope that won't open later

test("an envelope that won't open reads as missing, is reported, and is kept until the user replaces it", () => {
  const t = setup(), ss = fakeSafeStorage(); t.make(ss).unlock();
  const before = JSON.parse(t.disk('secrets.json')).values;
  ss.wipe();
  const s = t.make(ss), st = s.unlock();
  assert.deepEqual([...st.unreadable].sort(), [...SECRET_NAMES].sort());
  const view = JSON.parse(s.readPrefs());
  assert.ok(view.keys === undefined && view.syncCode === undefined, 'they read as missing');
  // the page writes back what it saw (a look change): nothing it couldn't see is lost
  s.writePrefs(JSON.stringify({ ...view, pcLook: 'classic' }));
  same(JSON.parse(t.disk('secrets.json')).values, before, 'every envelope kept');
  // the user adds a Gemini key again: that envelope is replaced, the others stay as they were
  s.writePrefs(JSON.stringify({ ...view, keys: { gemini: [entry(KEY)] } }));
  const after = JSON.parse(t.disk('secrets.json')).values;
  assert.ok(after['keys.gemini'] !== before['keys.gemini'], 'gemini replaced');
  assert.ok(after['keys.groq'] === before['keys.groq'] && after.syncCode === before.syncCode, 'the others kept');
  assert.ok(!s.status().unreadable.includes('keys.gemini'));
});

test('an unexpected error in the unlock never stops Atlas or loses a key', () => {
  const t = setup(), ss = fakeSafeStorage();
  let first = true;
  const s = createSecrets({ file: t.file, fs, safeStorage: ss, log: () => { if (first) { first = false; throw new RangeError('unexpected'); } } });
  s.unlock();
  same(JSON.parse(s.readPrefs()), OLD, 'the page sees everything');
  const next = t.make(ss); next.unlock();
  same(JSON.parse(next.readPrefs()), OLD, 'and at the next start');
});

test("a prefs.json that can't be read at the unlock (a passing error) hides and loses nothing", () => {
  const t = setup(), ss = fakeSafeStorage();
  let n = 0;
  const odd = { ...fs, readFileSync: (p, e) => { if (String(p).endsWith('prefs.json') && n++ === 0) throw new RangeError('unexpected'); return fs.readFileSync(p, e); } };
  const s = createSecrets({ file: t.file, fs: odd, safeStorage: ss, log: () => {} });
  s.unlock();
  same(JSON.parse(s.readPrefs()), OLD, 'the page sees everything');
  s.writePrefs(JSON.stringify({ ...OLD, pcLook: 'classic' }));
  same(JSON.parse(s.readPrefs()), { ...OLD, pcLook: 'classic' }, 'nothing lost after a save');
  const next = t.make(ss); next.unlock();
  assert.ok(JSON.parse(next.readPrefs()).pcLook === 'classic' && JSON.parse(next.readPrefs()).syncCode === CODE, 'the next start moves it all');
  assertNoSecret('prefs.json', t.disk('prefs.json'));
});

test('a passing error at the unlock destroys nothing', () => {
  const t = setup(), ss = fakeSafeStorage(); t.make(ss).unlock();
  ss.failDecrypt = true;
  const s = t.make(ss); s.unlock(); s.writePrefs(s.readPrefs());
  ss.failDecrypt = false;
  const next = t.make(ss); next.unlock();
  same(JSON.parse(next.readPrefs()), OLD, 'everything survived');
});

test("a removed service of the user's own takes its unreadable keys with it", () => {
  const custom = { ...OLD, custom_services: [{ id: 'c_lx1', name: 'Mine', base: 'https://x.example/v1', model: 'm' }], keys: { ...OLD.keys, c_lx1: [entry('TEST-CANARY-KEY-c-1')] } };
  const t = setup(custom), ss = fakeSafeStorage(); t.make(ss).unlock();
  ss.wipe();
  const s = t.make(ss); s.unlock();
  const view = JSON.parse(s.readPrefs());
  s.writePrefs(JSON.stringify({ ...view, custom_services: [] }));
  assert.ok(JSON.parse(t.disk('secrets.json')).values['keys.c_lx1'] === undefined, 'its pool is gone');
  assert.ok(JSON.parse(t.disk('secrets.json')).values['keys.gemini'], 'the others are kept');
});

test('a secrets.json that cannot be parsed is kept aside, never deleted, and reported', () => {
  const t = setup(), ss = fakeSafeStorage(); t.make(ss).unlock();
  fs.writeFileSync(t.file('secrets.json'), '{not json');
  const s = t.make(ss), st = s.unlock();
  assert.ok(st.unreadable.includes('secrets.json'));
  assert.ok(fs.readdirSync(t.dir).some((n) => /^secrets\.unreadable-\d+\.json$/.test(n)));
});

// ------------------------------------------------------------------ steady state

test('the page writing unchanged secrets seals nothing; prefs.json never gets a secret back', () => {
  const t = setup(), ss = fakeSafeStorage(), s = t.make(ss); s.unlock();
  const n = ss.encrypts;
  for (let i = 0; i < 20; i++) s.writePrefs(JSON.stringify({ ...JSON.parse(s.readPrefs()), pcLook: i % 2 ? 'hud' : 'classic' }));
  assert.equal(ss.encrypts, n);
  assertNoSecret('prefs.json', t.disk('prefs.json'));
  // a key the user removes is removed from secrets.json too
  s.writePrefs(JSON.stringify({ ...JSON.parse(s.readPrefs()), keys: { gemini: [entry(KEY)] } }));
  assert.ok(JSON.parse(t.disk('secrets.json')).values['keys.groq'] === undefined && JSON.parse(s.readPrefs()).keys.groq === undefined, 'the removed key is gone');
});

test('the page can never read or write secrets.json itself', () => {
  const s = setup().make(fakeSafeStorage());
  for (const n of ['secrets.json', 'secrets.json.tmp', 'secrets.unreadable-1.json']) assert.ok(s.isOwnFile(n), n);
  for (const n of ['prefs.json', 'state.json', 'my-secrets.json']) assert.ok(!s.isOwnFile(n), n);
  assert.throws(() => s.writePrefs('not json'));
});

// ------------------------------------------------------------------ no secret in a log line or an error

test('no secret in any log line, status or error, even when safeStorage quotes data in its errors', () => {
  const t = setup(), ss = fakeSafeStorage(); ss.leaky = true;
  t.make(ss).unlock();
  ss.failEncrypt = true;
  const t2 = setup(), s2 = t2.make(ss); s2.unlock();
  s2.writePrefs(JSON.stringify({ ...OLD, syncCode: CODE + 'X' }));
  ss.failEncrypt = false; ss.failDecrypt = true;
  const s3 = t.make(ss); s3.unlock();
  assert.ok(t.logs.length + t2.logs.length > 0);
  for (const l of [...t.logs, ...t2.logs]) assertNoSecret('a log line', l);
  assertNoSecret('the status', JSON.stringify(s2.status())); assertNoSecret('the status', JSON.stringify(s3.status()));
  assert.equal(why(new Error('refused ' + KEY)), 'Error');
  try { s3.writePrefs('{' + KEY); } catch (e) { assertNoSecret('an error message', e.message); }
});

// ------------------------------------------------------------------ no piece of a key in an error either (review R12)

test("a service's error that quotes a key keeps no piece of it (the same vectors as the phone)", async () => {
  globalThis.window = globalThis.window || { atlasHost: { read: async () => null, write: async () => true } };
  const { scrubKeys } = await import('../renderer/brain.js');
  assert.equal(scrubKeys('Authentication Fails, Your api key: ****abcd is invalid'), 'Authentication Fails, Your api key: [key] is invalid');
  assert.equal(scrubKeys('Incorrect API key provided: sk-ab12************************wxyz. You can find your API key at https://platform.openai.com/account/api-keys.'),
    'Incorrect API key provided: [key]. You can find your API key at https://platform.openai.com/account/api-keys.');
  assert.equal(scrubKeys('Invalid API key: gsk_abcdefgh1234'), 'Invalid API key: [key]');
  assert.equal(scrubKeys('API key AIzaSyA-abcdefghijklmnopqrstu is invalid'), 'API key [key] is invalid');
  for (const same of ['API key not valid. Please pass a valid API key.', 'invalid x-api-key', 'skip the risk-free sk- path', 'press_keys failed']) assert.equal(scrubKeys(same), same);
});

// ------------------------------------------------------------------ no piece of a key in the settings either

test("remembered voices are named by a key's fingerprint, never by its last characters (the same tag as the phone)", async () => {
  globalThis.window = globalThis.window || { atlasHost: { read: async () => null, write: async () => true } };
  const { voiceKeyTag, retagVoices } = await import('../renderer/speech.js');
  const gem = 'TEST-CANARY-KEY-voice-3c9e51a0d7b2', el = 'TEST-CANARY-KEY-eleven-8d2b71f04c6a';
  const tag = await voiceKeyTag(gem);
  assert.equal(tag, 'a787ee0ae709');   // Speech.VoiceCache.keyTag on the phone gives the same
  const before = { pcLook: 'hud', 'atlasVoiceDesigned@a0d7b2': 'v3-1|a0d7b2|voice_x|1000', 'atlasVoiceDesigned@zz9zz9': 'v3-1|zz9zz9|-|1000', elevenVoice: 'f04c6a|voice_e' };
  const edits = await retagVoices(before, [gem], [el]);
  const after = { ...before }; for (const [k, v] of Object.entries(edits)) { if (v === null) delete after[k]; else after[k] = v; }
  assert.equal(after['atlasVoiceDesigned@' + tag], `v3-1|${tag}|voice_x|1000`);
  assert.equal(after.elevenVoice, (await voiceKeyTag(el)) + '|voice_e');
  assert.equal(Object.keys(after).length, 3);
  for (const tail of ['a0d7b2', 'f04c6a', 'zz9zz9']) assert.ok(!JSON.stringify(after).includes(tail), "a key's last characters stay in prefs");
  assert.equal(Object.keys(await retagVoices(after, [gem], [el])).length, 0, 'a second run changes nothing');
  // review R9: a pool that couldn't be unlocked this run (null) leaves its voices alone until a later start
  assert.equal(Object.keys(await retagVoices(before, null, null)).length, 0);
  assert.deepEqual(Object.entries(await retagVoices(before, [gem], null)).filter(([, v]) => v === null).map(([k]) => k).sort(), ['atlasVoiceDesigned@a0d7b2', 'atlasVoiceDesigned@zz9zz9']);
});
