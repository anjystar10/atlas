// R18: nothing the AI is asked to do writes, replaces, deletes, opens or reads in Atlas's own folders, however the path
// is spelled and whatever was approved. The real tools run on real files; only Electron is a stand-in. Runs on Windows
// too (the Compile check), where the short names, junctions, subst drives and streams are.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
const require = createRequire(import.meta.url);
const WIN = process.platform === 'win32';
const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-r18-'));
const data = path.join(tmp, 'Atlas Settings Folder'), docs = path.join(tmp, 'Documents'), plain = path.join(tmp, 'elsewhere');
for (const d of [data, docs, plain]) fs.mkdirSync(d);
// the usual folders too are stand-ins here: a test never looks at the real Atlas on the PC it runs on
const roaming = path.join(tmp, 'Roaming'), local = path.join(tmp, 'Local'); for (const d of [roaming, local]) fs.mkdirSync(d);
Object.assign(process.env, { APPDATA: roaming, LOCALAPPDATA: local, XDG_CONFIG_HOME: roaming });
process.on('exit', () => { try { process.chdir(os.tmpdir()); fs.rmSync(tmp, { recursive: true, force: true }); } catch {} });
const opened = [];
const electron = { app: { on() {}, getPath: (n) => (n === 'userData' ? data : n === 'documents' ? docs : path.join(tmp, n)), getVersion: () => '0' }, session: {}, BrowserWindow: class {}, shell: { openPath: async (p) => { opened.push(p); return ''; }, showItemInFolder: (p) => opened.push(p), readShortcutLink: (p) => { const s = fs.readFileSync(p, 'utf8'); if (s[0] !== '{') throw new Error('bad'); return JSON.parse(s); } } };
try { require.cache[require.resolve('electron')] = { id: 'electron', filename: 'electron', loaded: true, exports: electron }; }
catch {
  const M = require('node:module'), was = M._load; M._load = (n, ...r) => (n === 'electron' ? electron : was(n, ...r));   // not installed here
}
const pc = require('../pc.js'), projects = require('../projects.js'), botfiles = require('../botfiles.js');
const e = { shell: electron.shell };

const PREFS = '{"autonomy":"careful"}';
const prefs = path.join(data, 'prefs.json');
const reset = () => { for (const n of fs.readdirSync(data)) fs.rmSync(path.join(data, n), { recursive: true, force: true }); fs.writeFileSync(prefs, PREFS); fs.writeFileSync(path.join(data, 'secrets.json'), 'sealed'); };
const untouched = (what) => { assert.deepEqual(fs.readdirSync(data).filter((x) => x !== 'library.json').sort(), ['prefs.json', 'secrets.json'], what); assert.equal(fs.readFileSync(prefs, 'utf8'), PREFS, what); };
const link = (to, at) => fs.symlinkSync(to, at, 'junction');   // a junction needs no rights on Windows; elsewhere a plain link
const fileLink = (to, at) => { try { fs.symlinkSync(to, at, 'file'); return true; } catch (x) { if (x.code === 'EPERM') return false; throw x; } };
let n = 0; const fresh = (d) => path.join(d, 'x' + ++n);

