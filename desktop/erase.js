// Erase Atlas: takes Atlas on this PC back to how it was when it was first installed (Me, the last button; asked for by
// King Anjy, 2026-12-23). The page is renderer/erase.js; what is erased is eraselist.js; the proof that it's him is hello.js.
//
// Only he can do it. No tool, bot, connection, Device Link message or voice command leads here: the one way in is the
// page, in the main window. While it is under way, everything that could act for the AI or the phone is refused
// (guard()), a tap from the phone cancels it, and Windows Hello asks him in Windows' own window. The order of the steps
// and the times between them are kept here, not in the page.
//
// How it erases. Nothing is deleted while Atlas runs. When the countdown ends, one small file (.erasing) is written, and
// Atlas closes and starts again. Every start looks for that file before anything else: before the browser inside Atlas,
// before any window, before any store is read. If it's there, the erasing runs to its end and the file goes last. So a
// power cut, a crash or a killed Atlas at any point ends the same way: the next start finishes, and Atlas never opens
// half-erased. If something can't be deleted, Atlas says so and closes, and the next start tries again.
//
// It erases what is his and keeps what Atlas needs to work: the hearing and voice engines, their plain models and the voices he
// downloaded (King Anjy, 2026-12-24; erasekeep.js).
//
// It unlinks first: the sync code goes before anything else, so no deletion is ever recorded or sent. The other device
// and the encrypted copy in the cloud keep everything.
//
// Only inside Atlas's own folder: the folder is checked before anything is written (ownFolder), a link or junction in it
// is removed as a link and never followed, and a copy of Atlas run from its source refuses unless ATLAS_DATA names a
// made-up folder, so no test can ever erase the real one.
'use strict';
const path = require('path');
const crypto = require('crypto');
const nodeFs = require('fs');
const { STORES, MARKER, LOCKS, known } = require('./eraselist');
const { personalIn } = require('./erasekeep');
const { plan: voicePlan, TAKES: VOICE_TAKES } = require('./erasevoice');

/** After an error that leaves it open whether the marker is there. */
const UNSURE = 'Something went wrong while Atlas was starting to erase. It may erase itself the next time it starts.';
const WORD = 'ERASE ATLAS', COUNT_MS = 10_000, SEEN_MS = 700, BEAT_MS = 2_000, REMOTE_MS = 60_000;
const WIN = process.platform === 'win32';
class Stop extends Error { constructor(m) { super(m); this.plain = true; } }   // plain: a sentence to show as it is
const gone = (e) => !!e && (e.code === 'ENOENT' || e.code === 'ENOTDIR');
const norm = (p) => { const s = path.resolve(p); return WIN || process.platform === 'darwin' ? s.toLowerCase() : s; };
const within = (p, dir) => { const a = norm(p), d = norm(dir); return a === d || a.startsWith(d.endsWith(path.sep) ? d : d + path.sep); };
const napSync = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);

// ------------------------------------------------------------------ which folder

/**
 * The real path of Atlas's data folder, or an error when it isn't certainly that. usual: where it always is
 * (%APPDATA%\Atlas). chosen: ATLAS_DATA, or null. holders: folders of his that must never be it or be inside it.
 */
function ownFolder({ fs = nodeFs, dir, usual, chosen, packaged, holders = [], testing = false }) {
  const no = (why) => new Stop(`Atlas's own folder isn't what Atlas expects (${why}), so nothing was erased.`);
  if (!chosen && (!packaged || testing)) throw new Stop('This copy of Atlas runs from its source, so it erases nothing unless ATLAS_DATA names a made-up folder.');
  if (norm(dir) !== norm(chosen || usual)) throw no('it is somewhere else');
  let st; try { st = fs.lstatSync(dir); } catch { throw no("it can't be read"); }
  if (st.isSymbolicLink() || !st.isDirectory()) throw no('it is a link to another place');
  const real = fs.realpathSync.native(dir);
  if (chosen && !packaged) { let u = usual; try { u = fs.realpathSync.native(usual); } catch {} if (within(real, u) || within(u, real)) throw new Stop("ATLAS_DATA names the real Atlas's folder, so nothing was erased."); }
  if (path.dirname(real) === real) throw no('it is a whole drive');
  for (const h of holders.filter(Boolean)) { let r = h; try { r = fs.realpathSync.native(h); } catch {} if (within(r, real)) throw no('it holds other things of yours'); }
  const names = fs.readdirSync(real);
  if (!names.some((n) => n === MARKER || n === 'state.json' || n === 'prefs.json')) throw no("Atlas's files aren't in it");
  // the usual folder is Atlas's alone, so whatever else is in it goes too; a chosen one could hold anything
  if (chosen) { const odd = names.filter((n) => !known(n)); if (odd.length) throw no(`it also holds ${odd.slice(0, 3).join(', ')}`); }
  return real;
}

// ------------------------------------------------------------------ deleting

