// Where downloaded voices live: Atlas's data folder → voices. Each part of the list (the engine, a model, a voice) is one
// folder, and it's only there once every file in it has arrived whole and matched its checksum. Until then the files wait
// in voices/incoming, where nothing uses them; a stopped download carries on from there.
'use strict';
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

const ID = /^[A-Za-z0-9][A-Za-z0-9._-]{0,80}$/, SPARE = 200 * 1024 * 1024, STALL = 45_000;
const stopped = () => Object.assign(new Error('stopped'), { stopped: true });

/** Atlas's own list, checked before anything in it is trusted: plain names, https, sizes and checksums everywhere. */
function readList(file) {
  const list = JSON.parse(fs.readFileSync(file, 'utf8'));
  if (list.format !== 1) throw new Error('The list of voices is in a newer format.');
  const files = (fs_) => { for (const f of fs_) if (!ID.test(f.path) || !/^https:\/\//.test(f.url) || !(f.size > 0) || !/^[0-9a-f]{64}$/.test(f.sha256)) throw new Error('The list of voices has a bad entry: ' + f.path); };
  for (const [id, p] of Object.entries(list.parts)) { if (!ID.test(id)) throw new Error('bad part ' + id); files(p.files); }
  for (const v of list.voices) { if (!ID.test(v.id) || v.needs.some((n) => !list.parts[n])) throw new Error('bad voice ' + v.id); files(v.files); }
  return list;
}

/** SHA-256 of a file, read in pieces. */
const hashFile = (file) => new Promise((res, rej) => { const h = crypto.createHash('sha256'); fs.createReadStream(file, { highWaterMark: 1 << 20 }).on('data', (b) => h.update(b)).on('error', rej).on('end', () => res(h.digest('hex'))); });
const inside = (child, parent) => { const r = path.relative(path.resolve(parent), path.resolve(child)); return r === '' || (!r.startsWith('..') && !path.isAbsolute(r)); };

function create({ home, list, programDirs = [], get = fetch, space = (dir) => { const s = fs.statfsSync(dir); return s.bavail * s.bsize; }, wait = (ms) => new Promise((r) => setTimeout(r, ms)) }) {
  if (programDirs.some((d) => d && inside(home, d))) throw new Error("Voices can't be kept in the app's program folder.");
  const incoming = path.join(home, 'incoming');
  const voice = (id) => { const v = list.voices.find((x) => x.id === id); if (!v) throw new Error('There is no such voice.'); return v; };
  /** Everything a voice needs, as items of the list: [{ id, files }], shared parts first. */
  const itemsOf = (v) => [...v.needs.filter((n) => list.parts[n].platforms.includes('windows')).map((n) => ({ id: n, files: list.parts[n].files })), { id: v.id, files: v.files }];
  const dirOf = (id) => path.join(home, id);
  const sizeOf = (file) => { try { return fs.statSync(file).size; } catch { return -1; } };
  const there = (it) => it.files.every((f) => sizeOf(path.join(dirOf(it.id), f.path)) === f.size);
  const installed = (id) => itemsOf(voice(id)).every(there);
  const part = (it, f) => path.join(incoming, it.id, f.path + '.part');
  const total = (items) => items.reduce((a, it) => a + it.files.reduce((b, f) => b + f.size, 0), 0);
  const missing = (id) => itemsOf(voice(id)).filter((it) => !there(it));
  const got = (items) => items.reduce((a, it) => a + it.files.reduce((b, f) => { const done = sizeOf(path.join(incoming, it.id, f.path)); return b + (done === f.size ? done : Math.max(0, Math.min(f.size, sizeOf(part(it, f))))); }, 0), 0);
  /** { total, got }: bytes still to fetch for this voice, and how many of them are already waiting from a stopped download. */
  const need = (id) => { const m = missing(id); return { total: total(m), got: got(m) }; };

  /** One file into incoming, carrying on from what's there. A dropped connection is tried again; damage is not kept. */
  async function fetchFile(it, f, signal, onBytes) {
    const done = path.join(incoming, it.id, f.path), tmp = part(it, f);
    if (sizeOf(done) === f.size) return;   // (checked when it was put there; everything is checked once more before use)
    fs.mkdirSync(path.dirname(tmp), { recursive: true });
    for (let attempt = 0; ; attempt++) {
      if (signal.aborted) throw stopped();
      let from = Math.max(0, sizeOf(tmp)); if (from > f.size) { fs.rmSync(tmp, { force: true }); from = 0; }
      try {
        if (from < f.size) {
          const ctl = new AbortController(), stop = () => ctl.abort(); signal.addEventListener('abort', stop, { once: true });
          let timer = setTimeout(stop, STALL);
          try {
            const r = await get(f.url, { signal: ctl.signal, headers: from ? { Range: `bytes=${from}-` } : {} });
            if (!r.ok) throw Object.assign(new Error(`the server answered ${r.status}`), { final: r.status === 404 || r.status === 410 });
            if (from && r.status !== 206) from = 0;   // it sends the whole file again
            const out = fs.openSync(tmp, from ? 'a' : 'w');
            try {
              for await (const chunk of r.body) {
                clearTimeout(timer); timer = setTimeout(stop, STALL);
                from += chunk.length; if (from > f.size) throw Object.assign(new Error('it is larger than it should be'), { damaged: true });
                fs.writeSync(out, chunk); onBytes();
              }
            } finally { fs.closeSync(out); }
          } finally { clearTimeout(timer); signal.removeEventListener('abort', stop); }
        }
        if (signal.aborted) throw stopped();
        if (sizeOf(tmp) !== f.size) throw new Error('the connection dropped');
        if (await hashFile(tmp) !== f.sha256) throw Object.assign(new Error('it arrived damaged'), { damaged: true });
        fs.renameSync(tmp, done); return;
      } catch (e) {
        if (signal.aborted) throw stopped();
        if (e.damaged) fs.rmSync(tmp, { force: true });
        if (e.code === 'ENOSPC') throw new Error('This PC ran out of disk space.');
        if (e.final || attempt >= 3) throw new Error(`${f.path} couldn't be downloaded: ${e.name === 'AbortError' ? 'no answer' : e.message}.`);
        await wait(1000 * 2 ** attempt);
      }
    }
  }

  /** Downloads what [id] still needs. A part appears in its folder all at once, only when every file in it is right. */
  async function download(id, signal, onProgress = () => {}) {
    const items = missing(id), all = total(items); fs.mkdirSync(incoming, { recursive: true });
    const left = all - got(items);
    if (space(home) < left + SPARE) throw new Error(`There isn't enough disk space: this needs ${Math.ceil((left + SPARE) / 1e6)} MB free.`);
    let last = 0, moved = 0;
    const tell = (force) => { const now = Date.now(); if (force || now - last > 250) { last = now; onProgress({ got: moved + got(items.filter((it) => !there(it))), total: all }); } };
    tell(true);
    for (const it of items) {
      for (const f of it.files) await fetchFile(it, f, signal, () => tell(false));
      if (signal.aborted) throw stopped();
      fs.rmSync(dirOf(it.id), { recursive: true, force: true });
      fs.renameSync(path.join(incoming, it.id), dirOf(it.id)); moved += it.files.reduce((a, f) => a + f.size, 0); tell(true);
    }
  }
  /** Throws away what a stopped download left behind (parts another voice already has are not in there). */
  function discard(id) { for (const it of itemsOf(voice(id))) fs.rmSync(path.join(incoming, it.id), { recursive: true, force: true }); }
  /** Removes a voice, and the parts no other downloaded voice needs. */
  function remove(id) {
    const v = voice(id); discard(id); fs.rmSync(dirOf(v.id), { recursive: true, force: true });
    const kept = new Set(list.voices.filter((o) => o.id !== id && there({ id: o.id, files: o.files })).flatMap((o) => o.needs));
    for (const n of v.needs) if (!kept.has(n)) fs.rmSync(dirOf(n), { recursive: true, force: true });
  }
  /** Bytes deleting this voice would give back. */
  const frees = (id) => { const v = voice(id), kept = new Set(list.voices.filter((o) => o.id !== id && there({ id: o.id, files: o.files })).flatMap((o) => o.needs)); return total(itemsOf(v).filter((it) => it.id === id || !kept.has(it.id))); };
  /** Forgets one part that turned out damaged, so it's downloaded again and never half used. */
  const drop = (itemId) => { if (ID.test(itemId)) fs.rmSync(dirOf(itemId), { recursive: true, force: true }); };
  /** The files of a voice with their checksums, code first, for the check right before use. */
  const filesOf = (id) => itemsOf(voice(id)).flatMap((it) => it.files.map((f) => ({ item: it.id, file: path.join(dirOf(it.id), f.path), sha256: f.sha256 })));

  return { voice, itemsOf, installed, need, download, discard, remove, frees, drop, filesOf, dirOf };
}

module.exports = { create, readList, hashFile, inside };
