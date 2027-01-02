// R22: how Atlas hears. The rules against the fixtures the phone shares (tools/hearing-fixtures.json), then the real
// listen() with a made-up microphone and made-up speech services: no sound, no network.
import { his } from './hisyes.mjs';
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const F = JSON.parse(fs.readFileSync(new URL('../../tools/hearing-fixtures.json', import.meta.url), 'utf8'));
let service = () => ({ ok: false, status: 0, error: 'offline' });
const calls = [], written = [];
const store0 = globalThis.setTimeout;
globalThis.window = { atlasHost: { read: async () => null, write: async (n, t) => { written.push([n, String(t)]); return true; }, fetch: async (url, o) => { calls.push({ url, o }); return service(url, o, calls.length); } } };
const sp = await import('../renderer/speech.js');
const S = await import('../renderer/hearsure.js');
const L = await import('../renderer/hearlong.js');
const K = await import('../renderer/hearkept.js');
const voice = await import('../renderer/voice.js');
const aware = his(await import('../renderer/aware.js'));
const { db, load } = await import('../renderer/store.js');
await load();
const entry = (key) => [{ key, restUntil: 0, bad: false, fails: 0 }];

test('fixtures: tidying, trust, approvals', () => {
  for (const c of F.fixHeard) assert.equal(sp.fixHeard(c.text, c.speechMs ?? 10000, c.hint ?? '', c.trust ?? null), c.out, JSON.stringify(c));
  for (const c of F.wakeLeftover) assert.equal(S.dropWakeLeftover(c.text), c.out, c.text);
  for (const c of F.trust) { const h = sp.heardFrom(c.answer); assert.equal(h.trust, c.trust, c.name); assert.equal(S.trustOf(c.answer), c.trust, c.name); assert.equal(h.unsure, c.unsure, c.name); }
  for (const c of F.gemini) assert.equal(S.geminiTrust(c.candidate), c.trust);
  for (const c of F.second) assert.equal(S.secondOpinion(c.first, c.second, c.trust), c.out, JSON.stringify(c));
  for (const c of F.settle) { const r = S.settle({ text: c.first, trust: S.UNSURE, unsure: true }, { text: c.second, trust: c.trust, unsure: false }); assert.deepEqual([r.text, r.trust], [c.text, c.out], JSON.stringify(c)); }
  for (const c of F.whole) assert.equal(S.whole(c.trusts, c.doubt, c.speechMs), c.out, JSON.stringify(c));
  for (const c of F.worst) assert.equal(S.worst(c.list), c.out);
  for (const c of F.approves) { aware.heard(c.text, { spoken: c.trust !== 'typed', trust: c.trust }); const k = aware.consent(); assert.deepEqual([k.yes, k.always], [c.yes, c.always], JSON.stringify(c)); }
});
test('fixtures: long talk', () => {
  for (const c of F.pieces) assert.deepEqual(L.pieces(c.runs.flatMap(([v, ms]) => Array(ms / 20).fill(!!v))).map((p) => [p.from, p.to, p.voiced]), c.out, c.name);
  for (const c of F.join) assert.deepEqual(L.join(c.a, c.b, c.voiced), { text: c.text, doubt: c.doubt }, c.name);
  for (const c of F.cues) assert.equal(L.cue(c.ms, c.pausing, c.byItself), c.out);
  for (const c of F.television) { const ep = new sp.Endpointer({ byItself: c.byItself }); let v = 'going'; for (const [l, ms] of c.steps) for (let i = 0; i < ms / 20 && v === 'going'; i++) v = ep.feed(l); assert.equal(v, c.out, c.name); }
  // ten minutes without a breath: every frame is in a piece, and each piece fits every service (Gemini: 20 MB with base64)
  const ps = L.pieces(Array(L.LONGEST_MS / 20).fill(true));
  ps.forEach((p, i) => { assert.ok((p.to - p.from) * 640 * 4 / 3 < 20e6 / 4); if (i) assert.ok(p.from < ps[i - 1].to); });
  assert.equal(ps[0].from, 0); assert.equal(ps.at(-1).to, 30000);
});

