// A bot's restrictions live in its record in botx.json. When that file is held by another program or damaged, a job must
// not carry on without them, and nothing here may read as deleted for the phone (board R13, findings R13-R1, R2 and R4).
// The real bots.js, botx.js and sync.js run; the AI service, the tools and the cloud are stand-ins.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createBots } from '../renderer/bots.js';
import { createExtras } from '../renderer/botx.js';
import * as A from '../renderer/autonomy.js';

const NOACCESS = { trading: 'off', web: 'write', other: 'off' };
const BOTX = { seeded: true, skills: [], routines: [], policy: { level: 'autopilot', modes: {}, rules: [], updatedAt: 5 }, specialists: [{ id: 'sp1', name: 'Scout', v: 2, access: NOACCESS, budget: { minutesPerDay: 60, callsPerDay: 60, moneyPerDay: 0 }, updatedAt: 5 }] };
const saved = (more = {}) => ({ id: 'j1', goal: 'g', details: '', state: 'running', createdAt: 1, updatedAt: 1, history: [], plan: [], notes: [], steps: [], recent: [], sources: [], children: [], inbox: [], retries: 0, toolCalls: 0, workMs: 0, bot: 'sp1', specialist: 'sp1', ...more });

function world({ botx, jobs }) {
  const w = { ran: [], offered: [], told: [], now: 1_000_000, timers: [], saves: [], sessions: 0 };
  let n = 0;
  w.extras = createExtras({ load: async () => botx(), save: async (t) => { w.saves.push(['botx', t]); }, now: () => w.now, uid: () => 'u' + ++n, deviceId: () => 'pc', setTimer: () => 0, clearTimer: () => {}, fire: (r) => w.bots.deploy(r.goal, '', { specialist: r.specialist, routine: r.id }) });
  w.bots = createBots({
    load: async () => JSON.stringify(jobs), save: async (t) => { w.saves.push(['bots', t]); }, provider: () => ({ id: 'p', name: 'P' }),
    session: (p, brief, tools) => { w.sessions++; w.offered.push(tools.map((t) => t.name)); let turn = 0; return { call: async () => (turn++ === 0 ? { text: '', calls: [{ name: 'trade_order', args: { symbol: 'BTCUSDT' } }] } : { text: '', calls: [{ name: 'finish', args: { report: 'done' } }] }), results() {} }; },
    callWithKeys: (p, s, call) => call(), isSwitch: () => false, isRetryable: () => false,
    tools: [{ name: 'trade_order' }, { name: 'web_search' }], runTool: async (c) => { w.ran.push(c.name); return { out: 'ok' }; },
    systemPrompt: () => '', notify: (t, b) => w.told.push(b), post() {}, plainReply: (s) => s, plainMemory: (s) => s, now: () => w.now, uid: () => 'u' + ++n, deviceId: () => 'pc',
    setTimer: (f, ms) => { w.timers.push([f, ms]); return w.timers.length; }, clearTimer() {}, extras: w.extras,
  });
  // as app.js starts them
  w.start = async () => { await w.extras.load(); await w.bots.init(); await w.extras.init(); await w.settle(); };
  w.settle = async () => { for (let i = 0; i < 20; i++) { await w.bots.idle(); await new Promise((r) => setImmediate(r)); for (const [f, ms] of w.timers.splice(0)) if (!ms) f(); } };
  return w;
}

test('a bot whose Trading is off can\'t trade: its record is there', async () => {
  const w = world({ botx: () => JSON.stringify(BOTX), jobs: [saved()] }); await w.start();
  assert.deepEqual(w.ran, []); assert.ok(w.offered[0] && !w.offered[0].includes('trade_order')); assert.equal(w.bots.job('j1').state, 'completed');
});

