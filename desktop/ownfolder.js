// Atlas's own folders (its settings, its data, its program): nothing the AI is asked to do may write, replace, delete,
// open or read in them, whatever was approved and whatever the autonomy level says.
//
// Why: the settings there say what Atlas may do without asking, and the program there is Atlas itself. A bot misled by
// a web page could otherwise change either with an ordinary "write a file", which can be always-allowed.
//
// How: a path is judged by where it really leads, not by how it's spelled. Windows itself is asked for the final place
// (links, junctions, short names like ATLAS~1, letter case, ".." and drive letters made with subst all disappear), and
// every folder on the way up is compared with Atlas's own by its identity on the disk, so another name for the same
// folder is still that folder. A place that can't be worked out is refused. Writing goes through write(): it opens the
// file first, checks what was really opened, and only then changes it, so nothing can be swapped in between.
//
// Atlas's own code (settings, the Library's list, updates) and what the user does in the app don't come this way.
'use strict';
const fs = require('fs');
const path = require('path');
const os = require('os');

const WIN = process.platform === 'win32';
const anyCase = WIN || process.platform === 'darwin';

class Refused extends Error { constructor(m) { super(m); this.plain = true; } }   // plain: a sentence to show as it is (mail.js)
const OWN = "That's in Atlas's own folders (its settings, data or program), so Atlas's AI can't touch it, whatever was approved. Only the user can change things there, in the app. Use another folder.";
const UNSURE = "Atlas couldn't work out where that path really leads, so it left it alone. Use a plain path in another folder.";
const ODD = "That shortcut doesn't lead to a web page for certain, so Atlas's AI can't open it. The user can open it.";

/** This copy's folders, the usual ones even when this copy keeps its data elsewhere, the native app's, and the shortcuts that start them. */
function ownDirs() {
  const el = (() => { try { const e = require('electron'); return typeof e === 'object' && e ? e : {}; } catch { return {}; } })();
  const get = (n) => { try { return (el.app && el.app.getPath(n)) || null; } catch { return null; } };
  const roaming = process.env.APPDATA || (WIN ? path.join(os.homedir(), 'AppData', 'Roaming') : process.env.XDG_CONFIG_HOME || path.join(os.homedir(), '.config'));
  const local = process.env.LOCALAPPDATA || path.join(os.homedir(), 'AppData', 'Local');
  return [get('userData'), path.join(roaming, 'Atlas'), path.join(roaming, 'Atlas Native'), path.join(roaming, 'atlas-native'),
    ...(WIN ? [path.join(local, 'Programs', 'Atlas'), path.join(local, 'AtlasNative')] : []),
    path.dirname(process.execPath), process.resourcesPath, __dirname,
    ...(WIN ? [path.join(roaming, 'Microsoft', 'Windows', 'Start Menu', 'Programs'), path.join(roaming, 'Microsoft', 'Windows', 'Start Menu', 'Programs', 'Startup'), get('desktop')]
      .filter(Boolean).flatMap((d) => [path.join(d, 'Atlas.lnk'), path.join(d, 'Atlas Native.lnk')]) : [])].filter(Boolean);
}

const gone = (e) => e && (e.code === 'ENOENT' || e.code === 'ENOTDIR');
/** Where an existing path really is. Throws ENOENT when there's nothing there. */
function finalPath(p) {
  try { return fs.realpathSync.native(p); } catch (e) { if (gone(e)) throw e; }
  return fs.realpathSync(p);   // some drives can't answer the first way
}
/** Where [p] really leads: { there: the part that exists, for real; rest: names that don't exist yet }. */
function resolve(p) {
  const s = String(p || '');
  if (!s || s.includes('\0')) throw new Refused(UNSURE);
  let cur = path.resolve(s); const rest = [];
  if (WIN && (/^[\\/]{2}[.?]([\\/]|$)/.test(cur) || cur.replace(/^[a-z]:/i, '').includes(':'))) throw new Refused(UNSURE);   // device paths; hidden streams
  for (;;) {
    try { return { there: finalPath(cur), rest }; } catch (e) {
      if (!gone(e)) throw new Refused(UNSURE);
      let link = false; try { link = !!fs.lstatSync(cur); } catch (e2) { if (!gone(e2)) throw new Refused(UNSURE); }
      if (link) throw new Refused(UNSURE);   // a link to something that isn't there: writing would make it, wherever that is
      const up = path.dirname(cur); if (up === cur) throw new Refused(UNSURE);
      if (WIN && /[. ]$/.test(cur)) throw new Refused(UNSURE);   // Windows sometimes drops these, so it could be another name
      rest.unshift(path.basename(cur)); cur = up;
    }
  }
}
const idOf = (p) => { try { const st = fs.statSync(p, { bigint: true }); return st.ino ? st.dev + ':' + st.ino : null; } catch { return null; } };
const norm = (p) => { const s = p.replace(/^\\\\\?\\(UNC\\)?/i, (_m, unc) => (unc ? '\\\\' : '')); return anyCase ? s.toLowerCase() : s; };
const within = (p, dir) => { const a = norm(p), d = norm(dir); return a === d || a.startsWith(d.endsWith(path.sep) ? d : d + path.sep); };
/** Atlas's folders as they are now: { at, id }. One that isn't there yet (the native app's) is still known by where it would be. */
const own = () => ownDirs().map((d) => { let at = path.resolve(d); try { const r = resolve(d); at = path.join(r.there, ...r.rest); } catch {} return { at, id: idOf(at) }; });

