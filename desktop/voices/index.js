// Voices on this PC: the list, the downloads, and speaking with a downloaded voice. Lives in the main process, asked only
// by Atlas's own window (main.js), and only by his presses there: Atlas's AI has no tool that reaches any of this.
// The model itself runs in a process of its own (worker.js), started when Atlas is about to speak and closed when it has
// been quiet for a while, so no voice sits in memory all day.
'use strict';
const path = require('path');
const fs = require('fs');
const { toWords, piecesGently } = require('./say');
const shelves = require('./shelf');

const QUIET = 120_000, LIMIT = 20_000, LEAVE = 8_000, THREADS = 4, LONGEST = 20_000;

/** spawn(): starts worker.js and gives { postMessage, on('message'|'exit'|'error'), kill }. limit: ms for loading, and for each piece. */
function create({ dataDir, listFile, samplesDir, programDirs, spawn, onChange = () => {}, get, space, wait, clear, quiet = QUIET, limit = LIMIT, leave = LEAVE }) {
  const list = shelves.readList(listFile);
  const shelf = shelves.create({ home: path.join(dataDir, 'voices'), list, programDirs, get, space, wait, clear });
  const jobs = new Map(), problems = new Map();
  let proc = null, loaded = null, ready = null, giveUp = null, gone = Promise.resolve(), waiting = new Map(), nextId = 1, run = 1, timer = null, speed = null, removing = false; const made = { secs: 0, ms: 0 };

  // ---- the voice process
  /** Ends it, and tells everyone waiting for it why. Answers when Windows has really let go of its files (or after [leave] ms). */
  function close(why = 'stopped') {
    clearTimeout(timer); timer = null; const p = proc, all = waiting, no = giveUp; proc = null; loaded = null; ready = null; giveUp = null; waiting = new Map();
    for (const w of all.values()) w.reject(new Error(why)); if (no) no(new Error(why));
    if (p) { gone = new Promise((res) => { const t = setTimeout(res, leave); p.on('exit', () => { clearTimeout(t); res(); }); }); try { p.kill(); } catch {} }
    return gone;
  }
  function rest() { clearTimeout(timer); timer = setTimeout(close, quiet); if (timer.unref) timer.unref(); }
  const trouble = (id, why) => { problems.set(id, why); close(why); onChange(); };
  /** Has [id] loaded, starting or changing the process if needed. */
  function warm(id) {
    if (removing) return Promise.reject(new Error('a voice is being deleted'));   // (it would hold the files again)
    if (proc && loaded === id) { rest(); return ready; }
    close(); const v = shelf.voice(id); if (!shelf.installed(id)) return Promise.reject(new Error(`${v.name} isn't downloaded.`));
    const needs = (start) => v.needs.find((n) => n.startsWith(start)), say = needs('say-en-us') ? 'us' : 'gb';
    const o = { files: shelf.filesOf(id), threads: THREADS, engineDir: shelf.dirOf(needs('engine-')), modelDir: shelf.dirOf(needs('kokoro-')), voiceFile: path.join(shelf.dirOf(v.id), v.files[0].path), say, sayDir: shelf.dirOf(needs('say-')) };
    const p = proc = spawn(); loaded = id;
    const mine = ready = new Promise((resolve, reject) => {
      const late = setTimeout(() => { if (p === proc) trouble(id, 'it took too long to start'); }, limit); const done = (fn) => (x) => { clearTimeout(late); fn(x); };
      giveUp = done(reject); const ok = done(resolve);
      p.on('message', (m) => {
        if (p !== proc) return;
        if (m.ready) { problems.delete(id); giveUp = null; return ok(true); }
        if (m.failed === 'load') { if (m.damaged) shelf.drop(m.damaged); return trouble(id, m.damaged ? 'a file was damaged; download it again' : m.error); }
        const n = m.piece ?? m.failed, w = waiting.get(n); if (!w) return; waiting.delete(n);
        if (m.failed) return w.reject(new Error(m.error));
        made.secs += m.pcm.length / 2 / m.rate; made.ms += m.ms; if (made.secs > 60) { made.secs /= 2; made.ms /= 2; }   // (the last minute or so counts, not one piece)
        if (made.secs > 1) speed = { voice: id, times: Math.round((made.secs / (made.ms / 1000)) * 10) / 10 };
        rest(); w.resolve({ pcm: m.pcm, rate: m.rate });
      });
      p.on('exit', () => { if (p === proc) trouble(id, 'the voice stopped working'); });
      p.on('error', () => { if (p === proc) trouble(id, 'the voice stopped working'); });   // (Electron: a fatal error inside it)
    });
    mine.catch(() => {}); p.postMessage({ load: o }); rest(); return mine;
  }
  function one(id, words, last, rate, names, mine) {
    return new Promise((resolve, reject) => {
      const n = nextId++, late = setTimeout(() => { if (waiting.has(n)) trouble(id, 'it took too long to answer'); }, limit); const done = (fn) => (x) => { clearTimeout(late); fn(x); };
      waiting.set(n, { resolve: done(resolve), reject: done(reject) }); proc.postMessage({ say: { id: n, run: mine, text: words, names, speed: Math.min(1.3, Math.max(0.7, Number(rate) || 1)), last } });
    });
  }
  /** Speech for [text], as written: { pcm, rate }. Longer than one piece (this voice standing in for another): made in pieces and joined. */
  async function say(id, text, { last = true, rate = 1, names = {} } = {}) {
    const mine = run, all = await piecesGently(text, () => mine !== run), got = []; if (!all.length) throw new Error('there is nothing to say'); await warm(id);
    for (const [i, t] of all.entries()) { if (mine !== run || !proc) throw new Error('stopped'); got.push(await one(id, toWords(t), last && i === all.length - 1, rate, names, mine)); }
    return got.length === 1 ? got[0] : { pcm: new Uint8Array(Buffer.concat(got.map((g) => g.pcm))), rate: got[0].rate };
  }
  /** Stops at once: nothing more is made, and what's being made is thrown away. */
  function stop() { const old = run++; for (const w of waiting.values()) w.reject(new Error('stopped')); waiting = new Map(); if (proc) { proc.postMessage({ stop: old }); rest(); } }
  /** A reply as pieces of its own text. A very long one is read up to a point, and that is said aloud. */
  async function parts(text) {
    const mine = run, t = String(text || ''), gently = (x) => piecesGently(x, () => mine !== run); if (t.length <= LONGEST) return gently(t);
    return [...(await gently(t.slice(0, LONGEST).replace(/\S*$/, ''))), 'The rest is on your screen.'];
  }

  // ---- what the section in Me shows
  function status() {
    const wanted = shelf.wanted();
    const thanks = (x) => ({ text: x.credit, licence: x.licence.id, url: x.licence.url });
    return { speed, downloading: jobs.size > 0, credits: [...new Map([...Object.values(list.parts).filter((p) => p.platforms.includes('windows')), ...list.voices].map((x) => [x.credit, thanks(x)])).values()], voices: list.voices.map((v) => {
      const here = shelf.installed(v.id), n = here ? { total: 0, got: 0 } : shelf.need(v.id), job = jobs.get(v.id);
      return { id: v.id, name: v.name, accent: v.accent, gender: v.gender, about: v.about, engine: v.engine, grade: v.grade, installed: here, size: n.total, waiting: wanted.includes(v.id) && !here ? n.got : 0, stopped: wanted.includes(v.id) && !here && !job,
        frees: shelf.frees(v.id), busy: !!job, got: job ? job.got : n.got, total: job ? job.total : n.total, problem: problems.get(v.id) || null, sample: !!v.sample };
    }) };
  }
  const calm = () => { if (jobs.size) throw new Error('Wait for the download to finish first, or stop it.'); };
  /** Downloads one voice at a time; two could want the same shared part. */
  async function download(id) {
    shelf.voice(id); if (jobs.size) throw new Error('Another voice is still downloading.');
    const ctl = new AbortController(), job = { ctl, ...shelf.need(id) }; jobs.set(id, job); problems.delete(id); onChange();
    try { if (loaded === id) await close(); await shelf.download(id, ctl.signal, (p) => { Object.assign(job, p); onChange(); }); return true; } catch (e) { if (e.stopped) return false; problems.set(id, e.message); throw e; } finally { jobs.delete(id); onChange(); }
  }
  const cancel = (id) => { const j = jobs.get(id); if (j) j.ctl.abort(); return !!j; };
  function discard(id) { calm(); shelf.discard(id); problems.delete(id); onChange(); return true; }
  async function remove(id) { calm(); removing = true; problems.delete(id); try { await close(); await shelf.remove(id); return true; } catch (e) { problems.set(id, e.message); throw e; } finally { removing = false; onChange(); } }
  /** The short sample that comes with the app: { bytes, mime }. */
  function sample(id) { const v = shelf.voice(id); if (!v.sample || !/^[\w.-]+$/.test(v.sample.path)) throw new Error('No sample.'); return { bytes: fs.readFileSync(path.join(samplesDir, v.sample.path)), mime: 'audio/webm' }; }

  return { status, download, cancel, discard, remove, sample, warm, say, stop, close, parts };
}

/** Everything the window may ask, and nothing else. There is no operation that takes a recording. */
const OPS = {
  status: (v) => v.status(), sample: (v, id) => v.sample(id), download: (v, id) => v.download(id), cancel: (v, id) => v.cancel(id), discard: (v, id) => v.discard(id), remove: (v, id) => v.remove(id),
  parts: (v, text) => v.parts(text), warm: (v, id) => v.warm(id), stop: (v) => v.stop(),
  say: (v, id, text, o) => v.say(id, String(text || ''), { last: !(o && o.last === false), rate: o && o.rate, names: o && o.names && typeof o.names === 'object' ? o.names : {} }),
};
/** One question from the window, answered with { ok } or { error }. shelf(): the voices, made on first use. */
async function answer(shelf, op, args) {
  if (typeof op !== 'string' || !Object.prototype.hasOwnProperty.call(OPS, op)) return { error: 'not allowed' };
  try { return { ok: await OPS[op](shelf(), ...args) }; } catch (err) { return { error: err.message }; }
}

module.exports = { create, answer, OPS };
