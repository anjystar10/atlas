// Voices on this PC: the list, the downloads, and speaking with a downloaded voice. Lives in the main process, asked only
// by Atlas's own window (main.js), and only by his presses there: Atlas's AI has no tool that reaches any of this.
// The model itself runs in a process of its own (worker.js), started when Atlas is about to speak and closed when it has
// been quiet for a while, so no voice sits in memory all day.
'use strict';
const path = require('path');
const fs = require('fs');
const { toWords, pieces } = require('./say');
const shelves = require('./shelf');

const QUIET = 120_000, THREADS = 4;

/** spawn(): starts worker.js and gives { postMessage, on('message'|'exit'), kill }. */
function create({ dataDir, listFile, samplesDir, programDirs, spawn, onChange = () => {}, get, space, quiet = QUIET }) {
  const list = shelves.readList(listFile);
  const shelf = shelves.create({ home: path.join(dataDir, 'voices'), list, programDirs, get, space });
  const jobs = new Map(), problems = new Map();
  let proc = null, loaded = null, ready = null, waiting = new Map(), nextId = 1, run = 1, timer = null, speed = null;

  // ---- the voice process
  function close() { clearTimeout(timer); timer = null; const p = proc; proc = null; loaded = null; ready = null; for (const w of waiting.values()) w.reject(new Error('stopped')); waiting = new Map(); if (p) try { p.kill(); } catch {} }
  function rest() { clearTimeout(timer); timer = setTimeout(close, quiet); if (timer.unref) timer.unref(); }
  /** Has [id] loaded, starting or changing the process if needed. */
  function warm(id) {
    if (proc && loaded === id) { rest(); return ready; }
    close(); const v = shelf.voice(id); if (!shelf.installed(id)) return Promise.reject(new Error(`${v.name} isn't downloaded.`));
    const needs = (start) => v.needs.find((n) => n.startsWith(start)), say = needs('say-en-us') ? 'us' : 'gb';
    const o = { files: shelf.filesOf(id), kind: v.engine, threads: THREADS, engineDir: shelf.dirOf(needs('engine-')), say, sayDir: shelf.dirOf(needs('say-')) };
    if (v.engine === 'kokoro') Object.assign(o, { modelDir: shelf.dirOf(needs('kokoro-')), voiceFile: path.join(shelf.dirOf(v.id), v.files[0].path) });
    else Object.assign(o, { model: path.join(shelf.dirOf(v.id), v.files.find((f) => f.path.endsWith('.onnx')).path), british: say === 'gb' });
    const p = proc = spawn(); loaded = id;
    ready = new Promise((resolve, reject) => {
      p.on('message', (m) => {
        if (p !== proc) return;
        if (m.ready) { problems.delete(id); return resolve(true); }
        if (m.failed === 'load') { if (m.damaged) { shelf.drop(m.damaged); } const why = m.damaged ? 'a file was damaged; download it again' : m.error; problems.set(id, why); close(); reject(new Error(why)); return onChange(); }
        const w = waiting.get(m.piece ?? m.failed); if (!w) return; waiting.delete(m.piece ?? m.failed);
        if (m.failed) return w.reject(new Error(m.error));
        const secs = m.pcm.length / 2 / m.rate; if (secs > 1) speed = { voice: id, times: Math.round((secs / (m.ms / 1000)) * 10) / 10 };
        rest(); w.resolve({ pcm: m.pcm, rate: m.rate });
      });
      p.on('exit', () => { if (p !== proc) return; for (const w of waiting.values()) w.reject(new Error('the voice stopped working')); waiting = new Map(); close(); reject(new Error('the voice stopped working')); });
    });
    ready.catch(() => {}); p.postMessage({ load: o }); rest(); return ready;
  }
  /** One piece of speech (plain words, from parts()): { pcm, rate }. */
  async function say(id, text, { last = true, rate = 1, names = {} } = {}) {
    const mine = run; await warm(id); if (mine !== run) throw new Error('stopped');
    return new Promise((resolve, reject) => { const n = nextId++; waiting.set(n, { resolve, reject }); proc.postMessage({ say: { id: n, run: mine, text: String(text).slice(0, 1200), names, speed: Math.min(1.3, Math.max(0.7, Number(rate) || 1)), last } }); });
  }
  /** Stops at once: nothing more is made, and what's being made is thrown away. */
  function stop() { const old = run++; for (const w of waiting.values()) w.reject(new Error('stopped')); waiting = new Map(); if (proc) { proc.postMessage({ stop: old }); rest(); } }

  // ---- what the section in Me shows
  function status() {
    return { default: list.default, speed, credits: [...new Set([...Object.values(list.parts).filter((p) => p.platforms.includes('windows')), ...list.voices].map((x) => `${x.credit} Licence: ${x.licence.id}.`))], voices: list.voices.map((v) => {
      const here = shelf.installed(v.id), n = here ? { total: 0, got: 0 } : shelf.need(v.id), job = jobs.get(v.id);
      return { id: v.id, name: v.name, accent: v.accent, gender: v.gender, about: v.about, engine: v.engine, grade: v.grade, credit: v.credit, licence: v.licence, installed: here, size: n.total, waiting: n.got, frees: here ? shelf.frees(v.id) : 0,
        busy: !!job, got: job ? job.got : n.got, total: job ? job.total : n.total, problem: problems.get(v.id) || null, sample: !!v.sample };
    }) };
  }
  /** Downloads one voice at a time; two could want the same shared part. */
  async function download(id) {
    shelf.voice(id); if (jobs.size) throw new Error('Another voice is still downloading.');
    const ctl = new AbortController(), job = { ctl, ...shelf.need(id) }; jobs.set(id, job); problems.delete(id); onChange();
    try { await shelf.download(id, ctl.signal, (p) => { Object.assign(job, p); onChange(); }); return true; } catch (e) { if (e.stopped) return false; problems.set(id, e.message); throw e; } finally { jobs.delete(id); onChange(); }
  }
  const cancel = (id) => { const j = jobs.get(id); if (j) j.ctl.abort(); return !!j; };
  function discard(id) { if (!jobs.has(id)) shelf.discard(id); problems.delete(id); onChange(); }
  function remove(id) { if (jobs.size) throw new Error('Wait for the download to finish first.'); close(); shelf.remove(id); problems.delete(id); onChange(); return true; }
  /** The short sample that comes with the app: { bytes, mime }. */
  function sample(id) { const v = shelf.voice(id); if (!v.sample || !/^[\w.-]+$/.test(v.sample.path)) throw new Error('No sample.'); return { bytes: fs.readFileSync(path.join(samplesDir, v.sample.path)), mime: 'audio/webm' }; }

  return { status, download, cancel, discard, remove, sample, warm, say, stop, close, parts: (text) => pieces(toWords(text)) };
}

module.exports = { create };
