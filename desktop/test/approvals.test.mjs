// R17: a yes only ever approves the request it was given for. The app's real pieces run here (linkwire.js, linkcore.js,
// botwire.js, bots.js, aware.js, brain.js) with a scripted AI and a stand-in for the cloud relay; the other device is the
// same link code, told what to answer. The phone's side of the same cases: ApprovalIdTest.kt.
import { his } from './hisyes.mjs';
import test, { after } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRelay } from './fixtures/relay.js';
import * as Y from '../renderer/yes.js';   // whose yes it is, and to what: Rust

const relay = createRelay(), notes = [], CODE = 'ATLS-ABCD-EFGH-JKMN-PQRS-TVWX';
let script = [], opened = [];
globalThis.window = { atlasHost: {
  botBrowser: { check: async () => null, sends: async () => '', run: async () => ({ out: 'nothing' }), close: async () => true, info: async () => ({ open: false }) },   // (a bot is offered its tools only when Atlas has a browser as it starts)
  read: async () => null, write: async () => true, on() {}, show() {}, notify: (t, b) => { notes.push([t, b]); return true; }, pc: async () => ({ out: 'ran' }),
  fetch: async (url, o) => {
    const b = JSON.parse(o.body || '{}'), fn = (/\/rpc\/(\w+)$/.exec(url) || [])[1];
    if (fn) { const out = fn.startsWith('link_') ? await relay.rpc(fn, b) : fn === 'sync_claim' ? { holder: b.p_device, mine: true, until_ms: Date.now() + 1e6 } : null; return { ok: true, status: 200, text: JSON.stringify(out) }; }
    const n0 = script.shift() || { text: 'hm' }, r = typeof n0 === 'function' ? n0() : n0, m = r.call ? { role: 'assistant', content: null, tool_calls: [{ id: 'c' + Math.random(), type: 'function', function: { name: r.call, arguments: JSON.stringify(r.args || {}) } }] } : { role: 'assistant', content: r.text };
    return { ok: true, status: 200, text: JSON.stringify({ choices: [{ message: m }] }) };
  } } };
const store = await import('../renderer/store.js'); await store.load();
const { db } = store;
Object.assign(db.prefs, { syncCode: CODE, provider: 'openai', keys: { openai: [{ key: 'sk-test', restUntil: 0, bad: false, fails: 0 }] } });
const sync = await import('../renderer/sync.js'), wire = await import('../renderer/linkwire.js'), { bots } = await import('../renderer/botwire.js');
const aware = his(await import('../renderer/aware.js')), brain = await import('../renderer/brain.js'), B = await import('../renderer/bots.js'), A = await import('../renderer/approvalid.js');
brain.ui.reached = () => true;   // here he has every reply in front of him (what that takes: voicelive.test.mjs, seen.e2e.js)
const { createLink } = await import('../renderer/linkcore.js');
aware.use({ bots, S: B.S, labels: B.LABELS, final: B.FINAL });
await bots.init();

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (f, what) => { for (let i = 0; i < 300; i++) { const v = await f(); if (v) return v; await sleep(20); } assert.fail('never: ' + what); };
const got = [];
const phone = createLink({ rpc: relay.rpc, encrypt: (t) => sync.encrypt(CODE, t), decrypt: (t) => sync.decrypt(CODE, t), owner: await sync.owner(CODE), me: 'phone', info: () => ({ name: 'Phone', platform: 'android' }), onMessage: (m) => { got.push(m); }, alwaysLongPoll: true, idleMs: 20 });
const ui = { sheet: (o) => new Promise((resolve) => { const s = { ...o, answer: resolve, closed: false }; opened.push(s); if (o.onOpen) o.onOpen({ querySelector: () => ({ click: () => { s.closed = true; resolve(false); } }) }); }) };
wire.start(ui); await until(() => wire.linked(), 'linked'); phone.start(); await phone.beat(); await sleep(100);
after(() => setTimeout(() => process.exit(process.exitCode || 0), 50));
const me = db.state.deviceId;

