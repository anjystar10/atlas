// The real engine, in the real Electron, with no window and no sound: npm run test:voices
// Needs a voice that has been downloaded: ATLAS_VOICES_FROM is a data folder that has one (its "voices" folder is copied to a
// temporary one first, so nothing of his is touched). Without it there is nothing to test, and it says so. Not part of
// npm test or CI: the files are 134 MB.
'use strict';
require('./offline.js');
const { app, utilityProcess } = require('electron');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const voices = require('../voices');

const from = process.env.ATLAS_VOICES_FROM;
if (!from) { console.log('skipped: set ATLAS_VOICES_FROM to a data folder with a downloaded voice'); app.exit(0); }
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-voices-e2e-')); app.setPath('userData', path.join(dir, 'electron'));

async function run() {
  fs.cpSync(path.join(from, 'voices'), path.join(dir, 'voices'), { recursive: true });
  let started = 0; const tools = path.join(__dirname, '..', '..', 'tools');
  const make = (more = {}) => voices.create({ dataDir: dir, listFile: path.join(tools, 'voices.json'), samplesDir: path.join(tools, 'voice-samples'), programDirs: [path.join(__dirname, '..')], spawn: () => { started++; return utilityProcess.fork(path.join(__dirname, '..', 'voices', 'worker.js'), [], { stdio: 'ignore' }); }, ...more });
  const v = make({ quiet: 4000 }), id = v.status().voices.find((x) => x.installed).id, secs = (r) => r.pcm.length / 2 / r.rate;
  const step = async (name, fn) => { const t = Date.now(); const more = await fn(); console.log(`ok  ${name} (${Date.now() - t} ms)${more ? ': ' + more : ''}`); };
  const names = { anjy: 'AN-jee' };
  await step('loads', () => v.warm(id).then(() => ''));
  await step('says a sentence', async () => { const r = await v.say(id, 'Good evening, Anjy.', { names }); assert.ok(secs(r) > 1 && secs(r) < 4); let top = 0; const x = new Int16Array(r.pcm.buffer, r.pcm.byteOffset, r.pcm.length / 2); for (const s of x) top = Math.max(top, Math.abs(s)); assert.ok(top > 3000, 'there is sound in it'); return secs(r).toFixed(1) + ' s of speech'; });
  await step('says a long text whole, in pieces', async () => { const r = await v.say(id, 'The price is $60,000-$62,000 now, and it was lower this morning. '.repeat(6), { names }); assert.ok(secs(r) > 25); return secs(r).toFixed(1) + ' s of speech'; });
  for (const t of ['こんにちは。今日は会議が2つあります。', 'Привет, как дела?', 'مرحبا بك.']) await step('hands on: ' + t, () => assert.rejects(v.say(id, t), /only speaks English/));
  await step('a stop is obeyed, and the next words come', async () => { const long = v.say(id, 'It opened lower this morning, moved up through the afternoon, and closed a little higher than it did yesterday, which is what you expected.', { names }); long.catch(() => {}); await new Promise((r) => setTimeout(r, 300)); v.stop(); await assert.rejects(long, /stopped/); const t = Date.now(); await v.say(id, 'Yes.'); return `next words after ${Date.now() - t} ms`; });
  await step('is closed when quiet', async () => { const n = started; await new Promise((r) => setTimeout(r, 6000)); await v.say(id, 'Yes.'); assert.equal(started, n + 1); });
  await step('can be deleted right after speaking', async () => { await v.remove(id); const s = v.status().voices.find((x) => x.id === id); assert.equal(s.installed, false); assert.equal(s.frees, 0); });
  v.close(); console.log('all passed');
}
app.whenReady().then(run).then(() => 0, (e) => { console.log('FAILED ' + (e.stack || e)); return 1; }).then(async (code) => { await new Promise((r) => setTimeout(r, 1500)); try { fs.rmSync(path.join(dir, 'voices'), { recursive: true, force: true }); } catch {} app.exit(code); });
