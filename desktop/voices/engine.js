// Runs a voice model: Kokoro or Piper, on this PC's processor, through Microsoft's ONNX Runtime.
// Only two files of the runtime are used (onnxruntime.dll and its small Node binding), downloaded with the first voice;
// the big npm package isn't in the installer. Loaded in Atlas's voice process (worker.js), never in the app itself.
'use strict';
const fs = require('fs');
const path = require('path');

/** The little the binding needs to know about a tensor. */
class Tensor { constructor(type, data, dims) { this.type = type; this.data = data; this.dims = dims; this.location = 'cpu'; } get size() { return this.data.length; } }

let ort = null;
function runtime(dir) { if (!ort) { ort = require(path.join(dir, 'onnxruntime_binding.node')); ort.initOrtOnce(3, Tensor, false); } return ort; }   // 3: errors only
function session(dir, model, threads) {
  const s = new (runtime(dir).InferenceSession)();
  // the memory arena makes it twice as fast for about 250 MB more; the whole process is closed soon after it goes quiet
  s.loadModel(model, { executionProviders: ['cpu'], intraOpNumThreads: threads, interOpNumThreads: 1, graphOptimizationLevel: 'all', enableCpuMemArena: true, enableMemPattern: true });
  return s;
}
const floats = (file) => { const b = fs.readFileSync(file); return new Float32Array(new Uint8Array(b).buffer); };

function kokoro({ engineDir, modelDir, voiceFile, threads }) {
  const vocab = JSON.parse(fs.readFileSync(path.join(modelDir, 'tokenizer.json'), 'utf8')).model.vocab;
  const s = session(engineDir, path.join(modelDir, 'model_quantized.onnx'), threads); let style = floats(voiceFile);
  return {
    rate: 24000, max: 500,
    setVoice(file) { style = floats(file); },
    run(sounds, speed) {
      const ids = [...sounds].map((c) => vocab[c]).filter((i) => i !== undefined).slice(0, 508); if (!ids.length) return new Float32Array(0);
      const at = Math.min(ids.length, 509) * 256;
      const r = s.run({ input_ids: new Tensor('int64', BigInt64Array.from([0, ...ids, 0].map(BigInt)), [1, ids.length + 2]), style: new Tensor('float32', style.slice(at, at + 256), [1, 256]), speed: new Tensor('float32', Float32Array.of(speed), [1]) }, { waveform: null }, {});
      return r.waveform.data;
    },
  };
}

/** Kokoro's sounds in the spelling Piper's voices learned (espeak's), one symbol each. */
function piperSounds(sounds, british, map) {
  let s = sounds.replace(/T/g, 'ɾ').replace(/ᵊ/g, 'ə').replace(/ʤ/g, 'dʒ').replace(/ʧ/g, 'tʃ').replace(/—|…/g, ',');
  if (british) s = s.replace(/a/g, 'æ').replace(/ɛː/g, 'eə').replace(/əː/g, 'ɜː').replace(/Q/g, 'əʊ').replace(/O/g, 'əʊ');
  else s = s.replace(/ɜɹ/g, 'ɜː').replace(/əɹ/g, 'ɚ').replace(/ɑ/g, 'ɑː').replace(/ɔ/g, 'ɔː').replace(/u/g, 'uː').replace(/([ˈˌ])i/g, '$1iː').replace(/O/g, 'oʊ').replace(/Q/g, 'oʊ');
  s = s.replace(/A/g, 'eɪ').replace(/I/g, 'aɪ').replace(/W/g, 'aʊ').replace(/Y/g, 'ɔɪ');
  const out = []; const cs = [...s];
  for (let i = 0; i < cs.length; i++) { const two = cs[i] + (cs[i + 1] || ''); if (map[two]) { out.push(two); i++; } else if (map[cs[i]]) out.push(cs[i]); }
  return out;
}
function piper({ engineDir, model, british, threads }) {
  const c = JSON.parse(fs.readFileSync(model + '.json', 'utf8')), map = c.phoneme_id_map, inf = c.inference;
  const s = session(engineDir, model, threads); const pad = map._[0];
  return {
    rate: c.audio.sample_rate, max: 400,
    run(sounds, speed) {
      const ids = [map['^'][0], pad]; for (const p of piperSounds(sounds, british, map)) ids.push(map[p][0], pad); ids.push(map.$[0]);
      const r = s.run({ input: new Tensor('int64', BigInt64Array.from(ids.map(BigInt)), [1, ids.length]), input_lengths: new Tensor('int64', BigInt64Array.of(BigInt(ids.length)), [1]),
        scales: new Tensor('float32', Float32Array.of(inf.noise_scale, inf.length_scale / speed, inf.noise_w), [3]) }, { output: null }, {});
      return r.output.data;
    },
  };
}

/**
 * One piece, ready to join to the next: the model's silence at both ends cut to the pause a speaker would leave (by how the
 * piece ends), a few milliseconds of fade so no join clicks, and 16-bit samples.
 */
const PAUSE = { ',': 0.16, ';': 0.22, ':': 0.22, '—': 0.2, '…': 0.4, '.': 0.34, '!': 0.34, '?': 0.36 };
function finishPiece(x, rate, endsWith, last) {
  let top = 0; for (const v of x) { const a = v < 0 ? -v : v; if (a > top) top = a; }
  const gate = Math.max(0.004, top * 0.012); let a = 0, b = x.length - 1;
  while (a < b && Math.abs(x[a]) < gate) a++; while (b > a && Math.abs(x[b]) < gate) b--;
  a = Math.max(0, a - Math.round(rate * 0.03)); b = Math.min(x.length - 1, b + Math.round(rate * 0.06));
  const n = b - a + 1, tail = Math.round(rate * (last ? 0.08 : PAUSE[endsWith] ?? 0.05)), out = new Int16Array(n + tail), f = Math.round(rate * 0.005);
  const gain = top > 0.98 ? 0.98 / top : 1;
  for (let i = 0; i < n; i++) out[i] = Math.round(x[a + i] * gain * Math.min(1, i / f, (n - 1 - i) / f) * 32767);
  return out;
}

module.exports = { kokoro, piper, piperSounds, finishPiece };