function isOwn({ there, rest }) {
  const dirs = own(), full = path.join(there, ...rest);
  if (dirs.some((d) => within(full, d.at))) return true;
  const ids = new Set(dirs.map((d) => d.id).filter(Boolean));
  for (let cur = there; ;) { const id = idOf(cur); if (id && ids.has(id)) return true; const up = path.dirname(cur); if (up === cur) return false; cur = up; }
}

/** The real place [p] names, for writing or making something there. Throws Refused when it's Atlas's own, or unclear. */
function place(p) {
  const r = resolve(p);
  if (isOwn(r)) throw new Refused(OWN);
  return path.join(r.there, ...r.rest);
}
const why = (f) => { try { f(); return null; } catch (e) { return e instanceof Refused ? e.message : UNSURE; } };
/** Why [p] may not be opened, written or worked in; null when it may. */
const refusal = (p) => why(() => { place(p); });

/** Why [p] may not be read: as above, and not under a second name (a hard link) for one of Atlas's own files either. */
const readRefusal = (p) => why(() => {
  const f = place(p); let st; try { st = fs.statSync(f, { bigint: true }); } catch { return; }
  if (!st.isFile() || st.nlink < 2n) return;
  const id = st.dev + ':' + st.ino;
  for (const d of ownDirs().slice(0, 4)) {   // the settings and data; the program holds nothing private
    let names = []; try { names = fs.readdirSync(d); } catch {}
    if (names.some((n) => idOf(path.join(d, n)) === id)) throw new Refused(OWN);
  }
});

/**
 * Whether a web shortcut (.url) certainly leads to a web page, an email or a game, and to nothing on this PC. Windows takes a
 * plain path, "file:", UTF-16 and lines under several headings, so it isn't searched for what is bad: only a plain text
 * file with exactly one URL line, and an address of a known kind on it, passes (R18-R1).
 */
function webShortcut(f) {
  if (fs.statSync(f).size > 64 * 1024) return false;
  const text = fs.readFileSync(f, 'latin1');
  if (/[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]|^(\xff\xfe|\xfe\xff)/.test(text)) return false;
  // Windows ignores characters that can't be seen around a key's name, so a name with anything but plain ASCII is refused
  const keyed = text.split(/[\r\n]+/).filter((l) => l.includes('=')), key = (l) => l.slice(0, l.indexOf('='));
  if (!keyed.every((l) => /^[\t\x20-\x7e]*$/.test(key(l)))) return false;
  const urls = keyed.filter((l) => key(l).replace(/[^a-z]/gi, '').toLowerCase() === 'url');
  return urls.length === 1 && /^[ \t]*URL[ \t]*=[ \t]*(https?:\/\/|mailto:|steam:\/\/|com\.epicgames\.launcher:\/\/)/i.test(urls[0]);
}
const ODD_SHORTCUTS = new Set(['.website', '.pif', '.scf']);   // old kinds that start things and can't be judged

/** Why [p] may not be opened: as refusal(), and a shortcut is judged by what it starts. One that can't be read is refused. */
const openRefusal = (p) => why(() => {
  let f = place(p);
  for (let hop = 0; hop < 5; hop++) {
    const ext = path.extname(f).toLowerCase();
    if (!fs.existsSync(f)) return;
    if (ODD_SHORTCUTS.has(ext)) throw new Refused(ODD);
    if (ext === '.url') { if (webShortcut(f)) return; throw new Refused(ODD); }
    if (ext !== '.lnk') return;
    const s = require('electron').shell.readShortcutLink(f), to = String(s.target || '');
    for (const w of String(s.args || '').match(/"[^"]*"|\S+/g) || []) { const no = argsRefusal(w.replace(/"/g, '')); if (no) throw new Refused(no); }
    if (!to) return;   // an app from the Store has no file
    f = place(to.replace(/%([^%]+)%/g, (m, k) => process.env[k] || m));
  }
  throw new Refused(UNSURE);
});

