// Atlas starts talking while the answer is still being written (R34), measured with a pretend AI and pretend speech
// services (voicesim.mjs): the real brain.js and voice.js, made-up delays. Every number here is simulated.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import * as sim from './voicesim.mjs';
import { plainSpoken } from '../renderer/plain.js';
const { evening, voice, brain, aware, world } = sim;

export const SHORT = 'Your first meeting is at nine with the design team. After that you are free until two, when Tunde wants to go over the budget. It looks like rain in the evening, so take the umbrella.';
export const LONG = Array.from({ length: 16 }, (_, i) => `This is sentence number ${i + 1} of a fairly long spoken answer that keeps going on for a while.`).join(' ');
const bare = (t) => t.replace(/[\s.]+/g, ' ').trim();

test('the first sound comes with the first sentence, not after the whole answer', async (t) => {
  for (const engine of ['elevenlabs', 'gemini']) for (const [name, text] of [['short', SHORT], ['long', LONG]]) {
    const r = await evening({ ai: { turns: [{ text }] } }, { engine });
    t.diagnostic(`SIMULATED ${engine}, ${name} answer: first sound ${r.first} ms after his words were written down, longest gap ${r.gap} ms, ${r.requests} speech requests`);
    assert.ok(r.first < 2200, `${engine} ${name}: ${r.first} ms`); assert.ok(r.gap <= 400, `${engine} ${name}: a gap of ${r.gap} ms`);
    assert.equal(bare(r.asked.join(' ')), bare(plainSpoken(text)), 'all of it, once, in order'); assert.ok(r.requests <= Math.ceil(text.length / 900) + 1, `${r.requests} requests`);
  }
});

// ---- halfway: nothing said twice, nothing dropped, nothing after Stop
/** What was said: every piece asked for, but those taken back before a sound of them came. */
const said = () => bare([...world.asked.filter((a) => !a.cut).map((a) => a.text)].join(' '));
const A = 'It is five o’clock now. ', B = 'The shop is open until eight tonight, so there is time. ', C = 'I would take the umbrella with me.';
const silentAfter = (at) => world.heard.every((h) => h.to <= at + 1 || h.to <= h.from);

