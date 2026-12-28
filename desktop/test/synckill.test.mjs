// Sync when Atlas is killed, when a file can't be written, and when its place is lost, at every step (SY-R1 to SY-R3). Whole
// PCs run the page's real code against a pretend cloud (fixtures/syncsim). The rule under all of it: nothing is ever deleted
// that he didn't delete, and what he did delete stays deleted.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { World, rng } from './fixtures/syncsim/sim.mjs';

const KINDS = ['memory', 'task', 'chat', 'skill', 'routine', 'specialist', 'thread'];
const pair = async (o = {}) => { const w = new World(o), a = await w.dev('a-pc', { off: o.off || 0 }), b = await w.dev('b-phone'); await a.sync(); await b.sync(); return [w, a, b]; };
const same = async (w, why = 'both the same') => { const [x, ...rest] = await Promise.all(w.devs.map((d) => d.do('get'))); for (const y of rest) assert.deepEqual(y, x, why); return x; };

test('killed at any step between the pull and the save: everything is still there, on both devices, and what he deleted is gone', async () => {
  const run = async (n) => {
    const [w, a, b] = await pair(), ids = {};
    await a.do('add', 'memory', 'old', 'x'); await a.do('add', 'memory', 'bye', 'x'); await w.settle(1);
    for (const k of KINDS) ids[k] = await b.do('add', k, k + '1', 'one'); await b.do('add', 'memory', 'edited', 'one'); await b.do('setting', 'quietStart', '21:15'); await b.sync(2); await w.tick(1500);
    await a.do('add', 'memory', 'mine', 'x'); await a.do('del', 'memory', 'bye'); await a.do('flush');
    const killed = await a.syncKilledAt(n); await w.tick(700); await b.do('edit', 'memory', 'edited', 'two'); await b.sync(); await w.tick(700); await a.restart(() => {}, { flush: false }); await w.settle(2);
    const g = await same(w, `half-step ${n}`), at = `half-step ${n}: `;
    for (const k of KINDS) assert.ok(g[k][ids[k]] !== undefined, at + k); assert.equal(g.memory.edited, 'two', at + 'the later edit'); assert.ok(g.memory.old && g.memory.mine, at + 'his own'); assert.equal(g.memory.bye, undefined, at + 'the deleted one'); assert.equal(g.settings.quietStart, '21:15', at);
    assert.deepEqual([...new Set(w.del.map((x) => x.k))], ['memory:bye'], at); await w.end(); return killed;
  };
  let n = 1; for (let more = true; more; n += 5) { assert.ok(n < 120, 'it never got to the end'); more = (await Promise.all([0, 1, 2, 3, 4].map((i) => run(n + i)))).every(Boolean); }
  console.log(`killed at about ${n - 5} half-steps`); assert.ok(n > 12, 'too few: is it still killed where it should be?');
});

for (const [what, first] of [['new records', false], ['after losing everything', true]]) test(`killed at any step while 20 records come in, three to a page (${what})`, async () => {
  for (let n = 0, killed = true; killed; n += 3) {
    const [w, a, b] = await pair({ page: 7 }); for (let i = 0; i < 20; i++) await (first ? a : b).do('add', 'memory', 'm' + i, 'x'); await w.devs[first ? 0 : 1].sync(2); await w.tick(1500); if (first) await a.lose();
    killed = await a.syncKilledAt(n + 1); await a.restart(() => {}, { flush: false }); await w.settle(2);
    assert.equal(w.live('memory'), 20, `half-step ${n + 1}`); assert.equal(Object.keys((await same(w)).memory).length, 20); assert.deepEqual(w.del, []); await w.end();
  }
});

