// Atlas's ears and voice on the PC.
// Listening: records until you stop talking, then a Gemini (or OpenAI) key turns it into words.
// Speaking: the same natural voices as on the phone (Atlas's designed ElevenLabs voice, Gemini's, OpenAI's), with the
// same "AI system" finish (finish.js). When none of them can, Daniel does, a voice he downloads (King Anjy, 2026-12-30);
// without Daniel the answer stays on the screen, with a line saying why. Windows' own voice never speaks.
import { keyFor, readyKey, byId, modelOf, keys as poolKeys, scrubKeys } from './brain.js';
import { applyPcm, LIGHT } from './finish.js';
import { mask } from './keyecho.js';
import { pref, setPref, savePrefs, db, secretUnreadable } from './store.js';
import { Endpointer, Pace, minVoiceFor, heardFrom, chunks, fixHeard, names, rate, pace, speed as speedOf, voiceRev, voiceEntry, voiceRead, voiceKeyTag, retagVoices, ttsKeyProblem, ttsRestMs, NATURAL_FIRST, NATURAL_REST, fallbackNote, quietNote, sentences } from './speech.js';
import { Script, showable, AGAIN as OVER, OPENER_WAIT } from './instep.js';
import { prepare, silence } from './fast.js';
import * as aware from './aware.js';
import { Clip, FinishLive, warm, rest, level } from './pcmplay.js';
export { level };
import { sse, errorCode } from './streamread.js';
import { plainSpoken } from './plain.js';
import { UNSURE, whole, settle, late, geminiTrust, laptopTrust } from './hearsure.js';
import { LONGEST_MS, FRAME_MS, FULL, AGAIN, cue, pieces, voicedMs, joinAll } from './hearlong.js';
import * as KEPT from './hearkept.js';
import { refused } from './crew.js';
const host = window.atlasHost;

// An original voice with a butler's manner (not a copy of any actor or character's voice).
const ATLAS_STYLE = 'a composed, impeccably polite British assistant: Received Pronunciation, crisp consonants, low and even pitch, unhurried and precise, quietly warm with understated dry wit; never theatrical, never sing-song';
// With Gemini, how a line is delivered (Google asks for delivery only here: accent and timbre belong to the voice itself)
const ATLAS_DELIVERY = 'composed and unhurried, crisp and precise, quietly warm with understated dry wit; never theatrical, never sing-song';
// The voice itself, designed once from a description (Gemini's voice design): Atlas's own, made up fresh, naming no real person or character.
export const ATLAS_DESIGN = 'A composed, impeccably polite British assistant in his forties with a crisp Received Pronunciation accent and a low, ' +
  'smooth, even baritone; unhurried and precise, quietly warm, with an understated dry wit.';
export const GEMINI_VOICES = [
  { id: 'atlas', label: 'Atlas', about: 'British, calm, refined', voice: 'Charon', style: ATLAS_DELIVERY },
  { id: 'charon', label: 'Charon', about: 'deep, informative', voice: 'Charon', style: 'clear and steady, informative, relaxed' },
  { id: 'algenib', label: 'Algenib', about: 'gravelly, low', voice: 'Algenib', style: 'low and gravelly, unhurried, quietly confident' },
  { id: 'gacrux', label: 'Gacrux', about: 'mature, assured', voice: 'Gacrux', style: 'mature and assured, measured pace' },
  { id: 'puck', label: 'Puck', about: 'upbeat, playful', voice: 'Puck', style: 'upbeat and playful, lively' },
  { id: 'fenrir', label: 'Fenrir', about: 'energetic', voice: 'Fenrir', style: 'energetic and excited, fast-paced' },
  { id: 'sulafat', label: 'Sulafat', about: 'warm (female)', voice: 'Sulafat', style: 'warm and friendly, relaxed' },
  { id: 'kore', label: 'Kore', about: 'firm (female)', voice: 'Kore', style: 'firm and confident, clear' },
  { id: 'zephyr', label: 'Zephyr', about: 'bright (female)', voice: 'Zephyr', style: 'bright and cheerful' },
];
export const OPENAI_VOICES = [
  { id: 'atlas', label: 'Atlas', about: 'British, calm, refined', voice: 'fable', style: 'Accent: British Received Pronunciation throughout. Manner: ' + ATLAS_STYLE + '. Pacing: measured, with brief natural pauses at commas and full stops.' },
  { id: 'onyx', label: 'Onyx', about: 'deep', voice: 'onyx', style: 'Deep, calm and confident.' },
  { id: 'ash', label: 'Ash', about: 'clear, direct', voice: 'ash', style: 'Clear and direct, friendly.' },
  { id: 'echo', label: 'Echo', about: 'smooth', voice: 'echo', style: 'Smooth and relaxed.' },
  { id: 'cedar', label: 'Cedar', about: 'natural', voice: 'cedar', style: 'Natural and warm, like a friend.' },
  { id: 'marin', label: 'Marin', about: 'natural (female)', voice: 'marin', style: 'Natural and warm, like a friend.' },
  { id: 'nova', label: 'Nova', about: 'bright (female)', voice: 'nova', style: 'Bright and upbeat.' },
];
// ElevenLabs: one voice, Atlas's own, designed there from a description of traits (no one's voice is copied).
// Checked against ElevenLabs' API reference (November 2026); the same calls, seed and description as the phone's ElevenLabs.kt.
export const ELEVEN_DESIGN = 'A refined British man in his mid-forties with a crisp, educated Received Pronunciation accent. ' +
  'A calm, low, smooth baritone with precise diction; unhurried, composed and quietly confident, with an understated dry wit. ' +
  'Courteous and warm but reserved, like a polished butler who is also a highly capable AI assistant. ' +
  'Clean studio recording, close microphone, no background noise.';
const ELEVEN_SEED = 1096043603, ELEVEN = 'https://api.elevenlabs.io/v1';
export const ELEVEN_VOICES = [{ id: 'atlas', label: 'Atlas', about: 'designed for Atlas: British, calm, refined', voice: '', style: '' }];
/** The natural voices, best first. "atlas" is Atlas Voice: Atlas's own designed voice on this laptop's graphics card. */
export const ENGINES = ['atlas', 'elevenlabs', 'gemini', 'openai', 'device'];
export const engineName = (e) => ({ backup: 'Daniel', device: 'On This PC', atlas: 'Atlas Voice', elevenlabs: 'ElevenLabs', gemini: 'Gemini', openai: 'OpenAI' }[e] || 'No voice');
export const LOCAL_VOICES = [{ id: 'atlas', label: 'Atlas', about: "Atlas's own designed voice, on this laptop", voice: '', style: '' }];
// Atlas Voice's state, from the main process (atlasvoice.js): kept fresh here so choosing a voice never waits
export const local = { ready: false, status: null };
export async function refreshLocal() {
  try { const st = host.atlasVoice ? await host.atlasVoice.status() : null; local.status = st; local.ready = !!(st && st.ready); } catch { local.ready = false; }
  return local;
}
if (host && host.atlasVoice) {
  refreshLocal(); setInterval(refreshLocal, 15_000);
  try { host.on('voice-local', (st) => { local.status = st; local.ready = !!(st && st.ready); }); } catch {}
}
// Downloaded voices (voices/ in the main process, voicesui.js in Me): which are here, and asking for them
export const device = { status: null, get here() { return ((this.status && this.status.voices) || []).filter((v) => v.installed); } };
export async function deviceAsk(op, ...args) { const r = await host.voices(op, ...args); if (r.error) throw new Error(r.error); return r.ok; }
export async function refreshDevice() { try { device.status = await deviceAsk('status'); } catch { device.status = null; } return device.status; }
if (host && host.voices) { refreshDevice(); try { host.on('voices-changed', refreshDevice); } catch {} }
// after it hung or crashed, a downloaded voice is left alone for a few minutes, so the next replies don't wait for it too
let deviceRest = 0;
const restDevice = () => { deviceRest = Date.now() + 5 * 60_000; };
export const wakeDevice = () => { deviceRest = 0; };
/**
 * The downloaded voice he pressed Use on and hasn't stopped ('voiceDevice'), if it's still here; else null. It's kept apart
 * from his own voice's settings, and nothing about a downloaded voice ever changes those: his own voice is what is left when
 * this is empty. Without it no downloaded voice speaks, not even when the others fail (King Anjy's voice is settled, R21-R14).
 */
export const deviceInUse = () => { const id = pref('voiceDevice', ''); return (id && device.here.find((v) => v.id === id)) || null; };
const deviceReady = () => !!deviceInUse() && Date.now() >= deviceRest;
/** The downloaded voice he last used, if it's still here: what the chip "On This PC" goes back to. None used yet: no chip. */
export const deviceLast = () => device.here.find((v) => v.id === pref('voice_device', '')) || null;
export function useDevice(id) { if (!device.here.some((v) => v.id === id)) return; setPref('voice_device', id); setPref('voiceDevice', id); wakeDevice(); }
/** Back to his own voice, whose settings were never touched. */
export function stopDevice() { if (pref('voiceDevice', '')) { hush(); setPref('voiceDevice', ''); } }
/** Signs that plainSpoken would drop or soften, kept for the ear: "5–10", "5%-6%", "~$450", a line that starts with "> 70" or ">= $64,000" (a condition far
 * more often than a quotation that opens with a number). */