test('while botx.json is held no job starts, Atlas is at Careful, and nothing is saved or synced', async () => {
  let read; const w = world({ botx: () => new Promise((r) => { read = () => r(JSON.stringify(BOTX)); }), jobs: [saved()] });
  const started = w.start(); await new Promise((r) => setImmediate(r));
  assert.equal(w.sessions, 0); assert.equal(w.extras.autonomy.level(), 'careful'); assert.equal(w.extras.synced(), null, 'not read is not "all deleted"'); assert.equal(w.bots.ready(), false);
  w.extras.saveSkill({ name: 's', steps: 'x' }); w.bots.deploy('meanwhile'); await w.extras.idle(); assert.deepEqual(w.saves, [], 'not even the jobs, which aren\'t read yet either');
  read(); await started;
  assert.deepEqual(w.ran.filter((x) => x === 'trade_order').length, 1, 'only the plain job, which has no bot'); assert.equal(w.extras.autonomy.level(), 'autopilot'); assert.equal(w.extras.synced().length, 2);
  assert.equal(w.bots.jobs.length, 2, 'the job that was saved is still there');
});

for (const [what, job] of Object.entries({ 'its own': saved(), 'one it had been given a yes for': saved({ state: 'queued', approval: { what: 'Buy', tool: 'trade_order', args: {}, decision: 'approved', auto: true, req: 'r', ok: 'x' } }),
  'an agent\'s, with an access of its own': saved({ bot: null, specialist: null, parent: 'root', access: { trading: 'write' } }), 'an agent\'s whose parent is gone': saved({ bot: null, specialist: null, parent: 'gone' }) }))
  test(`after botx.json was damaged, a bot's job gets no tools and waits (${what})`, async () => {
    const root = saved({ id: 'root', state: 'paused', children: ['j1'] });
    const w = world({ botx: () => JSON.stringify({ policy: { level: 'careful', updatedAt: 9 }, local: { held: { aside: 'botx.json.1' } } }), jobs: job.parent === 'root' ? [root, job] : [job] });
    await w.start();
    assert.deepEqual(w.ran, []); assert.equal(w.sessions, 0, 'the AI isn\'t even asked'); assert.deepEqual(w.offered, []);
    const j = w.bots.job('j1'); assert.equal(j.state, 'waiting_retry'); assert.match(j.error, /doesn't have this bot's settings/); assert.equal(w.told.filter((x) => /doing nothing/.test(x)).length, 1);
    w.now += 61000; w.bots.pump(); await w.settle(); assert.equal(w.sessions, 0); assert.equal(w.told.length, 1, 'said once'); if (job.approval) assert.ok(j.approval, 'the yes is still there, not used');
    if (job.parent === 'gone') return;
    // its record comes back (from the other device): it carries on, inside its limits
    w.extras.applySynced('specialist', 'sp1', BOTX.specialists[0]); w.bots.pump(); await w.settle(); assert.ok(w.sessions > 0 || job.approval); assert.equal(j.error, null);
    if (!job.access && !job.approval) assert.deepEqual(w.ran, []);
  });

test('a plain job, which never had a bot, still works after damage; so does its agent', async () => {
  const w = world({ botx: () => JSON.stringify({ policy: { level: 'careful' } }), jobs: [saved({ bot: null, specialist: null }), saved({ id: 'k', bot: null, specialist: null, parent: 'p' }), saved({ id: 'p', bot: 'atlas', specialist: null, state: 'paused', children: ['k'] })] });
  await w.start(); assert.equal(w.bots.job('j1').state, 'completed'); assert.equal(w.bots.job('k').state, 'completed');
});

test('a bot removed while it works stops at once', async () => {
  const w = world({ botx: () => JSON.stringify({ ...BOTX, specialists: [{ ...BOTX.specialists[0], access: { trading: 'write' } }] }), jobs: [saved()] });
  await w.extras.load(); w.extras.removeSpecialist('sp1'); await w.bots.init(); await w.settle();
  assert.deepEqual(w.ran, []); assert.equal(w.bots.job('j1').state, 'waiting_retry');
});

