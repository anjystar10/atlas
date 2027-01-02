// This PC lost its data but kept its id (a damaged file, a reset sync place, a restored backup), and everything it had sent
// is still in the cloud: it must come back, and nothing may be deleted anywhere (R27-R7). The page's real sync.js,
// botwire.js and threads.js run against a pretend cloud with the real one's rules; nothing leaves this process.
import test, { after } from 'node:test';
import assert from 'node:assert/strict';

const el = () => ({ style: {}, dataset: {}, appendChild() {}, remove() {}, querySelector: () => null });
globalThis.document = { addEventListener() {}, createElement: el, head: el(), body: el(), querySelectorAll: () => [], querySelector: () => null, visibilityState: 'hidden' };
const files = new Map([
  ['state.json', JSON.stringify({ schema: 3, deviceId: 'pc-device', settings: {}, tasks: [], log: [], memories: [] })],
  ['botx.json', JSON.stringify({ seeded: true, skills: [], routines: [], policy: { level: 'careful', updatedAt: 5 }, specialists: [] })],
]);
const cloud = { rows: new Map(), rev: 0, fails: () => false, deletedEver: new Set() };
function push2(items) {
  const now = Date.now(), rejected = [];
  for (const it of items) {
    const k = it.kind + ':' + it.id, s = cloud.rows.get(k), ms = Math.min(Number(it.updated_ms) || 0, now);
    if (!s || s.updated_ms < ms || (s.updated_ms === ms && s.device <= it.device)) { cloud.rows.set(k, { ...it, deleted: !!it.deleted, updated_ms: ms, rev: ++cloud.rev }); if (it.deleted) cloud.deletedEver.add(k); }
    else rejected.push({ kind: it.kind, id: it.id });
  }
  return { now, rejected, rev: cloud.rev };
}
globalThis.window = { addEventListener() {}, atlasHost: {
  read: async (n) => files.get(n) ?? null, write: async (n, t) => { files.set(n, t); return true; }, info: async () => ({ version: '1' }), on() {}, notify() {},
  fetch: async (url, o) => {
    const fn = url.split('/').pop(), b = o.body ? JSON.parse(o.body) : {}, ok = (x) => ({ ok: true, status: 200, text: JSON.stringify(x) });
    const f = cloud.fails(fn, b); if (f === 'before') return { ok: false, status: 0, text: '' };
    const r = fn === 'sync_time' ? Date.now() : fn === 'sync_push2' ? push2(b.p_items) : fn === 'sync_pull' ? [...cloud.rows.values()].filter((x) => x.rev > b.p_since).sort((x, y) => x.rev - y.rev).slice(0, b.p_limit) : null;
    return f === 'after' ? { ok: false, status: 0, text: '' } : ok(r);
  },
} };
const { db, load } = await import('../renderer/store.js'); await load();
const sync = await import('../renderer/sync.js');
const { extras, bots } = await import('../renderer/botwire.js');
const threads = await import('../renderer/threads.js');
await extras.load(); await bots.init(); await threads.init();
after(() => setImmediate(() => process.exit()));   // the watchers' clocks would keep this open

const CODE = sync.newCode();
const wait = () => new Promise((r) => setTimeout(r, 4));
const run = async (n = 1) => { for (let i = 0; i < n; i++) { await wait(); const r = await sync.runOnce(); if (!cloud.expectFail) assert.match(r, /^Synced/); } };
const mem = (id) => db.state.memories.find((m) => m.id === id);
const add = (id, text = id) => db.state.memories.push({ id, text, at: Date.now() });
const inCloud = async (k) => { const r = cloud.rows.get(k); return !r ? null : r.deleted ? 'deleted' : JSON.parse(await sync.decrypt(CODE, r.payload)); };
const phone = async (kind, id, json) => push2([{ kind, id, updated_ms: Date.now(), device: 'a-phone', payload: json ? await sync.encrypt(CODE, JSON.stringify(json)) : '', deleted: !json }]);
/** Everything afresh, with [ids] made here and synced. */
async function begin(...ids) {
  cloud.fails = () => false; cloud.expectFail = false; Object.assign(db.state, { memories: [], tasks: [], log: [] }); db.chat.length = 0; files.set('sync-gone.json', '{}');
  cloud.rows.clear(); cloud.deletedEver.clear(); await sync.link(CODE); for (const id of ids) add(id); await run(2);
}
/** What was here is lost; the id stays, and sync's place is reset, as main.js does. */
const lose = () => { Object.assign(db.state, { memories: [], tasks: [], log: [] }); db.chat.length = 0; files.set('sync-state.json', '{}'); };

