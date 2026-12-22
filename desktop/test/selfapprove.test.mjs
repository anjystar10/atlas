// Atlas's own mouse and keyboard input must never land in Atlas (only the user answers Atlas): R16.
// pc.js runs for real here; PowerShell is a stand-in that plays Windows with a chosen window under the pointer and in
// front. The same scripts run on a real Windows desktop in selfapprove.win.test.mjs (the Compile check).
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { EventEmitter } from 'node:events';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
const require = createRequire(import.meta.url);
const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');

const desk = { pointer: 'ok', front: 'ok', landed: [], scripts: [], answer: null, atLanding: null };
const cp = require('node:child_process');
Object.defineProperty(process, 'platform', { value: 'win32' });
cp.spawn = (_exe, args) => {
  const p = new EventEmitter();
  p.stdout = Object.assign(new EventEmitter(), { setEncoding() {} }); p.stderr = Object.assign(new EventEmitter(), { setEncoding() {} }); p.kill = () => {};
  const script = Buffer.from(args[args.indexOf('-EncodedCommand') + 1], 'base64').toString('utf16le');
  desk.scripts.push(script);
  const act = () => { p.stdout.emit('data', desk.answer != null ? desk.answer : windows(script)); if (desk.hang) return; p.emit('close', 0); };
  p.stdin = Object.assign(new EventEmitter(), { end: (line) => setImmediate(() => { if (line === 'go\n') act(); else p.emit('close', 0); }) });
  // a script that waits for "go" acts only then
  setImmediate(() => { if (/::In\.ReadLine\(\) -ceq 'go'/.test(script)) p.stdout.emit('data', 'ATLAS-INPUT ready\n'); else act(); });
  return p;
};
/** What Windows would do with [script]: a script that asks who owns the window stops there; one that doesn't just acts. */
function windows(script) {
  if (desk.atLanding) desk.atLanding();
  const guarded = /\[AtlasInput\]::(Click|Wheel|Keys)\(/.exec(script);
  if (guarded) {
    const who = guarded[1] === 'Click' ? desk.pointer : guarded[1] === 'Keys' ? desk.front : desk.pointer !== 'ok' ? desk.pointer : desk.front;
    if (who !== 'ok') return `ATLAS-INPUT ${who} 0`;
    desk.landed.push('other'); return 'ATLAS-INPUT done 1';
  }
  if (/::mouse_event\((\d|0x0800)/.test(script)) desk.landed.push(desk.pointer); else if (/SendWait\(/.test(script)) desk.landed.push(desk.front);
  return 'clicked';
}
const pc = require('../pc.js');
const image = { getSize: () => ({ width: 1000, height: 500 }), toJPEG: () => Buffer.from('x') };
const e = { screen: { getPrimaryDisplay: () => ({ id: 1, scaleFactor: 1, size: { width: 1000, height: 500 } }) }, desktopCapturer: { getSources: async () => [{ display_id: '1', thumbnail: image }] } };
const { createShield, guardDialogs, filter } = require('../inputshield.js');
/** A shield over one page that always answers. */
const shielded = (over = {}) => { const told = []; const s = createShield({ pages: () => [{ id: 1 }], send: (page, on, id) => { told.push(on); setImmediate(() => s.ack(1, id)); }, drainMs: 20, ackMs: 100, ...over }); s.told = told; return s; };
e.shield = shielded();
const reset = (over = {}) => Object.assign(desk, { pointer: 'ok', front: 'ok', landed: [], scripts: [], answer: null, atLanding: null }, over);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const INPUTS = [['click', { x: 10, y: 10 }], ['click', { x: 10, y: 10, double: true }], ['click', { x: 10, y: 10, button: 'right' }], ['type_text', { text: 'hello' }],
  ['type_text', { text: 'hello\n' }], ['press_keys', { keys: 'enter' }], ['press_keys', { keys: 'space' }], ['press_keys', { keys: 'tab' }], ['scroll', { direction: 'down' }]];

test("no click, key or scroll lands in Atlas's own window, and the AI is told why", async () => {
  await pc.run('look_at_screen', {}, e);
  for (const [name, args] of INPUTS) {
    reset({ pointer: 'own', front: 'own' });
    const r = await pc.run(name, args, e);
    assert.deepEqual(desk.landed, [], `${name} ${JSON.stringify(args)} reached Atlas`);
    assert.match(r.error || '', /only the user/, name);
    assert.equal(r.out, undefined);
  }
});

test("when Windows can't say whose window it is, or gives no clear answer, it counts as refused", async () => {
  await pc.run('look_at_screen', {}, e);
  for (const [name, args] of INPUTS) {
    reset({ pointer: 'unknown', front: 'unknown' });
    assert.ok((await pc.run(name, args, e)).error, name); assert.deepEqual(desk.landed, []);
    for (const answer of ['', 'clicked', 'typed', 'ATLAS-INPUT', 'ATLAS-INPUT maybe 1']) { reset({ answer }); assert.ok((await pc.run(name, args, e)).error, `${name}: ${answer}`); }
  }
});

test("Atlas's own shortcut is never pressed, in any order or spelling", async () => {
  for (const keys of ['ctrl+shift+space', 'Shift+Ctrl+Space', ' control + shift + space ', 'ctrl+shift+alt+space']) {
    reset(); const r = await pc.run('press_keys', { keys }, e);
    assert.deepEqual(desk.scripts, [], keys); assert.match(r.error || '', /only the user/);
  }
  const { isOwnHotkey, HOTKEY } = require('../pcguard.js');
  assert.ok(isOwnHotkey(HOTKEY.replace('CommandOrControl', 'Ctrl')));
  assert.match(fs.readFileSync(path.join(root, 'main.js'), 'utf8'), /globalShortcut\.register\(HOTKEY,/);
});

test('other apps still get clicks, typing, shortcuts and scrolling', async () => {
  await pc.run('look_at_screen', {}, e);
  for (const [name, args] of [...INPUTS, ['press_keys', { keys: 'ctrl+shift+t' }], ['press_keys', { keys: 'ctrl+space' }]]) {
    reset(); const r = await pc.run(name, args, e);
    assert.equal(r.error, undefined, name); assert.deepEqual(desk.landed, ['other'], name);
  }
});

test('the check is made again before every single key press, with Atlas\'s own process named', async () => {
  const { keyPresses } = require('../pcguard.js');
  assert.deepEqual(keyPresses(pc.sendKeysText('a{}+\nb 😀')), ['a', '{{}', '{}}', '{+}', '{ENTER}', 'b', ' ', '😀']);
  assert.deepEqual(keyPresses(pc.sendKeysCombo('ctrl+shift+t')), ['^+t']);
  const any = 'It\'s “50%” (a+b)^2 ~ [x] {y}\r\nline 2'; assert.equal(keyPresses(pc.sendKeysText(any)).join(''), pc.sendKeysText(any), 'nothing is lost');
  reset(); await pc.run('type_text', { text: 'hi' }, e);
  assert.ok(desk.scripts[0].includes(`::Start(${process.pid},`));
  // in the source: no input call without an owner check since the previous one
  const src = fs.readFileSync(path.join(root, 'pcguard.js'), 'utf8');
  const body = src.slice(src.indexOf('public static string Click'), src.indexOf('}`;'));
  let checked = false;
  for (const line of body.split('\n')) {
    if (/who = (Pointer|Front)\(\); if \(who != "ok"\) return/.test(line)) checked = true;
    if (/mouse_event\(|SendWait\(/.test(line)) { assert.ok(checked, line); checked = false; }
  }
  assert.doesNotMatch(fs.readFileSync(path.join(root, 'pc.js'), 'utf8'), /mouse_event|SendWait|keybd_event|SendInput/, 'pc.js sends input only through pcguard.js');
});

test("while input is on its way, and until it has drained, Atlas's own windows are shielded; then never left up", async () => {
  await pc.run('look_at_screen', {}, e); await e.shield.whenDown();
  for (const [name, args] of INPUTS) for (const over of [{}, { pointer: 'own', front: 'own' }, { answer: 'garbage' }]) {
    let up = null; reset({ ...over, atLanding: () => { up = e.shield.active(); } });
    await pc.run(name, args, e);
    if (over.answer == null) assert.equal(up, true, name);
    assert.equal(e.shield.active(), true, 'still up while the events drain');
    await e.shield.whenDown(); assert.equal(e.shield.active(), false);
  }
  // no shield, or a page that doesn't confirm: nothing is sent, and it comes down again
  reset(); assert.ok((await pc.run('click', { x: 1, y: 1 }, { ...e, shield: null })).error); assert.deepEqual(desk.landed, []);
  const deaf = shielded({ send() {} }); reset();
  assert.match((await pc.run('type_text', { text: 'x' }, { ...e, shield: deaf })).error, /shield/); assert.deepEqual(desk.landed, []); assert.equal(deaf.active(), false);
  // two at once: up until both are done
  const s = shielded(), a = await s.up(), b = await s.up(); a(); a(); await sleep(40); assert.equal(s.active(), true); b(); await s.whenDown(); assert.equal(s.told.at(-1), false);
});

test('a page drops real clicks and keys made while shielded, even when it gets to them late', () => {
  const on = {}; let clock = 100;
  const set = filter({ addEventListener: (n, f, o) => { assert.ok(o.capture); on[n] = f; } }, () => clock);
  const hit = (type, timeStamp, isTrusted = true) => { let dropped = 0; on[type]({ isTrusted, timeStamp, preventDefault() { dropped++; }, stopImmediatePropagation() { dropped++; } }); return dropped === 2; };
  assert.equal(hit('click', 90), false);
  set(true); for (const n of Object.keys(on)) assert.equal(hit(n, 110), true, n);
  assert.equal(hit('click', 110, false), false, "the page's own code still works");
  clock = 200; set(false);
  assert.equal(hit('keydown', 150), true, 'made while shielded, handled after');
  assert.equal(hit('keydown', 201), false, "the user's next key works");
});

test("a yes in one of Atlas's dialogs while shielded is asked again; Cancel always counts", async () => {
  const s = shielded(); let asked = 0; const answers = [0, 0];
  const dialog = { async showMessageBox() { asked++; return { response: answers.shift() }; } };
  guardDialogs(dialog, s);
  const down = await s.up(); const p = dialog.showMessageBox({}, { cancelId: 1 }); await sleep(10); assert.equal(asked, 1); down();
  assert.equal((await p).response, 0); assert.equal(asked, 2);
  answers.push(1); const d2 = await s.up(); assert.equal((await dialog.showMessageBox({ cancelId: 1 })).response, 1); d2();
});

test('the app wires it: shortcut, orb, tray, dialogs, and the page filter before anything else', () => {
  const main = fs.readFileSync(path.join(root, 'main.js'), 'utf8'), pre = fs.readFileSync(path.join(root, 'preload.js'), 'utf8');
  for (const m of [/globalShortcut\.register\(HOTKEY, \(\) => \{ if \(shield\.active\(\)\) return;/, /'orb:clicked', \(\) => \{ if \(shield\.active\(\)\) return;/, /'Talk to Atlas', click: \(\) => \{ if \(shield\.active\(\)\) return;/, /guardDialogs\(dialog, shield\)/, /pc\.run\(name, args, \{[^}]*shield \}/]) assert.match(main, m);
  assert.ok(pre.indexOf("require('./inputshield').filter(window") < pre.indexOf('exposeInMainWorld') && pre.includes("require('./inputshield').filter(window"));
});

test("the user's own hand (their phone, through Device Link) is a separate way in that the AI can't use", () => {
  const read = (f) => fs.readFileSync(path.join(root, f), 'utf8');
  assert.doesNotMatch(read('remote.js'), /pcguard'\)|ATLAS-INPUT/, 'the phone may work every window');
  const callers = fs.readdirSync(path.join(root, 'renderer')).filter((f) => f.endsWith('.js') && /remote\s*\.\s*input\b/.test(read('renderer/' + f)));
  assert.deepEqual(callers, ['linkwire.js']);
  const link = read('renderer/linkwire.js');
  assert.equal(link.match(/remote\s*\.\s*input\b/g).length, 1);
  assert.match(link, /async function inputIn\(m\) \{\s*const s = controlled\.get\(m\.sid\); if \(!s \|\| s\.from !== m\.from/);
  assert.doesNotMatch(read('pc.js'), /require\('\.\/remote'\)/);
});