/** Deletes [p] and all it holds, inside [root] only. A link goes as a link: what it leads to is never touched. */
function remove(fs, p, root) {
  if (!within(p, root) || norm(p) === norm(root)) throw new Error('outside');
  let st; try { st = fs.lstatSync(p); } catch (e) { if (gone(e)) return; throw e; }
  if (st.isSymbolicLink()) { try { fs.unlinkSync(p); } catch (e) { if (gone(e)) return; fs.rmdirSync(p); } return; }
  if (st.isDirectory()) {
    // a drive mounted in a folder isn't always told apart as a link: it leads out of the root, so only the mount goes
    if (within(fs.realpathSync.native(p), fs.realpathSync.native(root))) {
      let first = null;
      for (const n of fs.readdirSync(p)) { try { remove(fs, path.join(p, n), root); } catch (e) { first = first || e; } }   // one that's held doesn't keep the rest
      if (first) throw first;
    }
    fs.rmdirSync(p); return;
  }
  try { fs.unlinkSync(p); } catch (e) {
    if (gone(e)) return;
    if (!['EPERM', 'EACCES'].includes(e.code) || st.nlink > 1) throw e;
    fs.chmodSync(p, 0o600); fs.unlinkSync(p);   // read-only (Python's and git's files often are)
  }
}
/** Deletes every one of [names] in [root], trying again while a program that is closing still holds one. Returns those left. */
function removeAll({ fs, root, names, until, nap = napSync, now = Date.now }) {
  let left = names;
  for (;;) {
    left = left.filter((n) => { try { remove(fs, path.join(root, n), root); return false; } catch (e) { return !gone(e); } });
    if (!left.length || now() >= until) return left;
    nap(200);
  }
}

// ------------------------------------------------------------------ the erasing itself, at a start

/** Takes a marker away again. True only when it's certainly gone: then nothing is erased at the next start. */
function unmark(fs, dir) { try { fs.unlinkSync(path.join(dir, MARKER)); } catch {} try { fs.lstatSync(path.join(dir, MARKER)); return false; } catch (e) { return gone(e); } }
/** Is an erase under way here? A leftover .erasing.tmp was never confirmed, so it isn't one. */
const underWay = (fs, dir) => { try { fs.lstatSync(path.join(dir, MARKER)); return true; } catch (e) { return !gone(e); } };

/** The confirmed erase, written so that a power cut leaves all of it or none of it. */
function writeMarker(fs, dir, ticked) {
  const t = ticked && typeof ticked === 'object' ? ticked : { files: ticked };
  const f = path.join(dir, MARKER), tmp = f + '.tmp', text = JSON.stringify({ v: 2, files: t.files === true, projects: t.projects === true, voice: t.voice === true });
  const fd = fs.openSync(tmp, 'w'); try { fs.writeSync(fd, text); fs.fsyncSync(fd); } finally { fs.closeSync(fd); }
  if (fs.readFileSync(tmp, 'utf8') !== text) { fs.rmSync(tmp, { force: true }); throw new Error('not written'); }
  fs.renameSync(tmp, f);
}

const STEPS = ['unlink', 'keys', 'data', 'browser', 'files', 'windows'];
/**
 * Erases what is his, from the first step, whatever an earlier try got to; what Atlas needs to work stays (erasekeep.js, with
 * shelf: Atlas's list of voices). root: ownFolder()'s answer. docs: his Documents, or null
 * (then the bots' files stay). windows(): turns off Start With Windows. Returns { left: names in Atlas's folder that
 * couldn't go (then the marker stays too), filesLeft: true when some of the bots' files couldn't }. onStep: told after each (tests stop there).
 */
function finish({ fs = nodeFs, root, docs = null, home = null, shelf = null, windows = () => {}, waitMs = 20_000, nap = napSync, now = Date.now, onStep = () => {} }) {
  if (!underWay(fs, root)) throw new Stop('No erase was confirmed here, so nothing was erased.');
  let ticked = {}; try { ticked = JSON.parse(fs.readFileSync(path.join(root, MARKER), 'utf8')) || {}; } catch {}   // damaged: his files in Documents stay
  const until = now() + waitMs, held = [];
  const here = (pick) => fs.readdirSync(root).filter((n) => n !== MARKER && !LOCKS.includes(n) && pick(known(n)));
  const kept = () => here((k) => k && k.keep);
  let filesLeft = false;
  for (const step of STEPS) {
    if (step === 'files') for (const [n, on] of [['Atlas Bot', ticked.files === true], ['Atlas Projects', ticked.projects === true]]) { if (on && !removeDocs({ fs, docs, name: n, until, nap, now })) filesLeft = true; }
    if (step === 'files') { if (ticked.voice === true && !removeVoice({ fs, docs, home, until, nap, now })) filesLeft = true; }
    else if (step === 'windows') windows();
    // the last of the folder's steps takes everything that is still there, known to the list or not
    else held.push(...removeAll({ fs, root, names: here((k) => (step === 'browser' ? !k || (k.what !== 'lock' && !k.keep) : k && k.step === step && !k.keep)), until, nap, now }));
    if (step === 'data') {
      for (const n of kept()) {
        const p = personalIn(fs, root, n, shelf); held.push(...removeAll({ fs, root, names: p.gone, until, nap, now }));
        if (p.config) { try { const tmp = p.config.file + '.tmp'; fs.writeFileSync(tmp, p.config.text); fs.renameSync(tmp, p.config.file); } catch { held.push(n); } }
      }
      if (!removeTradingLog({ fs, docs, until, nap, now })) filesLeft = true;
    }
    if (step === 'unlink' && held.length) return { left: held, filesLeft };   // still linked: nothing else is touched
    onStep(step);
  }
  // what is still his: everything but the kept folders, and in those whatever isn't known to be needed
  const left = here((k) => !(k && k.keep)); for (const n of kept()) { const p = personalIn(fs, root, n, shelf); left.push(...p.gone, ...(p.config ? [path.join(n, 'config.json')] : [])); }
  if (left.length) return { left, filesLeft };
  fs.unlinkSync(path.join(root, MARKER)); onStep('marker');
  return { left: [], filesLeft };
}