test('data lost here, the id kept: all of it comes back from the cloud, and nothing is deleted anywhere', async () => {
  await begin('m1', 'm2'); db.state.tasks.push({ id: 't1', title: 'T', createdAt: Date.now() }); db.state.log.push({ id: 'l1', at: 5, type: 'note', title: 'L' }); db.chat.push({ id: 'c1', user: true, text: 'hello', at: 5 });
  await phone('memory', 'p1', { id: 'p1', text: 'phone', at: 5 }); await run(2);
  lose(); await run(4);
  assert.deepEqual(db.state.memories.map((m) => m.id).sort(), ['m1', 'm2', 'p1']); assert.equal(db.state.tasks[0].id, 't1'); assert.equal(db.state.log[0].id, 'l1'); assert.equal(db.chat[0].text, 'hello');
  assert.deepEqual([...cloud.deletedEver], []); assert.equal((await inCloud('memory:m1')).text, 'm1');
});

test('also when the first sync after it stops between two pages, or before the end', async () => {
  await begin(...Array.from({ length: 700 }, (_, i) => 'm' + i)); lose();
  let pulls = 0; cloud.fails = (fn) => (fn === 'sync_pull' && ++pulls === 2 ? 'before' : false); cloud.expectFail = true; await run(); assert.ok(db.state.memories.length >= 499 && db.state.memories.length < 700);
  cloud.fails = () => false; cloud.expectFail = false; await run(3);
  assert.equal(db.state.memories.length, 700); assert.deepEqual([...cloud.deletedEver], []);
});

test('a backup older than the cloud loses nothing: newer copies win, what it lacks comes back', async () => {
  await begin('m1', 'm2'); const backup = structuredClone(db.state.memories);
  await wait(); Object.assign(mem('m1'), { text: 'newer', at: Date.now() }); add('m3'); await run(2); await phone('memory', 'p1', { id: 'p1', text: 'phone', at: 5 });
  lose(); db.state.memories = backup; await run(4);
  assert.equal(mem('m1').text, 'newer'); assert.ok(mem('m2') && mem('m3') && mem('p1')); assert.equal((await inCloud('memory:m1')).text, 'newer'); assert.deepEqual([...cloud.deletedEver], []);
  // and when it stops between two pages: what the backup holds is still compared by time
  await begin(...Array.from({ length: 700 }, (_, i) => 'm' + i)); const old = structuredClone(db.state.memories); await wait(); Object.assign(mem('m699'), { text: 'newer', at: Date.now() }); await run(2);
  lose(); db.state.memories = old; let pulls = 0; cloud.expectFail = true; cloud.fails = (fn) => (fn === 'sync_pull' && ++pulls === 2 ? 'before' : false); await run(); cloud.fails = () => false; cloud.expectFail = false; await run(3);
  assert.equal(mem('m699').text, 'newer'); assert.equal((await inCloud('memory:m699')).text, 'newer');
});

test('a deletion he really made still deletes, and does not come back', async () => {
  await begin('m1', 'm2', 'm3'); db.state.memories = db.state.memories.filter((m) => m.id !== 'm1'); await run(3);
  assert.equal(await inCloud('memory:m1'), 'deleted'); assert.ok(!mem('m1') && mem('m2'));
  // after a loss, what he had deleted stays deleted, also when a backup still holds it
  lose(); await run(3); assert.ok(!mem('m1') && mem('m2')); lose(); add('m1'); mem('m1').at = 5; await run(3); assert.ok(!mem('m1')); assert.equal(await inCloud('memory:m1'), 'deleted');
  // made here and sent, but the answer never came; deleted before the next sync
  add('m9'); let n = 0; cloud.expectFail = true; cloud.fails = (fn) => (fn === 'sync_push2' && ++n === 1 ? 'after' : false); await run(); cloud.expectFail = false; assert.equal((await inCloud('memory:m9')).text, 'm9');
  db.state.memories = db.state.memories.filter((m) => m.id !== 'm9'); await run(3); assert.ok(!mem('m9')); assert.equal(await inCloud('memory:m9'), 'deleted');
});

test('New Chat just before the place was lost: those messages stay deleted, and go from the phone too', async () => {
  await begin(); db.chat.push({ id: 'c1', user: true, text: 'one', at: 5 }); await run(2); await wait();
  lose(); await sync.noteDeleted('chat', ['c1']); await run(3);
  assert.equal(db.chat.length, 0); assert.equal(await inCloud('chat:c1'), 'deleted');
});

test('messages too old for the synced part are left as they are here', async () => {
  await begin(); for (let i = 0; i < 700; i++) db.chat.push({ id: 'c' + i, user: true, text: 'whole ' + i, at: i + 1 });
  await phone('memory', 'x', { id: 'x', text: 'x', at: 1 }); push2([{ kind: 'chat', id: 'c0', updated_ms: Date.now(), device: 'pc-device', payload: await sync.encrypt(CODE, JSON.stringify({ id: 'c0', user: true, text: 'cut', at: 1 })) }]);
  files.set('sync-state.json', '{}'); await run(3); assert.equal(db.chat.find((m) => m.id === 'c0').text, 'whole 0'); assert.equal(db.chat.length, 700); assert.deepEqual([...cloud.deletedEver], []);
});