export const forEar = (text) => String(text || '')
  // an en dash next to a number (or a long one squeezed between two) becomes a figure dash, which plainSpoken leaves alone and say.js knows
  .replace(/(?<=[\p{L}\d$£€₦¥₹%)]\s?)–(?=\s?[+-]?(?:[$£€₦¥₹]|[A-Z]{3,4} ?)?\s?\.?\d)/gu, '\u2012').replace(/(?<=[\d$£€₦¥₹%kKmMbBn])—(?=[$£€₦¥₹]?\d)/g, '\u2012')
  .replace(/(\d)\s?\*\s?(?=[$£€₦¥₹]?\.?\d)/g, '$1 times ')
  .replace(/[~∼](?=\s?[$£€₦¥₹]?\d)/g, 'about ').replace(/^([ \t]*(?:(?:[-*•]|\d+[.)])[ \t]+)?)>=[ \t]*/gm, '$1at least ').replace(/^([ \t]*(?:(?:[-*•]|\d+[.)])[ \t]+)?)>[ \t]*(?=[+-]?[$£€₦¥₹]?\.?\d)/gm, '$1more than ');
/**
 * Daniel, the backup: he speaks when his own voices can't, or with Natural Voice off. A downloaded voice like the others,
 * but the only one that may speak without being in use (King Anjy, 2026-12-30, in place of Windows' voice; R21-R14 stands
 * for all the rest). His choice of voice and its settings are never touched by it.
 */
export const DANIEL = 'kokoro-bm_daniel';
export const danielHere = () => device.here.some((v) => v.id === DANIEL);
let danielRest = 0;
const danielReady = () => danielHere() && Date.now() >= danielRest;
/** How names are said, as he wrote them in Me → Voices: one per line, "Anjy = AN-jee". */
export const NAMES_DEFAULT = 'Anjy = AN-jee';
export const saidNames = () => pref('voiceNames', NAMES_DEFAULT);
export function parseNames(text) {
  const out = {};
  for (const line of String(text || '').split('\n').slice(0, 200)) { const m = /^\s*([^=]{1,40}?)\s*=\s*(.{1,60}?)\s*$/.exec(line); if (m) out[m[1].toLowerCase()] = m[2]; }
  return out;
}
/**
 * Gets the voice that runs here ready while he's still talking or Atlas is thinking, so the answer starts sooner: the one
 * in use, or Daniel when he is the one who'll speak, or may have to (his own voice failed in the last ten minutes). Loaded,
 * a voice takes about half a gigabyte of memory; two minutes after it was last needed it's gone again (voices/index.js).
 */
export function warmUp() {
  const e = engine(); if (e === 'device') return void deviceAsk('warm', current('device').id).catch(() => {});
  if ((!e || Date.now() - failedAt < REST_MS) && danielReady()) deviceAsk('warm', DANIEL).catch(() => {});
}
let failedAt = 0;
/** His own natural voices that can speak right now, best first (none when Natural Voice is off). */
const ownEngines = () => (!pref('voiceNatural', true) ? [] : ENGINES.filter((e) => (e === 'atlas' ? local.ready : e !== 'device' && keyFor(e))));
/** Every voice that can speak right now: his own, and a downloaded one only while he uses it. */
export const engines = () => [...ownEngines(), ...(deviceReady() ? ['device'] : [])];
/** The chips under Voice Service: his own, and "On This PC" once he has used a downloaded voice. */
export const choices = () => [...ownEngines(), ...(deviceLast() ? ['device'] : [])];
/**
 * Which of his own voices speaks: Atlas Voice whenever it's running (unless the user picked another voice while it was
 * there), else the one chosen in Me → Voice if it can speak, else the best that can; null: Daniel, the backup.
 */
export function chooseEngine(have, pick, localOff) {
  if (have.includes('atlas') && (pick === 'atlas' || !localOff)) return 'atlas';
  return have.includes(pick) ? pick : have.find((e) => e !== 'atlas') || have[0] || null;
}
const ownEngine = () => chooseEngine(ownEngines(), pref('voiceEngine', ''), pref('voiceLocalOff', false));
export const engine = () => (deviceReady() ? 'device' : ownEngine());
export function setEngine(e) {
  if (e === 'device') { const v = deviceLast(); if (v) useDevice(v.id); return; }
  stopDevice(); setPref('voiceEngine', e); if (local.ready) setPref('voiceLocalOff', e !== 'atlas');
}
/** The Natural Voice switch. Off means Daniel, so a downloaded one in use stops too. */
export const naturalOn = () => pref('voiceNatural', true) || !!deviceInUse();
export function setNatural(on) { if (!on) stopDevice(); setPref('voiceNatural', !!on); }
/** The "AI system" finish on every spoken reply (on unless switched off). */
export const finishOn = () => pref('voiceFinish', true);
export const setFinish = (on) => setPref('voiceFinish', !!on);
/** Spoken replies may address the user as "sir" now and then. */
export const sir = () => pref('voiceSir', false);
export const setSir = (on) => setPref('voiceSir', !!on);
export const voices = (eng = engine()) => (eng === 'device' ? device.here.map((v) => ({ id: v.id, label: v.name, about: `${v.accent}, ${v.about.toLowerCase()}` })) : eng === 'atlas' ? LOCAL_VOICES : eng === 'openai' ? OPENAI_VOICES : eng === 'elevenlabs' ? ELEVEN_VOICES : GEMINI_VOICES);
export const current = (eng = engine()) => (eng === 'backup' ? { id: DANIEL, label: 'Daniel' } : eng === 'device' && (deviceInUse() || deviceLast()) ? voices(eng).find((v) => v.id === (deviceInUse() || deviceLast()).id) : null) || voices(eng).find((v) => v.id === pref('voice_' + (eng || 'gemini'), 'atlas')) || voices(eng)[0];
// busy: from the moment Atlas is asked to speak until it has finished or been hushed (so also while the voice is fetched)
export const state = { speaking: false, busy: false, lastSpoke: null, lastProblem: null, engines: {} };
const stamp = () => new Date().toTimeString().slice(0, 5);
/** show(line): tells the user (app.js: its toast). offer(): Daniel is needed for the first time and isn't here. */
export const notices = { show: null, offer: null };
const tell = (line) => { try { notices.show && notices.show(line); } catch {} };
let notedAt = 0;
/** Once every few hours: Daniel spoke instead of his own voice, and why. */
function noteFallback() {
  if (!naturalOn() || Date.now() - notedAt < 3 * 60 * 60_000) return;
  notedAt = Date.now();
  const msg = fallbackNote(state.lastProblem);
  console.warn('[AtlasVoice] Daniel spoke instead:', state.lastProblem || 'no natural voice'); tell(msg);
}
/** Mostly in letters no voice here can say (they speak English only): downloading Daniel wouldn't help. */
const foreign = (t) => { const all = t.match(/\p{L}/gu) || []; return all.length > 0 && all.filter((c) => !/\p{Script=Latin}/u.test(c)).length > all.length / 2; };
/** Nobody can say this: one plain line why, every time (the answer is on the screen), and the first time an offer of Daniel. [some]: part of it was said. */
function quiet(why, some, tried) {
  tell(quietNote(why, (tried && state.lastProblem) || '', some));
  if (why === 'missing' && !pref('danielOffered', false) && notices.offer) { setPref('danielOffered', true); try { notices.offer(); } catch {} }
}
export const speed = () => speedOf(pref('voiceSpeed', 'normal'));
export const setSpeed = (v) => { const sp = speedOf(v); setPref('voiceSpeed', sp); return sp; };

let audio = null, clipNow = null, gen = 0, deviceBusy = false;
const calls = new Set();   // speech requests still coming in: hush ends them
export function hush() {
  gen++; state.speaking = false; state.busy = false; rest();
  if (audio) { try { audio.pause(); } catch {} audio = null; }
  if (clipNow) { const c = clipNow; clipNow = null; c.stop(); }
  for (const id of calls) host.streamStop(id); calls.clear();
  if (deviceBusy) { deviceBusy = false; deviceAsk('stop').catch(() => {}); }
}

// ---- how long each part of the wait took (R34): numbers only, kept on this PC, never a word of what was said
/** When he stopped talking and when his words were written down; taken up by the reply that follows. */
let heardTimes = null;
const KEEP_TIMES = 20;
function keepTimes(t) { const { on, ...n } = t; setPref('voiceTimes', [...(Array.isArray(pref('voiceTimes', [])) ? pref('voiceTimes', []) : []), n].slice(-KEEP_TIMES)); }
export const lastTimes = () => (pref('voiceTimes', []) || []).slice(-1)[0] || null;

/** Voices that make speech right here: a piece costs nothing, so pieces are short. The others count every request. */
const HERE = new Set(['atlas', 'device', 'backup']), HERE_REST = 320;
const downloaded = (e) => e === 'device' || e === 'backup';
/** How a voice did lately: ms until a piece could start, and the characters it says in a second. */
const pastMs = new Map(), pastCps = new Map();
/** Voices that just failed in a way that won't pass in a moment (turned down, gone): they're asked last for a while. */
const resting = new Map(); const REST_MS = 10 * 60_000;
/** His own voice hasn't come after this long: Daniel gets ready, in case. */
const WARM_AFTER = 2500;
/** Services that wouldn't send speech in parts: asked for whole pieces. */
const wholeOnly = new Set();
const inParts = (e) => (e === 'elevenlabs' || e === 'gemini') && !wholeOnly.has(e) && !!(host && host.stream) && typeof AudioContext !== 'undefined' && rate(speed()) === 1;   // (another speed needs the player that keeps the pitch)

/**
 * Says [text]. A long reply is spoken in pieces (a short first one, so the voice starts quickly; the next is fetched
 * while it plays). If the voice fails part-way, the next one says the rest, Daniel last; what nobody can say is on the
 * screen, and a line says so.
 */
