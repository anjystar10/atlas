// Atlas Hearing (R28): the laptop's own speech model first, the cloud as backup. The real listen() with a made-up
// microphone, a made-up laptop model and made-up services; then the main-process side with a made-up program.
import { his } from './hisyes.mjs';
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { EventEmitter } from 'node:events';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);

const LANGS = ['en', 'fr', 'ar', 'es', 'pt'];
let laptop = async () => ({ ok: true, text: 'hello', language: 'en', unsure: false }), service = () => ({ ok: false, status: 0, error: 'offline' }), told = null;
const asked = [], calls = [];
globalThis.window = { atlasHost: { read: async () => null, write: async () => true, on: (c, f) => { if (c === 'hear-local') told = f; },
  fetch: async (url, o) => { calls.push({ url, o }); return service(url, o); },
  atlasHear: { status: async () => ({ ready: true, languages: LANGS }), hear: async (...a) => { asked.push(a); return laptop(...a); } } } };
const voice = await import('../renderer/voice.js'), S = await import('../renderer/hearsure.js'), P = await import('../renderer/hearparts.js'), aware = his(await import('../renderer/aware.js'));
const { db, load } = await import('../renderer/store.js'); await load(); await voice.refreshEars();
const H = require('../atlashear.js');
const entry = (key) => [{ key, restUntil: 0, bad: false, fails: 0 }];
let mic;
globalThis.AudioContext = class { createMediaStreamSource() { return { connect() {} }; } createScriptProcessor() { return (mic = { connect() {} }); } createGain() { return { gain: {}, connect() {} }; } close() {} };
Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { mediaDevices: { getUserMedia: async () => ({ getTracks: () => [{ stop() {} }] }) } } });
const talk = async (steps = [[0.001, 300], [0.1, 1000], [0.001, 2100]]) => {
  mic = null; const c = voice.listen(); c.done.catch(() => {}); for (let i = 0; i < 200 && !(mic && mic.onaudioprocess); i++) await new Promise((r) => setImmediate(r));
  if (mic) for (const [l, ms] of steps) for (let i = 0; i < ms / 20; i++) mic.onaudioprocess({ inputBuffer: { getChannelData: () => new Float32Array(320).fill(l) } });
  return c.done;
};
const groqSays = (text, lp = -0.1) => () => ({ ok: true, status: 200, text: JSON.stringify({ text, segments: [{ start: 0, end: 1, avg_logprob: lp, compression_ratio: 1, no_speech_prob: 0.01 }] }) });
const may = (text) => { aware.heard(text, { spoken: true, trust: voice.trustFor(text) }); const c = aware.consent(); return [c.yes, c.always]; };
const fresh = (keys = { groq: entry('gsk_test_0123456789') }) => { db.prefs.keys = keys; db.prefs.hearLang = ''; db.prefs.hearLocal = true; voice.localEars.restUntil = 0; told({ ready: true, languages: LANGS }); asked.length = calls.length = 0; laptop = async () => ({ ok: true, text: 'hello', language: 'en', unsure: false }); service = groqSays('from the cloud'); };