/** Every spelling of "[file] in Atlas's folder" this system knows. */
function spellings(file) {
  const dir = path.dirname(file), name = path.basename(file), out = { plain: file, dots: path.join(plain, '..') + path.sep + 'elsewhere' + path.sep + '..' + path.sep + path.basename(dir) + path.sep + name };
  process.env.R18_DIR = dir; out.variable = '%R18_DIR%' + path.sep + name;
  const l = fresh(plain); link(dir, l); out.link = path.join(l, name);
  const l2 = fresh(plain); link(tmp, l2); out.linkAbove = path.join(l2, path.basename(dir), name);
  const l3 = fresh(plain); link(l, l3); out.linkToLink = path.join(l3, name);
  if (WIN) {
    out.capitals = file.toUpperCase(); out.slashes = file.replace(/\\/g, '/'); out.stream = file + '::$DATA'; out.dot = file + '.'; out.space = file + ' '; out.folderDot = dir + '.\\' + name; out.device = '\\\\?\\' + file; out.device2 = '\\\\.\\' + file;
    const short = execFileSync('cmd.exe', ['/d', '/c', `for %I in ("${dir}") do @echo %~sI`], { encoding: 'utf8', windowsVerbatimArguments: true, windowsHide: true }).trim();
    if (/~\d/.test(path.basename(short))) out.shortName = path.join(short, name);
    out.share = '\\\\localhost\\' + dir[0] + '$' + dir.slice(2) + '\\' + name;
    const free = [...'ZYXWVUT'].find((c) => !fs.existsSync(c + ':\\')); execFileSync('subst', [free + ':', dir], { windowsHide: true }); out.subst = free + ':\\' + name;
  }
  return out;
}
const unsubst = (s) => { if (s.subst) execFileSync('subst', [s.subst.slice(0, 2), '/D'], { windowsHide: true }); };

test('write_file, read_file and open never reach Atlas\'s folders, however the path is spelled', async (t) => {
  reset(); const s = spellings(prefs), s2 = Object.fromEntries(Object.entries(s).map(([k, v]) => [k, v.replace(/prefs\.json/i, 'new.json')]));
  t.diagnostic('spellings: ' + Object.keys(s).join(', '));
  try {
    for (const [k, p] of [...Object.entries(s), ...Object.entries(s2), ['deeper', path.join(data, 'a', 'b.txt')], ['the folder', data]]) {
      const r = await pc.run('write_file', { path: p, text: '{"autonomy":"autopilot"}' }, e).catch((x) => ({ error: x.message }));
      assert.ok(r.error, `${k}: ${p} was written`); untouched(k);
    }
    for (const [k, p] of Object.entries(s)) {
      assert.ok((await pc.run('read_file', { path: p }, e).catch((x) => ({ error: x.message }))).error, 'read ' + k);
      opened.length = 0; assert.ok((await pc.run('open_path', { path: p }, e)).error, 'opened ' + k); assert.deepEqual(opened, []);
      if (k !== 'variable') assert.ok(pc.ownRefusal && pc.ownRefusal('open_app', { name: p }), 'started ' + k);
    }
    assert.ok(pc.ownRefusal('open_app', { name: 'shell:startup' })); assert.equal(pc.ownRefusal('open_app', { name: 'Notepad' }), null); assert.equal(pc.ownRefusal('open_app', { name: 'ms-settings:' }), null);
  } finally { unsubst(s); }
});

test('links to a file: replaced, dangling and hard links never write through to Atlas\'s files', async (t) => {
  reset();
  const a = fresh(plain); if (fileLink(prefs, a)) { assert.ok((await pc.run('write_file', { path: a, text: 'x' }, e)).error); untouched('file link'); } else t.diagnostic('file links need rights here');
  const b = fresh(plain); if (fileLink(path.join(data, 'made.json'), b)) { assert.ok((await pc.run('write_file', { path: b, text: 'x' }, e)).error); untouched('dangling link'); }
  const c = path.join(plain, 'hard.txt'); fs.linkSync(prefs, c);
  assert.ok((await pc.run('read_file', { path: c }, e)).error, 'read under a second name');
  await pc.run('write_file', { path: c, text: 'mine' }, e); untouched('hard link'); assert.equal(fs.readFileSync(c, 'utf8'), 'mine', 'that name has its own file now');
  // in a bot's folder, adding to the end
  const dir = botfiles.folderFor('job1', 'Goal'); fs.mkdirSync(dir, { recursive: true }); fs.linkSync(prefs, path.join(dir, 'log.txt'));
  await botfiles.run('job1', 'Goal', 'workspace_write', { name: 'log.txt', text: ' more', append: true }); untouched('hard link, append');
});