export function speak(text, onDone) { const t = speakLive(onDone); return t.end(text); }

/**
 * Says an answer while the AI is still writing it (R34; what may be said when: instep.js Script). text(so far) as the
 * words come; turn(text) when that was only the words before a tool call; again() when the service dropped out and the
 * words start over; end(text) with the finished reply; stop() for silence. shown(): what of it the screen may show now, in
 * step with the voice (null: all of it); open(): the screen needn't wait. [onDone]: once all of it has been said.
 */
export function speakLive(onDone, { spoken = false } = {}) {
  hush(); const mine = gen, eng = engine();
  const script = new Script({ clean: !eng || eng === 'device' ? (t) => plainSpoken(forEar(t)) : plainSpoken, again: !lastHeard.language || lastHeard.language === 'en' ? OVER : '' });
  // if a downloaded voice fails, his own voice is the first to take over; Daniel comes after all of his own
  const own = ownEngine(), order = [...new Set([eng, own, ...ownEngines()])].filter(Boolean); if (danielReady() && !(eng === 'device' && current(eng).id === DANIEL)) order.push('backup');
  const out = new Set();   // voices that failed in this reply
  let all = false, silent = '', made = 0, now = null, next = null, small = [], wake = null, timer = 0, broke = null, closed = false, toolTurn = false, afterTool = false, opened = 0;
  const times = { ...(spoken && heardTimes ? heardTimes : { end: Date.now() }), gap: 0, requests: 0, on: 0 }; heardTimes = null;
  const live = () => mine === gen;
  const nudge = () => { if (wake) { const w = wake; wake = null; w(); } ahead(); };

  /**
   * How long a piece may be: up to NATURAL_REST, to spare requests. But a voice that sends its sound only once all of it is
   * made must have it ready before the piece before it has played out, so there the pieces grow as they buy time.
   */
  function longest(e) {
    const p = pastMs.get(e); if (inParts(e)) return NATURAL_REST;
    if (!p || !p.chars) return NATURAL_FIRST;
    const left = now ? (now.sound && now.playing ? now.sound.left(now.text.length / (pastCps.get(e) || 14) * 1000) : now.text.length / (pastCps.get(e) || 14) * 1000) : 0;
    return Math.min(NATURAL_REST, Math.max(NATURAL_FIRST, Math.floor(0.8 * left / (p.ms / p.chars))));
  }
  /** The next piece of what can be said now, its sound already asked for; null when there is nothing yet. */
  function make() {
    if (silent) return null;
    if (!small.length) {
      // "Sure.": said in one breath with what follows, if that comes in a moment (a downloaded voice makes the next one while it says this: it needn't wait)
      if (!made && !toolTurn && script.left && script.opener && !downloaded(order.find((e) => !out.has(e)))) {
        if (!opened) { opened = Date.now(); setTimeout(nudge, OPENER_WAIT); }
        if (Date.now() - opened < OPENER_WAIT) return null;
      }
      const from = order.find((e) => !out.has(e)), local = HERE.has(from);
      const p = downloaded(from) ? script.take(1e9) : script.take(made ? (local ? HERE_REST : longest(from)) : NATURAL_FIRST, local ? HERE_REST : NATURAL_REST, !inParts(from));
      if (!p) return null;
      if (downloaded(from)) { p.cut = deviceAsk('parts', p.text).catch(() => null); deviceBusy = true; }
      small.push(p);
    }
    const p = small.shift(); if (!made++) times.sentence = Date.now();
    p.at = Date.now(); p.got = p.cut ? cutUp(p) : fetchPart(p);
    const slow = order.includes('backup') ? setTimeout(() => { if (live()) deviceAsk('warm', DANIEL).catch(() => {}); }, WARM_AFTER) : 0;
    p.got.then(() => { clearTimeout(slow); if (live()) ahead(); });
    return p;
  }
  /** A downloaded voice says in what small pieces it wants it (voices/say.js): the first of them now, the rest after it. */
  async function cutUp(p) {
    const parts = await p.cut; if (!live() || p.dropped) return { error: new Error('stopped') };
    if (parts && parts.length > 1) {
      let at = 0; const all = parts.map((t) => { const k = p.text.indexOf(t, at), a = k < 0 ? at : k; at = a + t.length; return { text: t, from: p.from + a, to: p.from + at }; });
      all[all.length - 1].to = p.to; Object.assign(p, all[0]); small.unshift(...all.slice(1));
    }
    return fetchPart(p);
  }
  // each piece from the chosen voice; if it fails, the next natural voice there's a key for says that piece
  async function fetchPart(p) {
    let error = null; const skip = broke; broke = null;
    const line = script.line, before = line.slice(Math.max(0, p.from - 600), p.from).trim(), after = line.slice(p.to, p.to + 600).trim();
    const rested = (e) => (resting.get(e) || 0) > Date.now();
    const his = order.filter((x) => x !== 'backup'), last = (x) => rested(x) || x === skip;   // (one that broke off a moment ago may still manage the rest, after the others)
    for (const e of [...his.filter((x) => !last(x)), ...his.filter(last), ...order.filter((x) => x === 'backup')]) {
      if (!live() || p.dropped) break;
      if (out.has(e)) continue;   // it failed in this reply: the others say the rest
      const t0 = Date.now(); if (!HERE.has(e)) times.requests++;
      try {
        const sound = await soundOf(e, p.text, before, after, script.ended && !script.left && !small.length, p);
        if (!live() || p.dropped) { sound.stop(); break; }
        pastMs.set(e, { ms: Date.now() - t0, chars: sound.whole ? p.text.length : 0 }); state.engines[e] = `worked ${stamp()}`; return { sound, used: e };
      } catch (err) {
        if (!live() || p.dropped) break; error = err;
        const english = /only speaks English/.test(err.message);
        if (downloaded(e)) { out.add(e); small = []; script.back(p.to); if (!english) { if (e === 'device') restDevice(); else danielRest = Date.now() + 5 * 60_000; } }
        else { failedAt = Date.now(); out.add(e); if (e !== 'elevenlabs' && [400, 404, 410].includes(err.code)) resting.set(e, Date.now() + REST_MS); }
        if (p === now && next) { script.back(next.from); next.dropped = true; if (next.stop) next.stop(); next.got.then((g) => { if (g.sound) g.sound.stop(); }); next = null; }   // the same voice says the rest, not one piece each
        if (!(english && e === 'backup')) state.lastProblem = `${engineName(e)}: ${err.message || String(err)}`; state.engines[e] = `failed ${stamp()}: ${err.message || String(err)}`;
        if (english) p.why = 'english'; else if (e === 'backup') p.why = p.why || 'failed';
      }
    }
    return { error: error || new Error('stopped'), why: p.why || (danielHere() ? 'failed' : foreign(p.text) ? 'english' : 'missing') };
  }
  /**
   * Asks for the next piece in time. With the whole answer known, or a voice that runs here, at once. Otherwise as late as
   * is safe: every request counts against a small limit, and waiting lets more of the answer into the piece.
   */
  function ahead() {
    clearTimeout(timer); if (!live() || next || !now || (!script.left && !small.length)) return;
    const e = now.used || order.find((x) => !out.has(x));
    if (script.ended || small.length || HERE.has(e) || script.left.length >= NATURAL_REST) { next = make(); return; }
    const total = now.text.length / (pastCps.get(e) || 14) * 1000, left = now.sound ? now.sound.left(total) : total;
    const p = pastMs.get(e), lead = p ? Math.min(8000, Math.max(1500, 500 + 1.5 * (p.chars ? p.ms * Math.min(NATURAL_REST, script.left.length) / p.chars : p.ms))) : 3000;
    if (left <= lead) next = make(); else timer = setTimeout(ahead, Math.max(20, left - lead));
  }
  /** Takes back what was handed over but isn't heard yet; answers how much was. */
  function drop() {
    const heard = now && now.playing ? now.to : now ? now.from : next ? next.from : small.length ? small[0].from : script.taken;
    for (const p of [next, now && !now.playing ? now : null]) if (p) { p.dropped = true; if (p.stop) p.stop(); p.got.then((g) => { if (g.sound) g.sound.stop(); }); }
    next = null; small = []; return heard;
  }
  // ---- the words on screen, in step with the voice: a little ahead of it, never behind
  const LEAD_CHARS = 6, LATE_MS = 2500; let raw = '', whole = null, open = false, most = 0;
  /** What of the answer may be on screen now, or null for all of it (nothing is being said, or the voice is late: then the words don't wait). */
  function shown() {
    const all = whole ?? raw;
    if (open || silent || !live() || (times.sentence && !times.sound && Date.now() - times.sentence > LATE_MS)) { open = true; return null; }
    if (now && now.playing && now.sound) {
      const total = Math.max(now.text.length / (pastCps.get(now.used) || 14) * 1000, 1), left = now.sound.left(total), full = now.sound.total ? now.sound.total() || total : total;
      most = Math.max(most, script.rawAt(Math.min(now.to, now.from + now.text.length * Math.min(1, Math.max(0, 1 - left / full)) + LEAD_CHARS)));
    }
    if (most >= all.length && whole != null) { open = true; return null; }
    if (!most) return '';
    const gap = all.slice(most).search(/\s|$/);   // whole words only
    return showable(all.slice(0, most + gap));
  }
  const finish = () => { if (!live()) return; all = !silent && !!times.sound; rest(); state.busy = false; state.speaking = false; if (times.sound) keepTimes(times); onDone && onDone(); };

  async function run() {
    for (;;) {
      if (!live()) return;
      if (silent) { if (closed) { quiet(silent, !!times.sound, order.length > 0); return finish(); } now = null; await new Promise((r) => { wake = r; }); continue; }
      const p = next || make(); next = null; now = p;
      if (!p) { if (script.ended) return finish(); await new Promise((r) => { wake = r; }); continue; }
      state.busy = true;
      const got = await p.got;
      if (!live()) { if (got.sound) got.sound.stop(); return; }
      if (p.dropped) continue;
      if (got.error) { silent = got.why; drop(); continue; }
      if (got.used === 'backup' && eng) noteFallback();
      const { used } = got; p.used = used; p.sound = got.sound;
      if (!times.on) { if (used === eng) state.lastProblem = null; state.lastSpoke = used === 'backup' ? 'Daniel, the backup voice' : `${current(used).label} (${engineName(used)})`; }
      p.playing = true; times.ready = times.ready || Date.now();
      const began = () => { if (!live()) return; const t = Date.now(); state.speaking = true; if (!times.sound) times.sound = t; else if (times.on) times.gap = Math.max(times.gap, t - times.on); };
      ahead();
      const r = await got.sound.play(began);
      if (!live()) return;
      state.speaking = false; times.on = Date.now() - (r.tail || 0); times.gap = Math.max(times.gap, r.gap || 0);
      if (r.cut && r.secs) {   // it broke off while speaking: another voice goes on from the sentence that was cut
        const done = Math.floor(r.secs * (pastCps.get(used) || 14) * 0.9); let at = 0; for (const s of sentences(p.text)) { const k = p.text.indexOf(s, at) + s.length; if (k > done) break; at = k; }
        state.lastProblem = `${engineName(used)}: it stopped in the middle`; state.engines[used] = `failed ${stamp()}: it stopped in the middle`;
        now = null; drop(); broke = used; script.back(p.from + at); continue;
      }
      if (!r.ok) { now = null; drop(); state.lastProblem = `${engineName(used)}: the audio couldn't be played`; out.add(used); if (order.every((e) => out.has(e))) silent = 'failed'; script.back(p.from); continue; }
      if (r.secs && p.text.length > 40) pastCps.set(used, p.text.length / r.secs);
    }
  }
  if (eng && inParts(eng)) warm();
  const running = run();
  return {
    text(t) { if (!live() || closed) return; if (!times.ai) times.ai = Date.now(); if (afterTool) { afterTool = false; if (times.on) times.on = Date.now(); } raw = t; script.feed(t);   // (waiting for a tool is no gap in the voice)
      nudge(); },
    turn(t) { if (!live() || closed) return; script.close(t); toolTurn = afterTool = true; raw = ''; most = 0; nudge(); },
    again() { if (!live() || closed) return; script.restart(drop()); raw = ''; most = 0; },
    shown, /** every piece of the finished reply was played to its end */ get saidAll() { return all; }, open: () => { open = true; }, thinking: () => { if (!times.think && !times.ai) times.think = Date.now(); }, trip: (t) => { times.trip = t; },
    end(text) { if (!live() || closed) return running; closed = true; if (!times.ai) times.ai = Date.now(); whole = String(text); if (!script.end(text)) { script.restart(drop()); script.end(text); most = 0; } nudge(); return running; },
    stop() { closed = true; if (live()) hush(); },
  };
}
const free = (clip) => { if (clip && clip.startsWith('blob:')) URL.revokeObjectURL(clip); };
/** Atlas Voice replies come out about 20% brisker than the designed voice (voice lab), so they play a touch slower. */
export const enginePace = (eng) => (eng === 'atlas' ? 0.86 : 1);
/** Plays one clip to its end: { ok, secs }. [began]: called when it can be heard. */
function play(clip, mine, eng, began = () => {}) {
  return new Promise((resolve) => {
    const a = new Audio(clip); audio = a;
    try { a.playbackRate = downloaded(eng) ? 1 : rate(speed()) * enginePace(eng); a.preservesPitch = true; } catch {}
    const end = (ok) => { free(clip); if (audio === a) audio = null; state.speaking = false; resolve({ ok, secs: a.duration > 0 && a.duration < 1e5 ? a.duration / (a.playbackRate || 1) : 0 }); };
    a.onended = () => end(true); a.onerror = () => end(false);
    a.onpause = () => { if (mine !== gen) end(true); };
    a.play().then(() => { if (mine === gen) { state.speaking = true; began(); } }, () => end(false));
  });
}
/** One piece from [eng], ready to play: { play(began), stop(), left(total ms) }. In parts where the service can, so it starts with the first of them. */
async function soundOf(eng, text, before, after, last, p = {}) {
  const mine = gen;
  if (inParts(eng)) {
    const c = new Clip({ rate: 24000, finish: finishOn() ? new FinishLive(24000, undefined, eng) : null });
    const v = current(eng), add = (b) => c.add(b), end = () => { if (add.stop) add.stop(); }; p.stop = end;   // taken back: its request ends too
    (eng === 'elevenlabs' ? elevenSpeech(text, before, after, add) : geminiSpeech(text, v, add)).then(() => c.end(), (e) => c.fail(e));
    try { await c.ready; } catch (e) { throw /^sent no audio/.test(e.message) ? new Error(`${engineName(eng)} sent no audio`) : e; }
    return { stop: () => { end(); c.stop(); }, left: (total) => 1000 * (c.over ? c.left : Math.max(c.left, total / 1000 - c.played)), total: () => (c.over ? c.secs * 1000 : 0),
      play: async (began) => { clipNow = c; c.onstart = began; const r = await c.play(); if (clipNow === c) clipNow = null; return { ...r, gap: Math.round(c.late * 1000) }; } };
  }
  const url = await speechClip(eng, text, before, last ? '' : after || ' ');
  return { whole: true, stop: () => free(url), play: (began) => play(url, mine, eng, began), left: (total) => (audio && audio.duration > 0 ? 1000 * (audio.duration - audio.currentTime) / (audio.playbackRate || 1) : total), total: () => (audio && audio.duration > 0 ? 1000 * audio.duration / (audio.playbackRate || 1) : 0) };
}