test('this laptop hears first, and nothing goes to the cloud', async () => {
  fresh(); assert.equal(await talk(), 'hello'); assert.equal(calls.length, 0); assert.match(asked[0][1], /Atlas/);
  // (asked once more in the silence after his words, to know whether he has finished: what counts is all of the recording, last. R42)
  assert.ok(asked.length <= 2 && asked.every(([b]) => b.length <= asked.at(-1)[0].length), `${asked.length}`); assert.deepEqual(voice.hearingBy(), ['this laptop', 'Groq']);
});
test('it works with no cloud key at all', async () => {
  fresh({}); assert.equal(await talk(), 'hello'); assert.equal(calls.length, 0);
  told({ ready: false }); await assert.rejects(talk(), /its own hearing on this laptop/);
});
test('it never counts as sure: only a short plain yes approves, never "always" or a longer sentence', async () => {
  for (const [t, unsure, want] of [['yes', false, [true, false]], ['yes, always allow that', false, [false, false]], ['okay', false, [false, false]], ['yes', true, [false, false]]]) {
    fresh({}); laptop = async () => ({ ok: true, text: t, language: 'en', unsure }); assert.equal(await talk(), t); assert.deepEqual(may(t), want, `${t} ${unsure}`);
  }
  assert.equal(S.laptopTrust({ unsure: false }), 'none'); for (const r of [null, {}, { unsure: true }, { unsure: 'false' }]) assert.equal(S.laptopTrust(r), 'unsure');
});
test('when it is unsure the cloud listens too; a no only it heard is kept', async () => {
  fresh(); laptop = async () => ({ ok: true, text: 'open stower', language: 'en', unsure: true }); service = groqSays('open Stoa'); assert.equal(await talk(), 'open Stoa'); assert.equal(calls.length, 1);
  fresh(); laptop = async () => ({ ok: true, text: 'no', language: 'en', unsure: true }); service = groqSays('yes'); assert.equal(await talk(), 'no'); assert.deepEqual(may('no'), [false, false]);
});
test('a failure goes to the cloud at once with the same recording, then the laptop rests', async () => {
  fresh(); laptop = async () => ({ ok: false, status: 0, error: 'it took too long' });
  assert.equal(await talk(), 'from the cloud'); assert.equal(calls.length, 1); assert.ok(calls[0].o.form.file.base64.length >= asked[0][0].length, 'all of the recording'); const n = asked.length;
  assert.equal(await talk(), 'from the cloud'); assert.equal(asked.length, n, 'it was asked again while resting');
  voice.localEars.restUntil = 0; laptop = async () => ({ ok: true, text: 'back', language: 'en', unsure: false }); assert.equal(await talk(), 'back');
});
// ---- FAST-R3: looking early whether he has finished never sends his recording anywhere
const step = async (l, ms) => { for (let i = 0; i < ms / 20; i++) { mic.onaudioprocess({ inputBuffer: { getChannelData: () => new Float32Array(320).fill(l) } }); if (i % 10 === 9) await new Promise((r) => setImmediate(r)); } };
const open = async () => { mic = null; const c = voice.listen(); c.done.catch(() => {}); for (let i = 0; i < 200 && !(mic && mic.onaudioprocess); i++) await new Promise((r) => setImmediate(r)); return c; };
const early = (a) => a[3] === true;
test('early listens that hang, fail or find the card busy: one at a time, no rest, and the recording that counts stays on this laptop', async () => {
  let letGo = () => {};   // (really the program ends it after 2.5 s: atlashear.js)
  for (const [why, answer] of [['it hangs', () => new Promise((r) => { letGo = () => r(null); })], ['it fails', async () => ({ ok: false, status: 0, error: 'it took too long' })], ['no room', async () => ({ ok: false, status: 503, loading: true, busy: true, error: 'busy' })],
    ['out of memory', async () => ({ ok: false, status: 507, error: 'the graphics card ran out of memory' })], ['it throws', async () => { throw new Error('gone'); }]]) {
    fresh(); let now = 0, most = 0;
    laptop = async (...a) => { if (!early(a)) return { ok: true, text: 'what he said', language: 'en', unsure: false }; now++; most = Math.max(most, now); try { return await answer(); } finally { now--; } };
    const c = await open(); await step(0.001, 300);
    for (let i = 0; i < 4; i++) { await step(0.1, 900); await step(0.001, 700); }   // he goes on talking after each pause
    await step(0.1, 500); await step(0.001, 2400);
    assert.equal(await c.done, 'what he said', why); assert.ok(asked.some(early), `${why}: an early listen was made`); assert.ok(most <= 1, `${why}: ${most} at once`);
    assert.equal(calls.length, 0, `${why}: nothing went to the cloud`); assert.equal(voice.localEars.restUntil, 0, `${why}: the laptop isn't rested`); assert.equal(asked.filter((a) => !early(a)).length, 1);
    letGo(); await new Promise((r) => setImmediate(r));
  }
});
test('busy with a real recording: it is asked again, not the cloud; a Cancel ends the asking', async () => {
  fresh(); let n = 0; laptop = async (...a) => (early(a) ? { ok: false, busy: true, loading: true } : ++n < 4 ? { ok: false, status: 503, loading: true, busy: true, error: 'busy' } : { ok: true, text: 'here', language: 'en', unsure: false });
  assert.equal(await talk(), 'here'); assert.equal(n, 4); assert.equal(calls.length, 0);
  fresh(); n = 0; laptop = async () => { n++; return { ok: false, status: 503, loading: true, busy: true, error: 'busy' }; };
  const c = await open(); await step(0.001, 300); await step(0.1, 1000); await step(0.001, 2100); await new Promise((r) => setTimeout(r, 400)); c.cancel(); assert.equal(await c.done, ''); const was = n; await new Promise((r) => setTimeout(r, 600)); assert.equal(n, was); assert.equal(calls.length, 0);
});
test('an early listen says so to the server, and waits only a moment', async () => {
  const sent = []; const { a } = world(async (url, o) => { sent.push([url, o]); return url.endsWith('/health') ? { status: 200, json: async () => ({ ready: true, languages: [] }) } : { status: 503, json: async () => ({ error: 'busy' }) }; });
  a.start(); await null; await a.health(); const r = await a.hear('AAAA', '', 'en', true); assert.equal(r.busy, true); const b = JSON.parse(sent.at(-1)[1].body); assert.equal(b.early, true); assert.ok(b.wait_ms <= 2000);
  await a.hear('AAAA', '', 'en'); assert.ok(!('early' in JSON.parse(sent.at(-1)[1].body))); a.stop();
  for (const f of ['main.js', 'preload.js']) assert.match(fs.readFileSync(new URL('../' + f, import.meta.url), 'utf8'), /hint, language, early === true\)/, f);
});
test('still loading, or a language it does not know: the cloud, with no rest', async () => {
  for (const o of [{ loading: true }, { unsupported: true }]) { fresh(); laptop = async () => ({ ok: false, error: 'x', ...o }); assert.equal(await talk(), 'from the cloud'); assert.equal(voice.localEars.restUntil, 0); }
  for (const l of ['yo', 'ha', 'ig']) { fresh(); db.prefs.hearLang = l; assert.equal(await talk(), 'from the cloud'); assert.equal(asked.length, 0, l); }
  fresh(); db.prefs.hearLang = 'en-NG'; await talk(); assert.equal(asked[0][2], 'en-NG');
});
test('switched off, it is not asked', async () => { fresh(); voice.setLocalEars(false); assert.equal(await talk(), 'from the cloud'); assert.equal(asked.length, 0); });
test('silence it heard nothing in is nothing, and is not sent on', async () => { fresh(); laptop = async () => ({ ok: true, text: '', language: null, unsure: false }); assert.equal(await talk(), ''); assert.equal(calls.length, 0); });

