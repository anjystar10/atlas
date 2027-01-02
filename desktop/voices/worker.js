// Atlas's voice process: loads one voice and turns text into sound, one piece at a time. It's a separate process, so a slow
// or broken model can't freeze the app, and closing it gives all its memory back (index.js closes it when it's been quiet).
// Messages in: { load }, { say } (text already in plain words, say.js), { stop }. Out: { ready }, { piece }, { failed }.
'use strict';
require('../netguard').install();   // (a process of its own: in a test it stays off the internet too)
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const port = process.parentPort || { on: (_e, fn) => process.on('message', (data) => fn({ data })), postMessage: (m) => process.send(m) };   // (a plain Node child in tests)
const g2p = require('./g2p');
const { createLine } = require('./line');

let model = null, sounds = null;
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
  model = require('./engine').kokoro(o);
  sounds = g2p.create({ gold: JSON.parse(read(o.sayDir, `${o.say}_gold.json`)), silver: JSON.parse(read(o.sayDir, `${o.say}_silver.json`)), oov: read(o.sayDir, `oov_${o.say}.safetensors`), british: o.say === 'gb' });
  port.postMessage({ ready: true });
}
function make(m) {
  const t = Date.now(), { finishPiece } = require('./engine'), lost = [], ps = sounds.phonemes(m.text, m.names || {}, lost);
  if (lost.length) throw new Error('this voice only speaks English');   // a voice that can say it takes over
  const pcm = /[^\s.,;:!?…—()"]/.test(ps) ? finishPiece(model.run(ps, m.speed || 1), model.rate, ps[ps.length - 1], m.last) : new Int16Array(model.rate / 10);
  return { piece: m.id, pcm: new Uint8Array(pcm.buffer), rate: model.rate, ms: Date.now() - t };
}
const line = createLine(make, (m) => port.postMessage(m));
port.on('message', ({ data }) => {
  if (data.load) { try { load(data.load); } catch (e) { port.postMessage({ failed: 'load', error: e.message, damaged: e.damaged || null }); } }
  if (data.stop) line.stop(data.stop);
  if (data.say) line.add(data.say);
});