/** One piece of speech from [eng], finished, as a playable WAV clip. */
async function speechClip(eng, text, before, after) {
  const v = current(eng);
  const { pcm, rate: hz } = downloaded(eng) ? await deviceSpeech(text, v, !after) : eng === 'atlas' ? await localSpeech(text) : eng === 'elevenlabs' ? await elevenSpeech(text, before, after) : eng === 'openai' ? await openAiSpeech(text, v) : await geminiSpeech(text, v);
  if (!pcm || pcm.length < 200) throw new Error(`${engineName(eng)} sent no audio`);
  // a downloaded voice comes with its own pauses, so the finish may not add its tail between two pieces
  const sound = !finishOn() ? pcm : !downloaded(eng) ? applyPcm(pcm, hz) : after ? applyPcm(pcm, hz, LIGHT).subarray(0, pcm.length) : applyPcm(pcm, hz, LIGHT);
  return URL.createObjectURL(new Blob([wav(sound, hz)], { type: 'audio/wav' }));
}
/** A downloaded voice: 16-bit PCM from Atlas's voice process. The speed is made by the voice itself, which sounds better than stretching. */
async function deviceSpeech(text, v, last) {
  deviceBusy = true;
  const r = await deviceAsk('say', v.id, text, { last, rate: rate(speed()) * DEVICE_PACE, names: parseNames(saidNames()) });
  return { pcm: r.pcm instanceof Uint8Array ? r.pcm : new Uint8Array(r.pcm), rate: r.rate };
}
/** A touch slower than the model's own pace: calmer, and numbers are easier to follow. */
export const DEVICE_PACE = 0.95;
/** Atlas Voice on this laptop: 16-bit PCM straight from the local voice server (main process). */
export async function localSpeech(text) {
  const r = await host.atlasVoice.speak(text, lastHeard && lastHeard.language ? languageName(lastHeard.language) : 'English');
  return { pcm: r.pcm instanceof Uint8Array ? r.pcm : new Uint8Array(r.pcm), rate: r.rate };
}
/** Qwen3-TTS takes a language name; the ears give a code ("en", "fr" …). Unknown ones fall back to English. */
export function languageName(code) {
  const c = String(code || '').toLowerCase().trim().split(/[-_]/)[0];
  const names = { en: 'English', zh: 'Chinese', ja: 'Japanese', ko: 'Korean', de: 'German', fr: 'French', ru: 'Russian', pt: 'Portuguese', es: 'Spanish', it: 'Italian' };
  return names[c] || Object.values(names).find((n) => n.toLowerCase() === c) || 'English';
}
const bytesOf = (b64) => Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
/** ElevenLabs' errors come as {"detail": {"message": …}}. */
function elevenError(r, key) {
  let msg = ''; try { const o = JSON.parse(r.text || '{}'); msg = (o.detail && (o.detail.message || (Array.isArray(o.detail) && o.detail[0] && o.detail[0].msg))) || (typeof o.detail === 'string' ? o.detail : ''); } catch {}
  msg = mask(msg, [key]);
  const e = new Error(scrubKeys(`ElevenLabs ${r.status || r.error}${msg ? ': ' + String(msg).slice(0, 160) : ''}`)); e.code = r.status || 0; return e;
}
/** A speech request whose sound is read as it comes; hush ends it. Nothing for this long: the next voice takes over. */
const START_MS = 12_000, IDLE_MS = 8_000;
async function speechParts(url, opts, onPart, onPcm) {
  let id = null; onPcm.stop = () => { if (calls.has(id)) host.streamStop(id); };
  try { return await host.stream(url, { ...opts, timeout: START_MS, idle: IDLE_MS }, onPart, (n) => { id = n; calls.add(n); }); } finally { calls.delete(id); }
}
async function elevenPost(key, url, body, binary, onPart = null) {
  const opts = { method: 'POST', binary, headers: { 'xi-api-key': key, 'Content-Type': 'application/json' }, body: JSON.stringify(body) };
  const r = onPart ? await speechParts(url, opts, onPart, onPart) : await host.fetch(url, { ...opts, timeout: 90000 });
  if (!r.ok) { if (binary && !r.text && r.base64) try { r.text = atob(r.base64); } catch {} throw elevenError(r, key); }
  return r;
}
/** Atlas's designed voice on this key: made the first time (design → create), then remembered with the key it belongs to. */
async function elevenVoice(key) {
  const tag = await voiceKeyTag(key); const saved = String(pref('elevenVoice', '') || '').split('|');   // the key's fingerprint, never a piece of it
  if (saved.length === 2 && saved[0] === tag) { if (saved[1] === '-') throw Object.assign(new Error("ElevenLabs couldn't design Atlas's voice on this key."), { code: 403 }); if (saved[1]) return saved[1]; }
  try {
    const d = await elevenPost(key, `${ELEVEN}/text-to-voice/design?output_format=mp3_22050_32`, { voice_description: ELEVEN_DESIGN, model_id: 'eleven_ttv_v3', auto_generate_text: true, seed: ELEVEN_SEED });
    const gen = ((JSON.parse(d.text).previews || [])[0] || {}).generated_voice_id; if (!gen) throw new Error('ElevenLabs designed no voice.');
    const m = await elevenPost(key, `${ELEVEN}/text-to-voice`, { voice_name: 'Atlas', voice_description: ELEVEN_DESIGN, generated_voice_id: gen, labels: { made_by: 'Atlas' } });
    const id = JSON.parse(m.text).voice_id; if (!id) throw new Error('ElevenLabs saved no voice.');
    setPref('elevenVoice', `${tag}|${id}`); return id;
  } catch (e) {
    // turned down (not the key itself, not a limit, not the network): don't ask again on this key
    if (e.code >= 400 && e.code < 500 && ![401, 408, 409, 429].includes(e.code)) setPref('elevenVoice', `${tag}|-`);
    throw e;
  }
}
async function elevenSpeech(text, before, after, onPcm = null) {
  let key = keyFor('elevenlabs');
  for (let attempt = 0; ; attempt++) {
    try {
      const id = await elevenVoice(key);
      const body = { text, model_id: 'eleven_multilingual_v2', voice_settings: { stability: 0.55, similarity_boost: 0.8, style: 0, use_speaker_boost: true } };
      if (before) body.previous_text = before.slice(-600); if (after) body.next_text = after.slice(0, 600);
      let r;
      try { r = await elevenPost(key, `${ELEVEN}/text-to-speech/${id}/stream?output_format=pcm_24000`, body, true, onPcm); }
      catch (e) { if (e.code === 404) setPref('elevenVoice', ''); throw e; }   // the voice was removed: designed again next time
      return onPcm ? null : { pcm: bytesOf(r.base64), rate: 24000 };
    } catch (e) {
      // a key that's turned down or out of credit: the next key in the pool tries once
      const other = [401, 402, 403, 429].includes(e.code) && attempt === 0 ? poolKeys('elevenlabs').find((k) => !k.bad && k.key !== key)?.key : null;
      if (!other) throw e;
      key = other;
    }
  }
}