test('a recording from the phone is put together from its slices, whatever their order; bad ones are refused', () => {
  let t = 0; const p = P.createParts(() => t), m = (part, wav, more) => ({ from: 'ph', tid: 'a', part, parts: 3, wav, hint: 'Atlas', language: 'en', ...more });
  assert.equal(p.add(m(2, 'C')), null); assert.equal(p.add(m(0, 'A')), null); assert.deepEqual(p.add(m(1, 'B')), { wav: 'ABC', hint: 'Atlas', language: 'en' }); assert.equal(p.size, 0);
  p.add(m(0, 'A')); assert.equal(p.add(m(1, 'B', { from: 'other' })), null); assert.equal(p.add(m(1, 'B')), null); assert.equal(p.add(m(2, 'C')).wav, 'ABC', "another device's slice is never mixed in");
  for (const bad of [{ parts: 99 }, { parts: 0 }, { part: 3 }, { part: -1 }, { part: 0.5 }, { wav: '' }, { wav: 5 }, { wav: 'x'.repeat(P.PART + 1) }]) assert.throws(() => p.add(m(0, 'A', bad)), /whole/, JSON.stringify(bad).slice(0, 40));
  const q = P.createParts(() => t); q.add(m(0, 'A')); t = P.FORGET_MS + 1; assert.equal(q.add(m(1, 'B')), null); assert.equal(q.add(m(2, 'C')), null, 'an old slice was used');
  const r = P.createParts(() => t); for (let i = 0; i < 50; i++) r.add(m(0, 'A', { tid: 't' + i })); assert.ok(r.size <= 5);
});