test('a damaged botx.json: skills, bots and routines made here come back, with what each bot may do', async () => {
  await begin(); extras.saveSkill({ name: 'Skill', steps: 'x' }); const b = extras.createBot({ name: 'Scout', access: { web: 'read', trading: 'off' } }); extras.saveSpecialist({ id: 'sp-finance', name: 'Finance Bot', access: { web: 'write', trading: 'off' }, groups: [] });
  const fin = extras.data.specialists.find((x) => x.id === 'sp-finance') || extras.data.specialists.find((x) => x.name === 'Finance Bot');
  extras.saveRoutine({ name: 'R', goal: 'g', scheduleText: 'every day at 8am' }); await run(2);
  const had = [...cloud.rows.keys()].filter((k) => /^(skill|specialist|routine):/.test(k)).sort(); assert.equal(had.length, 4);
  const { remadeBot } = await import('../renderer/botx.js');
  // as load() leaves it after damage: strict, and the built-in one remade
  extras.data.skills.length = 0; extras.data.routines.length = 0; extras.data.specialists.length = 0; extras.data.specialists.push({ ...remadeBot({ id: fin.id, name: 'Finance Bot', groups: [] }) });
  Object.assign(extras.data, { policy: { modes: {}, rules: [], level: 'careful', updatedAt: Date.now() } }); extras.data.local.held = { aside: 'x' }; files.set('sync-state.json', '{}');
  await run(4);
  assert.equal(extras.data.skills.length, 1); assert.equal(extras.data.routines.length, 1); assert.equal(extras.data.specialists.find((x) => x.id === b.id).access.trading, 'off');
  const f = extras.data.specialists.find((x) => x.id === fin.id); assert.ok(!f.remade); assert.equal(f.access.web, 'write'); assert.deepEqual([...cloud.deletedEver], []);
  extras.removeSkill(extras.data.skills[0].id); await run(2); assert.equal([...cloud.deletedEver].length, 1, 'one he removes himself goes');
});

// V127-T1: opened before the first sync after a loss was over, a bot's conversation is made anew and newer than the whole one.
test('a conversation made anew here is put together with the whole one, and that goes up', async () => {
  await begin(); const full = { id: 'dm-sp-t1', kind: 'direct', title: 'A', participants: ['user', 'sp-t1'], updatedAt: 5, messages: [{ id: 'm1', at: 5, from: 'user', text: 'hello', mentions: [] }] };
  await phone('thread', full.id, full); await wait(); lose();
  const t = threads.direct('sp-t1', 'A'); t.messages.push({ id: 'm2', at: Date.now(), from: 'user', text: 'new', mentions: [] }); t.updatedAt = Date.now(); await run(3);
  assert.deepEqual(threads.get(full.id).messages.map((m) => m.text), ['hello', 'new']);
  assert.deepEqual((await inCloud('thread:' + full.id)).messages.map((m) => m.text), ['hello', 'new']);
});

// V127-T10: outside the catching up too.
test('what is said on both devices at once ends up on both', async () => {
  await begin(); const at = Date.now(), t = threads.direct('sp-t10', 'A'); t.messages.push({ id: 'a', at, from: 'user', text: 'first', mentions: [] }); t.updatedAt = at; await run(2);
  const theirs = { ...(await inCloud('thread:' + t.id)), updatedAt: at + 1 }; theirs.messages = [...theirs.messages, { id: 'b', at: at + 1, from: 'user', text: 'on the phone', mentions: [] }];
  await phone('thread', t.id, theirs); await wait(); const mine = threads.get(t.id); mine.messages.push({ id: 'c', at: Date.now(), from: 'user', text: 'on the PC', mentions: [] }); mine.updatedAt = Date.now(); await run(3);
  const all = ['first', 'on the phone', 'on the PC']; assert.deepEqual(threads.get(t.id).messages.map((m) => m.text), all); assert.deepEqual((await inCloud('thread:' + t.id)).messages.map((m) => m.text), all);
});

// V127-T4, T8: a kind this PC waits for is put by, and what comes after it arrives.
test('a kind that cannot be read just now holds up nothing', async () => {
  await begin(); let shut = true; const got = []; sync.registerKind('waits', { list: () => (shut ? null : {}), apply: (id) => { got.push(id); }, absentMeansDeleted: false });
  await phone('waits', 'w1', { id: 'w1' }); await phone('memory', 'after', { id: 'after', text: 'after it', at: 5 }); await run(2);
  assert.ok(mem('after')); assert.deepEqual(got, []); assert.equal(sync.status.waiting, 0, 'a newer Atlas would not help');
  shut = false; await run(2); assert.deepEqual(got, ['w1']);
});