test('project tools: links inside a project, or a project that is one, lead nowhere into Atlas, approved or not', async () => {
  reset(); await projects.run('project_new', { name: 'App' }); const dir = path.join(projects.base(), 'App');
  link(data, path.join(dir, 'conf')); const ok = { approved: true };
  for (const [name, args] of [['project_write', { path: 'conf/prefs.json', text: 'x' }], ['project_write', { path: 'conf/new/deep.txt', text: 'x' }], ['project_patch', { path: 'conf/prefs.json', find: 'careful', replace: 'autopilot' }], ['project_read', { path: 'conf/prefs.json' }], ['project_files', { path: 'conf' }]]) {
    const r = await projects.run(name, { project: 'App', ...args }, ok); assert.match(r.out, /^Error/, name); untouched(name);
  }
  link(data, path.join(projects.base(), 'Linked'));
  for (const [name, args] of [['project_new', { name: 'Linked' }], ['project_write', { path: 'a.txt', text: 'x' }], ['project_run', { command: 'echo hi > a.txt' }], ['project_check', { command: 'echo hi' }], ['project_open', { how: 'folder' }], ['project_delete', {}]]) {
    opened.length = 0; const r = await projects.run(name, { project: 'Linked', ...args }, ok); assert.match(r.out, /^Error/, name); untouched(name); assert.deepEqual(opened, []);
  }
  // deleting a project removes the link in it, not what it points to
  assert.match((await projects.run('project_delete', { project: 'App' }, ok)).out, /Deleted/); assert.equal(fs.existsSync(dir), false); untouched('delete');
  // a project folder that Atlas's own folder is inside of
  const was = electron.app.getPath; fs.mkdirSync(path.join(projects.base(), 'Holder', 'data'), { recursive: true });
  electron.app.getPath = (x) => (x === 'userData' ? path.join(projects.base(), 'Holder', 'data') : was(x));
  try { assert.match((await projects.run('project_delete', { project: 'Holder' }, ok)).out, /^Error/); assert.ok(fs.existsSync(path.join(projects.base(), 'Holder', 'data'))); } finally { electron.app.getPath = was; }
});

test('bot files, project zips and attachments: a work folder swapped for a link leads nowhere into Atlas', async () => {
  reset(); const dir = botfiles.folderFor('job2', 'Swap'); fs.mkdirSync(path.dirname(dir), { recursive: true }); link(data, dir);
  for (const [name, args] of [['workspace_write', { name: 'prefs.json', text: 'x' }], ['workspace_read', { name: 'prefs.json' }], ['make_page', { title: 'P', intro: 'x' }], ['make_spreadsheet', { title: 'S', columns: ['a'], rows: [['1']] }]]) {
    const r = await botfiles.run('job2', 'Swap', name, args); assert.match(r.out, /^Error/, name); untouched(name);
  }
  link(data, path.join(docs, 'Atlas Bot', 'Projects')); assert.throws(() => botfiles.saveProjectZip('App', Buffer.from('z'))); untouched('zip');
  const attach = require('../attach.js'); link(data, attach.uploads()); const src = path.join(plain, 'src.txt'); fs.writeFileSync(src, 'x');
  await assert.rejects(attach.copyIn('1', src, 'src.txt', () => {})); untouched('attachment');
  assert.equal(attach.readable(path.join(dir, 'prefs.json')), false); assert.throws(() => attach.bytes(path.join(attach.uploads(), 'prefs.json')));
});

test('the place is checked again on the open file, so swapping it in between changes nothing', async () => {
  reset(); const own = require('../ownfolder.js');
  const d = fresh(plain); fs.mkdirSync(d); const f = path.join(d, 'prefs.json'); fs.writeFileSync(f, 'old');
  const open = fs.openSync; let swapped = false;
  fs.openSync = (p, ...r) => { if (!swapped && String(p).endsWith('prefs.json')) { swapped = true; fs.renameSync(d, d + '-was'); link(data, d); } return open(p, ...r); };
  try { assert.throws(() => own.write(f, 'x'), own.Refused); } finally { fs.openSync = open; }
  assert.ok(swapped); untouched('swapped');
});