test('a routine that is due waits for the jobs to be read, and never writes over them', async () => {
  const w = world({ botx: () => JSON.stringify({ ...BOTX, routines: [{ id: 'r1', name: 'R', goal: 'due', enabled: true, nextAt: 5, schedule: { kind: 'interval', minutes: 60 }, history: [], specialist: 'sp1', device: 'pc' }] }), jobs: [saved({ state: 'paused' })] });
  await w.start(); assert.equal(w.bots.jobs.length, 2);
  for (const [f, t] of w.saves) if (f === 'bots') assert.ok(JSON.parse(t).some((j) => j.id === 'j1'));
});

test('after damage the strict choices hold: an older copy loses, a looser newer one is only offered until his tap', async () => {
  const NOW = 1000; const w = world({ botx: () => JSON.stringify({ policy: { level: 'careful', updatedAt: NOW }, local: { held: { aside: 'botx.json.1' } } }), jobs: [] }); await w.start();
  const au = w.extras.autonomy, phone = { level: 'autopilot', modes: { command: 'allow' }, rules: [], grants: [], updatedAt: 5 };
  assert.equal(w.extras.applySynced('botpolicy', 'me', phone), 'kept-mine'); assert.equal(au.level(), 'careful');
  assert.equal(w.extras.synced().find((x) => x.kind === 'botpolicy').json.level, 'careful', 'and it goes to the phone');
  for (const x of [{ ...phone, updatedAt: NOW + 5 }, { level: 'careful', modes: {}, grants: [{ kind: 'send_known', scope: 'always' }], updatedAt: NOW + 6 }]) {
    assert.equal(w.extras.applySynced('botpolicy', 'me', x), undefined); assert.equal(au.level(), 'careful'); assert.deepEqual(au.grants(), []); assert.equal(au.held().offered.updatedAt, x.updatedAt);
  }
  // a stricter one is simply taken
  w.extras.applySynced('botpolicy', 'me', { level: 'careful', modes: { command: 'deny' }, updatedAt: NOW + 7 }); assert.equal(w.extras.mode('command'), 'deny'); assert.ok(!au.held().offered);
  w.extras.applySynced('botpolicy', 'me', { ...phone, updatedAt: NOW + 8 }); w.now = NOW + 50;
  await w.extras.idle();
  // kept over a restart, then his tap
  const again = world({ botx: () => w.saves.filter((x) => x[0] === 'botx').at(-1)[1], jobs: [] }); await again.start(); assert.equal(again.extras.autonomy.level(), 'careful'); assert.ok(again.extras.autonomy.held().offered);
  again.extras.autonomy.useOffered(); assert.equal(again.extras.autonomy.level(), 'autopilot'); assert.equal(again.extras.autonomy.held(), null);
  // choosing a level here ends it too; from then on sync works as always
  assert.equal(au.setLevel('balanced', { byTap: true }), null); assert.equal(au.held(), null); w.extras.applySynced('botpolicy', 'me', { ...phone, updatedAt: w.now + 9 }); assert.equal(au.level(), 'autopilot');
});

test('looser: anything Atlas could newly do', () => {
  const base = { level: 'careful', modes: { command: 'ask' }, rules: ['never call'], grants: [], recipients: ['a'], botLevels: {} };
  assert.equal(A.looser(base, base), false);
  for (const d of [{ level: 'balanced' }, { level: undefined }, { modes: { command: 'allow' } }, { rules: [] }, { grants: [{ kind: 'x', scope: 'always' }] }, { recipients: ['a', 'b'] }]) assert.equal(A.looser({ ...base, ...d }, base), true, JSON.stringify(d));
  assert.equal(A.looser({ ...base, modes: {} }, { ...base, modes: { command: 'deny' } }), true); assert.equal(A.looser({ ...base, modes: { command: 'deny' } }, base), false);
  assert.equal(A.looser({ ...base, level: 'autopilot', botLevels: {} }, { ...base, level: 'autopilot', botLevels: { b: 'careful' } }), true);
});
