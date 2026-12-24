// "Recordings of your voice, and hearing models trained on it": what the tuning tools (tools/hearlab) keep outside Atlas's folder.
// A box on Erase Atlas's page, ticked at first, because his voice is personal and personal things go (King Anjy, 2026-12-24).
//
// These aren't Atlas's folders, so the rule is the other way round here: a file goes only when it is certainly one those tools
// made. Three places, by their exact names, never through a link, never anything above them:
//   Documents\Atlas voice test, Documents\Atlas voice training   his takes: <id>.wav in the recorder's own format
//   <his user folder>\atlas-hear-tune\runs\<attempt>             prepared clips, the add-on, the tuned model, what it heard
// Everything else there stays, and the page names it: the tool's own Python, public recordings (speech), and an attempt trained
// only on public speakers, apart from what it wrote down of his test lines. Documents\Atlas voice clips is not his voice (Atlas's
// designed voices): nothing here knows that name.
'use strict';
const path = require('path');

const TAKES = ['Atlas voice test', 'Atlas voice training'];
const TAKE = /^[a-z][a-z0-9_]{0,40}\.wav$/, HALF = /^\.[a-z][a-z0-9_]{0,40}\.[0-9a-f]{8}\.part$/;   // record.py: "t12.wav", ".t12.9f01ab23.part"
/** What prepare, train, merge and judge write in an attempt's folder. */
const RUN = [/^(train|held)\.(jsonl|part)$/, /^(report|log)\.json(\.part)?$/, /^state\.pt(\.part)?$/, /^sound\/[A-Za-z0-9_.-]+\.wav$/, /^others\/(lines\.tsv|[a-z0-9_]+\.other\.wav)$/, /^best\/adapter\.(safetensors|json)(\.part)?$/,
  /^model(\.part)?\/([A-Za-z0-9_.-]+\.(json|txt)(\.part)?|[A-Za-z0-9_.-]+\.safetensors)$/, /^results\/(his|general|judge-[a-z]+)-(base|tuned)\.json$/, /^results\/server-(base|tuned)\.log$/, /^results\/verdict\.(json|txt)$/];
/** In an attempt trained on public speakers only, this alone is his: his fifty lines as they were heard, and the verdict that quotes them. */
const HIS_RESULTS = /^results\/(his-(base|tuned)\.json|verdict\.(json|txt))$/;

const kind = (fs, p) => { try { const st = fs.lstatSync(p); return st.isSymbolicLink() ? 'link' : st.isDirectory() ? 'dir' : st.isFile() ? 'file' : 'other'; } catch { return null; } };
const names = (fs, d) => { try { return fs.readdirSync(d); } catch { return []; } };
/** [path, kind] of all that isn't a plain folder under [dir], and its folders, deepest first. */
function walk(fs, dir) {
  const files = [], dirs = [];
  const go = (rel) => { for (const n of names(fs, path.join(dir, rel))) { const r = rel ? rel + '/' + n : n, k = kind(fs, path.join(dir, r)); if (k === 'dir') { go(r); dirs.push(r); } else files.push([r, k]); } };
  go(''); return { files, dirs };
}
/** Is it a recording as record.py saves it: WAV, one channel, 16,000 a second, 16 bits? */
function take(fs, p) {
  let fd; try { fd = fs.openSync(p, 'r'); const b = Buffer.alloc(36), n = fs.readSync(fd, b, 0, 36, 0); return n === 36 && b.toString('latin1', 0, 4) === 'RIFF' && b.toString('latin1', 8, 16) === 'WAVEfmt ' && b.readUInt16LE(20) === 1 && b.readUInt16LE(22) === 1 && b.readUInt32LE(24) === 16000 && b.readUInt16LE(34) === 16; }
  catch { return false; } finally { if (fd !== undefined) fs.closeSync(fd); }
}
/** crowd.py's report: made of public speakers, and of no recording of his. Anything less certain counts as his. */
function publicOnly(fs, run) {
  try { const r = JSON.parse(fs.readFileSync(path.join(run, 'report.json'), 'utf8')); return Array.isArray(r.source_sha256) && r.source_sha256.length === 0 && Number.isInteger(r.speakers) && r.speakers > 0 && !!r.sources && !('clips' in r); } catch { return false; }
}
/** The folder [name] of [up], for real: not a link, and really inside. */
function folder(fs, up, name) {
  if (!up) return null; const d = path.join(up, name);
  try { return kind(fs, d) === 'dir' && path.relative(fs.realpathSync.native(up), fs.realpathSync.native(d)) === name ? d : null; } catch { return null; }
}

/**
 * What the box covers, as it is now: [{ label, dir, gone, dirs, files, bytes, stays }], only places where something of his is. gone: files
 * under dir; dirs: folders to take away if they are empty then; stays: names of what isn't recognised, for the page.
 */
function plan({ fs, docs = null, home = null }) {
  const out = [], add = (label, dir, gone, dirs, stays) => { if (!gone.length) return; let bytes = 0; for (const f of gone) { try { bytes += fs.lstatSync(path.join(dir, f)).size; } catch {} } out.push({ label, dir, gone, dirs, files: gone.length, bytes, stays }); };
  for (const n of TAKES) {
    const d = folder(fs, docs, n); if (!d) continue; const gone = [], stays = [];
    for (const f of names(fs, d)) (kind(fs, path.join(d, f)) === 'file' && ((TAKE.test(f) && take(fs, path.join(d, f))) || HALF.test(f)) ? gone : stays).push(f);
    add('Documents → ' + n, d, gone, [''], stays);
  }
  const tune = folder(fs, home, 'atlas-hear-tune'), runs = tune && folder(fs, tune, 'runs');
  for (const n of runs ? names(fs, runs) : []) {
    const d = folder(fs, runs, n); if (!d) continue; const { files, dirs } = walk(fs, d), others = publicOnly(fs, d), gone = [], stays = [];
    for (const [f, k] of files) { if (k === 'file' && (others ? HIS_RESULTS : { test: (x) => RUN.some((r) => r.test(x)) }).test(f)) gone.push(f); else if (!others || !RUN.some((r) => r.test(f))) stays.push(f); }
    add('atlas-hear-tune → runs → ' + n, d, gone, others ? [] : [...dirs.filter((x) => /^(sound|others|best|model|model\.part|results)$/.test(x)), ''], stays);
  }
  return out;
}

module.exports = { plan, TAKES };