/** The `voice_…` id in a voice-design answer (it may come as "id" or as a resource name ending in it). */
export function voiceId(o) {
  let found = null;
  (function walk(x) {
    if (found || !x || typeof x !== 'object') return;
    if (Array.isArray(x)) { x.forEach(walk); return; }
    for (const k of ['id', 'name', 'voice']) { const v = x[k]; if (typeof v === 'string' && v.split('/').pop().startsWith('voice_')) { found = v.split('/').pop(); return; } }
    for (const [k, v] of Object.entries(x)) if (k !== 'sample_audio') walk(v);
  })(o);
  return found;
}
/**
 * Atlas's own voice, designed once on this Gemini key and remembered (Google keeps it a year after last use).
 * A refusal is remembered so it isn't asked again; a dropped connection or a busy server tries again next time.
 */
const TTS_MODEL = 'gemini-3.8-flash-tts';
const rev = () => voiceRev(ATLAS_DESIGN, TTS_MODEL);
const designKey = (tag) => 'atlasVoiceDesigned@' + tag;
/** Renames voices remembered before 0.12.1 by their key's fingerprint (retagVoices): run once the prefs are loaded. */
export async function retagCaches() {
  // a pool that couldn't be unlocked this run only looks empty: its voices are left for a later start (review R9)
  const pool = (id) => (secretUnreadable('keys.' + id) ? null : poolKeys(id).map((e) => e.key));
  const edits = await retagVoices(db.prefs, pool('gemini'), pool('elevenlabs'));
  for (const [k, v] of Object.entries(edits)) { if (v === null) delete db.prefs[k]; else db.prefs[k] = v; }
  if (Object.keys(edits).length) savePrefs();
}
async function designedVoice(key) {
  const tag = await voiceKeyTag(key), now = Date.now();
  const hit = voiceRead(pref(designKey(tag), ''), rev(), tag, now);
  if (hit.use) return hit.use;
  if (hit.refused) return null;
  const body = { store: true, voice: { model: TTS_MODEL, type: 'prompted', display_name: 'Atlas', gender: 'male', language_code: 'en-GB', prompted: { input: ATLAS_DESIGN } } };
  const r = await host.fetch('https://generativelanguage.googleapis.com/v1beta/voices', { method: 'POST', headers: { 'x-goog-api-key': key, 'Content-Type': 'application/json' }, body: JSON.stringify(body), timeout: 60000 });
  if (!r.ok) {
    state.engines['gemini-design'] = `Gemini voice design: ${r.status || r.error}`;
    // turned down: not again for a few hours (it used to be never again, so the voice could never change)
    if (r.status >= 400 && r.status < 500 && r.status !== 429 && r.status !== 408) setPref(designKey(tag), voiceEntry(rev(), tag, null, now));
    return null;
  }
  let id = null; try { id = voiceId(JSON.parse(r.text)); } catch {}
  setPref(designKey(tag), voiceEntry(rev(), tag, id, now));
  return id;
}
/** Gemini refused the voice itself (not the network, a busy server or a limit). */
export const refusedVoice = (status) => status >= 400 && status < 500 && status !== 429 && status !== 408;
async function geminiCall(key, text, voice, style, onPcm = null) {
  const body = { model: TTS_MODEL, input: [{ type: 'user_input', content: [{ type: 'text', text, annotations: [{ type: 'speech_metadata', style }] }] }],
    response_format: { type: 'audio' }, generation_config: { speech_config: [{ voice }] } };
  if (onPcm) {
    // "stream": true sends step.delta events with raw 16-bit sound at 24 kHz (Google's speech guide, December 2026)
    let error = null, any = false;
    const events = sse((o) => { if (!o) return; if (o.error) error = error || o.error; else if (o.event_type === 'step.delta' && o.delta && o.delta.type === 'audio' && o.delta.data) { const b = bytesOf(o.delta.data); any = true; onPcm(wavData(b).pcm); } });
    const r = await speechParts('https://generativelanguage.googleapis.com/v1beta/interactions', { method: 'POST', headers: { 'x-goog-api-key': key, 'Content-Type': 'application/json' }, body: JSON.stringify({ ...body, stream: true }) }, events.part, onPcm);
    events.end();
    return error ? { ok: false, status: errorCode(error), text: JSON.stringify({ error }), any } : { ...r, any };
  }
  return host.fetch('https://generativelanguage.googleapis.com/v1beta/interactions', { method: 'POST', headers: { 'x-goog-api-key': key, 'Content-Type': 'application/json' }, body: JSON.stringify(body), timeout: 60000 });
}
/** Keys resting from speech only (the speech model's limit is far smaller than chat's): key tail → until. */
const ttsRest = new Map();
/** Every Gemini key in the pool that isn't turned down, those not resting from speech first. */
export function ttsKeyOrder(all, rest, now) {
  const list = [...new Set(all.filter((e) => e && !e.bad).map((e) => e.key))];
  const resting = (k) => (rest.get(k.slice(-6)) || 0) > now;
  return [...list.filter((k) => !resting(k)), ...list.filter(resting)];
}
async function geminiSpeech(text, v, onPcm = null) {
  const order = ttsKeyOrder(poolKeys('gemini'), ttsRest, Date.now());
  if (!order.length) { const k = keyFor('gemini'); if (k) order.push(k); else throw new Error('no Gemini key'); }
  let last = null;
  for (const key of order) {
    try { return await geminiSpeechWith(key, text, v, onPcm); }
    catch (e) {
      last = e;
      if (!ttsKeyProblem(e.code) || e.heard) throw e;
      // a used-up limit or a turned-down key: this key rests from speech and the next key in the pool tries
      ttsRest.set(key.slice(-6), Date.now() + ttsRestMs(e.code, e.message, 0));
    }
  }
  throw last || new Error('Gemini voice');
}
async function geminiSpeechWith(key, text, v, onPcm = null) {
  const style = v.style + (pace(speed()) ? '; ' + pace(speed()) : '');
  // "Atlas": its own designed voice when it can be made, else Charon
  const designed = v.id === 'atlas' ? await designedVoice(key).catch(() => null) : null;
  let r = await geminiCall(key, text, designed || v.voice, style, onPcm);
  if (onPcm && !r.ok && !r.any && refusedVoice(r.status) && !ttsKeyProblem(r.status)) {
    // turned down: because of the parts, or because of the voice? Asked whole, the same voice answers that
    r = await geminiCall(key, text, designed || v.voice, style); if (r.ok) wholeOnly.add('gemini');
  }
  if (!r.ok && !r.any && designed && !ttsKeyProblem(r.status)) {
    // only Gemini turning the voice down (a 4xx other than 429/408) means it's gone; a dropped connection (status 0),
    // a busy server or a used-up limit says nothing about the voice, so it's kept for next time
    if (refusedVoice(r.status)) { const tag = await voiceKeyTag(key); setPref(designKey(tag), voiceEntry(rev(), tag, null, Date.now())); }
    r = await geminiCall(key, text, v.voice, style, onPcm);
  }
  if (!r.ok) {
    let msg = ''; try { msg = (JSON.parse(r.text || '{}').error || {}).message || ''; } catch {}
    throw Object.assign(new Error(scrubKeys(`Gemini voice: ${r.status || r.error}${msg ? ' ' + mask(msg, [key]).slice(0, 160) : ''}`)), { code: r.status || 0, heard: !!r.any });
  }
  if (r.streamed) return null;
  let best = null;
  (function walk(x) { if (Array.isArray(x)) x.forEach(walk); else if (x && typeof x === 'object') for (const [k, val] of Object.entries(x)) { if (k === 'data' && typeof val === 'string' && val.length > (best ? best.length : 200)) best = val; else walk(val); } })(JSON.parse(r.text));
  if (!best) throw new Error('Gemini sent no audio');
  const whole = wavData(bytesOf(best)); if (onPcm) onPcm(whole.pcm);
  return whole;
}
/** (rate, sound) of a WAV file's "data" chunk; anything that isn't one is raw 16-bit sound at 24 kHz (what Gemini sends). */
export function wavData(b) {
  const tag = (at, t) => at + 4 <= b.length && String.fromCharCode(b[at], b[at + 1], b[at + 2], b[at + 3]) === t;
  const le32 = (at) => (b[at] | (b[at + 1] << 8) | (b[at + 2] << 16) | (b[at + 3] << 24)) >>> 0;
  if (!(tag(0, 'RIFF') && tag(8, 'WAVE'))) return { pcm: b, rate: 24000 };
  let rate = 24000, at = 12;
  while (at + 8 <= b.length) {
    const len = le32(at + 4);
    if (tag(at, 'fmt ') && at + 16 <= b.length) rate = le32(at + 12);
    if (tag(at, 'data')) return { pcm: b.subarray(at + 8, Math.min(b.length, at + 8 + len)), rate };
    at += 8 + len + (len & 1);
  }
  return { pcm: new Uint8Array(0), rate };
}
export function wav(pcm, rate) {
  const h = new DataView(new ArrayBuffer(44)); const w = (o, s) => [...s].forEach((c, i) => h.setUint8(o + i, c.charCodeAt(0)));
  w(0, 'RIFF'); h.setUint32(4, 36 + pcm.length, true); w(8, 'WAVE'); w(12, 'fmt '); h.setUint32(16, 16, true); h.setUint16(20, 1, true); h.setUint16(22, 1, true);
  h.setUint32(24, rate, true); h.setUint32(28, rate * 2, true); h.setUint16(32, 2, true); h.setUint16(34, 16, true); w(36, 'data'); h.setUint32(40, pcm.length, true);
  const out = new Uint8Array(44 + pcm.length); out.set(new Uint8Array(h.buffer)); out.set(pcm, 44); return out;
}
async function openAiSpeech(text, v) {
  const r = await host.fetch('https://api.openai.com/v1/audio/speech', { method: 'POST', binary: true, headers: { Authorization: 'Bearer ' + keyFor('openai'), 'Content-Type': 'application/json' },
    body: JSON.stringify({ model: 'gpt-4o-mini-tts', input: text, voice: v.voice, instructions: v.style + ' Natural, never robotic.' + (pace(speed()) ? ' Pace: ' + pace(speed()) + '.' : ''), response_format: 'pcm' }), timeout: 12000 + 40 * text.length });
  if (!r.ok) throw Object.assign(new Error(`OpenAI voice: ${r.status || r.error}`), { code: r.status || 0 });
  return { pcm: bytesOf(r.base64), rate: 24000 };   // raw 24 kHz 16-bit mono
}

