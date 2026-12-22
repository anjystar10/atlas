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
const opened = [];
const electron = { app: { on() {}, getPath: (n) => (n === 'userData' ? data : n === 'documents' ? docs : path.join(tmp, n)), getVersion: () => '0' }, session: {}, BrowserWindow: class {}, shell: { openPath: async (p) => { opened.push(p); return ''; } } };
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
    out.capitals = file.toUpperCase(); out.slashes = file.replace(/\\/g, '/'); out.stream = file + '::$DATA'; out.device = '\\\\?\\' + file; out.device2 = '\\\\.\\' + file;
    const short = execFileSync('cmd.exe', ['/d', '/c', `for %I in ("${dir}") do @echo %~sI`], { encoding: 'utf8', windowsVerbatimArguments: true }).trim();
    if (/~\d/.test(path.basename(short))) out.shortName = path.join(short, name);
    out.share = '\\\\localhost\\' + dir[0] + '$' + dir.slice(2) + '\\' + name;
    const free = [...'ZYXWVUT'].find((c) => !fs.existsSync(c + ':\\')); execFileSync('subst', [free + ':', dir]); out.subst = free + ':\\' + name;
  }
  return out;
}
const unsubst = (s) => { if (s.subst) execFileSync('subst', [s.subst.slice(0, 2), '/D']); };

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