/** Documents\Atlas Bot (or Atlas Projects), for real: null when it isn't there or is a link to another place (then it isn't Atlas's to delete). */
function botFolder(fs, docs, name = 'Atlas Bot') {
  if (!docs) return null;
  const f = path.join(docs, name);
  try { const st = fs.lstatSync(f); if (!st.isDirectory() || st.isSymbolicLink()) return null; return within(fs.realpathSync.native(f), fs.realpathSync.native(docs)) ? f : null; } catch { return null; }
}
/** They aren't Atlas's data: one that is open in another program stays and is told, and never keeps Atlas shut. */
function removeDocs({ fs, docs, name, until, nap, now }) {
  if (!docs) return false;
  const f = botFolder(fs, docs, name); if (!f) { try { fs.lstatSync(path.join(docs, name)); return false; } catch { return true; } }
  return !removeAll({ fs, root: docs, names: [name], until: Math.min(until, now() + 5000), nap, now }).length;
}

/** Recordings of his voice and what learned from it, outside Atlas's folder: exactly the files erasevoice.js knows, then the folders that are empty. */
function removeVoice({ fs, docs, home, until, nap, now }) {
  let all = true;
  for (const p of voicePlan({ fs, docs, home })) {
    if (removeAll({ fs, root: p.dir, names: p.gone, until: Math.min(until, now() + 5000), nap, now }).length) all = false;
    for (const d of p.dirs) { try { fs.rmdirSync(path.join(p.dir, d)); } catch {} }   // (only an empty one goes)
  }
  return all;
}

/** The history of his trades, which trading.js writes among the bots' files: it goes with the accounts, ticked or not. Only that one file. */
function removeTradingLog({ fs, docs, until, nap, now }) {
  const f = botFolder(fs, docs); if (!f) return true;
  const dir = path.join(f, 'Trading'); try { const st = fs.lstatSync(dir); if (st.isSymbolicLink() || !st.isDirectory()) return true; } catch { return true; }
  const ok = !removeAll({ fs, root: dir, names: ['trading-log.csv'], until: Math.min(until, now() + 5000), nap, now }).length;
  try { fs.rmdirSync(dir); } catch {}   // (only when nothing else is in it)
  return ok;
}

// ------------------------------------------------------------------ what is there, with real numbers

const readJson = (fs, f) => { try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch { return null; } };
const len = (a) => (Array.isArray(a) ? a.length : 0);
/** Files and bytes under [p] (links not followed); stops counting at [most] so a big folder can't hold Atlas up. */
function measure(fs, p, most = 60_000) {
  let files = 0, bytes = 0; const todo = [p];
  while (todo.length && files < most) {
    const at = todo.pop(); let st; try { st = fs.lstatSync(at); } catch { continue; }
    if (st.isDirectory()) { try { for (const n of fs.readdirSync(at)) todo.push(path.join(at, n)); } catch {} } else if (st.isFile()) { files++; bytes += st.size; }
  }
  return { files, bytes, more: todo.length > 0 };
}
/** The page's numbers, read from what is really saved. prefs: the settings with the secrets in (secrets.js); signins: how many. */
function look({ fs = nodeFs, root, docs, home = null, prefs = {}, signins = 0, codeLocked = false, now = Date.now }) {
  const j = (n) => readJson(fs, path.join(root, n)), st = j('state.json') || {}, bots = j('bots.json'), botx = j('botx.json') || {}, conn = j('connections.json') || {}, trade = j('trading.json') || {};
  const keys = prefs.keys && typeof prefs.keys === 'object' ? Object.values(prefs.keys) : [], voice = ['atlas-voice', 'atlas-hearing', 'voices'].map((n) => measure(fs, path.join(root, n))).reduce((a, m) => a + m.bytes, 0);
  const bf = botFolder(fs, docs), pf = botFolder(fs, docs, 'Atlas Projects'), none = { files: 0, bytes: 0, more: false }, there = (at) => { try { return fs.lstatSync(at).isDirectory(); } catch { return false; } };
  return { messages: len(j('chat.json')), reminders: len(st.tasks), memories: len(st.memories), log: len(st.log), bots: len(botx.specialists), jobs: len(Array.isArray(bots) ? bots : bots && bots.jobs),
    keys: keys.reduce((a, k) => a + len(k), 0), signins, email: !!(j('email.json') || {}).email, connections: len(conn.servers) + len(conn.apis), trading: len(trade.accounts),
    // his voice, which the tuning tools keep elsewhere (erasevoice.js): what the box covers, by name
    recordings: voicePlan({ fs, docs, home }).map(({ label, files, bytes, stays }) => ({ label, files, bytes, stays: stays.slice(0, 3), more: Math.max(0, stays.length - 3) })),
    coins: (Array.isArray(trade.accounts) ? trade.accounts : []).some((a) => a && a.broker === 'bybit'), projects: pf ? measure(fs, pf) : none,
    engines: voice, link: linkOf({ fs, root, prefs, codeLocked, now }), files: bf ? measure(fs, bf) : none };
}

/**
 * What this PC really knows about the link, from its last sync: only that is told (renderer/erase.js linkWords). Another
 * device was there when it last said so, no more: it may have been erased or unlinked since, and nobody would tell this PC.
 * others: { platform, seen, old } by this PC's clock, latest first. old: it was last there before this link began, so it may be this very PC
 * from before an erase, which comes back under a new name and never speaks again (R23-R8). pending: changes sync noted but hasn't sent. after: something was
 * saved here after the last sync (the 5 s: sync saves what it took in just after it is done).
 */
