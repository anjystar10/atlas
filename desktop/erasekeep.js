// What stays when Atlas is erased: only what it needs to work, so nothing has to be downloaded or set up again (King Anjy,
// 2026-12-24: "it shouldn't delete stuff like the model, the speech model, and all … Your personal information, everything
// should be gone"). Three folders of Atlas's data folder stay: the hearing engine, the voice engine and the downloaded voices.
//
// Inside them the same rule holds: a file stays only when it is known to be one Atlas downloaded or installed. Anything
// else counts as his and goes: a hearing model or an add-on tuned on his voice, a recording, notes, a half download. The two
// config.json files are written again with nothing in them but that the engine is installed and which plain model it uses.
//
// Not looked into: what pip put inside an engine's own Python (venv/Lib …). Atlas writes nothing there.
'use strict';
const path = require('path');
const HEAR = require('./atlashear').MODELS, SPEAK = require('./atlasvoice').MODELS;

const last = (id) => id.split('/').pop();
/** What a Python environment is made of, at its top. */
const VENV = new Set(['include', 'lib', 'lib64', 'scripts', 'bin', 'share', 'etc', 'pyvenv.cfg', '.gitignore']);
/** The files of a plain model, for a folder without its download notes. */
const MODEL_FILE = /^(config|generation_config|preprocessor_config|processor_config|chat_template|tokenizer|tokenizer_config|special_tokens_map|added_tokens|vocab|model\.safetensors\.index)\.json$|^model(-\d+-of-\d+)?\.safetensors$|^(merges\.txt|chat_template\.jinja|README\.md|LICENSE|\.gitattributes)$/;
/** A sign that a model was changed for him: merge.py's note (tools/hearlab/tune), or an add-on. */
const LEARNED = /^(atlas-tune\.json|adapter[^/]*)$/i;
const NOTES = '.cache/huggingface/download';

const list = (fs, d) => { try { return fs.readdirSync(d); } catch (e) { if (e && (e.code === 'ENOENT' || e.code === 'ENOTDIR')) return []; throw e; } };
const kind = (fs, p) => { try { const st = fs.lstatSync(p); return st.isSymbolicLink() ? 'link' : st.isDirectory() ? 'dir' : st.isFile() ? 'file' : 'other'; } catch { return null; } };
const json = (fs, p) => { try { return JSON.parse(fs.readFileSync(p, 'utf8')); } catch { return null; } };
function* files(fs, dir, rel = '') { for (const n of list(fs, dir)) { const r = rel ? rel + '/' + n : n, k = kind(fs, path.join(dir, n)); if (k === 'dir') yield* files(fs, path.join(dir, n), r); else yield [r, k]; } }

/**
 * A model's folder: { gone: files in it that go } or { gone: null } when all of it goes. The downloader (huggingface_hub) leaves a note
 * for every file it fetched, with the time; a file without one, or changed after it, isn't what was downloaded (its own rule).
 */
function model(fs, dir) {
  const all = [...files(fs, dir)], noted = kind(fs, path.join(dir, NOTES)) === 'dir', gone = [];
  if (all.some(([r]) => LEARNED.test(r))) return { gone: null };
  for (const [r, k] of all) {
    let ok = k === 'file';
    if (ok && r.startsWith('.cache/')) ok = /^\.cache\/huggingface\/(\.gitignore|CACHEDIR\.TAG|download\/[^/]+\.(metadata|lock))$/.test(r);
    else if (ok && noted) {
      let at = NaN; try { at = Number(fs.readFileSync(path.join(dir, NOTES, r + '.metadata'), 'utf8').split(/\r?\n/)[2]); } catch {}
      ok = Number.isFinite(at) && fs.statSync(path.join(dir, r)).mtimeMs / 1000 - 1 <= at;
      if (!ok && r.endsWith('.safetensors')) return { gone: null };   // the model itself was changed here: it learned from him
    } else if (ok) ok = MODEL_FILE.test(r);
    if (!ok) gone.push(r);
  }
  return all.some(([r]) => r.endsWith('.safetensors')) && kind(fs, path.join(dir, 'config.json')) === 'file' ? { gone } : { gone: null };
}

