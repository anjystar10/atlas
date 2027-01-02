// A pretend evening with Atlas: a pretend AI, pretend speech services with set delays, a pretend sound card and a clock
// that jumps instead of waiting, around the real brain.js and voice.js (R34). Everything said is recorded with its time.
// VOICE_SIM_ROOT: the renderer folder of another version, to measure what it did.
import { his } from './hisyes.mjs';
import { pathToFileURL } from 'node:url';
import path from 'node:path';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
const root = process.env.VOICE_SIM_ROOT || path.join(import.meta.dirname, '..', 'renderer');
const say = createRequire(import.meta.url)(path.join(root, '..', 'voices', 'say.js'));

// ---- the clock: timers run in order, at once, when nothing else is left to do
const real = { setTimeout: globalThis.setTimeout, setImmediate: globalThis.setImmediate };
let now = 1_800_000_000_000, n = 0; const timers = new Map();
globalThis.setTimeout = (fn, ms = 0, ...a) => { const id = ++n; timers.set(id, { at: now + Math.max(0, Number(ms) || 0), fn: () => fn(...a) }); return id; };
globalThis.clearTimeout = (id) => { timers.delete(id); };
globalThis.setInterval = () => 0; globalThis.clearInterval = () => {};
Date.now = () => now; performance.now = () => now - 1_800_000_000_000;
export const clock = { get now() { return now; } };
// a key's fingerprint is worked out in another thread: the clock stands still until it's done
let hashing = 0; const digest = crypto.subtle.digest.bind(crypto.subtle);
crypto.subtle.digest = async (...a) => { hashing++; try { return await digest(...a); } finally { hashing--; } };
const settle = async () => { for (let i = 0; i < 6 || hashing; i++) await new Promise((r) => real.setImmediate(r)); };
/** Runs until [p] is done (or [until] ms have passed). */
export async function runTo(p, until = Infinity) {
  let done = false, out, err; p.then((v) => { done = true; out = v; }, (e) => { done = true; err = e; });
  const end = now + until; let idle = 0;
  for (;;) {
    await settle(); if (done) { if (err) throw err; return out; }
    const next = [...timers.entries()].sort((a, b) => a[1].at - b[1].at || a[0] - b[0])[0];
    if (!next) { if (++idle > 40) throw new Error('nothing left to wait for'); await new Promise((r) => real.setTimeout(r, 5)); continue; }
    idle = 0; if (next[1].at > end) { now = end; return undefined; }
    timers.delete(next[0]); now = Math.max(now, next[1].at); next[1].fn();
  }
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ---- the pretend services
export const CPS = 14;   // characters said in a second
export const world = { ai: null, speech: null, calls: [], asked: [], heard: [], stopped: new Set(), here: [], ops: [], warm: 0 };
/** [ai]: { first: ms to the first words, every: ms per token of 4 characters, turns: [{ text, tool?, dieAt? }] }; [speech]: { first: ms, speed: times real time, fail(n, text) } */
export function set({ ai, speech }) { Object.assign(world, { ai: { first: 700, every: 12, at: 0, ...ai }, speech: { first: 600, speed: 3, ...speech }, calls: [], asked: [], heard: [], warm: 0, ops: [] }); }
const words = (t) => t.match(/[\s\S]{1,4}/g) || [];
const pcmOf = (text) => { const b = new Uint8Array(Math.round(text.length / CPS * 24000) * 2); const v = new DataView(b.buffer); for (let i = 0; i < b.length; i += 2) v.setInt16(i, 3000 * Math.sin(i / 20), true); return b; };
const b64 = (b) => Buffer.from(b).toString('base64');
const key = 'AIza-pretend-key-000000000000000000';
export const KEY = key;
const isChat = (u) => /enerateContent/.test(u);
export const router = { bodies: [], think: 0, refuses: false, inText: false, first: null };   // a thinking model behind an OpenAI-style address
const isRouter = (u) => /chat\/completions$/.test(u);
function textOf(body) { const c = body.input; return Array.isArray(c) ? c[0].content[0].text : body.text; }
async function chatWhole() {
  const t = world.ai.turns[world.ai.at++] || { text: 'Done.' }; world.calls.push(now);
  if (t.status) { await sleep(200); return { status: t.status, ok: false, text: JSON.stringify({ error: { message: 'no' } }) }; }
  await sleep(world.ai.first + words(t.text).length * world.ai.every);
  if (t.dieAt) return { status: 0, ok: false, error: 'ECONNRESET' };
  return { status: 200, ok: true, text: JSON.stringify({ candidates: [{ content: { role: 'model', parts: [{ text: t.text }, ...(t.tool ? [{ functionCall: { name: t.tool, args: t.args || {} } }] : [])] }, finishReason: 'STOP' }] }) };
}
async function chatParts(onPart, stopped) {
  const t = world.ai.turns[world.ai.at++] || { text: 'Done.' }; world.calls.push(now);
  if (t.status) { await sleep(200); return { status: t.status, ok: false, text: JSON.stringify({ error: { message: 'no' } }) }; }
  await sleep(world.ai.first); let sent = 0;
  const say = (o) => onPart(`data: ${JSON.stringify(o)}\n\n`);
  for (const w of words(t.text)) {
    if (stopped()) return { status: 0, ok: false, error: 'stopped' };
    if (t.dieAt && sent >= t.dieAt) return { status: 0, ok: false, error: 'ECONNRESET' };
    await sleep(world.ai.every); say({ candidates: [{ content: { role: 'model', parts: [{ text: w }] } }] }); sent += w.length;
  }
  say({ candidates: [{ content: { role: 'model', parts: t.tool ? [{ functionCall: { name: t.tool, args: t.args || {} } }] : [{ text: '', thoughtSignature: 'c2ln' }] }, finishReason: 'STOP' }] });
  return { status: 200, ok: true, streamed: true };
}
async function routerParts(body, onPart, stopped) {
  router.bodies.push(body); const off = !!(body.reasoning || body.chat_template_kwargs);
  if (off && router.refuses) { await sleep(150); return { status: 400, ok: false, text: JSON.stringify({ error: { message: 'Reasoning is mandatory for this endpoint and cannot be disabled.', code: 400 } }) }; }
  if (off && router.first) { const f = router.first.shift(); if (f === 'empty') { await sleep(100); onPart(`data: ${JSON.stringify({ choices: [{ index: 0, delta: {}, finish_reason: 'stop' }] })}\n\n`); return { status: 200, ok: true, streamed: true }; } if (f) { await sleep(100); return { status: 400, ok: false, text: JSON.stringify({ error: { message: f } }) }; } }
  const t = world.ai.turns[world.ai.at++] || { text: 'Done.' }, say = (delta, finish_reason = null) => onPart(`data: ${JSON.stringify({ choices: [{ index: 0, delta, finish_reason }] })}\n\n`); world.calls.push(now);
  if (t.status) { await sleep(200); return { status: t.status, ok: false, text: JSON.stringify({ error: { message: 'no' } }) }; }
  await sleep(world.ai.first);
  if (!off) for (let i = 0; i < router.think; i += 100) { if (stopped()) return { status: 0, ok: false, error: 'stopped' }; say(router.inText ? { content: 'hm. ' } : { reasoning: 'hm. ' }); await sleep(100); }
  if (!off && router.inText) say({ content: '</think>' });
  for (const w of words(t.text)) { if (stopped()) return { status: 0, ok: false, error: 'stopped' }; await sleep(world.ai.every); say({ content: w }); }
  if (t.tool) say({ tool_calls: [{ index: 0, id: 'c1', type: 'function', function: { name: t.tool, arguments: JSON.stringify(t.args || {}) } }] });
  say({}, t.tool ? 'tool_calls' : 'stop'); return { status: 200, ok: true, streamed: true };
}
/** One piece of speech, whole. */
async function speechWhole(text) {
  const s = world.speech, k = world.asked.push({ at: now, text }) - 1, why = s.fail && s.fail(k, text);
  if (why) { await sleep(300); return { status: why, ok: false, text: JSON.stringify({ error: { message: 'no' } }) }; }
  const pcm = pcmOf(text); await sleep(s.first + pcm.length / 48 / s.speed);
  world.asked[k].got = now; return { status: 200, ok: true, pcm };
}
async function speechParts(text, send, stopped) {
  const s = world.speech, k = world.asked.push({ at: now, text }) - 1, why = s.fail && s.fail(k, text);
  if (why) { await sleep(300); return { status: why, ok: false, text: JSON.stringify({ error: { message: 'no' } }) }; }
  const pcm = pcmOf(text), step = 9600; await sleep(s.first); world.asked[k].got = now;
  for (let i = 0; i < pcm.length; i += step) {
    if (stopped()) { world.asked[k].cut = true; return { status: 0, ok: false, error: 'stopped' }; }
    if (s.dieAfter && k === (s.dieOn || 0) && i / 48000 >= s.dieAfter) return { status: 0, ok: false, error: 'ECONNRESET' };
    await sleep(step / 48 / s.speed); send(pcm.slice(i, i + step));
  }
  return { status: 200, ok: true, streamed: true };
}
const id = (() => { let k = 0; return () => ++k; })();
export const host = {
  read: async () => null, write: async () => true, secrets: { status: async () => ({}) }, orbState() {}, show: async () => {}, notify() {}, on() {},
  async fetch(url, o) {
    if (isRouter(url)) { let text = ''; const r = await routerParts(JSON.parse(o.body), (p) => { const d = JSON.parse(p.slice(6)).choices[0].delta; text += d.content || ''; }, () => false); return r.ok ? { status: 200, ok: true, text: JSON.stringify({ choices: [{ message: { role: 'assistant', content: text } }] }) } : r; }
    if (isChat(url)) return chatWhole();
    const b = JSON.parse(o.body || '{}');
    if (/text-to-voice\/design/.test(url)) return { status: 200, ok: true, text: '{"previews":[{"generated_voice_id":"g"}]}' };
    if (/text-to-voice$/.test(url)) return { status: 200, ok: true, text: '{"voice_id":"pretend"}' };
    if (/elevenlabs/.test(url)) { const r = await speechWhole(b.text); return r.pcm ? { ...r, base64: b64(r.pcm) } : r; }
    if (/interactions/.test(url)) { const r = await speechWhole(textOf(b)); return r.pcm ? { ...r, text: JSON.stringify({ x: { data: b64(r.pcm) } }) } : r; }
    if (/openai.com.*speech/.test(url)) { const r = await speechWhole(b.input); return r.pcm ? { ...r, base64: b64(r.pcm) } : r; }
    return { status: 404, ok: false, text: '{}' };
  },
  async stream(url, o, onPart, onId) {
    const me = id(); onId(me); const stopped = () => world.stopped.has(me);
    if (isRouter(url)) return routerParts(JSON.parse(o.body), onPart, stopped);
    if (isChat(url)) return chatParts(onPart, stopped);
    const b = JSON.parse(o.body || '{}');
    if (/interactions/.test(url)) return speechParts(textOf(b), (p) => onPart(`event: step.delta\ndata: ${JSON.stringify({ event_type: 'step.delta', index: 0, delta: { type: 'audio', data: b64(p) } })}\n\n`), stopped);
    return speechParts(b.text, onPart, stopped);
  },
  // downloaded voices, on this PC: four times faster than they're spoken, half a second to load
  async voices(op, ...a) {
    world.ops.push([op, a[0]]);
    if (op === 'status') return { ok: { voices: world.here.map((v) => ({ id: v, name: v, accent: 'British', about: 'x', installed: true })) } };
    if (op === 'parts') return { ok: say.pieces(a[0]) }; if (op === 'warm') { world.warm = world.warm || now + 1500; return { ok: true }; } if (op !== 'say') return { ok: true };
    const k = world.asked.push({ at: now, text: a[1], by: a[0] }) - 1; if (world.speech.local) return { error: world.speech.local };
    world.warm = world.warm || now + 1500; const pcm = pcmOf(a[1]); await sleep(Math.max(0, world.warm - now) + pcm.length / 48 / 4); world.asked[k].got = now; return { ok: { pcm, rate: 24000 } };
  },
  streamStop(x) { world.stopped.add(x); },
};
globalThis.window = { atlasHost: host };

// ---- the pretend sound card: what is heard, from when to when
const urls = new Map(); let u = 0;
URL.createObjectURL = (b) => { const k = 'blob:' + ++u; urls.set(k, b.size); return k; }; URL.revokeObjectURL = () => {};
const sound = (from, secs) => { const h = { from, to: from + secs * 1000 }; world.heard.push(h); return h; };
globalThis.Audio = class {
  constructor(src) { this.duration = (urls.get(src) - 44) / 48000; this.playbackRate = 1; }
  get currentTime() { return this.h ? Math.min(this.duration, (now - this.h.from) / 1000 * this.playbackRate) : 0; }
  async play() { this.h = sound(now, this.duration / this.playbackRate); this.t = setTimeout(() => this.onended(), this.h.to - now); }
  pause() { if (this.h) this.h.to = Math.min(this.h.to, now); clearTimeout(this.t); if (this.onpause) this.onpause(); }
};
globalThis.AudioContext = class {
  constructor({ sampleRate }) { this.sampleRate = sampleRate; this.state = 'running'; this.born = now; }
  get currentTime() { return (now - this.born) / 1000; }
  createBuffer(_c, len, r) { return { len, r, getChannelData: () => ({ set() {} }) }; }
  createBufferSource() {
    const c = this; return { connect() {}, start(at) { this.h = sound(c.born + at * 1000, this.buffer.len / this.buffer.r); this.t = setTimeout(() => this.onended && this.onended(), this.h.to - now); }, stop() { clearTimeout(this.t); this.h.to = Math.max(this.h.from, Math.min(this.h.to, now)); } };
  }
  close() { this.state = 'closed'; }
};
globalThis.speechSynthesis = { getVoices: () => assert.fail(), speak: () => assert.fail("Windows' voice spoke"), cancel() {} };

const load = (f) => import(pathToFileURL(path.join(root, f)).href);
export const store = await load('store.js'), voice = await load('voice.js'), brain = await load('brain.js'), aware = his(await load('aware.js'));
/** Is there a screen with every word in front of him? Off: only what the voice said to its end counts, as the app finds out (onscreen.js). */
export const screen = { on: true }; const seen = process.env.VOICE_SIM_ROOT ? null : await load('onscreen.js'); if (seen) brain.ui.reached = (m) => screen.on || seen.reached(m);
await store.load();
export function fresh({ engine = 'elevenlabs', keys = ['gemini', engine], here = [] } = {}) {
  world.here = here; if (voice.device) voice.device.status = { voices: here.map((id) => ({ id, name: id, accent: 'British', about: 'x', installed: true })) };
  store.db.chat = []; for (const k of Object.keys(store.db.prefs)) delete store.db.prefs[k];
  Object.assign(store.db.prefs, { keys: Object.fromEntries(keys.map((k) => [k, [{ key: k === 'gemini' ? key : 'pretend-' + k }]])), voiceEngine: engine, provider: 'gemini', atlasVoiceSkip: true });
  voice.hush(); brain.convo.busy = false;
}
/** What app.js submit() does with a message he said aloud: { reply, done }. */
export async function ask(text, onDone = () => {}, onLive = () => {}) {
  if (voice.speakLive) {
    const live = voice.speakLive(onDone, { spoken: true }); onLive(live); const reply = await brain.send(text, { spoken: true, live });
    if (seen && reply) seen.spokenBy(reply, live);
    if (reply && reply.source !== 'error' && reply.source !== 'Stopped') live.end(reply.text); else live.stop();
    return reply;
  }
  const reply = await brain.send(text, { spoken: true });
  if (reply && reply.source !== 'error' && reply.source !== 'Stopped') voice.speak(reply.text, onDone);
  return reply;
}
/** The clock goes on by [ms], whatever is waiting. */
export const pass = (ms) => runTo(new Promise((r) => setTimeout(r, ms)));
/** Asks, and listens until Atlas has finished: { first, gap, sum, requests } in ms from the question. */
export async function evening(o, setup) {
  fresh(setup); set(o); const t0 = now;
  let end; const said = new Promise((r) => { end = r; }); await runTo(ask('What is up?', end).then(() => said), 600_000);
  const h = world.heard.filter((x) => x.to > x.from).sort((a, b) => a.from - b.from); let gap = 0, to = h[0] ? h[0].to : 0;
  for (const x of h.slice(1)) { gap = Math.max(gap, x.from - to); to = Math.max(to, x.to); }
  const tm = voice.lastTimes && voice.lastTimes(), a0 = world.asked[0] || {};
  const parts = tm ? { ai: tm.ai, sentence: tm.sentence, ready: tm.ready } : { ai: a0.at, sentence: a0.at, ready: a0.got };   // (an older version waits for the whole answer: its first words are its last)
  for (const k of Object.keys(parts)) parts[k] = Math.round(parts[k] - t0);
  return { parts, first: h[0] ? Math.round(h[0].from - t0) : null, gap: Math.round(gap), end: to - t0, requests: world.asked.length, asked: world.asked.map((a) => a.text), at: world.asked.map((a) => a.at - t0) };
}