test('the model that fits his card, and an install that stays in its own folder', () => {
  assert.equal(H.pickModel(6144).id, 'Qwen/Qwen3-ASR-1.7B'); assert.equal(H.pickModel(4096).size, '0.6B'); assert.equal(H.pickModel(2048), null);
  const plan = H.installPlan({ cmd: 'py', args: ['-3.12'] }, 'C:/A/atlas-hearing/venv', H.pickModel(6144), 'C:/A/atlas-hearing/Qwen3-ASR-1.7B', 'pins.txt'); assert.equal(plan[2].args.at(-1), 'pins.txt'); assert.match(plan[3].args.join(' '), /local_dir="C:\/A\/atlas-hearing\/Qwen3-ASR-1.7B"/, 'no links: Windows refuses them'); for (const s of plan.slice(1)) assert.match(s.cmd, /atlas-hearing/); assert.ok(plan[2].args.includes(H.PACKAGE));
  assert.ok(H.waitMs(100_000) < 9_000); assert.equal(H.waitMs(99e6), 45_000);
  assert.deepEqual(H.reading(200, { text: 'a' }), { ok: true, text: 'a', language: null, unsure: true, ms: 0 }, 'an answer that does not say is unsure');
  assert.match(fs.readFileSync(new URL('../hear-server/server.py', import.meta.url), 'utf8'), new RegExp(H.REVISIONS[H.MODELS.large])); assert.match(plan[3].args.join(' '), new RegExp(H.REVISIONS[H.MODELS.large])); assert.ok(plan[1].args.includes('torch==2.6.0'));
  assert.equal(H.reading(422, { error: 'x' }).unsupported, true); assert.equal(H.reading(200, null).ok, false);
});
const world = (get, port = 50123) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'atlashear-')), home = path.join(dir, 'atlas-hearing'), exe = path.join(home, 'venv', process.platform === 'win32' ? 'Scripts/python.exe' : 'bin/python');
  fs.mkdirSync(path.dirname(exe), { recursive: true }); fs.writeFileSync(exe, ''); fs.writeFileSync(path.join(home, 'config.json'), JSON.stringify({ installed: true, model: H.MODELS.large }));
  const runs = []; const a = H.create({ dataDir: dir, appDir: dir, get, launch: (cmd, args, o) => { const p = new EventEmitter(); p.stdout = new EventEmitter(); if (port) queueMicrotask(() => p.stdout.emit('data', Buffer.from(`listening ${port}\r\n`))); p.stdin = { end: () => { p.closed = true; } }; p.kill = () => { p.killed = true; }; runs.push({ cmd, args, o, p }); return p; } }); return { a, runs };
};
test('its token is never on the command line, it dies with Atlas, and it is asked only once it is ready', async () => {
  const seen = []; let ready = false;
  const { a, runs } = world(async (url, o) => { seen.push([url, o]); return url.endsWith('/health') ? { status: 200, json: async () => ({ ready, languages: ['en'] }) } : { status: 200, json: async () => ({ text: 'hi', language: 'en', unsure: false }) }; });
  a.start(); a.start(); assert.equal(runs.length, 1); await a.health(); assert.equal(seen.length, 0, 'asked before it said which port is its own'); await null; const { args, o } = runs[0], token = o.env.ATLAS_HEAR_TOKEN;
  assert.ok(token.length >= 40); assert.ok(!args.join(' ').includes(token)); assert.ok(args.includes('--until-stdin-closes')); assert.match(args[args.indexOf('--model') + 1], /atlas-hearing.Qwen3-ASR-1\.7B$/); assert.equal(o.stdio[0], 'pipe');
  assert.equal((await a.hear('AAAA', '', 'en')).loading, true); await a.health(); assert.equal(a.status().ready, false);
  ready = true; await a.health(); assert.equal((await a.hear('AAAA', 'Atlas', 'en')).text, 'hi'); assert.match(seen.at(-1)[0], /^http:\/\/127\.0\.0\.1:50123\/hear$/); assert.ok(JSON.parse(seen.at(-1)[1].body).wait_ms > 5000); assert.equal(seen.at(-1)[1].headers['X-Atlas-Token'], token);
  assert.equal((await a.hear('x'.repeat(H.MAX_WAV_B64 + 1), '', 'en')).ok, false); a.stop(); assert.ok(runs[0].p.closed, 'killing it would leave the real program holding the card'); assert.equal(a.status().ready, false); assert.equal((await a.hear('AAAA', '', 'en')).ok, false);
});
test('if it dies it is no longer called ready', async () => {
  const { a, runs } = world(async () => ({ status: 200, json: async () => ({ ready: true, languages: [] }) })); a.start(); await null; await a.health(); assert.equal(a.status().ready, true);
  runs[0].p.stdout.emit('data', 'load failed: OutOfMemoryError: no room\n'); runs[0].p.emit('exit', 1); assert.match(a.status().error, /no room/); assert.equal(a.status().ready, false); assert.equal(a.status().running, false); a.stop();
});

