// What a reminder does on the PC (renderer/store.js): Rust decides (remind.rs), and the JavaScript copy behind it says the same for any reminder.
import { test } from 'node:test';
import assert from 'node:assert/strict';

const saved = {}; globalThis.window = { atlasHost: { read: async () => null, write: async (n, t) => { saved[n] = t; return true; } } };
const store = await import('../renderer/store.js'), R = await import('../renderer/rules.js'); await store.load();
const MIN = 60000, DAY = 1440 * MIN, NOW = new Date(2026, 11, 28, 8, 0).getTime(), tz = R.zone(), real = globalThis.atlasRules, { COPY } = store;
const ask = (what, x) => COPY[what]({ device: 'd1', now: NOW, tz, ...x }), made = (title, startAt, recurrence = 'none', id = 't') => ask('make', { id, title, startAt, durationMin: 30, recurrence }).task;

test('Rust and the copy behind it give the same answer for any reminder', { skip: real ? false : 'needs Rust (Windows, after npm ci)' }, () => {
  let s = 20270102; const rnd = (n) => { s = (s * 1103515245 + 12345) & 0x7fffffff; return s % n; }, pick = (l) => l[rnd(l.length)];
  const when = () => pick([null, NOW + (rnd(400) - 200) * 17 * MIN, NOW - DAY * rnd(40), NOW + rnd(60000), NOW]);
  const one = (i) => { const at = when(), rep = pick(['none', 'daily', 'weekdays', 'weekly', 'hourly']); return { ...made(pick(['Gym', ' Pill ', 'Ẹ 😀']).trim(), at, rep, `t${i}`), status: pick(['planned', 'planned', 'active', 'awaiting', 'done', 'skipped', 'cancelled', 'blocked']),
    remindedAt: pick([null, null, NOW - DAY]), seriesId: pick([null, null, 't0', 't1']), seriesAt: pick([null, at, when()]), version: pick([1, 7, undefined]), durationMin: pick([5, 30, 720, undefined]), ...(rnd(4) ? {} : { newer: { a: [1, 'x'] } }) }; };
  const calls = { make: () => ({ id: 'n', title: pick(['Gym', '', '  ', ' x ']), startAt: when(), durationMin: pick([null, 0, 3, 45, 9999]), notes: pick(['', 'n']), priority: pick(['normal', 'high']), recurrence: pick(['none', 'daily', 'weekdays', 'weekly', 'x']), seriesId: pick([null, 's']) }),
    change: () => { const to = {}; if (rnd(2)) to.title = pick(['New', ' ']); if (rnd(2)) to.startAt = when(); if (rnd(2)) to.recurrence = pick(['none', 'daily', 'weekly', 'x']); if (rnd(2)) to.notes = 'n'; if (!rnd(3)) to.durationMin = pick([null, 10, 900]); if (!rnd(3)) to.priority = 'high'; return { task: rnd(20) ? one(0) : null, to }; },
    cancel: () => ({ task: one(0) }), answer: () => ({ task: rnd(20) ? one(rnd(3)) : null, kind: pick(['done', 'skipped', 'delay', 'unblock', 'progress', 'blocked', 'x']), startAt: when(), minutes: pick([null, 1, 30, 999]), reason: pick(['', ' ill ']), others: Array.from({ length: rnd(5) }, (_, i) => one(i)) }),
    due: () => { const tasks = Array.from({ length: rnd(7) }, (_, i) => one(i)), t = tasks[0]; return { tasks, off: 'PC', before: t && rnd(2) ? { [`${t.startAt}:${t.id}`]: NOW - rnd(3) * DAY } : {} }; } };
  const clean = (v) => JSON.parse(JSON.stringify(v)); let n = 0;
  for (const [what, x] of Object.entries(calls)) for (let i = 0; i < 1500; i++) {
    const args = { ...clean(x()), device: 'd1', now: NOW, tz }, rust = JSON.parse(real.call('remind.' + what, JSON.stringify(args))), copy = clean(COPY[what](args));
    assert.ok(R.same(rust, copy), `${what} ${JSON.stringify(args)}\n rust ${JSON.stringify(rust)}\n copy ${JSON.stringify(copy)}`); n++;
  }
  assert.equal(n, 7500);
});
test('the app: made, moved, answered, and it comes round again once', () => {
  const t = store.createTask('  Pill ', { startAt: NOW + 10 * MIN, recurrence: 'daily' }, NOW); assert.equal(t.title, 'Pill'); assert.equal(store.findTask(t.id), t);
  t.newer = 'kept'; const same = store.updateTask(t.id, { title: 'Pills' }, NOW); assert.equal(same, t, 'the same record, changed where it stands'); assert.equal(t.newer, 'kept'); assert.equal(t.startAt, NOW + 10 * MIN);
  assert.deepEqual(store.takeDue(NOW).map((x) => x.id), []); assert.deepEqual(store.takeDue(NOW + 10 * MIN).map((x) => x.id), [t.id]); assert.deepEqual(store.takeDue(NOW + 11 * MIN), [], 'it rings once');
  const next = store.db.state.tasks.filter((x) => x.seriesId === t.id); assert.equal(next.length, 1); assert.equal(next[0].startAt, NOW + 10 * MIN + DAY);
  store.respond(t.id, 'done', {}, NOW + 12 * MIN); assert.equal(store.db.state.tasks.filter((x) => x.seriesId === t.id).length, 1, 'answering it makes no second one');
  assert.throws(() => store.respond('gone', 'done'), /Reminder not found/); assert.throws(() => store.updateTask(t.id, { title: ' ' }), /Give the reminder a title/); assert.throws(() => store.respond(next[0].id, 'delay', { startAt: NOW - DAY }, NOW), /in the past/);
  assert.equal(next[0].status, 'planned', 'a refused answer changes nothing'); store.cancelTask('gone');
});
test('found hours after its time, it is in the Log as missed and does not ring; its series goes on', () => {
  const t = store.createTask('Long ago', { startAt: NOW - 7 * 3600000, recurrence: 'daily' }, NOW - DAY); assert.equal(store.takeDue(NOW).some((x) => x.id === t.id), false);
  const log = store.db.state.log.filter((e) => e.taskId === t.id || String(e.taskId).startsWith(t.id + '@')).map((e) => `${e.type} ${e.detail}`.trim()); assert.deepEqual(log, ['created', 'note missed: the PC was off at its time', 'created']);
});
test('when Rust breaks or answers nonsense, the reminder still rings', async () => {
  const { execFileSync } = await import('node:child_process'), at = new URL('../renderer/store.js', import.meta.url).href;
  for (const call of ["() => { throw new Error('broken'); }", "() => 'nonsense'", "() => '{}'", '() => \'{"task":{"id":1},"log":[]}\'', '() => \'{"rung":[],"ring":"x","made":[],"log":[]}\'']) {
    const out = execFileSync(process.execPath, ['--no-warnings', '--input-type=module', '-e', `globalThis.window = { atlasHost: { read: async () => null, write: async () => true } }; globalThis.atlasRules = { ready: () => true, call: ${call} };
      const s = await import(${JSON.stringify(at)}); await s.load(); const now = Date.now(), t = s.createTask('Pill', { startAt: now, recurrence: 'daily' }, now); const rang = s.takeDue(now).length; s.respond(t.id, 'done', {}, now); console.log(rang, s.db.state.tasks.length, t.status); process.exit(0);`], { encoding: 'utf8', windowsHide: true });
    assert.equal(out.trim(), '1 2 done', call);
  }
});