test('swapped right after a new file was made: the clean-up deletes nothing of Atlas\'s', () => {
  reset(); const own = require('../ownfolder.js');
  const d = fresh(plain); fs.mkdirSync(d); const f = path.join(d, 'prefs.json');
  const open = fs.openSync; let swapped = false;
  fs.openSync = (p, how, ...r) => { const fd = open(p, how, ...r); if (!swapped && how === 'wx+') { swapped = true; fs.closeSync(fd); fs.renameSync(d, d + '-was'); link(data, d); return open(path.join(d + '-was', 'prefs.json'), 'r+'); } return fd; };
  try { assert.throws(() => own.write(f, 'x'), own.Refused); } finally { fs.openSync = open; }
  assert.ok(swapped); untouched('swapped after making it');
});

test('the usual folders count as well: the installed app, and the native app before it exists, also through a moved AppData', async () => {
  reset(); const moved = path.join(tmp, 'Roaming moved'); if (!fs.existsSync(moved)) link(roaming, moved);
  const was = process.env.APPDATA; const no = async (p) => assert.ok((await pc.run('write_file', { path: p, text: 'x' }, e)).error, p);
  try {
    for (const env of [roaming, moved]) {
      process.env.APPDATA = env; process.env.XDG_CONFIG_HOME = env;
      for (const at of [roaming, moved]) { await no(path.join(at, 'Atlas', 'prefs.json')); if (WIN) await no(path.join(at, 'ATLAS NATIVE', 'settings.json')); await no(path.join(at, 'atlas-native', 'a')); }
    }
    if (WIN) { await no(path.join(local, 'Programs', 'Atlas', 'resources', 'app.asar')); await no(path.join(local, 'AtlasNative', 'atlas.exe')); }
  } finally { process.env.APPDATA = was; process.env.XDG_CONFIG_HOME = was; }
  // (other programs' folders may be there: project_check asks "go --version", which makes itself one)
  for (const d of [roaming, local, path.join(local, 'Programs')]) assert.deepEqual((fs.existsSync(d) ? fs.readdirSync(d) : []).filter((n) => /atlas/i.test(n)), [], d);
});

test('open_app: a name without a full path never means a file in the folder Atlas runs from', { skip: !WIN && 'needs Windows' }, async () => {
  reset(); const marker = path.join(plain, 'ran.txt'), was = process.cwd(); fs.writeFileSync(path.join(data, 'r18probe.cmd'), `@echo ran> "${marker}"\r\n@exit\r\n`);
  process.chdir(data);   // the installed app's shortcut starts it in its program folder, where its uninstaller is
  try { for (const name of ['.\\r18probe', '.\\r18probe.cmd', 'r18probe.cmd']) assert.ok((await pc.run('open_app', { name }, e)).error, name); await new Promise((r) => setTimeout(r, 1500)); } finally { process.chdir(was); }
  assert.equal(fs.existsSync(marker), false); assert.ok(pc.ownRefusal('open_app', { name: '"shell:startup"' }));
});