function linkOf({ fs = nodeFs, root, prefs = {}, codeLocked = false, now = Date.now }) {
  const st = readJson(fs, path.join(root, 'sync-state.json')) || {}, skew = Number(st.skew) || 0, lastAt = Math.min(Number(st.lastAt) || 0, now());
  const others = Object.entries(st.devices || {}).filter(([id, d]) => id !== st.device && d && typeof d === 'object').map(([, d]) => ({ platform: String(d.platform || ''), seen: Math.min(now(), Math.max(0, (Number(d.said) || 0) - skew)) })).map((o) => ({ ...o, old: o.seen <= (Number(prefs.linkBegan) || 0) })).sort((a, b) => b.seen - a.seen);
  const after = ['state.json', 'chat.json', 'bots.json', 'botx.json', 'threads.json'].some((n) => { try { return fs.statSync(path.join(root, n)).mtimeMs > lastAt + 5000; } catch { return false; } });
  return { linked: !!prefs.syncCode, codeLocked: !!codeLocked, others, lastAt, pending: Object.keys(st.dirty || {}).length, tooBig: Object.keys(st.tooBig || {}).length, after };
}

// ------------------------------------------------------------------ what has to wait

/** Why nothing may be erased now, in plain words ([] = nothing in the way). Whatever can't be checked is in the way. */
async function inTheWay({ fs = nodeFs, root, trade, voiceInstalling = () => false, hearInstalling = () => false, remoteAt = () => 0, shielded = () => false, now = Date.now }) {
  const out = [];
  const f = path.join(root, 'bots.json');
  let bots = []; try { const t = fs.readFileSync(f, 'utf8'), v = JSON.parse(t); bots = Array.isArray(v) ? v : v.jobs; if (!Array.isArray(bots)) throw new TypeError(); } catch (e) { bots = []; if (!gone(e)) out.push("Atlas can't check whether a bot is working."); }
  const busy = bots.filter((b) => !b || !['completed', 'failed', 'cancelled', 'paused'].includes(b.state));
  if (busy.length) out.push(`${busy.length === 1 ? 'A bot is' : busy.length + ' bots are'} still at work or waiting for your answer. Finish or stop ${busy.length === 1 ? 'it' : 'them'} on the Bots page first.`);
  out.push(...await tradesInTheWay({ fs, root, trade }));
  if (voiceInstalling()) out.push('Atlas Voice is being installed. Wait until that is done.');
  if (hearInstalling()) out.push('Atlas Hearing is being installed. Wait until that is done.');   // its installer is a program of its own: it would go on writing after the erase
  if (now() - remoteAt() < REMOTE_MS) out.push('Your phone is controlling this PC. Only you, at this PC, can erase Atlas here.');
  if (shielded()) out.push('Atlas is typing or clicking on this PC. Wait until it is done.');
  return out;
}
async function tradesInTheWay({ fs, root, trade }) {
  const CANT = "Atlas can't check your trading accounts just now, so it erases nothing. Try again, or remove the account in Me → Trading first.";
  let accounts;
  try { const d = JSON.parse(fs.readFileSync(path.join(root, 'trading.json'), 'utf8')); accounts = d.accounts === undefined ? [] : d.accounts; if (!Array.isArray(accounts)) return [CANT]; } catch (e) { if (gone(e)) return []; return [CANT]; }
  const out = [];
  for (const a of accounts) {
    let said = ''; try { said = String((await trade(a.id)).out); } catch {}
    const pos = /^Positions: (.+)\.$/m.exec(said), ord = /^Open orders: (.+)\.$/m.exec(said);
    if (!pos || !ord) return [CANT];
    // Bybit here is spot only, without borrowing (brokers.js): what it calls positions are coins he owns. They are nobody's to watch, and stay his.
    // A minus would be something owed, so that counts as open. Anything else that is open would be left with nobody watching it.
    const coins = a.broker === 'bybit' && /\(Bybit spot\)/.test(said) && !/(^|; )\S+ -/.test(pos[1]);
    if ((pos[1] !== 'none' && !coins) || ord[1] !== 'none') out.push(`${a.name || 'A trading account'} has an open ${ord[1] !== 'none' ? 'order' : 'trade'}, and nobody would be watching it. Close or cancel it first, or remove the account in Me → Trading: then only the broker looks after it.`);
  }
  return out;
}

// ------------------------------------------------------------------ the copy he can save first

const COPIED = ['state.json', 'chat.json', 'threads.json', 'bots.json', 'botx.json', 'triggers-state.json'];
const PRIVATE = /key|token|secret|passw|code|inbox/i, HIDDEN = '[taken out by Atlas]';
/** Every string in [v] through [f], and the whole without the settings whose name says they are private. */
const mapStrings = (v, f) => (typeof v === 'string' ? f(v) : Array.isArray(v) ? v.map((x) => mapStrings(x, f)) : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [f(k), mapStrings(x, f)])) : v);
/**
 * The text that finds any of [secrets], whatever its letters' case is and wherever it has spaces or dashes: an app password
 * is shown as "abcd efgh" and used as "abcdefgh". Short ones would match ordinary words, so 6 characters at least (the page says so).
 */