// ------------------------------------------------------------------ listening

const RATE = 16000, FRAME = RATE * 20 / 1000;
/** Atlas Hearing on this laptop's graphics card (atlashear.js): kept fresh here so listening never waits to find out. */
export const localEars = { ready: false, status: null, restUntil: 0 };
const earsNow = (st) => { localEars.status = st || null; localEars.ready = !!(st && st.ready); };
export async function refreshEars() { try { earsNow(host.atlasHear ? await host.atlasHear.status() : null); } catch { localEars.ready = false; } return localEars; }
if (host && host.atlasHear) { refreshEars(); const t = setInterval(refreshEars, 15_000); if (t && t.unref) t.unref(); try { host.on('hear-local', earsNow); } catch {} }
export const localEarsOn = () => pref('hearLocal', true);
export const setLocalEars = (on) => setPref('hearLocal', !!on);
/** Loads the model when Atlas starts, unless he switched it off (then the graphics card stays free). Called once his settings are read. */
export async function startEars() { if (host.atlasHear && localEarsOn()) { try { earsNow(await host.atlasHear.start()); } catch {} } }
/** He also speaks Yoruba, Hausa or Igbo, which the laptop's model doesn't know and can't tell apart: with the language on Any, the cloud hears him. */
export const alsoSpeaks = () => pref('hearAlso', false);
export const setAlsoSpeaks = (on) => setPref('hearAlso', !!on);
/** Does the laptop's model know [lang]? (Hausa, Yoruba and Igbo it doesn't: they go to the cloud.) '' (any) is left to the model. */
export const laptopKnows = (lang, known) => { const l = String(lang || '').toLowerCase().split(/[-_]/)[0]; return !l || l === 'auto' || (known || []).includes(l); };
const cloudEars = () => ['groq', 'openai', 'gemini'].map((id) => [id, readyKey(id)]).filter(([, k]) => k && k !== 'local');
/** What can write down what's said, in order: this laptop first (King Anjy, 2026-12-24), then the cloud models there are keys for: [id, key]. */
const ears = () => {
  const cloud = cloudEars();
  const here = localEars.ready && localEarsOn() && !(alsoSpeaks() && !language() && cloud.length) && laptopKnows(language(), (localEars.status || {}).languages) && (Date.now() >= localEars.restUntil || !cloud.length);
  return here ? [['laptop', null], ...cloud] : cloud;
};
/** Who hears right now, for Me → Voice. */
export const hearingBy = () => ears().map(([id]) => ({ laptop: 'this laptop', groq: 'Groq', openai: 'OpenAI', gemini: 'Gemini' }[id]));
/**
 * One piece written down on this laptop. A failure rests it for two minutes, so the next sentences don't each wait for it. Busy is no failure: it is
 * asked again until it has time (his phone's recordings are written down here too), rather than sending what he said to the cloud (FAST-R3).
 */
const BUSY_MS = 250, BUSY_TRIES = 60;
async function transcribeLaptop(b64, h, go = () => true) {
  let r = null;
  for (let i = 0; ; i++) {
    r = await host.atlasHear.hear(b64, h, language() || 'auto');
    if (i >= 0) break;
    await new Promise((ok) => setTimeout(ok, BUSY_MS)); if (!go()) throw new Error('Cancelled.');
  }
  if (!r || !r.ok) {
    if (!(r && (r.unsupported || r.loading))) localEars.restUntil = Date.now() + 120_000;
    throw Object.assign(new Error(`Couldn't make out the words on this laptop (${(r && r.error) || 'no answer'}).`), { passing: !cloudEars().length });
  }
  const trust = laptopTrust(r);
  return { text: r.text.trim(), language: r.language, unsure: trust === UNSURE, trust };
}
/**
 * His words so far, in a silence (R42): only to see whether his question is whole. Never more than one unfinished, whatever he does meanwhile; the
 * server lets it use the card only while nothing else needs it; and a failure changes nothing: no rest, no other service, no words (FAST-R3).
 */
