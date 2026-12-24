// A sync on the PC while a file of the page's is still waited for (another program holds it): what isn't read yet must
// never be told to the phone as deleted (board R13, finding R13-R2). The page's real botwire.js, threads.js, botmirror.js
// and sync.js run, against a pretend cloud that only writes down what it's sent.
import test, { after } from 'node:test';
import assert from 'node:assert/strict';

const el = () => ({ style: {}, dataset: {}, appendChild() {}, remove() {}, querySelector: () => null });
globalThis.document = { addEventListener() {}, createElement: el, head: el(), body: el(), querySelectorAll: () => [], querySelector: () => null, visibilityState: 'hidden' };
const held = new Map(), sent = [];
const files = new Map([
  ['state.json', JSON.stringify({ schema: 3, deviceId: 'pc-device', settings: {}, tasks: [], log: [], memories: [] })],
  ['botx.json', JSON.stringify({ seeded: true, skills: [{ id: 'sk1', name: 'S', steps: 'x', updatedAt: 5 }], routines: [], policy: { level: 'careful', updatedAt: 5 }, specialists: [{ id: 'sp1', name: 'Scout', updatedAt: 5 }] })],
  ['threads.json', JSON.stringify({ v: 2, threads: [{ id: 'th-1', kind: 'group', title: 'G', participants: ['sp1'], messages: [], updatedAt: 5 }], local: { since: 1 } })],
  ['bots.json', JSON.stringify([{ id: 'j1', goal: 'g', state: 'paused', createdAt: 1, updatedAt: 1, history: [], plan: [], notes: [], steps: [], recent: [], sources: [], device: 'pc-device' }])],
  ['bot-mirror.json', JSON.stringify({ others: { ph1: { id: 'ph1', device: 'phone', goal: 'x' } }, mine: {} })],
]);
const slow = new Set(['botx.json', 'threads.json', 'bots.json', 'bot-mirror.json']);
globalThis.window = { addEventListener() {}, atlasHost: {
  read: (n) => (slow.has(n) ? new Promise((r) => held.set(n, () => { slow.delete(n); r(files.get(n) ?? null); })) : Promise.resolve(files.get(n) ?? null)),
  write: async (n, t) => { files.set(n, t); return true; }, info: async () => ({ version: '1' }), on() {}, notify() {},
  fetch: async (url, o) => {
    const fn = url.split('/').pop(), b = o.body ? JSON.parse(o.body) : {};
    if (fn === 'sync_push2') sent.push(...b.p_items);
    return { ok: true, status: 200, text: fn === 'sync_time' ? String(Date.now()) : fn === 'sync_pull' ? '[]' : JSON.stringify({ now: Date.now(), rejected: [], rev: 1 }) };
  },
} };
const store = await import('../renderer/store.js'); await store.load();
const sync = await import('../renderer/sync.js');
const { extras, bots } = await import('../renderer/botwire.js');
const threads = await import('../renderer/threads.js');
const mirror = await import('../renderer/botmirror.js');
mirror.register({ visible: () => bots.visible(), labels: {}, ready: bots.ready });
after(() => setImmediate(() => process.exit()));   // the watchers' clocks would keep this open

const deleted = () => sent.filter((x) => x.deleted).map((x) => `${x.kind}:${x.id}`);
test('a sync while botx.json, threads.json and bots.json are held deletes nothing on the phone', async () => {
  await sync.link(sync.newCode());
  // the last sync, before Atlas was closed: the phone has all of these
  const known = Object.fromEntries(['specialist:sp1', 'skill:sk1', 'botpolicy:me', 'thread:th-1', 'botview:j1', 'botview:ph1'].map((k) => [k, 'fp']));
  files.set('sync-state.json', JSON.stringify({ v: 3, cursor: 5, recent: [], seen: {}, parked: {}, sent: known, dirty: {}, device: 'pc-device', skew: 0, base: Date.now() - performance.now(), said: Date.now(), devices: {}, tooBig: {} }));
  const starting = (async () => { await extras.load?.(); await bots.init(); await extras.init(); await threads.init(); })();
  await new Promise((r) => setTimeout(r, 5));
  await sync.runOnce(); assert.deepEqual(deleted(), []);
  // one after another, as app.js reads them, with a sync in every gap
  for (const n of ['botx.json', 'bots.json', 'bot-mirror.json', 'threads.json']) { if (held.has(n)) held.get(n)(); await new Promise((r) => setTimeout(r, 5)); await sync.runOnce(); assert.deepEqual(deleted(), [], 'after ' + n); }
  await starting; await sync.runOnce();
  assert.deepEqual(deleted(), []); assert.ok(sent.some((x) => x.kind === 'specialist' && x.id === 'sp1')); assert.ok(sent.some((x) => x.kind === 'thread'));
  // really removed: that the phone does hear
  extras.removeSpecialist('sp1'); await sync.runOnce(); assert.deepEqual(deleted(), ['specialist:sp1']);
});

test('a file that turns out lost while a sync is under way: what is missing isn\'t sent as deleted (R13-R13)', async () => {
  extras.data.specialists.push({ id: 'sp2', name: 'Two', updatedAt: 6 }); await sync.runOnce(); sent.length = 0;
  const read = window.atlasHost.read; let n = 0;
  window.atlasHost.read = async (f) => { const t = await read(f); if (f === 'sync-state.json' && ++n === 1) { files.set(f, '{}'); extras.data.specialists.length = 0; } return t; };   // lost and reset just after the sync read its place
  try { await sync.runOnce(); assert.deepEqual(deleted(), []); await sync.runOnce(); } finally { window.atlasHost.read = read; }
  assert.deepEqual(deleted(), []);
});