let n = 0;
/** A job sent from the phone whose bot asks [asks] one after the other. */
async function jobAsking(...asks) {
  const tid = 't' + ++n; script = [...asks.map((action) => ({ call: 'request_approval', args: { action } })), { call: 'finish', args: { report: 'Done.' } }, { call: 'verdict', args: { ok: true } }];
  await phone.send(me, 'task', { tid, text: 'Do the errands ' + n });
  await until(() => got.some((m) => m.k === 'task_ack' && m.tid === tid), 'the job started');
  const id = got.find((m) => m.k === 'task_ack' && m.tid === tid).jobId;
  const ask = (what) => until(() => got.filter((m) => m.k === 'task_approval' && m.tid === tid && m.what === what).pop(), 'asked: ' + what);
  return { tid, id, ask, job: () => bots.job(id), waiting: (what) => until(() => { const j = bots.job(id); return j.state === B.S.AWAITING_APPROVAL && j.approval && j.approval.what === what && j; }, 'waits for: ' + what) };
}
const yesTo = (m) => ({ tid: m.tid, allow: true, req: m.req, fp: A.fingerprint(m.what, m.detail, m.action) });

test("a bot's press on a website says what Atlas typed there, and isn't done when that changed since his yes (ONE-S9)", async () => {
  let says = 'What Atlas typed for this:\nMessage: I agree\nIt presses: Send'; const asked = [], ran = [], bb = window.atlasHost.botBrowser, was = { ...bb }, what = 'Click “Send” on a.example';
  Object.assign(bb, { check: async (_id, _t, name) => (name === 'browser_click' ? { what, riskText: 'send' } : null), sends: async (id, name, args, earlier) => { asked.push([name, args.target, earlier]); return says; }, run: async (_id, _t, name) => { ran.push(name); return { out: 'done', step: name === 'browser_type' ? 'Typed into “Message”' : 'Clicked “Send”' }; }, close: async () => {}, info: async () => ({ open: false }) });
  try {
    const tid = 't' + ++n, click = { call: 'browser_click', args: { target: '4' } }; script = [{ call: 'browser_type', args: { target: '3', text: 'I agree' } }, click, click, { call: 'finish', args: { report: 'Done.' } }, { call: 'verdict', args: { ok: true } }];
    await phone.send(me, 'task', { tid, text: 'Answer them ' + n }); await until(() => got.some((m) => m.k === 'task_ack' && m.tid === tid), 'the job started'); const id = got.find((m) => m.k === 'task_ack' && m.tid === tid).jobId;
    const waits = (but) => until(() => { const j = bots.job(id); return j.state === B.S.AWAITING_APPROVAL && j.approval && j.approval.req !== but && !j.approval.decision && { ...j.approval }; }, 'it asks');
    const first = await waits(); assert.equal(first.what, what); assert.equal(first.detail, says, 'on its card, and in the chat'); assert.deepEqual(asked[0], ['browser_click', '4', true], 'it says that something was typed in this job');
    assert.equal(aware.pending().find((p) => p.ref === 'bot:' + id).detail, says); await until(() => got.some((m) => m.k === 'task_approval' && m.tid === tid && m.detail === says), 'the phone gets it too');
    says += '\nAmount: 500'; assert.equal(bots.approve(id, true, false, null, B.tokenOf(bots.job(id).approval)), true); const second = await waits(first.req); assert.deepEqual(ran, ['browser_type'], 'what he allowed is not what it would send now'); assert.equal(second.detail, says);
    assert.equal(bots.approve(id, true, false, null, B.tokenOf(bots.job(id).approval)), true); await until(() => ran.includes('browser_click'), 'it is pressed'); await until(() => B.FINAL.has(bots.job(id).state), 'the job ends');
  } finally { Object.assign(bb, was); }
});
test('shared with the phone: hashes, what is shown, and what each answer means', () => {
  const F = JSON.parse(fs.readFileSync(new URL('../../tools/link-fixtures.json', import.meta.url), 'utf8')).approvals;
  for (const c of F.sha256) assert.equal(A.sha256(c.text), c.hex);
  for (const c of F.fingerprints) assert.equal(A.fingerprint(c.what, c.detail, c.action), c.fp);
  assert.equal(new Set(F.fingerprints.map((c) => c.fp)).size, F.fingerprints.length, 'no two alike');
  for (const c of F.details) assert.equal(A.detailOf(c.tool, c.args, c.what, c.extra), c.detail);
  for (const c of F.fits) assert.equal(A.fits('x'.repeat(c.what), 'y'.repeat(c.detail)), c.fits);
  for (const c of F.closing) { const { text, told } = Y.closing(c.reply, c.items, c.must, c.raw ?? c.reply); assert.deepEqual({ text, told }, c.out, c.reply); }
  assert.deepEqual(Y.closing('Shall I pay 500 dollars?', [{ token: 'x', ref: 'chat1', what: 'Pay 50' }]).told, []); assert.deepEqual(Y.closing('Pay 500 dollars', [{ token: 'x', ref: 'chat1', what: 'Pay 50' }]).told, []);
  for (const c of F.answered) assert.equal(Y.answers(c.told, c.waiting), c.out);
  for (const c of F.words) assert.deepEqual([A.aboutLevel(c.text), A.aboutBudget(c.text)], [c.level, c.budget], c.text);
  for (const c of F.answers) assert.equal(A.judge(c.waiting, c.m), c.out, JSON.stringify(c.m));
});

