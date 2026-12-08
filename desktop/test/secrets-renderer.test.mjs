// The page's side of the PC's encrypted secrets: the real store.js, brain.js and keyshare.js talking to the real
// secrets.js (the main process's store) through a stand-in atlasHost wired the way main.js and preload.js wire them,
// with safeStorage stood in by AES-256-GCM. It proves the page sees every key from its very first read (no "no keys"
// moment), that a key the page saves lands encrypted and never in prefs.json, and that Share My AI Keys never reads
// keys it couldn't unlock as removed. Every secret is a fake ("TEST-CANARY-…") and no assertion prints one.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { createSecrets } = require('../secrets.js');

const K1 = 'TEST-CANARY-KEY-gem-5d0c7e21aa94', K2 = 'TEST-CANARY-KEY-groq-b83f6610e2c7', K3 = 'TEST-CANARY-KEY-phone-0e7d42c9b1f5', K4 = 'TEST-CANARY-KEY-again-6a2f94d03e18';
const CODE = 'ATLS-TQ7M-CANR-Y2K9-XW4P-HB3D';
const entry = (key) => ({ key, restUntil: 0, bad: false, fails: 0, problem: '' });
const OLD = { provider: 'gemini', shareKeys: true, keys: { gemini: [entry(K1)] }, syncCode: CODE,
  keyshareMeta: { gemini: { added: { [K1]: 5 }, removed: {}, seen: [K1] } } };

const ssKey = crypto.randomBytes(32);
const safeStorage = {
  isEncryptionAvailable: () => true,
  encryptString(t) { const iv = crypto.randomBytes(12), c = crypto.createCipheriv('aes-256-gcm', ssKey, iv); return Buffer.concat([iv, c.update(t, 'utf8'), c.final(), c.getAuthTag()]); },
  decryptString(b) { const d = crypto.createDecipheriv('aes-256-gcm', ssKey, b.subarray(0, 12)); d.setAuthTag(b.subarray(b.length - 16)); return Buffer.concat([d.update(b.subarray(12, b.length - 16)), d.final()]).toString('utf8'); },
};
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-page-'));
const file = (n) => path.join(dir, n);
fs.writeFileSync(file('prefs.json'), JSON.stringify(OLD));
const start = () => { const s = createSecrets({ file, fs, safeStorage }); s.unlock(); return s; };   // main.js: at app ready
let main = start();
const files = new Map();
globalThis.window = {
  addEventListener() {},
  atlasHost: {
    read: async (n) => (n === 'prefs.json' ? main.readPrefs() : files.get(n) ?? null),
    write: async (n, t) => { if (n === 'prefs.json') return main.writePrefs(t); files.set(n, t); return true; },
    secrets: { status: async () => main.status() },
    info: async () => ({ version: '0.12.1' }),
    fetch: async () => ({ ok: false, status: 0, error: 'offline' }),
  },
};
const store = await import('../renderer/store.js');
const brain = await import('../renderer/brain.js');
const ks = await import('../renderer/keyshare.js');
const settle = () => new Promise((r) => setTimeout(r, 300));   // prefs are saved 150 ms after a change
const disk = (n) => fs.readFileSync(file(n), 'utf8');
const poolKeys = (id) => brain.keys(id).map((e) => e.key).sort();
const same = (a, b, msg) => assert.ok(JSON.stringify(a) === JSON.stringify(b), msg);
const noKeyIn = (what, text) => { for (const k of [K1, K2, K3, K4, CODE]) assert.ok(!text.includes(k), `${what} holds a secret`); };
/** Damages one envelope in secrets.json (as a corrupted value would be), then restarts the "app". */
async function damage(name) {
  const st = JSON.parse(disk('secrets.json')); st.values[name] = 'enc:' + crypto.randomBytes(48).toString('base64');
  fs.writeFileSync(file('secrets.json'), JSON.stringify(st));
  main = start(); await store.load();
}

test("the page sees every key and the code from its very first read: there's no half-loaded moment", async () => {
  await store.load();
  same(poolKeys('gemini'), [K1], 'the Gemini key is there at once');
  assert.ok(store.pref('syncCode') === CODE, 'the code is there at once');
  assert.ok(ks.on());
  noKeyIn('prefs.json', disk('prefs.json'));
  assert.equal(store.secretNotices().keys, null);
});

test('a key the page adds is sealed into secrets.json and never written to prefs.json', async () => {
  brain.addKey('groq', K2); await settle();
  noKeyIn('prefs.json', disk('prefs.json'));
  noKeyIn('secrets.json', disk('secrets.json'));
  main = start(); await store.load();
  same(poolKeys('groq'), [K2], 'the new key survives a restart');
});

test("Share My AI Keys never reads a pool it couldn't unlock as removed, and the phone's keys fill it", async () => {
  await damage('keys.gemini');
  assert.ok(store.secretUnreadable('keys.gemini'));
  same(poolKeys('gemini'), [], 'the pool reads as missing');
  assert.ok(store.secretNotices().keys && store.secretNotices().keys.startsWith("Atlas couldn't unlock a saved key"));
  const out = await ks.list();
  assert.equal(out.gemini, undefined, "the pool that couldn't be unlocked isn't sent at all");
  same(store.pref('keyshareMeta').gemini.seen.length, 1, 'what was seen is kept, not turned into removals');
  // the phone's record for Gemini arrives: this PC's own key (from the bookkeeping) and the phone's both come back
  await ks.take('gemini', { added: { [K3]: 50 }, removed: {} }); await settle();
  same(poolKeys('gemini'), [K1, K3].sort(), 'the pool is filled from the shared record');
  assert.ok(!store.secretUnreadable('keys.gemini'));
  main = start();
  assert.ok(!main.status().unreadable.includes('keys.gemini'), 'the damaged envelope was replaced');
});

test('a key the user adds in place of keys that couldn\'t be unlocked makes Share My AI Keys forget what it saw', async () => {
  await damage('keys.gemini');
  brain.addKey('gemini', K4); await settle();
  same(store.pref('keyshareMeta').gemini.seen, [], 'what was seen before is forgotten');
  const out = await ks.list();
  assert.equal(Object.keys(out.gemini.removed).length, 0, 'nothing is marked removed (so nothing is removed on the phone)');
  same((await ks.present(out.gemini)).includes(K4), true, 'the new key goes up');
});

test("the page writing back what it saw keeps every envelope it couldn't unlock", async () => {
  await damage('keys.groq');
  const before = JSON.parse(disk('secrets.json')).values['keys.groq'];
  store.setPref('pcLook', 'classic'); await settle();
  assert.ok(JSON.parse(disk('secrets.json')).values['keys.groq'] === before, 'kept until the user replaces it');
});

test("removing, resting or waking a key never writes an empty pool over one that couldn't be unlocked (review R7)", async () => {
  await damage('keys.gemini');
  const before = JSON.parse(disk('secrets.json')).values['keys.gemini'];
  brain.removeKey('gemini', K1); brain.wakeKey('gemini', K1); await settle();
  assert.ok(JSON.parse(disk('secrets.json')).values['keys.gemini'] === before, 'the envelope is unchanged');
  assert.ok(store.secretUnreadable('keys.gemini'), 'and still reported');
});