/** Why [p] may not be deleted with all it holds: Atlas's own, or Atlas is somewhere inside it. */
const removeRefusal = (p) => why(() => { const f = place(p); if (own().some((d) => within(d.at, f))) throw new Refused(OWN); });

function writeAll(fd, data, at) { for (let n = 0; n < data.length;) n += fs.writeSync(fd, data, n, data.length - n, at + n); }

/**
 * Writes [data] (text or bytes) to [file], making its folders; [append]: adds to the end. Returns the real path.
 * The file is opened, then what was opened is checked, then it's changed, all through the same open file.
 */
function write(file, data, { append = false } = {}) {
  const buf = Buffer.isBuffer(data) ? data : Buffer.from(String(data), 'utf8');
  fs.mkdirSync(path.dirname(place(file)), { recursive: true });
  const at = place(file);
  let fd, made = false;
  try { fd = fs.openSync(at, 'r+'); } catch (e) { if (!gone(e)) throw e; fd = fs.openSync(at, 'wx+'); made = true; }
  let old = null, ok = false, st = null;
  try {
    st = fs.fstatSync(fd, { bigint: true });
    const now = place(file);   // where that name leads now that the file is open
    if (!st.isFile() || idOf(now) !== st.dev + ':' + st.ino) throw new Refused(UNSURE);
    if (!made && st.nlink > 1n) old = append ? fs.readFileSync(fd) : Buffer.alloc(0);   // one file under several names
    else { const end = append ? Number(st.size) : 0; if (!append) fs.ftruncateSync(fd, 0); writeAll(fd, buf, end); }
    ok = true;
  } finally {
    fs.closeSync(fd);
    // the empty file just made goes, but only if that name still leads to it: by now it could lead to one of Atlas's
    if (made && !ok && st) { try { const f = finalPath(at); if (idOf(f) === st.dev + ':' + st.ino) fs.rmSync(f, { force: true }); } catch {} }
  }
  // the other name could be one of Atlas's files: this name gets a file of its own, and the other keeps what it had
  if (old) {
    const tmp = `${at}.${process.pid}-${Date.now()}.tmp`, t = fs.openSync(tmp, 'wx');
    try { writeAll(t, Buffer.concat([old, buf]), 0); } finally { fs.closeSync(t); }
    try { place(tmp); fs.renameSync(tmp, at); } catch (e) { fs.rmSync(tmp, { force: true }); throw e; }
  }
  return at;
}

const HERE = () => new Set(['localhost', '127.0.0.1', '::1', '--1.ipv6-literal.net', '.', '?', os.hostname().toLowerCase()]);
/**
 * Why a connection's tool (an MCP server, a program of its own) may not be called with [args]: a path in them leads into
 * Atlas's folders, or, for a [tool] that by its name moves or deletes, holds them. Only full paths can be judged: what a server makes of a relative one, only it knows.
 */
function argsRefusal(args, tool = '') {
  const seen = new Set(), takesAway = /delete|remove|move|rename|trash|erase|unlink|rmdir|purge|(^|_)(rm|mv)(_|$)/i.test(tool);
  const look = (v, depth) => {
    if (typeof v === 'string') {
      let s = v.trim(); if (s.length < 3 || s.length > 4096 || /[\r\n]/.test(s)) return null;
      if (/^file:/i.test(s)) { try { s = require('url').fileURLToPath(s); } catch { return null; } }
      s = s.replace(/%([^%]+)%/g, (m, k) => process.env[k] || m).replace(/^~(?=[\\/]|$)/, () => os.homedir());
      // another PC's share isn't this folder, and asking for it could hang; this PC under its network name could be
      const unc = /^[\\/]{2}([^\\/]+)/.exec(s);
      if (unc ? !HERE().has(unc[1].toLowerCase()) : !(WIN ? /^([a-z]:|[\\/])/i : /^\//).test(s)) return null;
      const no = refusal(s) || (takesAway ? removeRefusal(s) : null);
      return no === OWN || (no && WIN && /^([a-z]:|[\\/]{2})/i.test(s)) ? no : null;
    }
    if (!v || typeof v !== 'object' || depth > 8 || seen.has(v)) return null;
    seen.add(v);
    for (const x of Object.values(v)) { const no = look(x, depth + 1); if (no) return no; }
    return null;
  };
  return look(args, 0);
}

module.exports = { argsRefusal, openRefusal, Refused, refusal, readRefusal, removeRefusal, place, write, ownDirs };