// ---- approvals, where they're decided
const jobs = [];
aware.use({ S: { AWAITING_APPROVAL: 'aa', AWAITING_ANSWER: 'aq' }, bots: { visible: () => jobs, helpers: () => [], approve: (id, yes, always) => { did.push([id, yes, !!always]); return true; }, answer: (id, t) => did.push([id, t]), approveAll: () => did.push('all') } });
let did = [];
const say = async (text, trust) => { await aware.brief(); aware.heard(text, { spoken: true, trust }); };
const answer = async (args) => (await aware.run({ name: 'answer_approval', args })).out;

test('an unsure yes does nothing, Atlas asks again and names it, and a clear yes then counts; an unsure no counts', async () => {
  let sent = 0; const ref = aware.addAsk('Email Bob the invoice', async () => { sent++; return { out: 'sent' }; });
  await aware.brief(); aware.finishReply('Shall I?');
  await say('yes', S.UNSURE);
  const no = await answer({ ref, yes: true });
  assert.equal(sent, 0, 'an unsure yes sent it'); assert.match(no, /wasn't sure/); assert.match(no, /Email Bob the invoice/);
  assert.match(aware.finishReply('Sorry, did you say yes?'), /Email Bob the invoice/, 'the question names what it is for');
  await say('yes', S.UNSURE); assert.match(await answer({ ref, yes: true }), /not allowed/); assert.equal(sent, 0, 'the answer to "did you say yes?" was unsure too');
  aware.finishReply('Did you say yes?');
  await say('Yes.', S.NONE); assert.equal(await answer({ ref, yes: true }), 'sent');
  const r2 = aware.addAsk('Pay 50 dollars', async () => { sent++; return { out: 'paid' }; });
  await aware.brief(); aware.finishReply('Pay?'); await say('no', S.UNSURE);
  assert.match(await answer({ ref: r2, yes: false }), /not doing it/); assert.equal(aware.listAsks().length, 0); assert.equal(sent, 1);
});
test('an unsure hearing gives no "approve all", no "always", no lower guard, no budget and no answer to a bot', async () => {
  did = []; jobs.length = 0; jobs.push({ id: 'bot11111', goal: 'g', state: 'aq', question: 'Carry on with more budget?', budgetStop: true, updatedAt: 1 });
  let level = null; aware.use({ autonomy: { setLevel: (l, { consentYes }) => { if (!consentYes) return "only the user's own words"; level = l; return null; }, level: () => 'careful', grants: () => [], recent: () => [] } });
  await aware.brief(); aware.finishReply('More? [bot:bot11111]');
  await say('yes give it more', S.UNSURE);
  await aware.run({ name: 'bots', args: { action: 'answer', id: 'bot11111', text: 'yes' } }); await answer({ ref: 'bot:bot11111', yes: true, answer: 'yes' });
  assert.deepEqual(did, [], 'more budget on an unsure yes');
  await aware.run({ name: 'bots', args: { action: 'answer', id: 'bot11111', text: 'no' } }); assert.deepEqual(did, [['bot11111', 'no']], 'a no always counts'); did = [];
  jobs[0] = { id: 'bot22222', goal: 'g', state: 'aq', question: 'Fifteen or fifty?', updatedAt: 1 };
  await say('fifty', S.UNSURE); assert.match(await answer({ ref: 'bot:bot22222', yes: true, answer: 'fifty' }), /wasn't sure/); await aware.run({ name: 'bots', args: { action: 'answer', id: 'bot22222', text: 'fifty' } }); assert.deepEqual(did, []);
  await say('fifty', S.SURE); await answer({ ref: 'bot:bot22222', yes: true, answer: 'fifty' }); assert.deepEqual(did, [['bot22222', 'fifty']]); did = [];
  await say('yes to all of them', S.UNSURE); await answer({ all: true, yes: true }); assert.deepEqual(did, []);
  await say('yes, set yourself to autopilot', S.UNSURE); await aware.run({ name: 'autonomy', args: { action: 'set_level', level: 'autopilot' } }); assert.equal(level, null);
  await say('yes, set yourself to autopilot', S.SURE); await aware.run({ name: 'autonomy', args: { action: 'set_level', level: 'autopilot' } }); assert.equal(level, 'autopilot');
  jobs.length = 0;
});
test('more budget needs a yes in his own words, both ways in, and an unsure one makes Atlas ask again by name', async () => {
  did = []; jobs.length = 0; const j = { id: 'bot33333', goal: 'g', state: 'aq', question: 'More budget for the research?', budgetStop: true, updatedAt: 3 }; jobs.push(j);
  let more = 0; aware.use({ crew: { bots: () => [{ id: 'std1', name: 'Scout' }], usage: () => ({}), missions: () => [], giveMore: () => more++ } }); aware.src.bots.botIdOf = () => 'std1';
  await aware.brief(); aware.finishReply('More? [bot:bot33333]');
  aware.heard('what is it doing'); assert.match((await aware.run({ name: 'bots', args: { action: 'answer', id: 'bot33333', text: 'yes' } })).out, /not allowed/); assert.deepEqual(did, [], 'the AI said yes for him');
  await aware.brief(); aware.finishReply('More? [bot:bot33333]'); await say('yes', S.UNSURE);
  assert.match((await aware.run({ name: 'bots', args: { action: 'more_budget', bot: 'Scout' } })).out, /Ask again/); assert.equal(more, 0);
  assert.match(aware.finishReply('Did you say yes?'), /More budget for the research/, 'it names what the yes is for');
  await say('yes', S.SURE); await aware.run({ name: 'bots', args: { action: 'more_budget', bot: 'Scout' } }); assert.equal(more, 1);
  aware.use({ crew: null }); jobs.length = 0;
  const { refused } = await import('../renderer/crew.js');   // typed straight into the bot's own card (bots.js answer)
  for (const t of ['leave it', 'forget about it', 'okay leave it', 'no', 'alright forget it', 'yes but not that much', 'stop', 'leave the rest', 'not for Bob', 'later']) assert.ok(refused(t), t);
  for (const t of ['yes', '100 more calls', 'no wahala, carry go', 'ok']) assert.ok(!refused(t), t);
});

// ---- the real listen(), with a made-up microphone
let mic;
globalThis.AudioContext = class { createMediaStreamSource() { return { connect() {} }; } createScriptProcessor() { return (mic = { connect() {} }); } createGain() { return { gain: {}, connect() {} }; } close() {} };
Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { mediaDevices: { getUserMedia: async () => ({ getTracks: () => [{ stop() {} }] }) } } });
const quiet = 0.001, loudness = 0.1;
/** Sound arriving from the microphone: [[level, ms], …]; stops when Atlas has stopped listening. */
function sound(steps) { for (const [level, ms] of steps) for (let i = 0; i < ms / 20; i++) mic.onaudioprocess({ inputBuffer: { getChannelData: () => new Float32Array(320).fill(level) } }); }
const until = async (f) => { for (let i = 0; i < 200 && !f(); i++) await new Promise((r) => setImmediate(r)); };
const start = async (o) => { mic = null; const c = voice.listen(o); await until(() => mic && mic.onaudioprocess); return c; };
const says = (text, more = {}) => ({ ok: true, status: 200, text: JSON.stringify({ text, ...more }) });
const sure = { segments: [{ start: 0, end: 1, avg_logprob: -0.1, compression_ratio: 1, no_speech_prob: 0.01 }] };

