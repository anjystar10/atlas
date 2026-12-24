// Atlas's voice process: loads one voice and turns text into sound, one piece at a time. It's a separate process, so a slow
// or broken model can't freeze the app, and closing it gives all its memory back (index.js closes it when it's been quiet).
// Messages in: { load }, { say } (text already in plain words, say.js), { stop }. Out: { ready }, { piece }, { failed }.
'use strict';
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const port = process.parentPort || { on: (_e, fn) => process.on('message', (data) => fn({ data })), postMessage: (m) => process.send(m) };   // (a plain Node child in tests)
const g2p = require('./g2p');

let model = null, sounds = null, queue = [], busy = false;
const read = (dir, name) => fs.readFileSync(path.join(dir, name));

/** Every file is checked against Atlas's own list again right before it's used: the two that are code first of all. */
function check(files) {
  for (const f of files) {
    const h = crypto.createHash('sha256').update(fs.readFileSync(f.file)).digest('hex');
    if (h !== f.sha256) { const e = new Error(`${path.basename(f.file)} is damaged`); e.damaged = f.item; throw e; }
  }
}
function load(o) {
  check(o.files);
  const engine = require('./engine');
  const t = Date.now();
  model = o.kind === 'kokoro' ? engine.kokoro(o) : engine.piper(o);
  sounds = g2p.create({ gold: JSON.parse(read(o.sayDir, `${o.say}_gold.json`)), silver: JSON.parse(read(o.sayDir, `${o.say}_silver.json`)), oov: read(o.sayDir, `oov_${o.say}.safetensors`), british: o.say === 'gb' });
  port.postMessage({ ready: true, ms: Date.now() - t });
}
function say(m) {
  const t = Date.now(), { finishPiece } = require('./engine');
  const ps = sounds.phonemes(m.text, m.names || {});
  const pcm = ps ? finishPiece(model.run(ps, m.speed || 1), model.rate, ps[ps.length - 1], m.last) : new Int16Array(0);
  port.postMessage({ piece: m.id, pcm: new Uint8Array(pcm.buffer), rate: model.rate, ms: Date.now() - t });
}
function next() {
  if (busy || !queue.length) return; busy = true; const m = queue.shift();
  try { say(m); } catch (e) { port.postMessage({ failed: m.id, error: e.message }); }
  busy = false; setImmediate(next);   // (a stop that came in meanwhile is read before the next piece)
}
port.on('message', ({ data }) => {
  if (data.load) { try { load(data.load); } catch (e) { port.postMessage({ failed: 'load', error: e.message, damaged: e.damaged || null }); } }
  if (data.stop) queue = queue.filter((m) => m.run > data.stop);
  if (data.say) { queue.push(data.say); setImmediate(next); }
});