test('Bob, then the payment: a second or late yes to Bob never pays; the right yes still works, once', async () => {
  const w = await jobAsking('Email Bob', 'Pay 500 dollars');
  const bob = await w.ask('Email Bob'), yes = yesTo(bob);
  await phone.send(me, 'task_decide', yes); await w.waiting('Pay 500 dollars');
  await phone.send(me, 'task_decide', yes); await phone.send(me, 'task_decide', yes); await sleep(300);
  assert.equal(w.job().state, B.S.AWAITING_APPROVAL, 'the payment still waits'); assert.equal(w.job().approval.decision, null);
  const pay = await w.ask('Pay 500 dollars');
  await phone.send(me, 'task_decide', { ...yesTo(pay), fp: yes.fp }); await phone.send(me, 'task_decide', { ...yesTo(pay), req: yes.req }); await sleep(200);
  assert.equal(w.job().state, B.S.AWAITING_APPROVAL, 'both the number and what was shown must match');
  await phone.send(me, 'task_decide', yesTo(pay)); await until(() => B.FINAL.has(w.job().state), 'finished');
  assert.ok(w.job().steps.some((s) => /You approved: Pay 500/.test(s)));
});

test('a yes from an older Atlas names nothing: it never approves, and both sides are told to update; its no still counts', async () => {
  const w = await jobAsking('Pay 500 dollars'); await w.waiting('Pay 500 dollars'); notes.length = 0;
  await phone.send(me, 'task_decide', { tid: w.tid, allow: true });
  await until(() => notes.some(([t]) => /Update Atlas on both devices/.test(t)), 'said so here');
  assert.ok(await until(() => got.find((m) => m.k === 'task_approval' && m.tid === w.tid && /^Update Atlas on both devices/.test(m.what)), 'said so there'));
  assert.equal(w.job().state, B.S.AWAITING_APPROVAL);
  await phone.send(me, 'task_decide', { tid: w.tid, allow: false }); await until(() => w.job().steps.some((s) => /You said no to: Pay/.test(s)), 'the no counted');
});

test('the same request asked twice is two requests: the first yes is used up', async () => {
  const w = await jobAsking('Post the update', 'Post the update'); const first = await w.ask('Post the update');
  await phone.send(me, 'task_decide', yesTo(first));
  const second = await until(() => got.find((m) => m.k === 'task_approval' && m.tid === w.tid && m.req !== first.req), 'asked again');
  await phone.send(me, 'task_decide', yesTo(first)); await sleep(200); assert.equal(w.job().state, B.S.AWAITING_APPROVAL);
  bots.approve(w.id, false); assert.notEqual(second.req, first.req);
});

test('answering a phone job from this PC: the yes names what the sheet showed; a newer request closes it', async () => {
  const send = (what, req, extra = {}) => phone.send(me, 'task_approval', { tid, what, detail: '', action: 'aa', req, ...extra });
  await wire.sendTask('do things'); const tid = wire.outgoing()[0].tid; opened = []; got.length = 0;
  await send('Email Bob', 'q1'); const bob = await until(() => opened[0], 'the sheet'); await send('Pay 500 dollars', 'q2', { detail: 'amount: 500' });
  const pay = await until(() => opened[1], 'the newer sheet'); assert.ok(bob.closed, "Bob's sheet went"); assert.match(pay.html, /amount: 500/);
  assert.equal(await wire.answerTask(tid, true, 'q1.' + A.fingerprint('Email Bob', '', 'aa')), false, 'a yes to Bob is not sent for the payment'); await sleep(150);
  assert.ok(!got.some((m) => m.k === 'task_decide'), 'and the closed sheet sent nothing');
  pay.answer(true); const d = await until(() => got.find((m) => m.k === 'task_decide'), 'sent');
  assert.deepEqual([d.allow, d.req, d.fp], [true, 'q2', A.fingerprint('Pay 500 dollars', 'amount: 500', 'aa')]);
  // a request from an older phone can't be named, so it can't be allowed from here
  got.length = 0; opened = []; await send('Pay again', undefined); const old = await until(() => opened[0], 'the sheet'); assert.equal(old.primary, null); assert.match(old.body, /update Atlas on both devices/);
  assert.equal(await wire.answerTask(tid, true, null), false); old.answer(false); const no = await until(() => got.find((m) => m.k === 'task_decide'), 'the no'); assert.equal(no.allow, false);
});

