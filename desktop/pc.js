// Atlas using the PC: open apps, links and files; look at the screen; click, type and press keys; run commands.
// Everything here runs only when Atlas's brain asks for it; anything that changes files or runs a command is
// confirmed by the user in the app first (see renderer/brain.js).
'use strict';
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');
const os = require('os');
const zlib = require('zlib');
const guard = require('./pcguard');
const own = require('./ownfolder');
const R = require('./rules');

const WIN = process.platform === 'win32';
/** Atlas itself, whose windows its own clicks and typing never reach (pcguard.js). All its windows belong to this process. */
const OWN = { pid: process.pid, exe: process.execPath };
let lastShot = null;   // the last screenshot: its size, and the display it shows in real pixels, to turn its coordinates into places there

/** Runs a PowerShell script (passed encoded, so quotes in it can't break anything). */
function ps(script, timeoutMs = 60000, onLine = null, cwd = undefined) {
  return new Promise((resolve) => {
    if (!WIN) return resolve({ code: -1, out: '', err: 'This only works on Windows.' });
    // no progress bars (PowerShell sends them as noise on the error stream when run like this)
    // output as UTF-8 (piped, Windows PowerShell otherwise writes the OEM code page: "Résumé" came back garbled)
    const enc = Buffer.from("$ProgressPreference = 'SilentlyContinue'\ntry { [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false } catch {}\n" + script, 'utf16le').toString('base64');
    const p = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', enc], { windowsHide: true, cwd });
    let out = '', err = '', done = false, code = null;
    const finish = (r) => { if (done) return; done = true; clearTimeout(t); clearTimeout(late); resolve(r); };
    // a program the script started (a GUI app, "ping -t", a dev server) keeps the output pipes open after PowerShell
    // ends, so 'close' may never come: settle shortly after the exit, and on timeout stop the whole process tree
    let late = null;
    const t = setTimeout(() => {
      err += '\n(stopped after ' + Math.round(timeoutMs / 1000) + 's)';
      try { spawn('taskkill', ['/pid', String(p.pid), '/T', '/F'], { windowsHide: true }).on('error', () => {}); } catch {}
      try { p.kill(); } catch {}
      late = setTimeout(() => finish({ code, out: out.trim(), err: cleanErr(err) }), 3000);
    }, timeoutMs);
    p.stdout.setEncoding('utf8'); p.stderr.setEncoding('utf8');
    // [onLine]: for a script that talks back; it's given each whole line, and a way to answer
    let seen = 0; const say = (line) => { if (!done) { try { p.stdin.write(line + '\n'); } catch {} } };
    if (onLine) p.stdin.on('error', () => {});
    p.stdout.on('data', (d) => {
      if (out.length < 200000) out += d;
      if (onLine) for (let i; (i = out.indexOf('\n', seen)) >= 0; seen = i + 1) onLine(out.slice(seen, i).trim(), say);
    });
    p.stderr.on('data', (d) => { if (err.length < 50000) err += d; });
    p.on('exit', (c) => { code = c; clearTimeout(late); late = setTimeout(() => finish({ code, out: out.trim(), err: cleanErr(err) }), 1500); });
    p.on('close', (c) => finish({ code: c ?? code, out: out.trim(), err: cleanErr(err) }));
    p.on('error', (e) => finish({ code: -1, out: '', err: e.message }));
  });
}
let stops = 0;
/** The user pressed Stop: whatever is being typed stops before its next piece (within about a second). */
function stopInput() { stops++; }
const OPEN_MS = 120;   // how long Atlas's windows are fully open between two pieces of a long text
/**
 * Sends one of pcguard.js's scripts' clicks or keys, a short piece at a time, with Atlas's own windows shielded from
 * just before each piece until it has drained (inputshield.js). null when all of it was sent, else the error.
 * No shield, no input. [e.before] (screentask.js) is asked right before each piece and may say why it must not go; [e.after] hears that it went.
 */