/** An engine's folder. models: id → is it kept in this folder (hearing), or by Hugging Face's own tool elsewhere (voice)? */
function engine(fs, dir, models, inside) {
  const gone = [], here = []; let venv = false;
  for (const n of list(fs, dir)) {
    const at = path.join(dir, n), k = kind(fs, at);
    if (n === 'venv' && k === 'dir') { venv = true; for (const m of list(fs, at)) if (!VENV.has(m.toLowerCase()) || kind(fs, path.join(at, m)) === 'link') gone.push('venv/' + m); continue; }
    const id = inside && k === 'dir' ? models.find((x) => last(x) === n) : null;
    if (id) { const m = model(fs, at); if (m.gone) { here.push(id); gone.push(...m.gone.map((r) => n + '/' + r)); continue; } }
    if (n !== 'config.json' || k !== 'file') gone.push(n);
  }
  const was = json(fs, path.join(dir, 'config.json')) || {}, can = inside ? here : models, use = can.includes(was.model) ? was.model : can[0];
  // it never finished installing, or its model learned from him and there is no plain one: what is there of the plain engine stays, and
  // Set Up Hearing goes on from it. Without its Python nothing of it works
  if (!venv || (!was.installed && !here.length)) return { gone: null };
  if (!was.installed || !use) return { gone: kind(fs, path.join(dir, 'config.json')) ? [...gone, 'config.json'] : gone, keep: true };
  return { gone, keep: true, config: JSON.stringify({ installed: true, model: use }) };
}

/** The downloaded voices: only files of Atlas's own list, whole. incoming/ (half downloads, and which he asked for) goes. */
function voices(fs, dir, shelf) {
  const known = new Map(); if (shelf) for (const [id, x] of [...Object.entries(shelf.parts), ...shelf.voices.map((v) => [v.id, v])]) known.set(id, new Map(x.files.map((f) => [f.path, f.size])));
  const gone = []; let kept = 0;
  for (const n of list(fs, dir)) {
    const has = known.get(n); if (!has || kind(fs, path.join(dir, n)) !== 'dir') { gone.push(n); continue; }
    const bad = [], good = []; for (const m of list(fs, path.join(dir, n))) { const at = path.join(dir, n, m); (kind(fs, at) === 'file' && fs.statSync(at).size === has.get(m) ? good : bad).push(n + '/' + m); }
    if (good.length) { kept++; gone.push(...bad); } else gone.push(n);
  }
  return kept ? { gone, keep: true } : { gone: null };
}

const FOLDERS = { 'atlas-hearing': (fs, d) => engine(fs, d, Object.values(HEAR), true), 'atlas-voice': (fs, d) => engine(fs, d, Object.values(SPEAK), false), voices: (fs, d, shelf) => voices(fs, d, shelf) };

/**
 * What goes from the kept folder [name] of [root]: { gone: paths under root, config: { file, text } to write, or null }. A folder with
 * nothing in it that is known to be needed goes as a whole, and so does a link in its place. shelf: Atlas's list of voices (tools/voices.json).
 */
function personalIn(fs, root, name, shelf = null) {
  const dir = path.join(root, name), k = kind(fs, dir); if (!k) return { gone: [], config: null };
  const r = k === 'dir' ? FOLDERS[name](fs, dir, shelf) : { gone: null };
  if (!r.gone) return { gone: [name], config: null };
  const file = path.join(dir, 'config.json'); let now = null; try { now = fs.readFileSync(file, 'utf8'); } catch {}
  return { gone: r.gone.map((x) => path.join(name, ...x.split('/'))), config: r.config && r.config !== now ? { file, text: r.config } : null };
}

module.exports = { personalIn, FOLDERS, VENV };