test("a yes in the chat answers only what Atlas's last reply put to the user (R16-R10)", async () => {
  // while Atlas writes about Bob, Bob is allowed on the card and the bot asks for 500 dollars
  let w = await jobAsking('Email Bob', 'Pay 500 dollars'); await w.waiting('Email Bob'); const rest = script;
  script = [() => { script = rest; bots.approve(w.id, true, false, null, B.tokenOf(w.job().approval)); return { text: `A bot wants to email Bob. OK? [bot:${w.id}]` }; }];
  let r = await brain.send('anything waiting?', { hand: true }); await w.waiting('Pay 500 dollars');
  const after = script; script = [{ call: 'answer_approval', args: { yes: true } }, { text: 'Something else came up. OK?' }]; r = await brain.send('yes', { hand: true });
  assert.equal(w.job().state, B.S.AWAITING_APPROVAL, 'the yes was about Bob');
  assert.match(r.text, /Waiting for your OK:\*\* Pay 500 dollars$/, 'and Atlas asks about the payment by name');
  script = [{ call: 'answer_approval', args: { yes: true } }, { text: 'Paid.' }, ...after]; await brain.send('yes', { hand: true });
  await until(() => w.job().steps.some((s) => /You approved: Pay 500/.test(s)), 'now it was put to them');
  // waiting all along, but the reply never mentioned it
  w = await jobAsking('Pay 700 dollars'); await w.waiting('Pay 700 dollars'); const end = script;
  script = [{ text: 'Paris is the capital. Anything else?' }]; await brain.send('capital of France?', { hand: true });
  script = [{ call: 'answer_approval', args: { yes: true } }, { text: 'Do you mean the payment?' }]; await brain.send('yes', { hand: true }); assert.equal(w.job().state, B.S.AWAITING_APPROVAL);
  script = end; bots.approve(w.id, false); await until(() => B.FINAL.has(w.job().state), 'over');
});