let peeking = false;
async function wordsSoFar(b64, h) {
  if (peeking) return '';
  peeking = true;
  try { const r = await host.atlasHear.hear(b64, h, language() || 'auto', true); return r && r.ok && laptopTrust(r) !== UNSURE ? String(r.text || '').trim() : ''; }
  catch { return ''; } finally { peeking = false; }
}
// how this person talks, learned as they do (the same rules as the phone): their pace, how loud, words to expect
export const talkPace = () => Pace.parse(pref('hearPace', ''));
export const patient = () => pref('hearPatient', false);
export const setPatient = (on) => setPref('hearPatient', !!on);
export const endSilenceMs = () => talkPace().endSilenceMs(patient());
export const taughtWords = () => (Array.isArray(pref('hearWords', [])) ? pref('hearWords', []) : []);
export const setTaughtWords = (ws) => setPref('hearWords', [...new Map(ws.map((w) => String(w).trim()).filter(Boolean).map((w) => [w.toLowerCase(), w])).values()].slice(0, 60));
const voiceLevel = () => { const [l, n] = String(pref('hearLevel', '') || '').split(',').map(Number); return n >= 3 ? l : null; };
function learn(ep) {
  if (ep.pauses.length) setPref('hearPace', talkPace().learn(ep.pauses).save());
  if (ep.voiceLevel > 0) { const [l = 0, n = 0] = String(pref('hearLevel', '') || '').split(',').map(Number); setPref('hearLevel', `${l + (ep.voiceLevel - l) / (Math.min(n || 0, 20) + 1)},${(n || 0) + 1}`); }
}
/** What the last thing heard was like: its language, whether the speech model was unsure (Atlas's instructions take these in), and how far to trust it (hearsure.js). */
export const lastHeard = { language: null, unsure: false, at: 0, text: null, trust: UNSURE };
const note = (text, got, trust) => Object.assign(lastHeard, { text, trust, language: got.language || (language().slice(0, 2).toLowerCase() || null), unsure: got.unsure || trust === UNSURE, at: Date.now() });
/** How far a spoken message can be trusted: only the words just heard have a trust of their own; anything else is unsure. */
export const trustFor = (text, now = Date.now()) => (lastHeard.text != null && String(text || '').trim() === lastHeard.text.trim() && now - lastHeard.at < 60000 ? lastHeard.trust : UNSURE);

/** Names and words Atlas should expect to hear, so they're spelled right. */
export function hint() {
  const words = new Set(['Atlas']);
  try {
    const name = (db.state.settings.name || '').trim(); if (name) words.add(name);
    taughtWords().forEach((w) => words.add(w));
    [...db.state.memories.slice(-40).map((m) => m.text), ...db.state.tasks.slice(-40).map((t) => t.title)].forEach((t) => names(t).forEach((w) => words.add(w)));
  } catch {}
  let out = ''; for (const w of words) { if (out.length + w.length + 2 > 500) break; out += (out ? ', ' : '') + w; } return out;
}

/**
 * Listens until you stop talking (or [stop]() is called), up to ten minutes. Calls onLevel(0..1) as you speak,
 * onCue(line) when the line to show changes (hearlong.js; the first once sound really comes in) and onState('writing', line)
 * while a speech model writes it down, then resolves to the words heard ('' for silence, or after [cancel]()). Throws with a
 * sentence for the user when it can't; if it was the writing down that failed, the recording is kept (hearkept.js).
 * [byItself]: Atlas opened the microphone, not him (hearlong.js easyPause).
 */
export function listen({ onLevel = () => {}, onState = () => {}, onCue = () => {}, maxMs = LONGEST_MS, byItself = false } = {}) {
  warmUp(); prepare();   // the voice, the line to the AI, and what it needs to know, while he speaks (R42)
  // stopped before the microphone was even ready (Cancel straight away): don't start recording at all
  let stopped = false, cancelled = false;
  let stopFn = () => { stopped = true; };
  const done = (async () => {
    if (!ears().length) throw new Error('To hear you, Atlas needs a Groq, Gemini or OpenAI key (Me → Brain), or its own hearing on this laptop (Me → Voice).');
    let stream;
    try { stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true, channelCount: 1 } }); }
    catch (e) {
      // the truth for each: none plugged in, another app holding it, or Windows (or Atlas's setting) blocking it
      const n = e && e.name;
      if (n === 'NotFoundError' || n === 'OverconstrainedError') throw new Error('Atlas found no microphone on this PC. Plug one in (or turn it on), then try again.');
      if (n === 'NotReadableError' || n === 'AbortError') throw new Error("The microphone is busy: another app may be using it. Close that app's call or recording, then try again.");
      throw new Error("Atlas can't use the microphone. Check Windows Settings → Privacy → Microphone.");
    }
    if (stopped) { stream.getTracks().forEach((t) => t.stop()); return ''; }
    let ctx = null; const ep = new Endpointer({ maxMs, byItself, endSilenceMs: endSilenceMs(), minVoice: minVoiceFor(voiceLevel()) }); const pcm = [], loud = []; let verdict = 'going'; let shownCue = null;
    // >>> has he plainly finished? (R42) In a silence this laptop's own hearing writes down what he said so far: nothing leaves it, and if it can't, the wait is simply the usual one. A whole question ends
    // the wait sooner (fast.rs silence: never when something waits for his OK, never a request). Those words are only used for that: what counts is
    // written down afresh at the end, from all of the recording, so something said softly in the pause isn't lost.
    let peek = null, peeks = 0;
    const sooner = (e, all, l) => {
      if (e.quietMs < 300 || !e.speaking) { peek = null; return false; }
      if (e.quietMs < 300 + FRAME_MS) prepare();   // (in a long talk the line opened at its start may be closed by now; at most once in half a minute)
      if (!peek && !peeking && peeks < 4 && e.speechMs >= 700 && e.quietMs < 900 && all.length * FRAME_MS < 20000 && !byItself && !patient() && (ears()[0] || [])[0] === 'laptop' && !aware.pending().length) {
        const mine = peek = { text: '' }; peeks++;
        transcribeLaptop(wavBase64(all.slice(Math.max(0, e.startFrame - 15))), hint()).then((t) => { if (t && !t.unsure) mine.text = t.text || ''; }, () => {});
      }
      if (!peek || !peek.text) return false;
      const p = talkPace(); return e.quietMs >= silence({ text: peek.text, need: e.needMs, p90: p.p90, n: p.n, pending: aware.pending().length > 0, patient: patient(), byItself });
    };
    // <<<
    try {
      ctx = new AudioContext({ sampleRate: RATE });
      const src = ctx.createMediaStreamSource(stream);
      const tap = ctx.createScriptProcessor(1024, 1, 1); const mute = ctx.createGain(); mute.gain.value = 0;
      src.connect(tap); tap.connect(mute); mute.connect(ctx.destination);
      let carry = new Float32Array(0), shown = 0;
      await new Promise((resolve) => {
        stopFn = () => { stopped = true; resolve(); };
        tap.onaudioprocess = (e) => {
          if (stopped || verdict !== 'going') return;
          const inp = e.inputBuffer.getChannelData(0);
          const all = new Float32Array(carry.length + inp.length); all.set(carry); all.set(inp, carry.length);
          let o = 0;
          for (; o + FRAME <= all.length && verdict === 'going'; o += FRAME) {
            const f = all.subarray(o, o + FRAME); let sum = 0; for (const v of f) sum += v * v; const rms = Math.sqrt(sum / FRAME);
            pcm.push(pcm16(f)); verdict = ep.feed(rms); loud.push(ep.loud); if (verdict === 'going' && sooner(ep, pcm, loud)) verdict = 'done';
            shown += (Math.min(1, rms * 9) - shown) * 0.5;
          }
          const c = cue(pcm.length * FRAME_MS, ep.pausing, byItself); if (verdict === 'going' && c !== shownCue) { shownCue = c; onCue(c); }   // "Listening…" with the first sound that arrives, never before; "Still listening…" in a long pause or a long talk
          carry = all.slice(o); onLevel(shown);
          if (verdict !== 'going') resolve();
        };
      });
    } finally { stream.getTracks().forEach((t) => t.stop()); try { ctx && ctx.close(); } catch {} onLevel(0); }
    if (cancelled || verdict === 'nothing' || ep.speechMs < 150) return '';
    const closed = Date.now(), quiet = closed - (ep.quietMs || 0);
    // only the part with the voice in it (and a little either side) is sent
    const from = Math.max(0, ep.startFrame - 15);
    onState('writing', ep.full ? FULL : null);
    const rec = { pcm: pcm.slice(from), loud: loud.slice(from), speechMs: ep.speechMs };
    let got;
    for (let i = 0; ; i++) {
      try { got = await writeDown(rec, () => !cancelled); break; }
      catch (e) {
        if (cancelled) return '';
        if (e.passing && i < RETRY_MS.length) { onState('writing', AGAIN); await new Promise((r) => setTimeout(r, RETRY_MS[i])); if (cancelled) return ''; continue; }
        KEPT.keep(rec, rec.pcm.length * FRAME_MS / 1000);
        throw new Error(`${e.message} I kept the recording, so you needn't say it again.`);
      }
    }
    if (cancelled) return '';
    if (got.text) { learn(ep); note(got.text, got, got.trust); heardTimes = { end: quiet, closed, words: Date.now() }; }
    return got.text;
  })();
  return { done, stop: () => stopFn(), cancel: () => { cancelled = true; stopFn(); }, get cancelled() { return cancelled; } };
}
/** A service that couldn't be reached or was busy is asked again after these waits, before the recording is kept. */
const RETRY_MS = [2000, 5000];

/** A kept recording written down now; only the pieces still missing are sent. Its words count as unsure (hearsure.js late). */
export async function retryKept(id) {
  const rec = KEPT.get(id); if (!rec) throw new Error('That recording is gone.');
  const got = late(await writeDown(rec));
  KEPT.drop(id);
  if (got.text) note(got.text, got, got.trust);
  return got.text;
}

/**
 * A recording's words, piece by piece when it's long (hearlong.js): { text, language, unsure, trust }. What each piece
 * said stays with the recording ([rec].done), so trying again sends only the pieces still missing. [go]: false once he
 * has pressed Cancel; it's asked before anything is sent.
 */
