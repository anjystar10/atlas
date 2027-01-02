// Speaks the R37 lines in one version and times it. Each version runs in a process of its own, so its memory can be measured.
//   node gen.mjs <voice files> <out dir> <version name> '<settings as JSON>' [phone.json]
// "pc" is Atlas's own code, unchanged (desktop/voices, renderer/finish.js); "phone" takes its sounds from the phone's own Kotlin.
import fs from 'node:fs'; import path from 'node:path'; import { createRequire } from 'node:module';
import { applyPcm, LIGHT, DEFAULT } from '../../desktop/renderer/finish.js';
import { plainSpoken } from '../../desktop/renderer/plain.js';
const require = createRequire(import.meta.url), root = new URL('../../', import.meta.url);
const [, , files, out, name, settings, phoneFile] = process.argv, o = JSON.parse(settings), dir = path.resolve(files);
const { toWords, pieces } = require(new URL('desktop/voices/say.js', root).pathname.replace(/^\/(\w:)/, '$1'));
const g2p = require(new URL('desktop/voices/g2p.js', root).pathname.replace(/^\/(\w:)/, '$1')), engine = require(new URL('desktop/voices/engine.js', root).pathname.replace(/^\/(\w:)/, '$1'));
const lines = JSON.parse(fs.readFileSync(new URL('lines.json', import.meta.url), 'utf8')), RATE = 24000;
fs.mkdirSync(out, { recursive: true });
const read = (f) => fs.readFileSync(path.join(dir, f));
const sounds = g2p.create({ gold: JSON.parse(read('gb_gold.json')), silver: JSON.parse(read('gb_silver.json')), oov: read('oov_gb.safetensors'), british: true });
const vocab = JSON.parse(read('tokenizer.json')).model.vocab, style = new Float32Array(new Uint8Array(read('bm_fable.bin')).buffer);

// ---- the model with its pitch dial (patch.py)
class Tensor { constructor(type, data, dims) { this.type = type; this.data = data; this.dims = dims; this.location = 'cpu'; } get size() { return this.data.length; } }
let session = null, plain = null; const t0 = Date.now();
if (o.how === 'pc') plain = engine.kokoro({ engineDir: dir, modelDir: dir, voiceFile: path.join(dir, 'bm_fable.bin'), threads: 4 });
else {
  const ort = require(path.join(dir, 'onnxruntime_binding.node')); ort.initOrtOnce(3, Tensor, false); session = new ort.InferenceSession();
  session.loadModel(path.join(dir, o.model), { executionProviders: ['cpu'], intraOpNumThreads: 4, interOpNumThreads: 1, graphOptimizationLevel: 'all', enableCpuMemArena: true, enableMemPattern: true });
}
const loadMs = Date.now() - t0;
const middle = new Float32Array(256); for (let r = 0; r < 510; r++) for (let i = 0; i < 256; i++) middle[i] += style[r * 256 + i] / 510;
const f0s = [];
/** One piece of sounds → samples. row: which length's style; push: how far the manner half of it is taken from the voice's average. */
function run(ps, { speed = 1, range = 1, shift = 1, row = null, push = 1, tone = null, keep = null, pace = null }) {
  const kept = [...ps].map((c, i) => [vocab[c], i]).filter(([v]) => v !== undefined), ids = kept.map(([v]) => v), at = Math.min(509, row ?? ids.length - 1) * 256, st = style.slice(at, at + 256);
  for (let i = 128; i < 256; i++) st[i] = middle[i] + (st[i] - middle[i]) * push;
  const each = (a, none) => new Tensor('float32', Float32Array.from([none, ...kept.map(([, i]) => (a ? a[i] : none)), none]), [1, ids.length + 2]);
  const f = (x) => new Tensor('float32', Float32Array.of(x), [1]);
  const r = session.run({ input_ids: new Tensor('int64', BigInt64Array.from([0, ...ids, 0].map(BigInt)), [1, ids.length + 2]), style: new Tensor('float32', st, [1, 256]), speed: f(speed), f0_middle: f(o.middle || 115), f0_range: f(range), f0_shift: f(shift), f0_tone: each(tone, 0), f0_keep: each(keep, 1), pace: each(pace, 1) }, { waveform: null, '/encoder/F0_proj/Conv_output_0': null }, {});
  f0s.push([...r['/encoder/F0_proj/Conv_output_0'].data].map((v) => Math.round(v * 10) / 10)); return r.waveform.data;
}

