// One PC of the simulator (sim.mjs): the page's real store.js, sync.js, botwire.js and threads.js in a thread of its own,
// with made-up time and a disk and a network that live in the test, so it can be killed at any step.
import { parentPort, workerData as W } from 'node:worker_threads';
import { performance as P } from 'node:perf_hooks';
let virt = W.virt, off = W.off || 0; const t0 = virt, RD = Date;
globalThis.Date = class extends RD { constructor(...a) { a.length ? super(...a) : super(virt + off); } static now() { return virt + off; } };
Object.defineProperty(P, 'now', { value: () => virt - t0, configurable: true }); globalThis.performance = P;
const rT = setTimeout, rC = clearTimeout; let timers = [], tid = 1;
globalThis.setTimeout = (f, ms = 0, ...a) => { if (ms === 0) return rT(f, 0, ...a); timers.push({ id: ++tid, f, ms }); return tid; };
globalThis.clearTimeout = (id) => { if (typeof id === 'number') timers = timers.filter((t) => t.id !== id); else rC(id); }; globalThis.setInterval = () => 0;
const el = () => ({ style: {}, dataset: {}, appendChild() {}, remove() {}, querySelector: () => null });
globalThis.document = { addEventListener() {}, createElement: el, head: el(), body: el(), querySelectorAll: () => [], querySelector: () => null, visibilityState: 'hidden' };
let q = 1; const wait = new Map(); console.warn = () => {}; console.error = () => {};
const ask = (m) => new Promise((ok, no) => { const id = q++; wait.set(id, [ok, no]); parentPort.postMessage({ ask: id, ...m }); });
globalThis.window = { addEventListener() {}, atlasHost: { read: (n) => ask({ read: n }), write: (n, t) => ask({ write: n, t }), info: async () => ({ version: '1' }), on() {}, notify() {}, fetch: (url, o) => ask({ fn: url.split('/').pop(), body: o.body }) } };
parentPort.on('message', async (m) => {
  if (m.to) { const [ok, no] = wait.get(m.to); wait.delete(m.to); if (m.err) no(new Error(m.err)); else ok(m.val); return; }
  try { parentPort.postMessage({ done: m.op, val: await ops[m.name](...m.args) }); } catch (e) { parentPort.postMessage({ done: m.op, err: String(e.stack) }); }
});
const R = '../../../renderer/', store = await import(R + 'store.js'); await store.load(); const { db } = store;
const sync = await import(R + 'sync.js'), { extras: ex, bots } = await import(R + 'botwire.js'), threads = await import(R + 'threads.js');
await ex.load(); await bots.init(); await threads.init();
sync.PULL.limit = W.page;
const S = db.state, ops = {
  link: (c) => sync.link(c), unlink: () => sync.unlink(), sync: () => sync.runOnce(),
  flush: async () => { for (let i = 0; i < 3; i++) { const due = timers.filter((t) => t.ms <= 450); timers = timers.filter((t) => t.ms > 450); for (const t of due) await t.f(); await new Promise((r) => rT(r, 0)); } },
  add: (kind, id, text) => { if (kind === 'memory') { S.memories.push({ id, text, createdAt: Date.now(), at: Date.now() }); store.saveState(); } else if (kind === 'task') store.createTask(text, { id });
    else if (kind === 'chat') { db.chat.push({ id, user: true, text, at: Date.now() }); store.saveChat(); } else if (kind === 'skill') ex.saveSkill({ id, name: id, steps: text }); else if (kind === 'routine') { ex.saveRoutine({ name: id, goal: text, scheduleText: 'every day at 8am' }); return ex.data.routines.at(-1).id; }
    else if (kind === 'specialist') return ex.createBot({ name: id, instructions: text }).id; else if (kind === 'thread') { const t = threads.create(text, ['a', 'b']); return (t && t.id) || t; } return id; },
  edit: (kind, id, text) => { const now = Date.now(); if (kind === 'memory') { const m = S.memories.find((x) => x.id === id); if (!m) return false; m.text = text; m.at = now; store.saveState(); return true; } if (kind === 'task') { if (!store.findTask(id)) return false; store.updateTask(id, { title: text }); return true; }
    const x = (kind === 'skill' ? ex.data.skills : kind === 'routine' ? ex.data.routines : []).find((y) => y.id === id); if (!x) return false; if (kind === 'skill') ex.saveSkill({ id, steps: text }); else ex.saveRoutine({ id, goal: text }); return true; },
  del: (kind, id) => { const has = !!ops.get()[kind][id]; if (!has) return false; if (kind === 'memory') store.forget(id); else if (kind === 'task') store.deleteTask(id); else if (kind === 'skill') ex.removeSkill(id); else if (kind === 'routine') ex.removeRoutine(id); return true; },
  newChat: async () => { await sync.noteDeleted('chat', db.chat.map((m) => m.id)); db.chat = []; store.saveChat(); },
  setting: (k, v) => { S.settings[k] = v; store.saveState(); },
  get: () => ({ memory: Object.fromEntries(S.memories.map((m) => [m.id, m.text])), task: Object.fromEntries(S.tasks.map((m) => [m.id, m.title])), chat: Object.fromEntries(db.chat.map((m) => [m.id, m.text])), log: Object.fromEntries(S.log.map((m) => [m.id, m.type])),
    skill: Object.fromEntries(ex.data.skills.map((s) => [s.id, s.steps])), routine: Object.fromEntries(ex.data.routines.map((s) => [s.id, s.goal])), specialist: Object.fromEntries(ex.data.specialists.map((s) => [s.id, s.name])), thread: Object.fromEntries(threads.all().map((t) => [t.id, t.title])), settings: { ...S.settings } }),
  time: (v, o) => { virt = v; if (o !== undefined) off = o; }, fails: () => sync.status.problem && sync.status.problem.text,
};
parentPort.postMessage({ ready: 1 });