function finder(secrets) {
  const all = [...new Set(secrets.filter((s) => typeof s === 'string').map((s) => s.replace(/[\s-]/g, '')).filter((s) => s.length >= 6))].sort((a, b) => b.length - a.length);
  return all.length ? new RegExp(all.map((s) => [...s].map((c) => c.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('[\\s-]*')).join('|'), 'gi') : null;
}
/** The copy's text: what he wrote and made in Atlas, readable, with no key, password or code in it. */
function copyText({ fs = nodeFs, root, prefs = {}, secrets = [], version = '', now = Date.now }) {
  const re = finder(secrets), clean = (s) => (re ? s.replace(re, HIDDEN) : s), data = {};
  for (const n of COPIED) {
    let t; try { t = fs.readFileSync(path.join(root, n), 'utf8'); } catch (e) { if (gone(e)) continue; throw e; }
    data[n.replace('.json', '')] = mapStrings(JSON.parse(t), clean);   // one that can't be read stops the copy: never a copy with a hole in it
  }
  data.settings = mapStrings(Object.fromEntries(Object.entries(prefs).filter(([k]) => !PRIVATE.test(k) && !/^link/.test(k))), clean);
  return JSON.stringify({ what: 'A copy of what was in Atlas on this PC. Atlas took out the keys, passwords and link code it knows; one shorter than 6 characters, or one Atlas was never given, can still be where he wrote it. Atlas cannot load it back in yet.', format: 'atlas-copy', v: 1, madeAt: new Date(now()).toISOString(), atlas: version, data }, null, 1);
}
const sha = (b) => crypto.createHash('sha256').update(b).digest('hex');
/** Reads the saved copy back from disk: exactly what was written, whole, and with none of [secrets] in it. */
function checkCopy(fs, file, want, secrets) {
  const b = fs.readFileSync(file), o = JSON.parse(b.toString('utf8')), re = finder(secrets);
  if (sha(b) !== want || o.format !== 'atlas-copy' || !o.data) throw new Error('not the same');
  if (re && re.test(b.toString('utf8'))) throw new Error('a secret is in it');
}

// ------------------------------------------------------------------ the steps he goes through

/**
 * One erase, step by step: look → word (typed, then the red button) → Windows Hello → 10 seconds → begin(). [d]: look(),
 * inTheWay(), hello(), copyOk(), visible(), begin(files). Each call names the erase it belongs to, comes no sooner than
 * 700 ms after the step before was shown (as renderer/steady.js asks of a press), and nothing is remembered once it's cancelled.
 */
function createFlow(d, { clock = () => Number(process.hrtime.bigint() / 1_000_000n), later = setTimeout } = {}) {
  let f = null;
  const drop = (why) => { if (f && f.step !== 'erasing') { const w = f.waiting; f = null; last = why || null; if (w) clearTimeout(w); } };
  let last = null;
  const mine = (id) => f && typeof id === 'string' && f.id === id;
  const STALE = 'That was cancelled. Start again.';
  return {
    /** Is one past its first page? Then nothing else of Atlas's may act (guard()). */
    active: () => !!f && f.step !== 'look', erasing: () => !!f && f.step === 'erasing', cancel: drop,
    async look() {
      if (f && f.step === 'erasing') return { error: 'Atlas is erasing.' };
      drop(); last = null;
      const me = { id: crypto.randomUUID(), step: 'look', at: clock() }; f = me;
      const r = { id: me.id, ...(await d.look()), waits: await d.inTheWay() }, can = await d.can();   // (said here already, not only after he typed)
      if (can !== 'Available') r.waits.push(d.why(can));
      me.at = clock(); return r;
    },
    /** The red button, with what he typed. Asks Windows Hello, then starts the countdown. */
    async go(id, word, files, projects, voice) {
      if (!mine(id) || f.step !== 'look') return { error: STALE };
      const me = f;
      if (clock() - me.at < SEEN_MS) return { error: 'That was too quick. Look at it, then press again.' };
      if (word !== WORD) return { error: `Type ${WORD} exactly, in capitals.` };
      if (!d.visible()) { drop(); return { error: STALE }; }
      me.step = 'checking'; me.files = files === true; me.projects = projects === true; me.voice = voice === true;
      const back = (error) => { if (f === me) { me.step = 'look'; me.at = clock(); } return { error }; };
      const waits = await d.inTheWay(); if (f !== me) return { error: last || STALE };
      if (waits.length) return back(waits[0]);
      const no = d.copyOk(); if (no) return back(no);
      me.step = 'hello';
      const said = await d.hello(); if (f !== me) return { error: last || STALE };
      if (said !== 'Verified') return back(d.why(said));
      if (!d.visible()) { drop(); return { error: STALE }; }
      me.step = 'count'; me.end = clock() + COUNT_MS; me.beat = clock();
      // the count is kept here; the page only shows it, and has to keep asking: a page that is gone or frozen stops it
      const tick = async () => {
        if (f !== me) return;
        const t = clock();
        if (t - me.beat > BEAT_MS || !d.visible()) return drop("Atlas's window was put away, so nothing was erased.");
        if (t < me.end) { me.waiting = later(tick, 100); return; }
        me.step = 'last';
        let w; try { w = await d.inTheWay(); } catch { w = ["Atlas couldn't check that nothing is at work, so nothing was erased."]; }
        if (f !== me) return;
        const c = d.copyOk(); if (w.length || c) return drop(w[0] || c);
        if (!d.visible()) return drop("Atlas's window was put away, so nothing was erased.");
        me.step = 'erasing';
        try { d.begin(me.files, me.projects, me.voice); } catch (e) { f = null; last = e.plain ? e.message : UNSURE; }   // (begin says "nothing was erased" only when that is certain)
      };
      me.waiting = later(tick, 100);
      return { ok: true, ms: COUNT_MS };
    },
    /** The page asks 5 times a second while it counts. */
    left(id) {
      if (!mine(id)) return { stopped: true, why: last };
      if (f.step === 'count') { f.beat = clock(); return { ms: Math.max(0, f.end - clock()) }; }
      return { ms: 0, erasing: f.step === 'erasing' };
    },
    stop(id) { if (mine(id)) drop(); return true; },
  };
}

// ------------------------------------------------------------------ in the app (main.js)

/** What the AI, bots, connections and the phone act through: refused while an erase is under way. The word is the shape each answers in. */
const HANDS = new Set(['pc:run', 'screen', 'bot:browser', 'bot:files', 'projects:run', 'conn', 'mail', 'trade:run', 'self:install', 'file:load', 'attach:take', 'device:start-ollama', 'voice:install', 'hear:install', 'hear:start']);
const BUSY = 'Atlas is about to be erased, so it does nothing else now.';
let remoteAt = -Infinity, flow = null;

/** Goes around every ipcMain.handle made after it (main.js calls it before the first). */
function guard(ipcMain) {
  remoteAt = -Infinity; flow = null;
  const handle = ipcMain.handle.bind(ipcMain);
  ipcMain.handle = (channel, fn) => handle(channel, (e, ...a) => {
    if (channel === 'remote:input') { remoteAt = Date.now(); if (flow) flow.cancel('Your phone is controlling this PC, so nothing was erased.'); }
    if (flow && flow.erasing()) { if (channel === 'erase') return { erasing: true }; throw new Error(BUSY); }   // nothing is read, written or sent any more
    if (flow && flow.active() && HANDS.has(channel) && !(channel === 'conn' && a[0] === 'list')) return { error: BUSY, out: 'Error: ' + BUSY };
    return fn(e, ...a);
  });
}

const fakeHello = (app) => (!app.isPackaged && process.env.ATLAS_DATA && process.env.ATLAS_HELLO) || null;   // test hook: the answer Windows would give, in a source copy with made-up data only
function folderOf(app) {
  const get = (n) => { try { return app.getPath(n); } catch { return null; } };
  return ownFolder({ dir: app.getPath('userData'), usual: path.join(app.getPath('appData'), 'Atlas'), chosen: process.env.ATLAS_DATA || null, packaged: app.isPackaged, testing: !!process.env.NODE_TEST_CONTEXT || !!process.env.ATLAS_SHOT,
    holders: [...['home', 'appData', 'documents', 'desktop', 'downloads', 'pictures', 'music', 'videos', 'temp'].map(get), process.env.LOCALAPPDATA, path.dirname(process.execPath), __dirname] });
}
/** His Documents; with made-up data, only a made-up Documents (ATLAS_DOCS), never the real one. */
function docsOf(app) { if (process.env.ATLAS_DATA || !app.isPackaged) return process.env.ATLAS_DATA && process.env.ATLAS_DOCS ? process.env.ATLAS_DOCS : null; try { return app.getPath('documents'); } catch { return null; } }

/** Start With Windows is this copy's only when it's the installed one: a source copy has the same name in Windows. */
function windowsOff(app) { if (app.isPackaged && !process.env.ATLAS_DATA) { try { app.setLoginItemSettings({ openAtLogin: false, args: ['--hidden'] }); } catch {} } }

/**
 * Stops what still runs out of Atlas's own data folder and so holds its files: the voice and hearing engines. They stop by
 * themselves with Atlas, but an environment's python.exe only starts the real one, which can outlive it (seen on his laptop,
 * 2026-12-24). Only a program whose own file is in [root], or a Python that has files of [root] loaded; nothing else of his.
 */
function stopHolders(root, run = require('child_process').execFileSync) {
  if (!WIN) return;
  const script = `$ErrorActionPreference = 'SilentlyContinue'; $root = $env:ATLAS_ERASE_ROOT.TrimEnd('\\') + '\\'
function Mine($f) { $f -and $f.StartsWith($root, [StringComparison]::OrdinalIgnoreCase) }
Get-Process | Where-Object { $_.Id -ne $PID -and ((Mine $_.Path) -or ($_.ProcessName -like 'python*' -and @($_.Modules | Where-Object { Mine $_.FileName }).Count)) } | ForEach-Object { Stop-Process -Id $_.Id -Force }`;
  try {
    run(path.join(process.env.SystemRoot || 'C:\\Windows', 'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe'), ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', Buffer.from(script, 'utf16le').toString('base64')],
      { windowsHide: true, stdio: 'ignore', timeout: 20_000, env: { ...process.env, ATLAS_ERASE_ROOT: root } });
  } catch {}
}

/** His user folder, by the same rule: with made-up data, only a made-up one (ATLAS_HOME). */
function homeOf(app) { if (process.env.ATLAS_DATA || !app.isPackaged) return (process.env.ATLAS_DATA && process.env.ATLAS_HOME) || null; try { return app.getPath('home'); } catch { return null; } }

/** Atlas's own list of voices: which files in the voices folder are Atlas's downloads. Without it none can be told, and they go. */
function shelfOf(app) { try { return require('./voices/shelf').readList(app.isPackaged ? path.join(process.resourcesPath, 'voices.json') : path.join(__dirname, '..', 'tools', 'voices.json')); } catch { return null; } }

let done = null;
/** What he is told when it can't finish: what is in the way, by name, and what helps with that. */
function stuckWords({ left = [], why = '', dir }) {
  const end = "\n\nAtlas won't open half-erased.";
  if (why) return `${why.replace(/, so nothing was erased\.$/, '.')}\n\nAtlas erases only its own folder, ${dir}, and only when it is certain that it is that. Put the folder back as it was, then open Atlas: it finishes by itself.${end}`;
  if (left.length) return `These can't be deleted yet: ${left.slice(0, 3).join(', ')}${left.length > 3 ? ` and ${left.length - 3} more` : ''}, in ${dir}. Most likely another program has them open.\n\nClose it, or restart the PC, then open Atlas: it finishes by itself.${end}`;
  return `Something went wrong while Atlas was erasing its folder, ${dir}.\n\nRestart the PC, then open Atlas: it finishes by itself.${end}`;
}
/**
 * The first thing main.js does, before the browser inside Atlas has opened a file: finishes an erase that is under way.
 * Returns only when there is none left; else Atlas says why and closes.
 */
function atStart({ app, dialog, waits = [8_000, 20_000], holders = stopHolders }) {
  const dir = app.getPath('userData');
  if (!underWay(nodeFs, dir)) { try { nodeFs.unlinkSync(path.join(dir, MARKER + '.tmp')); } catch {} return; }
  let left = [], why = '', ok = false;
  try {
    // the Atlas that wrote the marker may still be closing: only one at a time may touch the folder
    const until = Date.now() + 20_000; while (!app.requestSingleInstanceLock()) { if (Date.now() > until) { app.exit(0); process.exit(0); } napSync(250); }
    // while this one waited, another start may have finished it: what is there now is the new Atlas (R23-R4)
    if (!underWay(nodeFs, dir)) return;
    const root = folderOf(app), go = (waitMs) => finish({ root, docs: docsOf(app), home: homeOf(app), shelf: shelfOf(app), windows: () => windowsOff(app), waitMs });
    // an engine that outlived Atlas still has what he said in memory, and holds its files: it is stopped first, whether anything is in the way or not
    if (['atlas-hearing', 'atlas-voice'].some((n) => nodeFs.existsSync(path.join(root, n)))) holders(root);
    let r = go(waits[0]);
    if (r.left.length) { holders(root); r = go(waits[1]); }
    left = r.left; done = { filesLeft: r.filesLeft }; ok = !left.length;
    if (ok) app.whenReady().then(() => windowsOff(app));   // and once more when Windows certainly listens
  } catch (e) { if (e && e.plain) why = e.message; console.log('[erase] stopped: ' + ((e && e.code) || (e && e.constructor && e.constructor.name))); }
  if (ok) { console.log('[erase] done'); return; }
  console.log('[erase] not finished');
  if (app.isPackaged || !process.env.ATLAS_DATA) dialog.showErrorBox('Atlas is still being erased', stuckWords({ left, why, dir }));
  app.exit(1); process.exit(1);
}

/**
 * From the end of the countdown to Atlas's last moment. Once the marker is written the erase is certain, so an error after it
 * is never "nothing was erased" unless the marker is certainly gone again (R23-R2). mark, unmark: the marker; go: starts Atlas again
 * and closes this one; certain(): it could be neither gone back on nor gone on with: say so, and close.
 */
function commit({ mark, unmark, go, certain }) {
  try { mark(); go(); } catch (e) {
    if (unmark()) throw e && e.plain ? e : new Stop("Atlas couldn't start erasing, so nothing was erased.");
    certain();
  }
}

/** The page's side: main.js calls it once its own parts are there. */
function wire({ app, ipcMain, dialog, safeStorage, shield, win, secrets, trade, voice, hear = () => null, stopAll, timing }) {
  let copy = null;   // { file, sha }: the copy saved in this run
  const prefs = () => { try { return JSON.parse(secrets.readPrefs() || '{}') || {}; } catch { return {}; } };
  const locked = () => { try { return ((secrets.status && secrets.status()) || {}).unreadable || []; } catch { return []; } };
  const hidden = () => privateTexts({ root: folderOf(app), prefs: prefs(), safeStorage });
  flow = createFlow({
    look: () => { const root = folderOf(app); let signins = 0; try { signins = require('./vault').list().length; } catch {} copy = null; return look({ root, docs: docsOf(app), home: homeOf(app), prefs: prefs(), signins, codeLocked: locked().includes('syncCode') }); },
    inTheWay: () => inTheWay({ root: folderOf(app), trade: (id) => trade().core.run('trade_account', { account: id }), voiceInstalling: () => !!(voice() && voice().status().installing), hearInstalling: () => !!(hear() && hear().status().installing), remoteAt: () => remoteAt, shielded: () => shield.active() }),
    can: async () => (fakeHello(app) ? 'Available' : require('./hello').available()),
    hello: () => fakeHello(app) || require('./hello').ask(win(), 'Erase Atlas on this PC'), why: (w) => require('./hello').why(w),
    copyOk: () => { if (!copy) return null; try { checkCopy(nodeFs, copy.file, copy.sha, []); return null; } catch { copy = null; return "The copy you saved isn't there any more, so nothing was erased. Save it again, or go on without it."; } },
    visible: () => { const w = win(); return !!w && !w.isDestroyed() && w.isVisible() && !w.isMinimized(); },
    begin: (files, projects, voice) => {
      const root = folderOf(app);
      commit({
        mark: () => writeMarker(nodeFs, root, { files, projects, voice }), unmark: () => unmark(nodeFs, root),
        go: () => {
          app.relaunch({ args: process.argv.slice(1).filter((a) => a !== '--hidden') });   // first: it is the step that can fail, and nothing is closed yet
          // everything that closes itself when Atlas quits (the engines' own programs, connections): app.exit skips those
          for (const stop of (app.listeners ? app.listeners('will-quit') : [])) { try { stop({ preventDefault() {} }); } catch {} }
          try { stopAll(); } catch {}
          app.exit(0);
        },
        certain: () => { try { dialog.showErrorBox('Atlas will be erased', "Something went wrong while closing Atlas, but the erase has begun and can't be stopped any more.\n\nAtlas closes now. It erases itself the next time it starts."); } catch {} app.exit(0); process.exit(0); },
      });
    },
  }, timing);
  async function saveCopy(id) {
    if (!id || flow.active()) return { error: 'That was cancelled. Start again.' };
    const day = new Date(), pad = (n) => String(n).padStart(2, '0'), root = folderOf(app);
    const r = process.env.ATLAS_DATA && !app.isPackaged && process.env.ATLAS_COPY ? { filePath: process.env.ATLAS_COPY }   // test hook, as above
      : await dialog.showSaveDialog(win(), { title: 'Save a copy of what is in Atlas', defaultPath: path.join(app.getPath('documents'), `Atlas copy ${day.getFullYear()}-${pad(day.getMonth() + 1)}-${pad(day.getDate())}.json`), filters: [{ name: 'Atlas copy', extensions: ['json'] }] });
    if (r.canceled || !r.filePath) return { canceled: true };
    const file = r.filePath, mine = docsOf(app) ? ['Atlas Bot', 'Atlas Projects', ...VOICE_TAKES].map((n) => path.join(docsOf(app), n)) : [], up = (() => { try { return nodeFs.realpathSync.native(path.dirname(file)); } catch { return path.dirname(file); } })();
    if (within(up, root) || mine.some((d) => within(up, d))) return { error: "That folder can be erased with Atlas, so the copy wouldn't last there. Pick another place." };
    try {
      const { texts: secret, locked: shut } = hidden(), text = copyText({ root, prefs: prefs(), secrets: secret, version: app.getVersion() });
      require('./ownfolder').write(file, text);
      checkCopy(nodeFs, file, sha(Buffer.from(text)), secret);
      copy = { file, sha: sha(Buffer.from(text)) };
      return { ok: true, file, bytes: Buffer.byteLength(text), shut: [...new Set([...shut, ...(locked().length ? ['AI keys or link code'] : [])])] };
    } catch (e) { copy = null; return { error: e && e.plain ? e.message : "The copy couldn't be saved and checked, so don't rely on it. Try another place." }; }
  }
  ipcMain.handle('erase', async (e, op, ...a) => {
    const w = win();
    if (!w || w.isDestroyed() || e.sender !== w.webContents) return { error: 'not allowed' };
    try {
      switch (op) {
        case 'look': return shield.active() ? { error: 'Atlas is typing or clicking on this PC.' } : await flow.look();
        case 'copy': return await saveCopy(a[0]);
        case 'go': return shield.active() ? { error: 'Atlas is typing or clicking on this PC.' } : await flow.go(a[0], a[1], a[2], a[3], a[4]);
        case 'left': return flow.left(a[0]);
        case 'stop': return flow.stop(a[0]);
        case 'done': { const d = done; done = null; return d; }   // right after an erase, once: the page says so
      }
      return { error: 'unknown' };
    } catch (err) { return { error: err && err.plain ? err.message : "Atlas couldn't do that just now, so nothing was erased." }; }
  });
}

/**
 * Every key, password and code Atlas can open here, to keep them out of the copy even where he wrote one in a chat:
 * { texts, locked }. locked: what couldn't be opened, in plain words, so that he is told (R23-R6).
 */
function privateTexts({ fs = nodeFs, root, prefs, safeStorage }) {
  const out = [], locked = new Set(); const take = (v) => { if (typeof v === 'string') out.push(v); else if (v && typeof v === 'object') for (const x of Object.values(v)) take(x); };
  const named = (v) => { if (v && typeof v === 'object') for (const [k, x] of Object.entries(v)) { if (typeof x === 'string' && /^(key|password|secret|apiKey|token|pass)$/i.test(k)) out.push(x); else named(x); } };
  if (prefs.syncCode) out.push(String(prefs.syncCode));
  for (const l of Object.values(prefs.keys || {})) for (const k of Array.isArray(l) ? l : []) out.push(typeof k === 'string' ? k : k && k.key);
  named(prefs.keyshareMeta); named(prefs.keyshareInbox);
  const { createSealedFile, mergeById, mergeByName } = require('./sealedfile');
  const sealed = (name, merge, what) => { try { const v = createSealedFile({ fs, dir: root, name, safeStorage, merge }).read(); if (v.problem) locked.add(what); return JSON.parse(v.text || 'null'); } catch { locked.add(what); return null; } };
  named(sealed('vault.bin', mergeById, 'saved sign-ins')); take(sealed('trading-keys.bin', (m, p) => mergeByName(m, p, () => true), 'trading keys'));
  const opened = (v, what) => { if (typeof v === 'string') { try { const t = v.startsWith('enc:') ? safeStorage.decryptString(Buffer.from(v.slice(4), 'base64')) : v.startsWith('raw:') ? Buffer.from(v.slice(4), 'base64').toString('utf8') : null; if (t != null) { let o = null; try { o = JSON.parse(t); } catch {} if (o && typeof o === 'object') take(o); else out.push(t); } } catch { locked.add(what); } } else if (v && typeof v === 'object') for (const x of Object.values(v)) opened(x, what); };
  for (const [name, what] of [['email.json', 'email password'], ['connections.json', 'connection tokens']]) {
    try { opened(JSON.parse(fs.readFileSync(path.join(root, name), 'utf8')), what); } catch (e) { if (!gone(e)) locked.add(what); }
  }
  return { texts: out.filter((s) => typeof s === 'string' && s), locked: [...locked] };
}

module.exports = { WORD, COUNT_MS, STEPS, ownFolder, remove, finish, underWay, writeMarker, unmark, commit, windowsOff, stopHolders, stuckWords, look, linkOf, inTheWay, copyText, checkCopy, sha, createFlow, guard, atStart, wire, privateTexts, HANDS, stores: STORES };