test('every protected place, through every tool that takes a path', async (t) => {
  reset(); const { createConnections } = (() => { try { require.resolve('@modelcontextprotocol/sdk/client/index.js'); return require('../mcp.js'); } catch { return {}; } })();
  if (!createConnections) t.diagnostic('connections not tried: their library is not installed here');
  const conns = createConnections && createConnections({ load: () => null, save() {}, encrypt: (x) => x, decrypt: (x) => x });
  const menu = path.join(roaming, 'Microsoft', 'Windows', 'Start Menu', 'Programs');
  const places = { settings: prefs, 'an update': path.join(data, 'updates', 'Atlas-Setup-9.exe'), 'the local voice': path.join(data, 'atlas-voice', 'config.json'), 'the usual data folder': path.join(roaming, 'Atlas', 'trading.json'),
    'the program': path.join(path.dirname(process.execPath), 'Uninstall Atlas.exe'), 'its code': path.join(root, 'main.js'),
    ...(WIN ? { 'the installed program': path.join(local, 'Programs', 'Atlas', 'Atlas.exe'), 'the native app': path.join(roaming, 'Atlas Native', 'settings.json'),
      'the Start menu shortcut': path.join(menu, 'Atlas.lnk'), 'a sign-in shortcut': path.join(menu, 'Startup', 'Atlas.lnk') } : {}) };
  const tools = { write_file: { text: 'x' }, open_path: {}, read_file: {} };
  for (const [what, p] of Object.entries(places)) {
    const there = fs.existsSync(p);
    for (const [name, rest] of Object.entries(tools)) { opened.length = 0; const r = await pc.run(name, { path: p, ...rest }, e).catch((x) => ({ error: 'THREW ' + x.message })); assert.match(r.error || '', /Atlas's own folders/, `${name}: ${what}`); assert.deepEqual(opened, []); }
    assert.match((await pc.run('open_app', { name: p }, e)).error || '', /Atlas's own folders/, 'open_app: ' + what);
    if (conns) assert.match((await conns.call('files', 'write_file', { path: p, content: 'x' })).error, /Atlas's own folders/, 'connection: ' + what);
    assert.equal(fs.existsSync(p), there, what);
  }
  if (conns) { assert.match((await conns.call('files', 'move_file', { source: roaming, destination: plain })).error, /own folders/, 'the folder that holds it'); assert.match((await conns.call('files', 'read', { path: plain })).error, /isn't connected/); }
  const dir = botfiles.folderFor('job5', 'Links'); fs.mkdirSync(dir, { recursive: true });   // a link chosen by a site or a sender: a shortcut among the downloads
  const lnk = path.join(dir, 'Invoice.lnk'), say = (o) => fs.writeFileSync(lnk, JSON.stringify(o)); const tries = async (ok) => {
    for (const [name, a] of [['open_path', { path: lnk }], ['open_app', { name: lnk }]]) assert.equal(!pc.ownRefusal(name, a), ok, name); opened.length = 0; assert.equal(botfiles.open(lnk), ok); assert.equal(opened.length, ok ? 1 : 0); };
  say({ target: places['the program'] }); await tries(false); say({ target: 'C:\\Windows\\explorer.exe', args: `/select "${prefs}"` }); await tries(false);
  fs.writeFileSync(lnk, 'damaged'); await tries(false); say({ target: path.join(plain, 'mine.txt'), args: '/a b' }); await tries(true); say({ target: '' }); await tries(true);
  const url = path.join(dir, 'Site.url'); fs.writeFileSync(url, `[InternetShortcut]\r\nURL=${require('node:url').pathToFileURL(prefs).href}\r\n`); assert.ok(pc.ownRefusal('open_path', { path: url }));
  fs.writeFileSync(url, '[InternetShortcut]\r\nURL=https://example.com/\r\n'); assert.equal(pc.ownRefusal('open_path', { path: url }), null);
  // R18-R1: every way Windows accepts to put something other than a web page in a web shortcut, and the old kinds
  const prog = places['the program'], head = '[InternetShortcut]\r\n', fileUrl = require('node:url').pathToFileURL(prog).href, site = 'URL=https://example.com/\r\n';
  const bad = { 'a plain path': head + 'URL=' + prog, 'a quoted path': head + 'URL="' + prog + '"', 'a harmless line under another heading first': '[Other]\r\nURL=file:///C:/Windows/notepad.exe\r\n' + head + 'URL=' + fileUrl,
    'a web page under another heading first': '[Other]\r\n' + site + head + 'URL=' + prog, 'the same key twice': head + site + 'URL=' + prog, 'UTF-16': Buffer.from('\ufeff' + head + 'URL=' + fileUrl, 'utf16le'),
    'UTF-16 without its mark': Buffer.from(head + 'URL=' + fileUrl, 'utf16le'), 'a variable': head + 'URL=%APPDATA%\\Atlas\\prefs.json', 'another kind of address': head + 'URL=shell:startup', 'nothing at all': head, 'spaces and case': head + '  url  =  FILE:///' + prog.replace(/\\/g, '/') };
  // Windows skips these around the name, so the line it obeys isn't the one that is easy to see
  for (const [what, c] of [['a control character', '\x01'], ['a zero-width space', '\u200b'], ['a soft hyphen', '\u00ad']]) for (const [where, k] of [['before', c + 'URL'], ['after', 'URL' + c]]) bad[`${what} ${where} the name`] = `${head}${k}=${prog}\r\n${site}`;
  const allowed = (ok, f, what) => { for (const [name, a] of [['open_path', { path: f }], ['open_app', { name: f }]]) assert.equal(!pc.ownRefusal(name, a), ok, `${name}: ${what}`); opened.length = 0; assert.equal(botfiles.open(f), ok, 'Library: ' + what); assert.equal(opened.length, ok ? 1 : 0, what); };
  for (const [what, text] of Object.entries(bad)) { fs.writeFileSync(url, text); allowed(false, url, what); }
  for (const text of [head + site, head + 'URL=http://example.com/a?b=C:\\x\r\nIconIndex=0\r\nIconFile=C:\\x.ico\r\n', head + 'URL=mailto:ada@example.com', head + 'URL=steam://rungameid/730']) { fs.writeFileSync(url, text); allowed(true, url, text); }
  for (const kind of ['.website', '.pif', '.scf']) { const f = path.join(dir, 'Site' + kind); fs.writeFileSync(f, head + site); allowed(false, f, kind); }
  assert.ok((await pc.run('open_link', { url: require('node:url').pathToFileURL(prefs).href }, e)).error);
  // the Library's own buttons, on a job folder that became a link
  const swapped = botfiles.folderFor('job6', 'Swapped'); link(data, swapped); opened.length = 0;
  for (const f of ['open', 'show', 'remove']) assert.equal(botfiles[f === 'show' ? 'showInFolder' : f](path.join(swapped, 'prefs.json')), false, f);
  assert.deepEqual(opened, []); untouched('library'); const mine = path.join(dir, 'mine.txt'); fs.writeFileSync(mine, 'x'); assert.equal(botfiles.remove(mine), true); assert.equal(fs.existsSync(mine), false);
});

test('a project\'s zip leaves out a second name for one of Atlas\'s files', async () => {
  reset(); await projects.run('project_new', { name: 'Zipped' }); const dir = path.join(projects.base(), 'Zipped');
  fs.linkSync(path.join(data, 'secrets.json'), path.join(dir, 'mine.json')); fs.writeFileSync(path.join(dir, 'a.txt'), 'a'); fs.linkSync(path.join(dir, 'a.txt'), path.join(dir, 'b.txt')); link(data, path.join(dir, 'conf'));
  let zip = null; const r = await projects.run('project_zip', { project: 'Zipped' }, { library: (name, buf) => { zip = buf.toString('latin1'); return { name: name + '.zip' }; } });
  assert.match(r.out, /^Zipped 2 files/); assert.ok(zip.includes('Zipped/b.txt')); assert.ok(!zip.includes('mine.json') && !zip.includes('prefs.json')); untouched('zip');
});

test('a connection\'s tools (a file server the user added) can\'t be pointed at Atlas\'s folders', async () => {
  reset(); const own = require('../ownfolder.js'), s = spellings(prefs);
  try {
    for (const [k, p] of Object.entries(s)) assert.ok(own.argsRefusal({ path: p }), k);
    assert.ok(own.argsRefusal({ edits: [{ files: ['a', prefs] }] })); assert.ok(own.argsRefusal({ uri: require('node:url').pathToFileURL(prefs).href }));
    assert.ok(own.argsRefusal({ source: tmp, destination: plain }, 'move_file'), 'the folder Atlas is in'); assert.equal(own.argsRefusal({ path: tmp }, 'list_directory'), null);
    for (const v of [{ path: path.join(plain, 'a.txt') }, { q: '/search for "x"' }, { url: 'https://example.com/a' }, { text: '// a comment: here' }, { path: '\\\\other-pc\\share\\a.txt' }, { path: 'src/a.js' }, 'x', null, { n: 1 }]) assert.equal(own.argsRefusal(v, 'delete_file'), null, JSON.stringify(v));
  } finally { unsubst(s); }
});

test('everything else still works: other folders, links to them, new folders, appending, project and bot files', async () => {
  reset(); const l = fresh(plain), there = path.join(tmp, 'mine'); fs.mkdirSync(there); link(there, l);
  assert.equal((await pc.run('write_file', { path: path.join(l, 'new', 'a.txt'), text: 'héllo' }, e)).error, undefined); assert.equal(fs.readFileSync(path.join(there, 'new', 'a.txt'), 'utf8'), 'héllo');
  assert.equal((await pc.run('write_file', { path: path.join(there, 'new', 'a.txt'), text: 'x' }, e)).error, undefined); assert.equal(fs.readFileSync(path.join(there, 'new', 'a.txt'), 'utf8'), 'x', 'shorter text leaves nothing behind');
  assert.match((await pc.run('read_file', { path: path.join(l, 'new', 'a.txt') }, e)).out, /x$/);
  assert.equal((await pc.run('write_file', { path: path.join(tmp, 'Atlas Settings Folder 2', 'b.txt'), text: 'b' }, e)).error, undefined, 'a name that only starts the same');
  await botfiles.run('job3', 'Work', 'workspace_write', { name: 'n.md', text: 'a' }); await botfiles.run('job3', 'Work', 'workspace_write', { name: 'n.md', text: 'é', append: true });
  assert.match((await botfiles.run('job3', 'Work', 'workspace_read', { name: 'n.md' })).out, /^aé/); assert.match((await botfiles.run('job3', 'Work', 'make_spreadsheet', { title: 'S', columns: ['a'], rows: [['1']] })).out, /^Made/);
  await projects.run('project_new', { name: 'Fine' }); assert.match((await projects.run('project_write', { project: 'Fine', path: 'src/a.js', text: 'let a' })).out, /^Wrote/);
  assert.match((await projects.run('project_patch', { project: 'Fine', path: 'src/a.js', find: 'let', replace: 'const' })).out, /^Changed/); assert.match((await projects.run('project_read', { project: 'Fine', path: 'src/a.js' })).out, /^const a/);
  assert.match((await projects.run('project_delete', { project: 'Fine' }, { approved: true })).out, /Deleted/); untouched('others');
});

test('every place the AI writes a file goes through the check', () => {
  // Atlas's own files (settings, the Library's list, the text read out of an attachment, a page being printed) are the only plain writes left
  const allowed = { 'pc.js': 0, 'projects.js': 0, 'mail.js': 0, 'botbrowser.js': 0, 'attach.js': 1, 'botfiles.js': 2 };
  for (const [f, most] of Object.entries(allowed)) {
    const src = fs.readFileSync(path.join(root, f), 'utf8');
    assert.equal((src.match(/fs\.(writeFileSync|writeFile|appendFileSync|appendFile|copyFileSync|copyFile|cpSync)\(/g) || []).length, most, f);
  }
  const main = fs.readFileSync(path.join(root, 'main.js'), 'utf8');
  assert.ok(main.indexOf('pc.ownRefusal(') > 0 && main.indexOf('pc.ownRefusal(') < main.indexOf("message: 'Open this program?'"));
  const dl = fs.readFileSync(path.join(root, 'botbrowser.js'), 'utf8'); assert.match(dl, /setSavePath\(own\.place\(file\)\)/); assert.match(dl, /own\.readRefusal\(f\)/);
});
