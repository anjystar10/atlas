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
function run(ps, { speed = 1, range = 1, shift = 1, row = null, push = 1 }) {
  const ids = [...ps].map((c) => vocab[c]).filter((i) => i !== undefined), at = Math.min(509, row ?? ids.length - 1) * 256, st = style.slice(at, at + 256);
  for (let i = 128; i < 256; i++) st[i] = middle[i] + (st[i] - middle[i]) * push;
  const f = (x) => new Tensor('float32', Float32Array.of(x), [1]);
  const r = session.run({ input_ids: new Tensor('int64', BigInt64Array.from([0, ...ids, 0].map(BigInt)), [1, ids.length + 2]), style: new Tensor('float32', st, [1, 256]), speed: f(speed), f0_middle: f(o.middle || 130), f0_range: f(range), f0_shift: f(shift) }, { waveform: null, '/encoder/F0_proj/Conv_output_0': null }, {});
  f0s.push([...r['/encoder/F0_proj/Conv_output_0'].data].map((v) => Math.round(v * 10) / 10)); return r.waveform.data;
}

// ---- B and C: what a line means, by plain rules
const SAD = /\b(sorry|unfortunately|sadly|afraid|bad news|cancelled|failed|lost|died)\b/i, GLAD = /\b(great|good|wonderful|fantastic) news\b|\bcongratulations\b|\bwell done\b|!/i;
const mood = (t) => (SAD.test(t) ? 'sad' : /\?\s*$/.test(t) ? 'ask' : GLAD.test(t) ? 'glad' : 'even');
/** "not on Monday, it's on Tuesday": the two words that are set against each other. */
const contrast = (t) => { const m = /\bnot (?:on |in |at |the |a )*([\w']+)\s*[,—–-]+\s*(?:but |it's |it is |on |in |at |the |a )*([\w']+)/i.exec(t); return m && [m[1], m[2]]; };
/** Everything but the words in [loud] said lighter. */
function lean(text, loud) {
  return text.split(/(\s+)/).map((w) => w).join('').replace(/\s+/g, ' ') && sounds.phonemes(text).split(' ').map((p, i) => (loud.includes(text.split(' ').filter((w) => /\w/.test(w))[i]?.replace(/[^\w']/g, '')) ? p : p.replace(/ˈ/g, 'ˌ'))).join(' ');
}
function better(text) {
  const t = plainSpoken(text), kind = mood(t), m = { ...o.all, ...(o[kind] || {}) };
  // an opener as short as "Great news!" goes with what follows it: the model reads very short pieces weakly (its makers say so)
  let cut = pieces(t); if (cut.length > 1 && cut[0].length < 25 && (cut[0] + cut[1]).length < 90) cut = [cut[0] + ' ' + cut[1], ...cut.slice(2)];
  return cut.map((c, i) => {
    const two = o.focus && contrast(c), w = toWords(c);
    let ps = two ? lean(w, two) : sounds.phonemes(w);
    if (two) ps = ps.replace(/, /, ' — ');
    return { say: () => engine.finishPiece(run(ps, { ...m, row: o.row ? Math.max(o.row, [...ps].length - 1) : null }), RATE, ps[ps.length - 1], i === cut.length - 1), ps };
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
