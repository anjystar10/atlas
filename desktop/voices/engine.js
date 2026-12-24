// Runs Kokoro, the voice model, on this PC's processor, through Microsoft's ONNX Runtime.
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
  const s = session(engineDir, path.join(modelDir, 'model_quantized.onnx'), threads), style = floats(voiceFile);
  return {
    rate: 24000,
    run(sounds, speed) {
      const ids = [...sounds].map((c) => vocab[c]).filter((i) => i !== undefined); if (!ids.length) return new Float32Array(0);
      if (ids.length > 508) throw new Error('that piece is too long to say');   // (never cut short without a word: another voice says it)
      const at = Math.min(ids.length, 509) * 256;
      const r = s.run({ input_ids: new Tensor('int64', BigInt64Array.from([0, ...ids, 0].map(BigInt)), [1, ids.length + 2]), style: new Tensor('float32', style.slice(at, at + 256), [1, 256]), speed: new Tensor('float32', Float32Array.of(speed), [1]) }, { waveform: null }, {});
      return r.waveform.data;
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

module.exports = { kokoro, finishPiece };