test('"Listening…" shows only once sound comes in', async () => {
  db.prefs.keys = { groq: entry('gsk_test_0123456789') };
  const cues = []; const c = await start({ onCue: (x) => cues.push(x) });
  assert.deepEqual(cues, [], 'it said Listening before the microphone gave any sound');
  service = () => says('hello there', sure); sound([[quiet, 300]]); assert.deepEqual(cues, ['Listening…']);
  sound([[loudness, 1000], [quiet, 1600]]); assert.equal(await c.done, 'hello there'); assert.deepEqual(cues, ['Listening…', 'Still listening…']);
});
test('two and a half minutes without a breath: nothing cut off, nothing doubled', async () => {
  calls.length = 0; const words = (from, to) => Array.from({ length: to - from }, (_, i) => `w${from + i}`).join(' ');
  // the made-up speaker says one word a second; each piece's words are worked out from its place in the recording
  const spans = [[0, 55], [52, 107], [104, 150]]; let n = 0;
  service = () => says(words(...spans[n++]), sure);
  const cues = []; const c = await start({ onCue: (x) => cues.push(x) });
  sound([[loudness, 150000], [quiet, 1600]]);
  assert.equal(await c.done, words(0, 150)); assert.equal(calls.length, 3); assert.ok(cues.includes('Still listening…'));
  for (const k of calls) assert.ok(k.o.form.file.base64.length < 3e6);
});
test('ten minutes is the most, and he is told before and at the end', async () => {
  const lines = []; service = () => says('la la', sure);
  const c = await start({ onCue: (x) => lines.push(x), onState: (_s, l) => lines.push(l) });
  sound([[loudness, 601000]]); await c.done;
  assert.ok(lines.includes(L.LAST_MINUTE)); assert.ok(lines.includes(L.FULL));
});
test('an unsure hearing reaches the approval as unsure; typed words and other text never borrow its trust', async () => {
  service = () => says('yes', { segments: [{ start: 0, end: 1, avg_logprob: -1.2, compression_ratio: 1, no_speech_prob: 0.1 }] });
  const c = await start(); sound([[quiet, 300], [loudness, 800], [quiet, 2100]]); assert.equal(await c.done, 'yes');
  assert.equal(voice.trustFor('yes'), 'unsure');
  service = () => says('yes', sure); const d = await start(); sound([[quiet, 300], [loudness, 800], [quiet, 2100]]); await d.done;
  assert.equal(voice.trustFor('yes'), 'sure'); assert.equal(voice.trustFor('yes, pay it'), 'unsure');
  assert.equal(voice.trustFor('yes', Date.now() + 61000), 'unsure', 'a minute later it is nobody\'s yes');
  assert.match(fs.readFileSync(new URL('../renderer/brain.js', import.meta.url), 'utf8'), /spoken && !can \? \{ trust: trustFor\(text\) \}/);
});
test('OpenAI is asked how sure it was, and an account that cannot say still gets the words', async () => {
  db.prefs.keys = { openai: entry('sk-test-0123456789') }; calls.length = 0;
  service = (_u, o) => (o.form['include[]'] ? { ok: false, status: 400, text: 'no logprobs' } : says('yes'));
  const c = await start(); sound([[quiet, 300], [loudness, 800], [quiet, 2100]]); assert.equal(await c.done, 'yes');
  assert.deepEqual(calls[0].o.form['include[]'], ['logprobs']); assert.equal(calls[1].o.form.model, 'gpt-transcribe'); assert.equal(voice.trustFor('yes'), 'none');
});
const talk = async (steps, o) => { const c = await start(o); sound(steps); return c.done; };
const oneYes = [[quiet, 300], [loudness, 1000], [quiet, 2100]];
const seg = (p) => ({ segments: [{ start: 0, end: 1, avg_logprob: -0.1, compression_ratio: 1, no_speech_prob: 0.01, ...p }] });
const may = (text) => { aware.heard(text, { spoken: true, trust: voice.trustFor(text) }); const c = aware.consent(); return [c.yes, c.always]; };
test('a cough written down as "Okay" approves nothing, however sure the engine was; a short "yes" still does', async () => {
  db.prefs.keys = { groq: entry('gsk_test_0123456789') }; const cough = [[quiet, 300], [loudness, 300], [quiet, 2100]];
  service = () => says('Okay.', seg({ avg_logprob: -0.6, no_speech_prob: 0.5 })); assert.equal(await talk(cough), 'Okay.'); assert.deepEqual(may('Okay.'), [false, false]);
  service = () => says('yes', sure); await talk(cough); assert.deepEqual(may('yes'), [true, false]);
  service = () => says('Okay.', sure); await talk(oneYes); assert.deepEqual(may('Okay.'), [true, false], 'a real one');
});
test('the quiet after a long talk is not sent, so nothing invented for it is added', async () => {
  calls.length = 0; service = (_u, _o, n) => says(n === 1 ? 'words he said' : 'Okay.', sure);
  assert.equal(await talk([[loudness, 54600], [quiet, 2100]]), 'words he said'); assert.equal(calls.length, 1); assert.deepEqual(may('words he said'), [false, false]);
  // a cough after it is sent, but judged by its own third of a second
  calls.length = 0; service = (_u, _o, n) => says(n === 1 ? 'words he said' : 'Thank you.', sure);
  assert.equal(await talk([[loudness, 54600], [quiet, 1000], [loudness, 300], [quiet, 2100]]), 'words he said'); assert.equal(calls.length, 2);
});
test('Gemini gives no score: a plain yes counts, "always" and a longer sentence do not', async () => {
  db.prefs.keys = { gemini: entry('AIza_test_0123456789') };
  const g = (text, more) => () => ({ ok: true, status: 200, text: JSON.stringify({ candidates: [{ content: { parts: [{ text }] }, ...more }] }) });
  for (const [t, more, want] of [['yes', {}, [true, false]], ['yes, always allow that', {}, [false, false]], ['okay', { avgLogprobs: -0.01 }, [false, false]], ['yes', { avgLogprobs: -1.5 }, [false, false]]]) {
    service = g(t, more); assert.equal(await talk(oneYes), t); assert.deepEqual(may(t), want, t);
  }
});
test('two engines: a yes, an "always" or a no that only one of them heard', async () => {
  db.prefs.keys = { groq: entry('gsk_test_0123456789'), openai: entry('sk-test-0123456789') };
  const two = (first, second) => (u) => (/groq/.test(u) ? says(first, seg({ avg_logprob: -1.2 })) : says(second));   // (this account gives no scores: the test before)
  for (const [a, b, text, want] of [['yes', 'yes', 'yes', [true, false]], ['guess', 'yes', 'yes', [false, false]], ['no', 'yes', 'no', [false, false]], ['no', 'now', 'no', [false, false]]]) {
    calls.length = 0; service = two(a, b); assert.equal(await talk(oneYes), text); assert.equal(calls.length, 2); assert.deepEqual(may(text), want, a + ' / ' + b);
  }
  db.prefs.keys = { groq: entry('gsk_test_0123456789') };
});
test('one unsure piece, or pieces that do not fit, make the whole recording unsure', async () => {
  const long = [[loudness, 40000], [quiet, 1000], [loudness, 40000], [quiet, 2100]];
  service = (_u, _o, n) => says(n === 1 ? 'Go through the list' : 'yes', seg(n === 2 ? { avg_logprob: -0.9 } : {}));
  calls.length = 0; const a = await talk(long); assert.equal(calls.length, 2); assert.equal(voice.trustFor(a), 'unsure', 'the second piece was unsure');
  service = (_u, _o, n) => says(n === 1 ? 'yes send that' : 'and tell Ada', sure); calls.length = 0; const b = await talk(long); assert.equal(voice.trustFor(b), 'sure');
  calls.length = 0; const c = await talk([[loudness, 80000], [quiet, 2100]]); assert.equal(calls.length, 2); assert.equal(c, 'yes send that and tell Ada'); assert.equal(voice.trustFor(c), 'unsure', 'the shared words were not found');
});
test('Cancel during a long talk: nothing more is sent, nothing is kept; the HUD cancels too', async () => {
  calls.length = 0; let c; service = (_u, _o, n) => { if (n === 2) c.cancel(); return says('la la', sure); };
  c = await start(); sound([[loudness, 300000], [quiet, 2100]]); assert.equal(await c.done, ''); assert.equal(calls.length, 2); assert.equal(c.cancelled, true);
  db.prefs.keys = { groq: entry('gsk_test_0123456789'), openai: entry('sk-test-0123456789') }; calls.length = 0;
  service = () => { c.cancel(); return { ok: false, status: 503 }; }; c = await start(); sound(oneYes); assert.equal(await c.done, ''); assert.equal(calls.length, 1, 'the next engine was asked'); assert.equal(K.list().length, 0);
  db.prefs.keys = { groq: entry('gsk_test_0123456789') };
  const hud = fs.readFileSync(new URL('../renderer/hud.js', import.meta.url), 'utf8');
  assert.match(hud.slice(hud.indexOf('export function exit()'), hud.indexOf('export const toggle')), /listenCtl\.cancel\(\)/); assert.match(hud.slice(hud.indexOf("e.key === 'Escape'"), hud.indexOf("e.code === 'Space'")), /listenCtl\.cancel\(\)/);
});
test('trying again sends only the pieces that are missing', async () => {
  globalThis.setTimeout = (f, ms, ...a) => store0(f, ms > 60000 ? ms : 0, ...a);
  try {
    let busy = true; calls.length = 0; service = (_u, _o, n) => (n >= 3 && busy ? { ok: false, status: 429 } : says(`part ${n}`, sure));
    const c = await start(); sound([[loudness, 40000], [quiet, 1000], [loudness, 40000], [quiet, 1000], [loudness, 40000], [quiet, 2100]]);
    await assert.rejects(c.done); assert.equal(calls.length, 5, 'two pieces, then the third three times');
    busy = false; assert.equal(await voice.retryKept(K.list().at(-1).id), 'part 1 part 2 part 6'); assert.equal(calls.length, 6);
  } finally { globalThis.setTimeout = store0; }
});
test('the bar: Delete counts only once he has had time to see it', () => {
  const made = []; const node = () => ({ style: {}, dataset: {}, setAttribute() {}, remove() {}, querySelectorAll: () => [], q: {}, querySelector(s) { return (this.q[s] ||= { dataset: {} }); } });
  globalThis.document = { createElement: () => { const n = node(); made.push(n); return n; }, body: { appendChild() {} } };
  try { K.bar({ retry() {}, send() {}, toast() {} }); const id = K.keep({}, 42); assert.equal(made[0].q['[data-k=del]'].dataset.yes, 'kept:' + id); assert.match(made[0].q.span.textContent, /0:42/); K.drop(id); } finally { delete globalThis.document; }
});
test('Cancel sends nothing', async () => {
  calls.length = 0; const c = await start(); sound([[quiet, 300], [loudness, 800]]); c.cancel(); assert.equal(await c.done, ''); assert.equal(calls.length, 0);
});
test('no service answers: tried again, then kept in memory only; Try Again writes it down, as unsure; Delete and time remove it', async () => {
  db.prefs.keys = { groq: entry('gsk_test_0123456789') }; calls.length = 0; written.length = 0;
  service = () => ({ ok: false, status: 0, error: 'offline' });
  globalThis.setTimeout = (f, ms, ...a) => store0(f, ms > 60000 ? ms : 0, ...a);   // the waits between tries, without waiting
  try {
    const c = await start(); sound([[quiet, 300], [loudness, 3000], [quiet, 2100]]);
    await assert.rejects(c.done, /kept the recording/); assert.equal(calls.length, 3);
    const [k] = K.list(); assert.ok(k.seconds > 3); assert.ok(!written.some(([, t]) => t.length > 40000), 'sound was written to disk');
    await assert.rejects(voice.retryKept(k.id)); assert.equal(K.list().length, 1, 'still kept after another failure');
    service = () => says('yes', sure); assert.equal(await voice.retryKept(k.id), 'yes');
    assert.equal(voice.trustFor('yes'), 'unsure', 'a yes said earlier never approves later'); assert.equal(K.list().length, 0);
    const a = K.keep({}, 5); K.drop(a); assert.equal(K.list().length, 0);
    K.keep({}, 5); assert.equal(K.list(Date.now() + K.KEEP_MS + 1).length, 0);
  } finally { globalThis.setTimeout = store0; }
});