// ---- B and C: what a line means, by plain rules, and the tune a British speaker would give it
const SAD = /\b(sorry|unfortunately|sadly|afraid|bad news|cancelled|failed|lost|died)\b/i, GLAD = /\b(great|good|wonderful|fantastic) news\b|\bcongratulations\b|\bwell done\b|!/i;
const YESNO = /^(?:so,? |and |but )?(?:is|are|am|was|were|do|does|did|can|could|shall|should|will|would|may|might|have|has|had|isn't|aren't|don't|doesn't|didn't|can't|won't)\b[^?]*\?["')”’]*$/i;
const mood = (t) => (SAD.test(t) ? 'sad' : /\?\s*$/.test(t) ? 'ask' : GLAD.test(t) ? 'glad' : 'even');
/** "not on Monday, it's on Tuesday": the two words that are set against each other. */
const contrast = (t) => { const m = /\bnot (?:on |in |at |the |a )*([\w']+)\s*[,—–-]+\s*(?:but |it's |it is |on |in |at |the |a )*([\w']+)/i.exec(t); return m && [m[1], m[2]]; };
const VOICED = /[AIOQWYaiuæɑɒɔəɛɜɪʊʌɐᵊᵻ]/;
/** For each sound of [ps]: how many semitones up or down, and how much longer. [k]: how strongly. */
function tune(text, ps, k, sad) {
  const c = [...ps], tone = c.map(() => 0), pace = c.map(() => 1), keep = c.map(() => 1);
  // the sounds of a stretch from [a] to [b], gliding from one height to the other
  const glide = (a, b, from, to) => { for (let i = a; i <= b; i++) tone[i] += k * (from + (to - from) * (b > a ? (i - a) / (b - a) : 1)); };
  const loud = (from, to) => { let i = to; while (i >= from && c[i] !== 'ˈ') i--; return i < from ? from : i; };   // the last stressed syllable in there
  const ends = c.map((x, i) => i).filter((i) => ',;:—.!?…'.includes(c[i])); const last = ends.at(-1) ?? c.length;
  const two = contrast(text);
  if (YESNO.test(text) && !/\bor\b/i.test(text)) { const s = loud(0, last - 1); glide(s, last, 0, 11); for (let i = s; i <= last; i++) { pace[i] = i < last ? 1.1 : 1; keep[i] = 0.15; } }   // up at the end, from the last stressed word on, in place of the model's own fall
  else if (two) {
    // the two words set against each other stand out, the first left hanging, the second falling for good
    const words = text.split(/\s+/).map((w) => w.replace(/[^\w']/g, '')), starts = [0]; c.forEach((x, i) => { if (x === ' ') starts.push(i + 1); });
    const heard = starts.filter((i) => c[i] !== '—');
    two.forEach((w, n) => { const i = heard[words.indexOf(w)]; if (i === undefined) return; let e = i; while (e < c.length && !' ,.—'.includes(c[e])) e++;
      if (n) glide(i, e, 5.5, -2); else glide(i, e, 3.5, 2.5); for (let j = i; j < e; j++) pace[j] = 1.15; });
  } else if (ends.filter((i) => c[i] === ',').length >= 2) for (const i of ends) { const from = ends.filter((j) => j < i).at(-1) ?? 0; if (c[i] === ',') glide(loud(from, i), i, 0, 4); else glide(loud(from, i), i, 1, -3); }   // a list: each thing left open, the last one closed
  else if (GLAD.test(text) && !sad) { const s = c.indexOf('ˈ'); glide(Math.max(0, s), Math.min(c.length - 1, s + 6), 3, 1); const e = loud(0, last - 1); glide(e, last, 4, -1); }
  else if (!sad) { const s = Math.max(0, c.indexOf('ˈ')); glide(s, Math.min(c.length - 1, s + 8), 2.5, 0); const e = loud(0, last - 1); glide(e, last, 2.5, -2.5); }   // telling: starts up, lands on the last important word
  else { const e = loud(0, last - 1); glide(e, last, 0, -2.5); }
  return { tone, pace, keep };
}
/** One piece ready to join: like engine.finishPiece, but the model's own long breath after a sentence goes too, which left gaps of over a second. */
function tight(x, endsWith, isLast) {
  let top = 0; for (const v of x) top = Math.max(top, Math.abs(v)); const w = RATE / 100, n = Math.floor(x.length / w), lev = []; for (let i = 0; i < n; i++) { let s = 0; for (let j = i * w; j < (i + 1) * w; j++) s += x[j] * x[j]; lev.push(Math.sqrt(s / w)); }
  // the breath is up to 30 dB under the voice, above finishPiece's own limit: cut there, leaving room for a soft last (or first) sound
  let e = n - 1, a = 0; while (e > 0 && lev[e] < top * 0.03) e--; while (a < e && lev[a] < top * 0.03) a++;
  const from = Math.max(0, (a - 8) * w), y = x.slice(from, Math.min(x.length, (e + 13) * w)), f = w * 6; for (let i = 0; i < f; i++) { y[y.length - 1 - i] *= i / f; if (from) y[i] *= Math.min(1, i / (w * 3)); }
  return engine.finishPiece(y, RATE, endsWith, isLast);
}
function better(text) {
  const t = plainSpoken(text), m = { ...o.all, ...(o[mood(t)] || {}) }, cut = pieces(t);
  return cut.map((c, i) => {
    let ps = sounds.phonemes(toWords(c)); if (contrast(c)) ps = ps.replace(', ', ' — ');
    return { ps, say: () => tight(run(ps, { ...m, ...(o.tune ? tune(c, ps, o.tune, mood(t) === 'sad') : {}) }), ps.at(-1), i === cut.length - 1) };
  });
}
const finish = { LIGHT, DEFAULT, OPEN: { ...LIGHT, ratio: 1.3, thresholdDb: -14, chorus: 0, room: 0.025 } }[o.finish || 'LIGHT'];

/** The phone's VoiceRules.pcm, in JavaScript. */
function phonePcm(x, after) {
  let top = 0; for (const v of x) top = Math.max(top, Math.abs(v)); const quiet = Math.max(0.004, top * 0.01), hop = RATE / 50; let a = 0, b = x.length - 1;
  while (Math.abs(x[a]) <= quiet) a++; while (Math.abs(x[b]) <= quiet) b--; a = Math.max(0, a - hop); b = Math.min(x.length, b + 1 + hop);
  const gain = top > 0.97 ? 0.97 / top : 1, d = new Int16Array(b - a + RATE * after / 1000), edge = RATE / 200;
  for (let i = a; i < b; i++) d[i - a] = Math.trunc(x[i] * gain * Math.min(1, Math.min(i - a, b - 1 - i) / edge) * 32767);
  return d;
}
const phone = o.how === 'phone' ? JSON.parse(fs.readFileSync(phoneFile, 'utf8')) : null;
function plan(line) {
  if (o.how === 'pc') return pieces(plainSpoken(line.text)).map((c, i, all) => ({ ps: null, say() { this.ps = sounds.phonemes(toWords(c)); return engine.finishPiece(plain.run(this.ps, 0.95), RATE, this.ps.at(-1), i === all.length - 1); } }));
  if (o.how === 'phone') return phone[line.id].map((p) => ({ ps: p.sounds, say: () => phonePcm(run(p.sounds, {}), p.pause) }));
  return better(line.text);
}
const bytes = (a) => new Uint8Array(a.buffer, a.byteOffset, a.byteLength);
/** As voice.js and Voice.kt do: the finish on each piece; on the PC its tail only after the last. */
const finished = (pcm, last) => { const b = applyPcm(bytes(pcm), RATE, finish); return o.how !== 'phone' && !last ? b.subarray(0, pcm.length * 2) : b; };
function wav(file, parts) {
  const d = Buffer.concat(parts.map((p) => Buffer.from(p))), h = Buffer.alloc(44);
  h.write('RIFF', 0); h.writeUInt32LE(36 + d.length, 4); h.write('WAVEfmt ', 8); h.writeUInt32LE(16, 16); h.writeUInt16LE(1, 20); h.writeUInt16LE(1, 22); h.writeUInt32LE(RATE, 24); h.writeUInt32LE(RATE * 2, 28); h.writeUInt16LE(2, 32); h.writeUInt16LE(16, 34); h.write('data', 36); h.writeUInt32LE(d.length, 40);
  fs.writeFileSync(path.join(out, file), Buffer.concat([h, d]));
}
const report = { name, settings: o, loadMs, lines: {} };
plan({ id: 'list', text: 'Just getting ready.' })[0].say();   // the first run of all is slower, as in the app, where the voice is warm by then
for (const line of lines) {
  const first = []; let whole = 0, raw = [], done = [], said = [];
  for (let k = 0; k < (o.times || 1); k++) {
    f0s.length = 0; raw = []; done = []; const t = performance.now(), all = plan(line);
    all.forEach((p, i) => { const x = p.say(); raw.push(bytes(x)); done.push(finished(x, i === all.length - 1)); if (!i) first.push(performance.now() - t); });
    whole = performance.now() - t; said = all.map((p) => p.ps);
  }
  first.sort((a, b) => a - b);
  wav(`${line.id}.wav`, done); wav(`${line.id}.raw.wav`, raw);
  report.lines[line.id] = { sounds: said, firstMs: Math.round(first[first.length >> 1]), wholeMs: Math.round(whole), secs: done.reduce((s, b) => s + b.length, 0) / 2 / RATE, f0: f0s.slice() };
}
report.peakMb = Math.round(process.resourceUsage().maxRSS / 1024);
fs.writeFileSync(path.join(out, 'report.json'), JSON.stringify(report)); console.log(name, 'load', loadMs, 'peak', report.peakMb, Object.entries(report.lines).map(([k, v]) => `${k} ${v.firstMs}ms ${v.secs.toFixed(1)}s`).join(', '));