async function writeDown(rec, go = () => true) {
  const { pcm, loud, speechMs } = rec, done = (rec.done = rec.done || {});
  const h = hint(), parts = [], heard = [];
  for (const p of pieces(loud)) {
    const t = done[p.from] || (done[p.from] = await writePiece(wavBase64(pcm.slice(p.from, p.to)), h, go));
    heard.push(t); parts.push({ text: fixHeard(t.text, voicedMs(loud, p), h, t.trust), voiced: p.voiced });
  }
  const { text, doubt } = joinAll(parts);
  const trust = whole(heard.map((t) => t.trust), doubt, speechMs);
  return { text: fixHeard(text, speechMs, h, trust), language: (heard.find((t) => t.language) || {}).language || null, unsure: doubt || heard.some((t) => t.unsure), trust };
}
/** The first speech model that manages it; when this laptop or Whisper is unsure, the next one listens too and the sure one is kept. */
async function writePiece(b64, h, go) {
  let last = null, unsure = null, from = null;
  for (const [id, key] of ears()) {
    if (!go()) throw new Error('Cancelled.');
    try {
      const t = id === 'laptop' ? await transcribeLaptop(b64, h, go) : id === 'gemini' ? await transcribeGemini(key, b64, h) : heardFrom(await transcribeWhisper(id, key, b64, h, go));
      if (unsure && t.text && !(t.unsure && id !== 'openai')) return settle(unsure, t);
      if (unsure && from !== 'laptop') return unsure;
      if (unsure) {   // this laptop wasn't sure
        if (refused(unsure.text)) return unsure;   // a no is never lost
        if (refused(t.text)) return { ...t, unsure: true, trust: UNSURE };   // nor one only the second heard
        if (!t.text) return t;   // the second heard nobody: the first wrote words for a noise
        if (id === 'groq') { unsure = t; from = id; }   // neither is sure: the next one listens too
        continue;
      }
      if (!t.text || !t.unsure || (id !== 'groq' && id !== 'laptop')) return t;
      unsure = t; from = id;
    } catch (e) { if (last && last.passing) continue; last = e instanceof SyntaxError ? new Error("Couldn't make out the words (the speech service sent back something unreadable).") : e; }   // an HTML error page, not a parser's message
  }
  if (unsure) return unsure;
  throw last || new Error("Couldn't make out the words.");
}
/** An error from a service; [passing]: it may work in a moment (not reached, busy, its own fault). */
const failed = (name, r) => Object.assign(new Error(`Couldn't make out the words (${name} ${r.status || r.error}).`), { passing: !r.status || r.status === 408 || r.status === 429 || r.status >= 500 });

const pcm16 = (f) => { const out = new Int16Array(f.length); for (let i = 0; i < f.length; i++) out[i] = Math.max(-1, Math.min(1, f[i])) * 32767; return out; };
function wavBase64(frames) {
  const bytes = new Uint8Array(frames.length * FRAME * 2); const dv = new DataView(bytes.buffer); let o = 0;
  for (const f of frames) for (const v of f) { dv.setInt16(o, v, true); o += 2; }
  const w = wav(bytes, RATE); let bin = '';
  for (let i = 0; i < w.length; i += 0x8000) bin += String.fromCharCode.apply(null, w.subarray(i, i + 0x8000));
  return btoa(bin);
}

async function transcribeGemini(key, b64, h) {
  const model = modelOf(byId('gemini'));
  const ask = 'Write down exactly what is said in this recording, in the language spoken. Output only the words: no quotes, no notes, no timestamps. If nobody speaks, output nothing at all.' + (h ? ` Names that may come up: ${h}.` : '');
  const r = await host.fetch(`https://generativelanguage.googleapis.com/v1beta/models/${model}:generateContent`, { method: 'POST', headers: { 'x-goog-api-key': key, 'Content-Type': 'application/json' }, timeout: 45000,
    body: JSON.stringify({ contents: [{ role: 'user', parts: [{ text: ask }, { inline_data: { mime_type: 'audio/wav', data: b64 } }] }],
      generationConfig: { temperature: 0, ...(model.startsWith('gemini-3') ? { thinkingConfig: { thinkingLevel: 'low' } } : {}) } }) });
  if (!r.ok) throw failed('Gemini', r);
  const c = (JSON.parse(r.text).candidates || [])[0];
  const trust = geminiTrust(c);
  return { text: ((c && c.content && c.content.parts) || []).map((p) => (p.thought ? '' : p.text || '')).join('').trim(), language: null, unsure: trust === UNSURE, trust };
}
/** The OpenAI-style transcription endpoint (Groq's Whisper, OpenAI). */
/** The language you speak ("en", "en-GB", "fr"…), or '' to let the speech model work it out. */
export const language = () => { const l = String(pref('hearLang', '') || '').trim(); return /^auto$/i.test(l) ? '' : l; };
export const setLanguage = (v) => setPref('hearLang', String(v || '').trim());
export const LANGUAGES = [['auto', 'Any'], ['en', 'English'], ['en-GB', 'English (UK)'], ['en-NG', 'English (Nigeria)'], ['fr', 'French'], ['es', 'Spanish'], ['pt', 'Portuguese'], ['ar', 'Arabic'], ['ha', 'Hausa'], ['yo', 'Yoruba'], ['ig', 'Igbo']];
/** Speech models take the two-letter code only. */
const whisperLang = () => { const l = language().slice(0, 2).toLowerCase(); return /^[a-z]{2}$/.test(l) ? l : ''; };

// OpenAI's newest speech model takes the expected names as keywords and the language as a list; older ones follow.
// A model OpenAI turns down is skipped from then on (until Atlas restarts).
const OPENAI_EARS = ['gpt-transcribe', 'gpt-4o-mini-transcribe', 'whisper-1'];
let openAiSkip = 0, openAiScores = true;
/** The form for one transcription request (exported for the tests). */
export function transcribeForm(model, h, lang, file, scores = true) {
  const newer = model === 'gpt-transcribe';
  const f = { model, response_format: model.startsWith('whisper') ? 'verbose_json' : 'json', ...(newer ? {} : { temperature: '0' }), ...(h ? { prompt: h } : {}) };
  if (newer) {
    const kw = h ? h.split(', ').map((w) => w.trim()).filter(Boolean).slice(0, 30) : [];
    if (kw.length) f['keywords[]'] = kw;
    if (lang) f['languages[]'] = [lang];
  } else if (lang) f.language = lang;
  if (scores && !model.startsWith('whisper')) f['include[]'] = ['logprobs'];   // how sure it was of each word (Whisper's own scores come with verbose_json)
  f.file = file;
  return f;
}
async function transcribeWhisper(id, key, b64, h, go = () => true) {
  const groq = id === 'groq';
  const url = groq ? 'https://api.groq.com/openai/v1/audio/transcriptions' : 'https://api.openai.com/v1/audio/transcriptions';
  const call = (model, scores = true) => { if (!go()) throw new Error('Cancelled.'); return host.fetch(url, { method: 'POST', headers: { Authorization: 'Bearer ' + key }, timeout: 30000,
    form: transcribeForm(model, h, whisperLang(), { base64: b64, type: 'audio/wav', name: 'speech.wav' }, scores) }); };
  let r;
  if (groq) r = await call('whisper-large-v3');   // the full model: 10.3% word error rate against turbo's 12% (Groq's figures)
  else {
    for (let i = Math.min(openAiSkip, OPENAI_EARS.length - 1); ; i++) {
      r = await call(OPENAI_EARS[i], openAiScores);
      if (r.status === 400 && openAiScores) { const plain = await call(OPENAI_EARS[i], false); if (plain.ok) openAiScores = false; r = plain; }   // an account that can't have the scores still gets the words
      if (r.ok || !(r.status === 404 || r.status === 400) || i >= OPENAI_EARS.length - 1) break;
      openAiSkip = i + 1;
    }
  }
  if (!r.ok) throw failed(groq ? 'Groq' : 'OpenAI', r);
  return r.text;   // the whole answer: heardFrom reads the words, the language and how sure it was
}

/** Plays a voice right away (Me → Voice → Hear It). */
/**
 * Me → Voice → Test Each Voice: each natural voice says a line in turn (or says exactly why it can't), then Daniel, the
 * backup. Resolves to one line per voice: the way to see, in seconds, which voice really speaks.
 */
export async function testAll() {
  hush(); const mine = gen; state.busy = true;
  const lines = [];
  for (const e of [...ENGINES, 'backup']) {
    if (mine !== gen) break;
    const missing = e === 'backup' ? (danielHere() ? null : 'not downloaded, so Atlas has no backup voice (Download is just above)') : e === 'atlas' ? (local.ready ? null : 'not set up or not running (Set Up below)') : e === 'device' ? (deviceInUse() ? null : 'no downloaded voice in use (Me → Voices)') : (poolKeys(e).some((k) => !k.bad) ? null : 'no key added');
    if (missing) { lines.push(`${engineName(e)}: ${missing}`); continue; }
    try {
      const clip = await speechClip(e, `This is ${engineName(e)}, speaking for Atlas.`);
      state.engines[e] = `worked ${stamp()}`;
      const { ok } = await play(clip, mine, e);
      lines.push(`${engineName(e)}: ${ok ? 'works ✓ (' + current(e).label + ')' : "made the audio but it couldn't be played"}`);
    } catch (err) {
      const m = err.message || String(err); state.engines[e] = `failed ${stamp()}: ${m}`; state.lastProblem = `${engineName(e)}: ${m}`;
      lines.push(`${engineName(e)}: failed — ${m}`);
    }
  }
  if (!pref('voiceNatural', true)) lines.push('Natural Voice is off, so Daniel speaks every reply.');
  if (mine === gen) { state.busy = false; state.speaking = false; }
  return lines.join('\n');
}
export function preview(eng, id) { setPref('voice_' + eng, id); speak("Good day. I'm Atlas. This is how I sound. What can I do for you?"); }
