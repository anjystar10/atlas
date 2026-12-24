// A small simulator for sync: PCs that run the page's real code (dev.mjs), each with its own disk, and one pretend cloud with
// the real one's rules, in made-up time. A PC can be killed at any step, have a file held by another program, lose its data
// or its sync place, or go back to a backup. Made for the review of R27-R7 and kept (tests: synckill.test.mjs).
import { Worker } from 'node:worker_threads';
import { createRequire } from 'node:module';
const { keepDeletions } = createRequire(import.meta.url)('../../../settingsfile.js');
const EMPTY = (id) => JSON.stringify({ schema: 3, deviceId: id, settings: {}, tasks: [], log: [], memories: [] });
export class World {
  constructor({ page = 500 } = {}) { this.v = 1798000000000; this.rows = new Map(); this.rev = 0; this.del = []; this.devs = []; this.page = page; this.fail = () => false; this.code = 'ATLS-ABCD-EFGH-JKMN-PQRS-TVWX'; }
  answer(fn, b, dev) {
    if (fn === 'sync_time') return this.v;
    if (fn === 'sync_pull') return [...this.rows.values()].filter((r) => r.rev > b.p_since).sort((x, y) => x.rev - y.rev).slice(0, b.p_limit);
    const rejected = []; for (const it of b.p_items) { const k = it.kind + ':' + it.id, s = this.rows.get(k), ms = Math.min(Math.max(+it.updated_ms || 0, 0), this.v);
      if (!s || s.updated_ms < ms || (s.updated_ms === ms && s.device <= it.device)) { this.rows.set(k, { ...it, deleted: !!it.deleted, updated_ms: ms, rev: ++this.rev }); if (it.deleted && s && !s.deleted) this.del.push({ k, by: dev }); } else rejected.push({ kind: it.kind, id: it.id }); }
    return { now: this.v, rejected, rev: this.rev };
  }
  async dev(name, { off = 0 } = {}) { const d = new Dev(this, name, off); this.devs.push(d); d.files = new Map([['state.json', EMPTY(name)], ['botx.json', JSON.stringify({ seeded: true, skills: [], routines: [], policy: { level: 'careful', updatedAt: 5 }, specialists: [] })]]); await d.start(); await d.do('link', this.code); await d.do('flush'); return d; }
  async tick(ms) { this.v += ms; for (const d of this.devs) if (!d.dead) await d.do('time', this.v); }
  async settle(n = 3) { this.fail = () => false; for (let i = 0; i < n; i++) for (const d of this.devs) { await d.sync(); await this.tick(1500); } await this.tick(40000); for (let i = 0; i < 2; i++) for (const d of this.devs) await d.sync(2); }
  async end() { for (const d of this.devs) await d.w.terminate(); }
  live(kind) { return [...this.rows.values()].filter((r) => r.kind === kind && !r.deleted).length; }
}
class Dev {
  constructor(world, name, off) { Object.assign(this, { world, name, off, n: 1, p: new Map(), held: new Set(), steps: 0, killAt: 0 }); }
  start() { return new Promise((ok, no) => {
    const me = this.w = new Worker(new URL('./dev.mjs', import.meta.url), { workerData: { off: this.off, virt: this.world.v, page: this.world.page } }); me.on('error', no);
    me.on('message', async (m) => {
      if (me !== this.w || this.dead) return;
      if (m.ready) return ok();
      if (!m.ask) { const q = this.p.get(m.done); this.p.delete(m.done); return m.err ? q[1](new Error(m.err)) : q[0](m.val); }
      const say = (val, err) => me.postMessage({ to: m.ask, val, err });
      if (m.read) return say(this.files.get(m.read) ?? null);
      // a step: a write to the disk, or a call to the cloud. Killed at a step: before it, or right after it was done
      const at = this.killAt && ++this.steps, dies = at && at === Math.ceil(this.killAt / 2);
      const kill = async () => { this.dead = true; this.killAt = 0; await me.terminate(); this.onKill(); };
      if (dies && this.killAt % 2) return kill();
      let val; if (m.write) { if (this.held.has(m.write)) { if (dies) return kill(); return say(null, 'EBUSY'); } this.files.set(m.write, m.t); val = true; }
      else { const b = JSON.parse(m.body), f = this.world.fail(m.fn, this, b); val = { ok: false, status: 0, text: '' }; if (f !== 'before') { const r = this.world.answer(m.fn, b, this.name); if (f !== 'after') val = { ok: true, status: 200, text: JSON.stringify(r) }; } }
      if (dies) return kill();
      say(val);
    }); }); }
  do(name, ...args) { return new Promise((a, b) => { const op = this.n++; this.p.set(op, [a, b]); this.w.postMessage({ op, name, args }); }); }
  async sync(n = 1) { let r; for (let i = 0; i < n; i++) { r = await this.do('sync'); await this.do('flush'); } return r; }
  /** Syncs, and is killed at half-step [at] (odd: before step (at+1)/2, even: right after step at/2). False: it was done before that. */
  async syncKilledAt(at) { this.steps = 0; this.killAt = at; const died = new Promise((r) => { this.onKill = () => r(true); }); const done = this.do('sync').then(() => false); const r = await Promise.race([died, done]); this.killAt = 0; return r; }
  /** Atlas is killed (what's on the disk stays), files may be changed, and it starts again. */
  async restart(change = () => {}, { flush = true } = {}) { if (flush && !this.dead) await this.do('flush'); this.p.clear(); const w = this.w; this.w = null; await w.terminate(); this.dead = false; change(this.files); await this.start(); }
  /** Sync's place is started afresh, as main.js does it. */
  resetPlace(f = this.files) { const g = keepDeletions(f.get('sync-state.json') || '{}', f.get('sync-gone.json')); if (g) f.set('sync-gone.json', g); f.set('sync-state.json', '{}'); }
  /** state.json and the chat are lost, or replaced by [backup]; the id stays unless [id]. */
  lose({ backup, id } = {}) { return this.restart((f) => { f.set('state.json', backup || EMPTY(id || this.name)); if (!backup) f.delete('chat.json'); this.resetPlace(f); }); }
  async backup() { await this.do('flush'); return this.files.get('state.json'); }
}
export function rng(s) { return () => ((s = Math.imul(s ^ (s >>> 15), 2246822519) + 0x9e3779b9 | 0, (s >>> 0) / 4294967296)); }