for (const file of ['state.json', 'chat.json', 'botx.json', 'threads.json']) test(`${file} is held by another program while records come in, and Atlas is closed: nothing is lost`, async () => {
  const [w, a, b] = await pair(), ids = {}; for (const k of KINDS) ids[k] = await b.do('add', k, k + '1', 'one'); await b.sync(2); await w.tick(1500);
  a.held.add(file); const place = a.files.get('sync-state.json'); for (let i = 0; i < 3; i++) { await a.sync(); await w.tick(1000); } assert.match(await a.do('fails'), /Couldn't sync/);
  assert.equal(JSON.parse(a.files.get('sync-state.json')).cursor, JSON.parse(place).cursor, 'its place stays where it was');
  await a.restart(); a.held.clear(); await w.settle(2); let g = await same(w); for (const k of KINDS) assert.ok(g[k][ids[k]] !== undefined, k); assert.deepEqual(w.del, []);
  // and freed while Atlas runs: it goes on by itself
  await b.do('add', 'memory', 'late', 'x'); const s2 = await b.do('add', 'skill', 'late', 'x'); await b.do('add', 'chat', 'late', 'x'); await b.sync(); await w.tick(1500); a.held.add(file); await a.sync(); a.held.clear(); await a.sync(2); await a.restart(() => {}, { flush: false }); await w.settle(2);
  g = await same(w); assert.ok(g.memory.late && g.skill[s2] && g.chat.late); assert.deepEqual(w.del, []); await w.end();
});

const KEEP = { memory: 'x', task: 'x', skill: 'x', routine: 'x' };
test('what he deleted stays deleted when sync\'s place is lost before it was sent: tried or not (SY-R2)', async () => {
  for (const tried of [true, false]) for (const how of ['place', 'data']) {
    const [w, a] = await pair(), ids = {}; for (const k of Object.keys(KEEP)) { ids[k] = await a.do('add', k, k, 'x'); await a.do('add', k, k + '2', 'x'); } await w.settle(1);
    w.fail = () => 'before'; for (const k of Object.keys(KEEP)) await a.do('del', k, ids[k]); await a.do('flush'); if (tried) await a.sync();
    if (how === 'data') await a.lose(); else await a.restart((f) => a.resetPlace(f)); await w.settle(2); const g = await same(w);
    for (const k of Object.keys(KEEP)) { assert.equal(g[k][ids[k]], undefined, `${k}, ${how}, ${tried}`); assert.equal(Object.keys(g[k]).length, 1, k); } assert.equal(w.del.length, 4); await w.end();
  }
});

test('a deletion that couldn\'t be saved is not told to the phone: after a restart it is back here, and still there', async () => {
  const [w, a, b] = await pair(), ids = {}, KS = { memory: 'state.json', task: 'state.json', skill: 'botx.json', routine: 'botx.json', thread: 'threads.json' };
  for (const k of Object.keys(KS)) { ids[k] = await a.do('add', k, k, 'x'); } ids.chat = await a.do('add', 'chat', 'c', 'x'); await w.settle(1);
  for (const f of ['state.json', 'botx.json', 'threads.json', 'chat.json']) a.held.add(f); for (const k of Object.keys(KS)) await a.do('del', k, ids[k]); await a.do('newChat'); await a.do('flush'); await a.sync();
  assert.deepEqual(JSON.parse(a.files.get('sync-gone.json') || '{}'), {}, 'nothing noted'); a.held.clear(); await a.restart((f) => a.resetPlace(f), { flush: false }); await w.settle(2); let g = await same(w); for (const [k, id] of Object.entries(ids)) assert.ok(g[k][id] !== undefined, k); assert.deepEqual(w.del, []);
  // held for a moment only: noted once it's saved
  for (const f of ['state.json', 'botx.json', 'threads.json', 'chat.json']) a.held.add(f); for (const k of Object.keys(KS)) await a.do('del', k, ids[k]); await a.do('newChat'); await a.do('flush'); a.held.clear(); await a.sync(); await w.settle(1);
  g = await same(w); for (const [k, id] of Object.entries(ids)) assert.equal(g[k][id], undefined, k); assert.equal(new Set(w.del.map((x) => x.k)).size, 6); await w.end();
});

test('a clock an hour slow: his edit that wasn\'t sent yet isn\'t replaced by the older copy (SY-R3)', async () => {
  const [w, a] = await pair({ off: -3600e3 }); await w.tick(2000); await a.do('add', 'task', 't', 'first'); await a.sync(2); await w.tick(600e3); await a.do('edit', 'task', 't', 'second');
  await a.restart((f) => a.resetPlace(f)); await w.settle(2); assert.equal((await same(w)).task.t, 'second'); await w.end();
});

// ------------------------------------------------------------------ random mixes (from the reviewer's fuzz.js), always the same seeds

for (let seed = 1; seed <= 16; seed++) test(`a random mix of edits, losses, kills, held files and broken connections (seed ${seed})`, async () => {
  const r = rng(seed * 7919 + 13), pick = (l) => l[Math.floor(r() * l.length)], w = new World({ page: pick([3, 5, 500]) }), T = new Map(), log = []; let n = 0, cleared = false; const say = (...x) => log.push(x.join(' '));
  for (const id of r() < 0.3 ? ['a-phone', 'b-pc', 'c-old'] : ['a-phone', 'b-pc']) { const d = await w.dev(id); d.un = new Set(); d.bk = null; }
  const unsure = (d) => { for (const id of d.un) T.get(id).exempt = true; };   // not on the disk or in the cloud yet: may be gone
  for (let step = 0; step < 40; step++) {
    await w.tick(Math.floor(r() * (r() < 0.2 ? 60000 : 4000)) + 5); const d = pick(w.devs), p = r(), ids = [...T.keys()], v = 'v' + step;
    const clash = (id) => { if (w.devs.some((x) => x !== d && x.un.has(id))) T.get(id).exempt = true; d.un.add(id); };
    if (p < 0.26) { const k = pick(['memory', 'memory', 'task', 'task', 'skill', 'routine', 'chat']), id = await d.do('add', k, 'x' + n++, v); T.set(id, { k, text: v }); d.un.add(id); say(d.name, 'add', k, id); }
    else if (p < 0.36 && ids.length) { const id = pick(ids), t = T.get(id); if (t.k !== 'chat' && await d.do('edit', t.k, id, v)) { t.text = v; if (t.ever) t.exempt = true; clash(id); say(d.name, 'edit', id); } }
    else if (p < 0.46 && ids.length) { const id = pick(ids), t = T.get(id); if (t.k !== 'chat' && await d.do('del', t.k, id)) { t.ever = t.del = true; clash(id); say(d.name, 'del', id); } }
    else if (p < 0.47) { cleared = true; await d.do('newChat'); say(d.name, 'new chat'); }
    else if (p < 0.5) { d.bk = await d.backup(); say(d.name, 'backup'); }
    else if (p < 0.57) { const f = pick(['before', 'after', 'pull2', 'flaky']); let c = 0; w.fail = (fn, x) => (x !== d ? false : f === 'pull2' ? (fn === 'sync_pull' && ++c >= 2 ? 'before' : false) : f === 'flaky' ? (r() < 0.4 ? pick(['before', 'after']) : false) : fn === 'sync_push2' || f === 'before' ? f : false); say(d.name, 'sync fails', f, await d.sync()); w.fail = () => false; }
    else if (p < 0.64) { const how = pick(['lose', 'backup', 'place', 'new id']); if (how === 'place') await d.restart((f) => d.resetPlace(f)); else { unsure(d); await d.lose({ backup: how === 'backup' ? d.bk || undefined : undefined, id: how === 'new id' ? d.name + step : undefined }); } say(d.name, 'LOSS', how); }
    else if (p < 0.72) { await d.do('flush'); const at = 1 + Math.floor(r() * 24), k = await d.syncKilledAt(at); await d.restart(() => {}, { flush: false }); say(d.name, 'killed at', at, k); }
    else if (p < 0.76) { const f = pick(['state.json', 'botx.json', 'chat.json']); await d.do('flush'); d.held.add(f); const x = await d.sync(); if (r() < 0.5) await d.restart(); d.held.clear(); say(d.name, f, 'held', x); }
    else { const x = await d.sync(); if (/^Synced/.test(x)) d.un.clear(); say(d.name, 'sync', x); }
  }
  await w.settle(4); const got = await Promise.all(w.devs.map((d) => d.do('get'))), bad = [];
  for (const { k, by } of w.del) { const [kind, id] = [k.slice(0, k.indexOf(':')), k.slice(k.indexOf(':') + 1)], t = T.get(id); if (kind === 'chat' ? !cleared : kind === 'log' || kind === 'profile' || (t && !t.ever)) bad.push(`${k} deleted by ${by}, and he didn't`); }
  for (const [id, t] of T) { const has = got.map((g) => g[t.k][id]); if (new Set(has.map(String)).size > 1) bad.push(`${t.k} ${id} differs: ${JSON.stringify(has)}`); if (t.exempt || (t.k === 'chat' && cleared)) continue;
    if (t.del) { if (has.some((x) => x !== undefined)) bad.push(`${t.k} ${id} came back`); } else if (has.some((x) => x !== t.text)) bad.push(`${t.k} ${id} is ${JSON.stringify(has)}, not ${t.text}`); }
  await w.end(); assert.deepEqual(bad, [], log.join('\n'));
});

test('two quiet devices send nothing, and a bots\' conversation deleted on the other one stays deleted (SY-R5)', async () => {
  const [w, a, b] = await pair(); for (const k of KINDS) await a.do('add', k, k + '1', 'one'); await w.settle(2);
  const rev = w.rev; for (let i = 0; i < 6; i++) { await a.sync(); await w.tick(1500); await b.sync(); await w.tick(1500); } assert.equal(w.rev, rev, 'nothing happened, so nothing is sent');
  for (let i = 0; i < 6; i++) {
    const id = await a.do('add', 'thread', 't' + i, 'talk ' + i); await a.sync(); await w.tick(1500); await b.sync(); await w.tick(1500);
    assert.ok(await b.do('del', 'thread', id), 'it reached the other one'); await b.do('flush'); await w.tick(700); await a.sync(); await w.tick(700); await b.sync(); await w.settle(1);
    assert.equal((await same(w)).thread[id], undefined, `try ${i}: it came back`);
  }
  await w.end();
});

test('the first sync after updating from 0.12.5 sends no conversation again, so what the phone did meanwhile stays (SY-R8)', async () => {
  const canon = (v) => v === null || v === undefined ? 'null' : Array.isArray(v) ? `[${v.map(canon).join(',')}]` : typeof v === 'object' ? `{${Object.keys(v).sort().map((k) => JSON.stringify(k) + ':' + canon(v[k])).join(',')}}` : JSON.stringify(v);
  // 0.12.5 counted an empty `links` in what it noted as sent
  const as0125 = (f) => { const st = JSON.parse(f.get('sync-state.json')); let n = 0; for (const t of JSON.parse(f.get('threads.json')).threads) { const k = 'thread:' + t.id, fp = (x) => createHash('sha1').update(canon(x)).digest('hex'), { links, ...json } = { ...t, messages: t.messages.slice(-200) };
    assert.equal(st.sent[k], fp(json), 'the test knows how it is noted'); st.sent[k] = fp({ ...json, links: null }); n++; } f.set('sync-state.json', JSON.stringify(st)); return n; };
  for (let i = 0; i < 4; i++) {
    const [w, a, b] = await pair(), gone = await a.do('add', 'thread', 'gone', 'gone'), kept = await a.do('add', 'thread', 'kept', 'kept'); await w.settle(2);
    assert.ok(await b.do('del', 'thread', gone)); await b.do('flush'); await b.sync(); await w.tick(1500);
    let n = 0; await a.restart((f) => { n = as0125(f); }); assert.ok(n >= 2); const rev = w.rev;
    await a.sync(2); assert.deepEqual([...w.rows.values()].filter((r) => r.kind === 'thread' && r.rev > rev), [], 'none sent again');
    await w.settle(2); const g = await same(w); assert.equal(g.thread[gone], undefined, 'it came back'); assert.equal(g.thread[kept], 'kept'); await w.end();
  }
});