async function send(e, script, limitMs) {
  if (!e || !e.shield) return 'Atlas can\'t shield its own windows right now, so nothing was sent.';
  const mine = stops; let over = false, release = null, why = null, sent = 0;
  const open = () => { if (release) release(); release = null; };
  const end = Date.now() + limitMs + 25000;   // 25 s for PowerShell to start
  try {
    const r = await ps(script, limitMs + 25000, async (line, say) => {
      const more = line.startsWith(guard.MORE);
      if (more) sent = Number(line.split(' ').pop()) || sent; else if (line !== guard.READY) return;
      try {
        if (more) { if (e.after) e.after(); open(); await e.shield.whenDown(); await new Promise((r2) => setTimeout(r2, OPEN_MS)); }
        if (stops !== mine) why = `The user pressed Stop. ${sent ? `It stopped after ${sent} keys (the rest was not sent).` : 'Nothing was sent.'}`;
        else if (Date.now() > end - 8000) why = `It took too long, so it stopped after ${sent} keys (the rest was not sent). Look at the screen before going on.`;
        if (why || over) return say('stop');
        const down = await e.shield.up();
        why = (!over && e.before && e.before()) || null;
        if (over || why) { down(); if (why) say('stop'); } else { release = down; say('go'); }
      } catch (err) { why = `Atlas couldn't shield its own windows (${err.message}), so ${sent ? `it stopped after ${sent} keys` : 'nothing was sent'}.`; say('stop'); }
    });
    return why || guard.refusal(r);
  } finally { over = true; if (e.after) e.after(); open(); }
}
// a PowerShell single-quoted string (nothing inside it runs); PowerShell also ends these at the curly quotes ‘ ’ ‚ ‛
const q = (s) => "'" + String(s).replace(/['\u2018\u2019\u201A\u201B]/g, "''") + "'";
/** A whole number from what the model sent, or [d] when it isn't one. */
const num = (v, d) => { const n = Math.round(Number(v)); return Number.isFinite(n) ? n : d; };
/** PowerShell's error stream in plain lines: its XML wrapping ("#< CLIXML") becomes just the error messages. */
function cleanErr(e) {
  const t = String(e || '').trim();
  if (!t.startsWith('#< CLIXML')) return t;
  return [...t.matchAll(/<S S="Error">([\s\S]*?)<\/S>/g)].map((m) => m[1].replace(/_x000D__x000A_/g, '\n').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&')).join('').trim();
}

/** SendKeys spelling: special characters wrapped in braces so they're typed as themselves. */
function sendKeysText(t) { return String(t).replace(/[+^%~(){}\[\]]/g, (c) => '{' + c + '}').replace(/\r?\n/g, '{ENTER}'); }
const KEY = { enter: '{ENTER}', return: '{ENTER}', tab: '{TAB}', esc: '{ESC}', escape: '{ESC}', backspace: '{BACKSPACE}', delete: '{DELETE}', del: '{DELETE}',
  up: '{UP}', down: '{DOWN}', left: '{LEFT}', right: '{RIGHT}', home: '{HOME}', end: '{END}', pageup: '{PGUP}', pagedown: '{PGDN}', space: ' ',
  f1: '{F1}', f2: '{F2}', f3: '{F3}', f4: '{F4}', f5: '{F5}', f6: '{F6}', f7: '{F7}', f8: '{F8}', f9: '{F9}', f10: '{F10}', f11: '{F11}', f12: '{F12}' };
function sendKeysCombo(combo) {
  const parts = String(combo).toLowerCase().split('+').map((s) => s.trim()).filter(Boolean);
  let mods = '', key = '';
  for (const p of parts) {
    if (p === 'ctrl' || p === 'control') mods += '^';
    else if (p === 'alt') mods += '%';
    else if (p === 'shift') mods += '+';
    else if (p === 'win' || p === 'windows' || p === 'meta') throw new Error('The Windows key can\'t be pressed this way; use open_app instead.');
    else key = KEY[p] || (p.length === 1 ? sendKeysText(p) : null);
    if (key === null) throw new Error('Unknown key: ' + p);
  }
  return mods + (key || '');
}

// ------------------------------------------------------------------ reading files (also for attachments)

const TEXT_EXT = new Set(['txt', 'md', 'markdown', 'csv', 'tsv', 'json', 'xml', 'yaml', 'yml', 'html', 'htm', 'log', 'ini', 'toml', 'kt', 'kts', 'java', 'py', 'js', 'ts', 'tsx', 'jsx', 'c', 'h', 'cpp', 'cs', 'go', 'rs', 'rb', 'php', 'swift', 'sh', 'ps1', 'bat', 'sql', 'lua', 'dart', 'css']);
const IMG = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', webp: 'image/webp', gif: 'image/gif' };
const VID = { mp4: 'video/mp4', webm: 'video/webm', mov: 'video/quicktime' };
const TEXT_MAX = 120000;

/** The words in a Word (.docx) file: reads its document.xml straight out of the zip. */
function docxText(buf) {
  // find the central directory, then the entry "word/document.xml"
  let eocd = -1;
  for (let i = buf.length - 22; i >= Math.max(0, buf.length - 65557); i--) if (buf.readUInt32LE(i) === 0x06054b50) { eocd = i; break; }
  if (eocd < 0) throw new Error('not a Word file');
  const count = buf.readUInt16LE(eocd + 10); let off = buf.readUInt32LE(eocd + 16);
  for (let n = 0; n < count; n++) {
    const method = buf.readUInt16LE(off + 10), csize = buf.readUInt32LE(off + 20);
    const nlen = buf.readUInt16LE(off + 28), xlen = buf.readUInt16LE(off + 30), clen = buf.readUInt16LE(off + 32), local = buf.readUInt32LE(off + 42);
    const name = buf.toString('utf8', off + 46, off + 46 + nlen);
    if (name === 'word/document.xml') {
      const lnl = buf.readUInt16LE(local + 26), lxl = buf.readUInt16LE(local + 28);
      const data = buf.subarray(local + 30 + lnl + lxl, local + 30 + lnl + lxl + csize);
      const xml = (method === 8 ? zlib.inflateRawSync(data) : data).toString('utf8');
      return xml.replace(/<\/w:p>/g, '\n').replace(/<w:tab\/>/g, '\t').replace(/<[^>]+>/g, '')
        .replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&apos;/g, "'")
        .split('\n').map((l) => l.trimEnd()).join('\n').replace(/\n{3,}/g, '\n\n').trim();
    }
    off += 46 + nlen + xlen + clen;
  }
  return '';
}

/** A file as an attachment: {kind: image|video|pdf|text, mime, name, base64 | text}. Throws past the limits. */
function loadAttachment(p) {
  const { nativeImage } = require('electron');
  const name = path.basename(p), ext = path.extname(p).slice(1).toLowerCase();
  const size = fs.statSync(p).size;
  if (IMG[ext]) {
    // pictures are shrunk to at most 1600 px and sent as JPEG (quick, accepted everywhere)
    let img = nativeImage.createFromPath(p);
    if (img.isEmpty()) throw new Error(`Couldn't open “${name}”.`);
    const { width, height } = img.getSize(); const s = Math.min(1, 1600 / Math.max(width, height));
    if (s < 1) img = img.resize({ width: Math.round(width * s), height: Math.round(height * s), quality: 'best' });
    return { kind: 'image', mime: 'image/jpeg', name, base64: img.toJPEG(85).toString('base64') };
  }
  if (VID[ext]) {
    if (size > 15 * 1024 * 1024) throw new Error(`“${name}” is ${Math.round(size / 1048576)} MB; videos can be up to 15 MB.`);
    return { kind: 'video', mime: VID[ext], name, base64: fs.readFileSync(p).toString('base64') };
  }
  if (size > 10 * 1024 * 1024) throw new Error(`“${name}” is ${Math.round(size / 1048576)} MB; files can be up to 10 MB.`);
  if (ext === 'pdf') return { kind: 'pdf', mime: 'application/pdf', name, base64: fs.readFileSync(p).toString('base64') };
  let text;
  if (ext === 'docx') text = docxText(fs.readFileSync(p));
  else if (TEXT_EXT.has(ext)) text = fs.readFileSync(p, 'utf8');
  else throw new Error(`Atlas can take pictures, videos, PDFs, text files and Word documents. “${name}” is none of those.`);
  if (!text.trim()) throw new Error(`“${name}” has no text I can read.`);
  if (text.length > TEXT_MAX) text = text.slice(0, TEXT_MAX) + '\n…(the rest of the file was cut: it\'s very long)';
  return { kind: 'text', mime: 'text/plain', name, text };
}

// The user's own folders, where Windows really keeps them (OneDrive often moves Desktop and Documents).
const KNOWN = ['Desktop', 'Documents', 'Downloads', 'Pictures', 'Music', 'Videos'];
function knownFolder(k) {
  try { const { app } = require('electron'); if (app && app.getPath) return app.getPath(k.toLowerCase()); } catch {}
  return path.join(os.homedir(), k);
}
/** A path the model gave, as a full path: "~", "Desktop/notes.txt", "~/Documents/x" and bare names all start at the user's
 *  home or their real known folders, never at the app's own working folder (its install folder, or System32 at sign-in). */
function expand(p, folder = knownFolder) {
  let s = String(p || '').trim().replace(/^["']|["']$/g, '');
  s = s.replace(/%([^%]+)%/g, (_m, v) => process.env[v] || _m);
  if (/^~([\\/]|$)/.test(s)) s = s.replace(/^~[\\/]*/, '');
  else if (path.isAbsolute(s)) return path.resolve(s);
  const [first, ...rest] = s.split(/[\\/]+/);
  const k = KNOWN.find((n) => n.toLowerCase() === String(first).toLowerCase());
  if (k) return path.join(folder(k), ...rest);
  return path.resolve(os.homedir(), s);
}

// ------------------------------------------------------------------ the tools

/** Why [name] may not touch the path it was given: Atlas's own folders are off limits to the AI (ownfolder.js). null: go ahead. */
function ownRefusal(name, a) {
  switch (name) {
    case 'open_path': return own.openRefusal(expand(a.path));
    case 'write_file': return own.refusal(expand(a.path));
    case 'read_file': return own.readRefusal(expand(a.path));
    case 'open_app': {
      const n = String(a.name || '').trim();
      if (/^["'\s]*(shell|file):/i.test(n)) return 'That opens a folder or a file, not an app: use open_path with its path.';
      // Windows drops dots and spaces at the end of a name when it starts something
      return /[\\/]|^[a-z]:/i.test(n) || !n.includes(':') ? own.openRefusal(expand(n).split(path.sep).map((s, i) => (i ? s.replace(/[. ]+$/, '') : s)).join(path.sep)) : null;
    }
    default: return null;
  }
}

/** A rectangle of Electron's, which counts in scaled pixels, in Windows' real ones. [f]: the scale of the display it is on. */
function real(screen, b, f = screen.getDisplayMatching(b).scaleFactor) {
  const at = screen.dipToScreenPoint ? screen.dipToScreenPoint({ x: Math.round(b.x), y: Math.round(b.y) }) : { x: b.x * f, y: b.y * f };
  return { x: Math.round(at.x), y: Math.round(at.y), width: Math.round(b.width * f), height: Math.round(b.height * f) };
}
/** What Windows itself says of each display, in real pixels: { x, y, w, h, free }. [free]: without the taskbar. Empty: it can't be asked. */
function monitors() { const ask = R.windows(); try { return ask ? ask('monitors') : []; } catch { return []; } }
/** Every display, in real pixels: a second one can have another scale, and can begin left of or above the main one. Its size is Windows' own word: worked out from Electron's scaled one it can be wrong. */
function displays(screen) {
  const known = screen.dipToScreenPoint ? monitors() : [];
  const main = screen.getPrimaryDisplay(), all = screen.getAllDisplays ? screen.getAllDisplays() : [main];
  return (all.length ? all : [main]).map((d) => {
    const b = d.bounds || { x: 0, y: 0, ...d.size }, mid = known.length ? screen.dipToScreenPoint({ x: Math.round(b.x + b.width / 2), y: Math.round(b.y + b.height / 2) }) : null;
    const m = mid && known.find((o) => mid.x >= o.x && mid.y >= o.y && mid.x < o.x + o.w && mid.y < o.y + o.h); if (m) return { id: d.id, main: d.id === main.id, ...m };
    const r = real(screen, b, d.scaleFactor);
    return { id: d.id, main: d.id === main.id, x: r.x, y: r.y, w: r.width, h: r.height };
  });
}
/** How bright each tile of 16 by 16 of the picture is: two of these say if anything changed (screen.rs, changed). */
function tiles(img, w, h) {
  const px = img.toBitmap(), columns = Math.ceil(w / 16), sum = new Float64Array(columns * Math.ceil(h / 16)), n = new Uint32Array(sum.length);
  for (let y = 0, i = 0; y < h; y++) for (let x = 0, row = (y >> 4) * columns; x < w; x++, i += 4) { const t = row + (x >> 4); sum[t] += px[i] + 2 * px[i + 1] + px[i + 2]; n[t]++; }
  return { columns, of: Array.from(sum, (v, i) => Math.round(v / (4 * n[i]))) };
}
/** A picture of one display. [a.screen]: which, counted from the left; [e.front]: the middle of the window in front; neither: the main one. [e.compare]: with its tiles. */
async function look(a, e) {
  const all = displays(e.screen), ask = a.screen == null || a.screen === '' ? null : num(a.screen, -1);
  const p = R.rule('screen.pick', () => ({ screens: all.map(({ x, y, w, h, main }) => ({ x, y, w, h, main })), ask, front: e.front || null }), () => ({ at: Math.max(0, all.findIndex((d) => d.main)), say: '' }));
  if (p.error) return { error: p.error };
  const d = all[p.at], s = Math.min(1, 1600 / d.w);
  const src = await e.desktopCapturer.getSources({ types: ['screen'], thumbnailSize: { width: Math.round(d.w * s), height: Math.round(d.h * s) } });
  // the display that was meant, by its id: with several they can come in any order, and another one's picture would send the clicks astray
  const one = src.find((x) => String(x.display_id) === String(d.id)) || (all.length === 1 ? src[0] : null);
  if (!one) return { error: 'Couldn\'t capture the screen.' };
  const img = one.thumbnail, sz = img.getSize();
  lastShot = { w: sz.width, h: sz.height, display: { x: d.x, y: d.y, w: d.w, h: d.h } };
  const what = p.say ? `Here is ${p.say}` : 'Here is the screen';
  return { out: `${what} (${sz.width}×${sz.height}). Give clicks in these coordinates.`, image: { mime: 'image/jpeg', base64: img.toJPEG(80).toString('base64') }, step: 'Looked at the screen',
    ...(e.compare ? { shot: { ...lastShot, id: d.id }, tiles: tiles(img, sz.width, sz.height) } : {}) };
}
/** Where (x, y) of the last picture is, in real pixels; null outside it. */
function placeOf(x, y) {
  const s = lastShot, d = s.display; if (!Number.isFinite(x) || !Number.isFinite(y)) return null;
  return R.rule('screen.point', () => ({ x, y, shot: { w: s.w, h: s.h }, display: d }), () => (x < 0 || y < 0 || x > s.w || y > s.h ? null : { x: d.x + Math.min(d.w - 1, Math.round(x * d.w / s.w)), y: d.y + Math.min(d.h - 1, Math.round(y * d.h / s.h)) }));
}

async function run(name, a, e) {
  const no = ownRefusal(name, a); if (no) return { error: no };
  switch (name) {
    case 'open_app': {
      const n = String(a.name || '').trim();
      if (!n) return { error: 'Say which app.' };
      const r = await ps(`$a = Get-StartApps | Where-Object { $_.Name -like ${q('*' + n + '*')} } | Sort-Object { $_.Name.Length } | Select-Object -First 1
if ($a) { Start-Process ("shell:AppsFolder\\" + $a.AppID); "Opened " + $a.Name }
else { try { Start-Process ${q(n)} -ErrorAction Stop; "Opened " + ${q(n)} } catch { "NOTFOUND" } }`, 20000, null, os.homedir());   // from the user's folder: a bare or relative name never means a file in Atlas's own (its uninstaller), and it's the folder ownRefusal judged
      if (r.code === -1) return { error: r.err };
      if (r.out.includes('NOTFOUND') || !r.out) return { error: `No app called “${n}” was found on this PC.` };
      return { out: r.out, step: r.out };
    }
    case 'list_apps': {
      const r = await ps(`Get-StartApps | Sort-Object Name | ForEach-Object { $_.Name }`, 20000);
      return r.code === -1 ? { error: r.err } : { out: 'Apps on this PC:\n' + r.out.split(/\r?\n/).slice(0, 400).join(', ') };
    }
    case 'open_link': { const u = String(a.url || ''); if (!/^(https?:|mailto:)/i.test(u)) return { error: 'Only web and email links.' }; await e.shell.openExternal(u); return { out: 'Opened ' + u, step: 'Opened ' + u.replace(/^https?:\/\//, '').slice(0, 50) }; }
    case 'open_path': { const p = expand(a.path); if (!fs.existsSync(p)) return { error: 'Nothing at ' + p }; const err = await e.shell.openPath(p); return err ? { error: err } : { out: 'Opened ' + p, step: 'Opened ' + path.basename(p) }; }
    case 'list_files': {
      const p = expand(a.path);
      const items = fs.readdirSync(p, { withFileTypes: true }).slice(0, 300).map((d) => {
        let info = ''; try { if (d.isFile()) { const st = fs.statSync(path.join(p, d.name)); info = ` (${Math.max(1, Math.round(st.size / 1024))} KB, ${st.mtime.toISOString().slice(0, 10)})`; } } catch {}
        return (d.isDirectory() ? '[folder] ' : '') + d.name + info;
      });
      return { out: `In ${p}:\n` + (items.join('\n') || '(empty)') };
    }
    case 'read_file': {
      const p = expand(a.path);
      const att = loadAttachment(p);
      if (att.kind !== 'text') return { error: `“${att.name}” isn't a text file; attach it to a message instead.` };
      return { out: `Contents of ${p}:\n${att.text}`, step: 'Read ' + path.basename(p) };
    }
    case 'write_file': {
      const p = expand(a.path);
      own.write(p, String(a.text ?? ''));   // checked again as it's written
      return { out: 'Saved ' + p, step: 'Saved ' + path.basename(p) };
    }
    case 'run_command': {
      const r = await ps(String(a.command || ''), Math.min(180, Math.max(5, num(a.timeout_s, 60))) * 1000);
      let out = (r.out || '') + (r.err ? '\n[errors]\n' + r.err : '');
      if (out.length > 8000) out = out.slice(0, 8000) + '\n…(cut)';
      return { out: `Exit code ${r.code}.\n${out || '(no output)'}`, step: 'Ran a command' };
    }
    case 'look_at_screen': return look(a, e);
    case 'click': {
      if (!lastShot) return { error: 'Look at the screen first (look_at_screen).' };
      const at = placeOf(num(a.x, NaN), num(a.y, NaN));
      if (!at) return { error: `Give x and y inside the screenshot (0-${lastShot.w}, 0-${lastShot.h}).` };
      const { x, y } = at;
      const no = await send(e, guard.click(OWN, x, y, { right: a.button === 'right', double: !!a.double }), 10000);
      return no ? { error: no } : { out: `Clicked at ${a.x},${a.y}. Look at the screen again to see what happened.`, step: 'Clicked' };
    }
    case 'type_text': {
      const text = String(a.text || '');
      if (!text) return { error: 'Say what to type.' };
      // each key is checked on its own and Atlas's windows open between pieces, so a long text gets longer to finish
      const no = await send(e, guard.keys(OWN, sendKeysText(text)), Math.min(300000, 15000 + text.length * 60));
      return no ? { error: no } : { out: 'Typed it.', step: 'Typed' };
    }
    case 'press_keys': {
      let k; try { k = sendKeysCombo(a.keys || ''); } catch (err) { return { error: err.message }; }
      if (guard.isOwnHotkey(a.keys)) return { error: guard.HOTKEY_REFUSAL };
      if (!guard.keyPresses(k).length) return { error: 'Say which keys.' };
      const no = await send(e, guard.keys(OWN, k), 10000);
      return no ? { error: no } : { out: 'Pressed ' + a.keys + '.', step: 'Pressed ' + a.keys };
    }
    case 'scroll': {
      const amount = (a.direction === 'up' ? 1 : -1) * 120 * Math.min(20, Math.max(1, num(a.amount, 5)));
      const no = await send(e, guard.wheel(OWN, amount), 10000);
      return no ? { error: no } : { out: 'Scrolled ' + (a.direction || 'down') + '.', step: 'Scrolled' };
    }
    default: return { error: 'Unknown PC action ' + name };
  }
}

/** Files that run something when opened (programs, scripts, installers, shortcuts): Atlas asks before opening these. */
const RUNS = new Set(['exe', 'com', 'bat', 'cmd', 'ps1', 'psm1', 'psd1', 'vbs', 'vbe', 'vb', 'js', 'jse', 'wsf', 'wsh', 'ws', 'msi', 'msp', 'msix', 'msixbundle', 'appx',
  'appxbundle', 'application', 'scr', 'hta', 'lnk', 'reg', 'cpl', 'msc', 'jar', 'pif', 'appref-ms', 'url', 'scf', 'inf', 'chm', 'settingcontent-ms',
  'diagcab', 'gadget', 'xbap', 'iso', 'img', 'vhd', 'vhdx', 'py', 'pyw', 'pyz', 'pyzw', 'sh']);   // Python and Git Bash run their scripts on open
// Windows ignores trailing dots and spaces ("setup.exe." runs setup.exe) and a "::$DATA" stream suffix, so look past them
function runsSomething(p) {
  const s = String(p || '').trim().replace(/["']/g, '').replace(/::\$data$/i, '').replace(/[. ]+$/, '');
  return RUNS.has(path.extname(s).slice(1).toLowerCase());
}

module.exports = { run, displays, real, placeOf: (x, y) => (lastShot ? placeOf(num(x, NaN), num(y, NaN)) : null), ownRefusal, stopInput, loadAttachment, docxText, sendKeysText, sendKeysCombo, expand, q, runsSomething };