test('two put to the user at once: a plain yes answers neither; a yes to something else raises no level and no budget', async () => {
  const a = aware.addAsk('Send the report', async () => ({ out: 'sent' })), b = aware.addAsk('Delete the folder', async () => ({ out: 'deleted' }));
  aware.heard('hello'); await aware.brief(); assert.doesNotMatch(aware.finishReply(`Two things. [${a}] [${b}]`), /\[chat/); aware.heard('yes');
  for (const ref of [a, b]) assert.match((await aware.run({ name: 'answer_approval', args: { ref, yes: true } })).out, /not allowed/);
  await aware.brief(); assert.match(aware.finishReply('Hm.'), /Waiting for your OK:\*\* Delete the folder$/); aware.heard('yes');
  assert.match((await aware.run({ name: 'answer_approval', args: { ref: a, yes: true } })).out, /not allowed/); assert.equal((await aware.run({ name: 'answer_approval', args: { ref: b, yes: true } })).out, 'deleted');
  // the other one alone is answered by a yes said after it was asked, not by one begun before
  aware.heard('hello'); await aware.brief(); aware.finishReply('Anything else?'); aware.listening(); aware.heard('hm'); await aware.brief(); aware.finishReply(`And this? [${a}]`); 
  aware.listening(); await aware.brief(); aware.finishReply('Nothing.'); aware.heard('yes', { spoken: true }); assert.equal((await aware.run({ name: 'answer_approval', args: { ref: a, yes: true } })).out, 'sent', 'it answers what was asked when they began to speak');
  const c = aware.addAsk('Pay the shop', async () => ({ out: 'paid' })), d = aware.addAsk('Email Bob', async () => ({ out: 'mailed' })); const tok = (ref) => aware.pending().find((p) => p.ref === ref).token;
  aware.heard('x'); await aware.brief(); aware.finishReply('Hm.'); aware.listening(); aware.heard('y'); await aware.brief(); aware.finishReply(`Pay? [${c}]`);
  // a button that showed one request answers only that one, whatever the last reply asked
  aware.heard('Yes, allow it.', { can: [tok(d)] }); assert.match((await aware.run({ name: 'answer_approval', args: { ref: c, yes: true } })).out, /not allowed/); assert.equal((await aware.run({ name: 'answer_approval', args: { ref: d, yes: true } })).out, 'mailed');
  aware.heard('no'); await aware.run({ name: 'answer_approval', args: { ref: c, yes: false } });
  aware.heard('yes'); assert.match((await aware.run({ name: 'autonomy', args: { action: 'set_level', level: 'autopilot' } })).out, /not changed|isn't available/);
  assert.equal(A.aboutLevel('yes, go autopilot'), true); assert.equal(A.aboutBudget('yes'), false); assert.equal(A.aboutBudget('yes give it more'), true);
});

test('a request that was already waiting when Atlas was updated gets its number, and can be allowed (R16-R11)', async () => {
  const old = { id: 'o1', goal: 'g', state: 'awaiting_approval', createdAt: 1, updatedAt: 1, history: [], plan: [], notes: [], steps: [], sources: [], recent: [], approval: { what: 'Run this command on your PC: del a', tool: 'run_command', args: { command: 'del a' }, decision: null, askedAt: Date.now() } };
  const o = B.createBots({ load: async () => JSON.stringify([old]), save: async () => {}, provider: () => null, notify() {}, plainReply: String, plainMemory: String, now: () => Date.now(), uid: () => 'new1', setTimer: () => 0, clearTimer() {} });
  await o.init(); const j = o.job('o1'), t = B.tokenOf(j.approval); assert.match(t, /^new1\./); assert.equal(o.approve('o1', true, false, null, t), true);
});

test('buttons and Approve All carry what they were drawn with; the action is checked again before it runs', async () => {
  const w = await jobAsking('Email Bob'); const a = (await w.waiting('Email Bob')).approval;
  assert.equal(bots.approve(w.id, true), false, 'a yes that names nothing'); assert.equal(bots.approve(w.id, true, true, 'today', 'x.y'), false);
  assert.equal(bots.approveAll([]).bulk.length, 0); assert.equal(w.job().state, B.S.AWAITING_APPROVAL);
  const t = B.tokenOf(a); a.what = 'Email everyone'; assert.equal(bots.approve(w.id, true, false, null, t), false, 'changed since it was drawn'); a.what = 'Email Bob';
  a.args = { x: 1 }; assert.equal(bots.approve(w.id, true, false, null, t), false, 'its arguments changed'); a.args = null;
  assert.equal(bots.approve(w.id, false), true);
  // changed after the yes, before it runs
  const ran = []; const turns = [{ calls: [{ id: '1', name: 'run_command', args: { command: 'Remove-Item a' } }] }, { calls: [{ id: '2', name: 'finish', args: { report: 'x' } }] }]; let u = 0;
  const own = B.createBots({ load: async () => null, save: async () => {}, provider: () => ({ id: 'g', name: 'G' }), session: () => ({ call: async () => ({ text: '', ...turns.shift() }), results() {} }), callWithKeys: (p, s, c) => c(), isSwitch: () => false, isRetryable: () => false,
    tools: [{ name: 'run_command' }], runTool: async (c) => { ran.push(c.args.command); return { out: 'ok' }; }, systemPrompt: () => '', notify() {}, post() {}, plainReply: String, plainMemory: String, now: () => Date.now(), uid: () => 'u' + ++u, setTimer: (f, ms) => (ms > 100 ? 0 : setTimeout(f, ms)), clearTimer: clearTimeout });
  await own.init(); const j = own.deploy('x', ''); await until(() => j.approval, 'asked');
  assert.match(j.approval.what, /Remove-Item a$/); const tok = B.tokenOf(j.approval), args = j.approval.args; assert.equal(own.approve(j.id, true, false, null, tok), true); args.command = 'Remove-Item everything';
  await until(() => B.FINAL.has(j.state), 'over'); assert.deepEqual(ran, []); assert.ok(j.steps.some((s) => /Not done, it changed/.test(s)));
});

test('every place that can say yes passes on what it showed', () => {
  const dir = new URL('../renderer/', import.meta.url);
  for (const f of fs.readdirSync(dir).filter((x) => x.endsWith('.js'))) {
    const src = fs.readFileSync(new URL(f, dir), 'utf8');
    for (const m of src.matchAll(/\b(?:bots|crew)\.approve\(([^()]*(?:\([^()]*\)[^()]*)*)\)/g)) if (!/^[^,]+, false$/.test(m[1])) assert.match(m[1], /shown|oken/, `${f}: ${m[0]}`);
    assert.doesNotMatch(src, /bots\.approveAll\(\)/, f);
  }
});