test('unsure here and unsure or silent there: the next one listens, a noise becomes nothing, a no stays', async () => {
  fresh({ groq: entry('gsk_test_0123456789'), openai: entry('sk-test-0123456789') }); laptop = async () => ({ ok: true, text: 'open stower', language: 'en', unsure: true });
  service = (u) => (u.includes('groq') ? groqSays('open store', -1.5)() : { ok: true, status: 200, text: JSON.stringify({ text: 'open Stoa', logprobs: [{ token: 'open', logprob: -0.1 }] }) });
  assert.equal(await talk(), 'open Stoa'); assert.equal(calls.length, 2);
  fresh(); laptop = async () => ({ ok: true, text: 'Atlas, Stoa', language: 'en', unsure: true }); service = groqSays(''); assert.equal(await talk(), '');
  fresh(); laptop = async () => ({ ok: true, text: "no, don't", language: 'en', unsure: true }); service = groqSays(''); assert.equal(await talk(), "no, don't");
});
test('a no that only Gemini heard is kept too', async () => {
  fresh({ gemini: entry('AIza_test_0123456789') }); laptop = async () => ({ ok: true, text: 'go on', language: 'en', unsure: true });
  service = () => ({ ok: true, status: 200, text: JSON.stringify({ candidates: [{ content: { parts: [{ text: "no, don't" }] }, avgLogprobs: -1.5 }] }) });
  assert.equal(await talk(), "no, don't"); assert.equal(voice.trustFor("no, don't"), 'unsure');
});
test('he also speaks Yoruba, Hausa or Igbo: on Any the cloud hears him, and a language he chose still counts', async () => {
  fresh(); voice.setAlsoSpeaks(true); assert.equal(await talk(), 'from the cloud'); assert.equal(asked.length, 0);
  db.prefs.hearLang = 'en'; assert.equal(await talk(), 'hello'); fresh({}); assert.equal(await talk(), 'hello', 'with no cloud key the laptop is better than nothing'); voice.setAlsoSpeaks(false);
});
test('switched off, the model is not loaded when Atlas starts', async () => {
  let n = 0; window.atlasHost.atlasHear.start = async () => { n++; return { ready: false }; }; db.prefs.hearLocal = false; await voice.startEars(); assert.equal(n, 0); db.prefs.hearLocal = true; await voice.startEars(); assert.equal(n, 1);
  const main = fs.readFileSync(new URL('../main.js', import.meta.url), 'utf8'); assert.match(main, /'hear:status', \(e\) => \{ if \(!fromMain\(e\)\) return null; return hearLocal\(\)\.status\(\); \}/);
  for (const c of ['install', 'start', 'stop', 'hear', 'detect']) assert.match(main.slice(main.indexOf(`'hear:${c}'`)).slice(0, 160), /fromMain\(e\)/, c);
});
test('the phone is told exactly how sure this laptop was, and never answered while it is switched off', async () => {
  const Q = await import('../renderer/hearreq.js'); const out = []; let on = true, r = { ok: true, text: 'yes', language: 'en', unsure: false };
  const req = Q.createHearReq({ ready: () => on, hear: async () => r, reply: async (to, o) => out.push([to, o]) }), m = { from: 'ph', tid: 't', part: 0, parts: 1, wav: 'AAAA' };
  await req(m); assert.deepEqual(out.pop(), ['ph', { tid: 't', text: 'yes', language: 'en', unsure: false }]);
  for (const u of [true, undefined, 'no']) { r = { ok: true, text: 'yes', unsure: u }; await req(m); assert.equal(out.pop()[1].unsure, true); }
  r = { ok: false, loading: true, error: 'x' }; await req(m); assert.equal(out.pop()[1].busy, true); r = { ok: false, unsupported: true, error: 'x' }; await req(m); assert.equal(out.pop()[1].unsupported, true);
  on = false; r = { ok: true, text: 'yes', unsure: false }; await req(m); assert.equal(out.pop()[1].text, undefined);
  on = true; await req({ ...m, at: Date.now() - Q.TOO_OLD_MS - 1000 }); assert.equal(out.length, 0, 'an old recording was written down for nobody'); await req({ ...m, at: Date.now() - 20_000 }); assert.equal(out.length, 1);
});
test('the server is a real file outside the packed app, with its pins', () => {
  const b = JSON.parse(fs.readFileSync(new URL('../package.json', import.meta.url), 'utf8')).build, f = 'hear-server/{server.py,constraints.txt}'; assert.ok(b.files.includes(f) && b.asarUnpack.includes(f));
  assert.match(fs.readFileSync(new URL('../hear-server/constraints.txt', import.meta.url), 'utf8'), /^transformers==4\.57\.6$/m);
  let cmd; const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ah-')), exe = path.join(dir, 'atlas-hearing/venv', process.platform === 'win32' ? 'Scripts/python.exe' : 'bin/python'); fs.mkdirSync(path.dirname(exe), { recursive: true }); fs.writeFileSync(exe, ''); fs.writeFileSync(path.join(dir, 'atlas-hearing/config.json'), '{"installed":true}');
  const a = H.create({ dataDir: dir, appDir: path.join('R', 'app.asar'), launch: (_c, args) => { cmd = args; const p = new EventEmitter(); p.stdout = new EventEmitter(); p.stdin = { end() {} }; p.kill = () => {}; return p; } }); a.start(); a.stop();
  assert.match(cmd[0], /app\.asar\.unpacked.hear-server.server\.py$/); assert.equal(cmd[cmd.indexOf('--port') + 1], '0');
});

test('it is started with Atlas, and set up only with the Python its pins are for', () => {
  assert.match(fs.readFileSync(new URL('../renderer/app.js', import.meta.url), 'utf8'), /^ {2}voice\.startEars\(\);/m);
  assert.ok(H.pythonOk([3, 12])); for (const v of [[3, 11], [3, 13], [3, 10], null]) assert.ok(!H.pythonOk(v));
});
test('a model that loads but dies on every recording is not started for ever', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { a, runs } = world(async (u) => { if (u.endsWith('/hear')) throw new Error('gone'); return { status: 200, json: async () => ({ ready: true, languages: ['en'] }) }; });
  a.start(); for (let i = 0; i < 8; i++) { await null; await a.health(); if (a.status().ready) await a.hear('AAAA', '', 'en'); runs.at(-1).p.emit('exit', 1); t.mock.timers.tick(60_000); }
  assert.equal(runs.length, 4, 'the first start and three more'); assert.match(a.status().error, /several times/); a.stop();
});