test('words before a tool call are said while the tool runs, then the answer, each once', async () => {
  const r = await evening({ ai: { turns: [{ text: 'Let me look in the Log.', tool: 'read_log' }, { text: A + B }] } });
  assert.equal(said(), bare('Let me look in the Log. ' + A + B)); assert.ok(r.first < 1700, `${r.first}`);
  await evening({ ai: { turns: [{ text: 'Let me look in the Log.', tool: 'read_log' }, { text: 'Let me look in the Log. ' + A }] } });
  assert.equal(said(), bare('Let me look in the Log. ' + A), 'an answer that opens with them goes on after them');
});
test('the service drops out halfway and is asked again: it goes on after what was heard', async () => {
  await evening({ ai: { turns: [{ text: A + B + C, dieAt: 60 }, { text: A + B + C }] } });
  assert.equal(said(), bare(A + B + C)); assert.equal(brain.convo.busy, false);
});
test('another service answers in other words: a word of warning, then all of the new answer', async () => {
  sim.fresh(); const N = 'Five o’clock, and the shop is still open. ';
  await evening({ ai: { turns: [{ text: A + B + C, dieAt: 60 }, { text: N + C }] } });
  const heard = said(); assert.ok(heard.endsWith(bare('Let me start again. ' + N + C)), heard); assert.ok(heard.startsWith(bare(A)));
});
test('the finished reply is not what was being said: the finished one is said whole', async () => {
  sim.fresh(); sim.set({ ai: { turns: [] } }); const live = voice.speakLive(null); live.text(A + 'And'); await sim.runTo(new Promise((r) => setTimeout(r, 1500)));
  await sim.runTo(live.end('It is six o’clock.')); assert.equal(said(), bare(A + 'Let me start again. It is six o’clock.'));
});
test('Stop: not a sound more, and nothing more is asked for', async () => {
  for (const wait of [300, 760, 1500, 2500]) {
    sim.fresh(); sim.set({ ai: { turns: [{ text: LONG }] } }); let over = 0; const p = sim.ask('Tell me.', () => { over++; });
    await sim.runTo(new Promise((r) => setTimeout(r, wait))); brain.stop(); const at = sim.clock.now, asked = world.asked.length;
    const reply = await sim.runTo(p); await sim.runTo(new Promise((r) => setTimeout(r, 60_000)));
    assert.ok(silentAfter(at), `stopped after ${wait} ms`); assert.equal(world.asked.length, asked); assert.equal(over, 0); assert.equal(reply.source, 'Stopped'); assert.equal(voice.state.busy, false);
  }
});
test('hush while the answer is being written: silence, and the answer still arrives on screen', async () => {
  sim.fresh(); sim.set({ ai: { turns: [{ text: LONG }] } }); const p = sim.ask('Tell me.');
  await sim.runTo(new Promise((r) => setTimeout(r, 2000))); voice.hush(); const at = sim.clock.now; const reply = await sim.runTo(p); await sim.runTo(new Promise((r) => setTimeout(r, 60_000)));
  assert.ok(silentAfter(at)); assert.equal(reply.text, LONG);
});
test('a new question midway: the old answer falls silent at once and only the new one is said', async () => {
  sim.fresh(); sim.set({ ai: { turns: [{ text: LONG }, { text: A }] } }); const p = sim.ask('Tell me.');
  await sim.runTo(new Promise((r) => setTimeout(r, 2500))); const at = sim.clock.now, before = world.asked.length; let end; const done = new Promise((r) => { end = r; });
  const q = sim.ask('When does the shop close?', end); await sim.runTo(Promise.all([p, q, done]));
  assert.ok(world.heard.filter((h) => h.from < at).every((h) => h.to <= at + 1)); assert.equal(bare(world.asked.slice(before).map((a) => a.text).join(' ')), bare(A));
});
test('a voice that breaks off in the middle of a piece: another goes on from the sentence that was cut', async () => {
  sim.fresh(); const text = A + B + C, long = [text, text.replace('five', 'six'), text.replace('five', 'two')].join(' ');
  await evening({ ai: { turns: [{ text: long }] }, speech: { dieAfter: 4, dieOn: 1 } }, { engine: 'elevenlabs', keys: ['gemini', 'elevenlabs'] });
  const all = said().split(' '), want = bare(plainSpoken(long)).split(' ');
  // every sentence is there, in order; at most the one that was cut (and what came just before it) is heard again
  let i = 0; for (const w of all) if (w === want[i]) i++; assert.equal(i, want.length, said()); assert.ok(world.asked.length <= 4);
});
test('with no other voice and no Daniel, one that broke off is asked for the rest itself', async () => {
  await evening({ ai: { turns: [{ text: [A + B + C, A + B + C].join(' ') }] }, speech: { dieAfter: 4, dieOn: 1 } }, { engine: 'gemini' }); assert.ok(said().endsWith(bare(C))); assert.equal(world.asked.length, 3);
});
test('a voice that fails outright hands over at once, and is not waited for again', async () => {
  const r = await evening({ ai: { turns: [{ text: A + B }] }, speech: { fail: (k) => (k === 0 ? 404 : 0) } });
  assert.match(said(), new RegExp(bare(A + B) + '$')); assert.ok(world.asked.length <= 4); assert.ok(r.first < 2200, `${r.first}`)
});
test('a question is only said once the whole answer is known', async () => {
  const r = await evening({ ai: { every: 40, turns: [{ text: A + 'Shall I remind you at six about the shop and the umbrella? ' + C }] } });
  assert.equal(said(), bare(A + 'Shall I remind you at six about the shop and the umbrella? ' + C)); assert.ok(r.at[1] >= 700 + 40 * 28, 'the second piece waited for the end');
});
test('no answer, or an error: nothing is said, and the next one is', async () => {
  sim.fresh(); sim.set({ ai: { turns: [{ status: 404 }] } }); const e = await sim.runTo(sim.ask('Hello?')); assert.equal(e.source, 'error'); assert.deepEqual(world.asked, []); assert.equal(voice.state.busy, false);
  await evening({ ai: { turns: [{ text: A }] } }); assert.equal(said(), bare(A));
});
test('the times of a spoken reply are kept as numbers, without a word of it', async () => {
  await evening({ ai: { turns: [{ text: A + B }] } }); const t = sim.store.db.prefs.voiceTimes;
  assert.equal(t.length, 1); const { trip, ...rest } = t[0]; for (const v of Object.values(rest)) assert.equal(typeof v, 'number');
  for (const [k, v] of Object.entries(trip)) assert.ok(v == null || typeof v === 'number' || typeof v === 'boolean', k);   // (where the time went: sizes and times, no word either)
  assert.ok(t[0].end <= t[0].ai && t[0].ai <= t[0].sentence && t[0].sentence <= t[0].ready && t[0].ready <= t[0].sound);
});
test('the words on screen keep in step with the voice: never behind it, never far ahead', async (t) => {
  const cps = sim.CPS; let worstAhead = 0, worstBehind = 0;
  for (const every of [12, 60]) {
    sim.fresh({ engine: 'elevenlabs' }); sim.store.db.prefs.voiceFinish = false;   // (no tail after each piece: seconds heard are characters said)
    sim.set({ ai: { every, turns: [{ text: LONG }] } }); let end, live = null; const done = new Promise((r) => { end = r; });
    const p = sim.ask('Tell me.', end, (l) => { live = l; }); let over = false; done.then(() => { over = true; });
    for (let i = 0; i < 1200 && !over; i++) {
      await sim.runTo(new Promise((r) => setTimeout(r, 100))); const on = live.shown(); if (on === null) continue;
      const now = sim.clock.now, secs = world.heard.reduce((s, h) => s + Math.max(0, Math.min(now, h.to) - h.from), 0) / 1000;
      const heard = secs * cps; if (!heard) { assert.equal(on, '', 'no words before the voice'); continue; }
      worstAhead = Math.max(worstAhead, (on.length - heard) / cps); worstBehind = Math.max(worstBehind, (heard - on.length) / cps);
    }
    await sim.runTo(p); assert.equal(live.shown(), null);
  }
  t.diagnostic(`SIMULATED: at most ${worstAhead.toFixed(1)} s ahead of the voice and ${worstBehind.toFixed(1)} s behind it`);
  assert.ok(worstAhead < 1.6, `${worstAhead} s ahead`); assert.ok(worstBehind < 0.25, `${worstBehind} s behind`);
});
test('a voice that is late does not hold the words back', async () => {
  sim.fresh(); sim.set({ ai: { turns: [{ text: A + B }] }, speech: { first: 9000 } }); let live; const p = sim.ask('Tell me.', () => {}, (l) => { live = l; });
  await sim.runTo(new Promise((r) => setTimeout(r, 2000))); assert.equal(live.shown(), ''); await sim.runTo(new Promise((r) => setTimeout(r, 2000))); assert.equal(live.shown(), null); await sim.runTo(p); voice.hush(); assert.equal(live.shown(), null);
});
// ---- Daniel, the backup voice (King Anjy, 2026-12-30: "delete the normal computer sounding voice and replace it with Daniel")
const DAN = 'kokoro-bm_daniel', notes = []; voice.notices.show = (l) => notes.push(l); let offers = 0; voice.notices.offer = () => { offers++; };
const down = { fail: () => 503 };
test('when his own voices fail, Daniel says the whole answer, and a line says why', async () => {
  notes.length = 0; const r = await evening({ ai: { turns: [{ text: A + B }] }, speech: down }, { here: [DAN, 'kokoro-bm_george'] });
  const his = world.asked.filter((a) => a.by); assert.ok(his.every((a) => a.by === DAN), 'George never speaks unasked'); assert.equal(bare(his.map((a) => a.text).join(' ')), bare(A + B)); assert.ok(r.first !== null);
  assert.equal(notes.length, 1); assert.match(notes[0], /^Atlas's natural voice didn't work \(.+\), so Daniel spoke\./);
});
test('his own voice breaks off midway: Daniel says the rest', async () => {
  await evening({ ai: { turns: [{ text: A + B + C }] }, speech: { fail: (k) => (k > 0 ? 503 : 0) } }, { engine: 'elevenlabs', keys: ['gemini', 'elevenlabs'], here: [DAN] });
  const own = world.asked[0].text, his = world.asked.filter((a) => a.by).map((a) => a.text).join(' '); assert.equal(bare(own + ' ' + his), bare(A + B + C));
});
test('Natural Voice off: Daniel, with no note, and his own services are never asked; warmed up as he is about to speak', async () => {
  sim.fresh({ here: [DAN] }); voice.setNatural(false); notes.length = 0; sim.set({ ai: { turns: [{ text: A + B }] } }); voice.warmUp(); let end; const done = new Promise((r) => { end = r; });
  await sim.runTo(sim.ask('Hello', end).then(() => done)); assert.ok(world.asked.every((a) => a.by === DAN)); assert.equal(said(), bare(A + B)); assert.deepEqual(notes, []); assert.deepEqual(world.ops[0], ['warm', DAN]);
});
test('Daniel is not kept loaded: while his own voice works nothing warms him', async () => {
  await sim.pass(11 * 60_000); await evening({ ai: { turns: [{ text: A + B }] } }, { here: [DAN] }); voice.warmUp(); assert.deepEqual(world.ops.filter(([op]) => op === 'warm'), []);
});
test('no Daniel: the answer stays on the screen, one line says why, he is offered once, and the talk goes on', async () => {
  offers = 0; notes.length = 0; sim.fresh();
  for (let n = 1; n <= 2; n++) {
    sim.store.db.chat = []; let over = 0; sim.set({ ai: { turns: [{ text: A + B }] }, speech: down }); const reply = await sim.runTo(sim.ask('Hello', () => { over++; })); await sim.runTo(new Promise((r) => setTimeout(r, 20_000)));
    assert.equal(over, 1, 'onDone fires once, so listening goes on'); assert.equal(reply.text, (A + B).trim()); assert.equal(world.heard.length, 0); assert.equal(voice.state.busy, false); assert.equal(notes.length, n); assert.match(notes[n - 1], /^The answer is on your screen: Atlas's voice didn't work \(.*\), and the backup voice, Daniel, isn't downloaded/); assert.equal(offers, 1);
  }
});
test('an answer Daniel cannot say, in another language, stays on the screen with a line; he is ready for the next', async () => {
  notes.length = 0; sim.fresh({ here: [DAN] }); voice.setNatural(false); let over = 0; sim.set({ ai: { turns: [{ text: 'Привет, Анджи. У вас три встречи.' }] }, speech: { local: 'this voice only speaks English' } });
  await sim.runTo(sim.ask('Hello', () => { over++; })); await sim.runTo(new Promise((r) => setTimeout(r, 5000))); assert.equal(over, 1); assert.deepEqual(notes, ["The answer is on your screen: it isn't in English, the only language the voices here speak."]);
  const p = voice.speak('Done.'); world.speech.local = null; await sim.runTo(p); assert.equal(world.asked.at(-1).got > 0, true);
});
// ---- a model that thinks before it answers (his is NVIDIA Nemotron 3 Ultra)
const NEMO = 'nvidia/nemotron-3-ultra-550b-a55b';
const nemo = (more = {}) => { sim.fresh({ engine: 'gemini', keys: ['gemini', 'openrouter'] }); Object.assign(sim.store.db.prefs, { provider: 'openrouter', model_openrouter: NEMO }); Object.assign(sim.router, { bodies: [], think: 6000, refuses: false, inText: false, ...more }); };
const spokenTo = async (turns, spoken = true) => { sim.set({ ai: { turns } }); const t0 = sim.clock.now; let end; const done = new Promise((r) => { end = r; }); const live = voice.speakLive(end, { spoken }), reply = await sim.runTo(brain.send('When does the shop close?', { spoken, live })); live.end(reply.text); await sim.runTo(done); return { reply, first: Math.round(world.heard[0].from - t0) }; };
test('a spoken request asks a thinking model for no thinking; a typed one leaves it alone', async (t) => {
  nemo(); const r = await spokenTo([{ text: A + B }]); assert.deepEqual(sim.router.bodies.map((b) => b.reasoning), [{ effort: 'none' }]); assert.equal(said(), bare(A + B));
  nemo(); const typed = await spokenTo([{ text: A + B }], false); assert.deepEqual(sim.router.bodies.map((b) => 'reasoning' in b), [false]); assert.equal(said(), bare(A + B));
  t.diagnostic(`SIMULATED, a model that thinks for 6 s: first sound ${r.first} ms after a spoken request (it was ${typed.first} ms with its thinking)`); assert.ok(r.first < typed.first - 5500);
  const at = sim.store.db.prefs.voiceTimes.at(-1); assert.ok(at.ai - at.think >= 5900, 'its thinking is timed by itself');
});
test('a model that will not answer without thinking is asked once more, remembered, and the reply never fails', async () => {
  nemo({ refuses: true }); const r = await spokenTo([{ text: A + B }]); assert.equal(r.reply.text, (A + B).trim()); assert.equal(said(), bare(A + B)); assert.deepEqual(sim.router.bodies.map((b) => 'reasoning' in b), [true, false]);
  sim.router.bodies = []; await spokenTo([{ text: A }]); assert.deepEqual(sim.router.bodies.map((b) => 'reasoning' in b), [false]);
  await sim.pass(25 * 3600_000); sim.router.bodies = []; await spokenTo([{ text: A }]); assert.equal('reasoning' in sim.router.bodies[0], true, 'a day later it is tried again');
});
test('one passing 400, or one empty answer, is no refusal: the next spoken question asks for no thinking again (R34-R4)', async () => {
  for (const hiccup of ['Provider returned error', 'empty']) {
    nemo({ first: [hiccup] }); const r = await spokenTo([{ text: A + B }]); assert.equal(r.reply.text, (A + B).trim(), hiccup);
    sim.router.bodies = []; await spokenTo([{ text: A }]); assert.deepEqual(sim.router.bodies.map((b) => 'reasoning' in b), [true], hiccup);
    nemo({ first: [hiccup, hiccup, hiccup] }); for (let i = 0; i < 3; i++) await spokenTo([{ text: A }]); sim.router.bodies = []; await spokenTo([{ text: A }]); assert.deepEqual(sim.router.bodies.map((b) => 'reasoning' in b), [false], 'three in a row are');
  }
});
test('tools still work without thinking, at every step of the request', async () => {
  nemo(); const r = await spokenTo([{ text: 'Let me look.', tool: 'read_log', args: { limit: 2 } }, { text: A }]); assert.equal(r.reply.text, A.trim()); assert.equal(sim.router.bodies.length, 2); assert.ok(sim.router.bodies.every((b) => b.reasoning.effort === 'none' && b.tools.length > 10)); assert.equal(sim.router.bodies[1].messages.at(-1).role, 'tool');
});
test('an address of his own never gets a setting it has not shown it takes; NVIDIA gets its own', async () => {
  for (const [base, want] of [['https://my-server.example/v1', undefined], ['https://integrate.api.nvidia.com/v1', { enable_thinking: false }]]) {
    nemo(); Object.assign(sim.store.db.prefs, { provider: 'custom', base_custom: base, model_custom: NEMO, keys: { ...sim.store.db.prefs.keys, custom: [{ key: 'pretend-custom' }] } });
    await spokenTo([{ text: A }]); assert.deepEqual(sim.router.bodies[0].chat_template_kwargs, want); assert.ok(!('reasoning' in sim.router.bodies[0]));
  }
});
test('thinking left in the text with only its end marked is never shown or said, not the first time either (R34-R5)', async () => {
  nemo({ refuses: true, inText: true, think: 400 }); const was = brain.ui.words, on = []; brain.ui.words = (m) => on.push(m.text);
  for (let i = 0; i < 2; i++) { const r = await spokenTo([{ text: A + B }]); assert.equal(said(), bare(A + B)); assert.equal(r.reply.text, (A + B).trim()); } brain.ui.words = was; assert.ok(on.length && on.every((t) => !/hm\./.test(t)), on[0]);
  // a model that keeps its thinking apart is trusted once that has been seen, and starts early from then on
  nemo({ refuses: true, think: 400 }); await spokenTo([{ text: LONG }]); const r = await spokenTo([{ text: LONG }]); assert.ok(r.first < 3000, `${r.first}`);
});
test('a language nobody here can say: Daniel is not blamed or offered (R34-R9)', async () => {
  const RU = 'Привет, Анджи. У вас три встречи.'; offers = 0; notes.length = 0;
  for (const setup of [{ here: ['kokoro-bm_fable'] }, { here: [] }]) { sim.fresh(setup); if (setup.here.length) sim.store.db.prefs.voiceDevice = setup.here[0]; voice.setNatural(setup.here.length > 0); sim.store.db.prefs.keys = { gemini: [], custom: [{ key: 'pretend' }] };
    sim.set({ ai: { turns: [] }, speech: { local: 'this voice only speaks English' } }); if (setup.here.length) voice.useDevice(setup.here[0]); let over = 0; await sim.runTo(voice.speak(RU, () => { over++; })); assert.equal(over, 1); }
  assert.equal(offers, 0); assert.equal(notes.length, 2); for (const n of notes) assert.match(n, /^The answer is on your screen: it isn't in English/);
});
test('a key that ends as it begins, quoted by the service, is never on screen, nor in the chat after Stop (R34-R1)', async () => {
  sim.fresh(); const KEY = 'AIzaPretend0000000000000000000000000000a'; sim.store.db.prefs.keys = { gemini: [{ key: KEY }], elevenlabs: [{ key: 'pretend-elevenlabs' }] };
  const text = `Your key is ${KEY}, keep it safe.`, was = brain.ui.words, on = []; brain.ui.words = (m) => on.push(m.text);
  for (let ms = 700; ms < 960; ms += 6) { sim.store.db.chat = []; sim.set({ ai: { turns: [{ text }] } }); const p = sim.ask('?'); await sim.pass(ms); brain.stop(); const r = await sim.runTo(p); assert.ok(!r.text.includes('AIzaP'), `${ms}: ${r.text}`); }
  brain.ui.words = was; assert.ok(on.length > 20 && on.every((t) => !t.includes('AIzaP')));
});
test('Atlas never says or shows that a thing is done before it was tried; the finished reply still says it (R34-R13)', async (t) => {
  const was = brain.ui.words, on = []; brain.ui.words = (m) => on.push(m.text);
  for (const lie of ['I have sent it to Bob.', 'I’ve sent it to Bob.', 'Done.', 'It’s set for six.']) {
    on.length = 0; const r = await evening({ ai: { turns: [{ text: `I'll see to it now for you. ${lie} Anything else you need today, tell me.`, tool: 'read_log' }, { text: 'Bob could not be reached. ' + B }] } });
    assert.equal(said(), bare(`I'll see to it now for you. Bob could not be reached. ${B}`), lie); assert.ok(on.length && on.every((x) => !x.includes(lie.slice(0, -1))), `${lie} was on screen: ${on.find((x) => x.includes(lie.slice(0, -1)))}`); void r;
  }
  const a = await evening({ ai: { turns: [{ text: 'I have sent it to Bob. He should have it by now.' }] } }); assert.equal(said(), bare('I have sent it to Bob. He should have it by now.')); assert.equal(sim.store.db.chat.at(-1).text, 'I have sent it to Bob. He should have it by now.');
  const b = await evening({ ai: { turns: [{ text: 'The team will be with Bob. He should have it by now.' }] } }); brain.ui.words = was;
  t.diagnostic(`SIMULATED: a short answer that opens with "I have sent it": first sound ${a.first} ms, against ${b.first} ms for an ordinary one`); assert.ok(a.first - b.first < 400);
});
test('he asked for something to be done: nothing is said or shown before that turn is over, however it is worded (R34-R16)', async () => {
  const was = brain.ui.words, on = []; brain.ui.words = (m) => { if (m.text) on.push(m.text); };
  const go = async (q, turns) => { sim.fresh(); sim.set({ ai: { every: 40, turns } }); const t0 = sim.clock.now; on.length = 0; let end; const done = new Promise((r) => { end = r; }); const p = sim.ask(q, end); await sim.runTo(p.then(() => done)); return world.asked.map((a) => [a.text, a.at - t0]); };
  for (const lie of ['Filled at 21,400.', 'The trade is live.', 'Fifty pounds went to Bob.', '✅ Email sent to Bob.', 'Bob will be pleased with that.', 'NQ is yours now, sir.']) {
    const got = await go('Buy one NQ.', [{ text: `${lie} Is there more?`, tool: 'read_log' }, { text: 'The market is shut, so nothing was bought. ' + C }]);
    assert.equal(said(), bare('The market is shut, so nothing was bought. ' + C), lie); assert.ok(on.every((t) => !t.includes(lie)), lie); void got;
  }
  // the last turn waits too, and only what Atlas is about to do is said before a tool
  const [a, b] = await go('Send Bob the report.', [{ text: "I'll send it now.", tool: 'read_log' }, { text: 'Bob has it on his desk, and he will be glad. ' + B }]); assert.equal(a[0], "I'll send it now."); assert.ok(on.length === 0); assert.ok(b[1] >= a[1] + 700 + 40 * 24, `${b[1]}`);
  const c = await go('Close it.', [{ text: 'On it. ' + A + B }]); assert.equal(c[0][0], 'On it.', 'a line that says nothing yet needn’t wait'); assert.deepEqual([...new Set(on)], ['On it.']);
  // a question keeps its early start, until a tool that changes something has run
  const d = await go('What is on today?', [{ text: A + B + C }]); assert.ok(d[0][1] < 1500); const e = await go('What is on today?', [{ text: '', tool: 'forget', args: { id: 'none' } }, { text: A + B + C }]); assert.ok(e[0][1] > 1400 + 40 * 28, `${e[0][1]}`);
  brain.ui.words = was;
});
test('the finished reply has nothing in it from before a tool call: no thinking, no claim, no question, no warning (R34-R22 to R24)', async () => {
  for (const spoken of [true, false]) assert.match(brain.systemPrompt(spoken), /before a tool call/i);
  const END = 'The bank said no.';
  for (const words of ['<think>This will delete all forty files, he may lose his tax papers. I should not tell him that.</think>I will empty it now.', "I've sent Bob fifty pounds, he will have it soon.", "I've deleted the files and it can't be undone.", 'You will be charged fifty pounds by the phone company, is that fine?', 'This will delete all forty files.', "I'll check your open orders."])
    for (const spoken of [true, false]) for (const [tool, args] of [['read_log', {}], ['forget', { id: 'none' }]]) for (const q of ['How are my orders?', 'Empty the folder.']) {
      sim.fresh(); sim.set({ ai: { turns: [{ text: words, tool, args }, { text: END }] } }); let end; const done = new Promise((r) => { end = r; });
      const reply = await sim.runTo(spoken ? sim.ask(q, end) : brain.send(q, {})); assert.equal(reply.text, END, words); assert.equal(sim.store.db.chat.at(-1).text, END); if (spoken) { await sim.runTo(done); assert.ok(said().endsWith(bare(END))); }
    }
});
// (last: what waits for his OK stays waiting)
test('while something waits for his OK nothing is said early; the finished reply is said whole, the question in one piece', async () => {
  sim.fresh(); const ref = aware.addAsk('Send “the report is done” to Bob', async () => 'sent');
  const r = await evening({ ai: { turns: [{ text: `I wrote to Bob. Shall I send it? [${ref}]` }] } });
  assert.equal(r.requests, 1, r.asked.join(' | ')); assert.match(r.asked[0], /^I wrote to Bob\. Shall I send it\? Waiting for your OK: Send “the report is done” to Bob/);
});
test('a yes during an unfinished answer, or after Stop or an error, answers nothing; only a finished reply can be answered (R34-R2)', async () => {
  for (const spoken of [false, true]) for (const how of ['unfinished', 'stopped', 'failed']) {
    let sent = 0; const ref = aware.addAsk('Send “hello” to Bob', async () => { sent++; return 'sent'; }); await aware.brief();
    assert.match(aware.finishReply(`Shall I? [${ref}]`), /Send “hello” to Bob/);
    sim.fresh(); sim.set({ ai: { turns: [how === 'failed' ? { status: 404 } : { text: LONG + ' Shall I book the table?' }] } });
    const p = brain.send('What is my week like?', {}); if (how !== 'failed') await sim.pass(1500); if (how === 'stopped') brain.stop(); if (how !== 'unfinished') await sim.runTo(p);
    if (spoken) aware.listening(); aware.heard('yes', spoken ? { spoken: true, trust: 'sure' } : {});
    const out = (await aware.run({ name: 'answer_approval', args: { ref, yes: true } })).out; assert.match(out, /not allowed/, `${how}, ${spoken ? 'said' : 'typed'}`); assert.equal(sent, 0); if (how === 'unfinished') { brain.stop(); await sim.runTo(p); }
    // and a finished reply that puts it to him can be answered
    await aware.brief(); aware.finishReply(`Shall I? [${ref}]`); aware.heard('yes'); await aware.run({ name: 'answer_approval', args: { ref, yes: true } }); assert.equal(sent, 1);
  }
});
test('a request that comes up in the middle of an answer: no question is ever said early, whole or half', async () => {
  const Q = 'I can send the fifty pounds to Bob for the taxi from last night right now, and I can add a note to it for you as well, shall I?!';
  for (const wait of [null, 800, 1000, 1400]) {
    sim.fresh(); sim.set({ ai: { every: 40, turns: [{ text: `${A}${Q} ${B}` }] } }); const p = sim.ask('?'); if (wait) { await sim.pass(wait); aware.addAsk(`Pay Bob £${wait}`, async () => 'x'); } await sim.pass(2600 - (wait || 0));
    assert.ok(world.asked.every((a) => !/fifty|taxi/.test(a.text)), world.asked.map((a) => a.text).join(' | ')); brain.stop(); await sim.runTo(p);
  }
});
const nothingWaits = async () => { for (const a of aware.listAsks()) await aware.run({ name: 'answer_approval', args: { ref: a.ref, yes: false } }); };
// >>> 0.12.7: R31 (his own hand) and R34 (he was shown all of it) together
test('a typed yes needs both: his own hand sent it, and the request was put to him with nothing newer below it (R31, R34)', async () => {
  let sent = 0, n = 0;
  const yes = async ({ hand = true, before = async () => {}, unfinished = false }) => {
    sim.fresh(); await nothingWaits(); sent = 0; const ref = aware.addAsk(`Send “hello ${++n}” to Bob`, async () => { sent++; return 'sent'; });
    sim.set({ ai: { turns: [{ text: `Shall I? [${ref}]` }, ...(unfinished ? [{ text: LONG }] : []), { text: '', tool: 'answer_approval', args: { ref, yes: true } }, { text: 'Right.' }] } });
    const first = await sim.runTo(brain.send('Anything waiting?', { hand: true })); assert.match(first.text, /Waiting for your OK:\*\* Send “hello/); await before();
    let p = null; if (unfinished) { p = brain.send('What is my week like?', { hand: true }); await sim.pass(1500); }
    await sim.runTo(brain.send('yes', { hand })); if (p) await sim.runTo(p); const got = sent, why = [aware.consent().why, (await aware.run({ name: 'answer_approval', args: { ref, yes: true } })).out].join(' ');
    return { got, why };
  };
  assert.equal((await yes({})).got, 1, 'both: it counts');
  let r = await yes({ hand: false }); assert.equal(r.got, 0, 'shown, but not his hand'); assert.match(r.why, /own hand/);
  r = await yes({ unfinished: true }); assert.equal(r.got, 0, 'his hand, but the answer above it is not finished');
  r = await yes({ before: async () => { sim.store.db.chat.push({ id: 'x', user: false, text: 'Shall I pay the gym?', source: 'Atlas', at: Date.now(), steps: [] }); } }); assert.equal(r.got, 0, 'his hand, but something newer stands below the request'); assert.match(r.why, /something newer stands below/);
  // (that the app hands over both, the hand and the voice: in the real app, test/seen.e2e.js and test/page.e2e.js)
});
test('in the chat is not enough: with nothing of it in view, a yes counts only once the voice said all of it to its end', async () => {
  const LETTER = Array.from({ length: 12 }, (_, i) => `Line ${i + 1} of the letter says something he has to know.`).join(' '); let n = 0;
  const after = async ({ detail = LETTER, aloud = true, then = async () => {}, spoken = false }) => {
    sim.fresh(); await nothingWaits(); let sent = 0; const ref = aware.addAsk(`Send the letter number ${++n}`, async () => { sent++; return 'sent'; }, detail);
    sim.set({ ai: { turns: [{ text: `Shall I? [${ref}]` }, { text: '', tool: 'answer_approval', args: { ref, yes: true } }, { text: 'Right.' }] } });
    if (aloud) { await sim.runTo(sim.ask('Anything waiting?')); await then(); } else await sim.runTo(brain.send('Anything waiting?', { hand: true }));
    if (spoken) { aware.listening(); aware.hearing(); Object.assign(voice.lastHeard, { text: 'yes', trust: 'sure', at: Date.now() }); }
    const r = await sim.runTo(brain.send('yes', spoken ? { spoken: true } : { hand: true })); return { sent, why: aware.consent().yes && !sent ? r.text : '' };
  };
  const was = brain.ui.asks, brought = []; brain.ui.asks = (m) => brought.push(m.text); sim.screen.on = false;
  try {
    for (const spoken of [false, true]) {
      assert.equal((await after({ spoken, then: () => sim.pass(200_000) })).sent, 1, 'heard to its end');
      brought.length = 0; const cut = await after({ spoken, then: async () => { await sim.pass(3000); voice.hush(); } }); assert.equal(cut.sent, 0, 'the voice was cut short');
      assert.match(cut.why, /^You haven't seen or heard all of that request yet/, 'he is told why, in words the app chose'); assert.match(cut.why, /Waiting for your OK:\*\* Send the letter/, 'it is asked again'); assert.equal(brought.length, 2, 'and brought into view again');
      assert.equal((await after({ spoken, aloud: false })).sent, 0, 'muted: nothing was said');
      assert.equal((await after({ spoken, detail: 'Pay at https://example.com/bill', then: () => sim.pass(60_000) })).sent, 0, 'the voice says "a link", not which');
    }
  } finally { brain.ui.asks = was; sim.screen.on = true; }
});
// (last: this service is asked for whole answers from here on)
test('a service that sends its answer whole: what waits for his OK is on screen at once, not as the voice gets to it', async () => {
  sim.fresh(); await nothingWaits(); const ref = aware.addAsk('Pay the gym £20', async () => 'paid'), stream = sim.host.stream; let live;
  sim.host.stream = async (url, ...a) => (/enerateContent/.test(url) ? { status: 400, ok: false, text: '{"error":{"message":"Streaming is not supported."}}' } : stream(url, ...a));
  try { sim.set({ ai: { turns: [{ text: `I wrote to Bob. Shall I? [${ref}]` }] } }); await sim.runTo(sim.ask('?', () => {}, (l) => { live = l; })); assert.equal(live.shown(), null); } finally { sim.host.stream = stream; brain.stop(); voice.hush(); }
});
// <<<
