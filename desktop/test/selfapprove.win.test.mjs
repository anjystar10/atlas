// R16 on a real Windows desktop: pc.js's own scripts against real windows (run by the Compile check on windows-latest;
// skipped anywhere else). A tiny window app is compiled here: a text box, a button, and the Ctrl+Shift+Space shortcut,
// writing down what reaches it. Named other.exe it's someone else's window; atlas.exe is a stand-in for another Atlas;
// and the process id or path given to pc.js makes it Atlas's own.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { spawn, spawnSync } = require('node:child_process');
const skip = process.platform !== 'win32' && 'needs Windows';
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-r16-'));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const APP = `
using System; using System.Drawing; using System.IO; using System.Windows.Forms; using System.Runtime.InteropServices;
public class W : Form {
  [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr h, int id, uint mods, uint vk);
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern bool AllowSetForegroundWindow(int pid);
  TextBox box = new TextBox(); Button b = new Button(); int clicks = 0, hot = 0; bool reg; string file;
  void Save() { try { File.WriteAllText(file, clicks + "|" + hot + "|" + (GetForegroundWindow() == Handle) + "|" + reg + "|" + box.Text); } catch {} }
  // [then]: another program to start once 40 characters are in; the one in front may let it come forward
  W(string f, string then) {
    file = f; if (then != null) box.TextChanged += delegate { if (box.TextLength >= 40 && then != null) { string t2 = then; then = null; AllowSetForegroundWindow(-1); System.Diagnostics.Process.Start(t2, "\\"" + f + ".over\\""); } };
     FormBorderStyle = FormBorderStyle.None; StartPosition = FormStartPosition.Manual; Bounds = new Rectangle(100, 100, 300, 200); TopMost = true;
    box.Multiline = true; box.Bounds = new Rectangle(10, 10, 280, 80); b.Bounds = new Rectangle(100, 120, 100, 50); b.Text = "Approve";
    b.Click += delegate { clicks++; Save(); }; Controls.Add(box); Controls.Add(b);
    Shown += delegate { reg = RegisterHotKey(Handle, 1, 6, 0x20); Activate(); SetForegroundWindow(Handle); box.Focus(); Save(); };
    Timer t = new Timer(); t.Interval = 100; t.Tick += delegate { Save(); }; t.Start();
  }
  protected override void WndProc(ref Message m) { if (m.Msg == 0x0312) hot++; base.WndProc(ref m); }
  [STAThread] public static void Main(string[] a) { SetProcessDPIAware(); Application.Run(new W(a[0], a.Length > 1 ? a[1] : null)); }
}`;
function build() {
  fs.writeFileSync(path.join(dir, 'app.cs'), APP);
  const exe = path.join(dir, 'other.exe');
  const r = spawnSync('powershell.exe', ['-NoProfile', '-Command', `Add-Type -Path '${path.join(dir, 'app.cs')}' -ReferencedAssemblies System.Windows.Forms,System.Drawing -OutputAssembly '${exe}' -OutputType WindowsApplication`], { encoding: 'utf8' });
  assert.ok(fs.existsSync(exe), r.stderr);
  for (const n of ['atlas.exe', 'over.exe']) fs.copyFileSync(exe, path.join(dir, n));
}
const CENTER = { x: 250, y: 245 };
const image = { getSize: () => ({ width: 1000, height: 700 }), toJPEG: () => Buffer.from('x') };
const e = { screen: { getPrimaryDisplay: () => ({ id: 1, scaleFactor: 1, size: { width: 1000, height: 700 } }) }, desktopCapturer: { getSources: async () => [{ display_id: '1', thumbnail: image }] },
  shield: { up: async () => () => {}, whenDown: async () => {} } };   // Atlas's side of the door is tested in shield.e2e.js
const real = { pid: process.pid, exe: process.execPath };

async function withWindow(name, own, body, more = []) {
  const log = path.join(dir, `${name}-${Math.random().toString(36).slice(2)}.txt`);
  const p = spawn(path.join(dir, name + '.exe'), [log, ...more]);
  try {
    // (the window rewrites its file ten times a second: a read can catch it half written)
    const read = () => { try { const p2 = fs.readFileSync(log, 'utf8').split('|'); return p2.length < 5 ? null : { clicks: +p2[0], hot: +p2[1], front: p2[2] === 'True', reg: p2[3] === 'True', text: p2.slice(4).join('|') }; } catch { return null; } };
    const state = () => { for (const end = Date.now() + 1000; Date.now() < end;) { const s = read(); if (s) return s; } return null; };
    for (let i = 0; i < 100 && !(state() && state().front); i++) await sleep(100);
    assert.ok(state() && state().front, 'the window is in front: ' + JSON.stringify(state()));
    const me = own === 'pid' ? { pid: p.pid, exe: real.exe } : own === 'exe' ? { pid: real.pid, exe: path.join(dir, name + '.exe') } : real;
    Object.defineProperty(process, 'pid', { value: me.pid, configurable: true }); process.execPath = me.exe;
    for (const f of ['../pc.js', '../pcguard.js']) { try { delete require.cache[require.resolve(f)]; } catch {} }
    const pc = require('../pc.js');
    await pc.run('look_at_screen', {}, e);
    await body(pc, state);
  } finally { Object.defineProperty(process, 'pid', { value: real.pid, configurable: true }); process.execPath = real.exe; p.kill(); await sleep(300); }
}

test('on real Windows', { skip }, async (t) => {
  build();
  await t.test("someone else's window gets the click, the typing, the wheel and the shortcut", () => withWindow('other', null, async (pc, state) => {
    let t0 = Date.now(); const text = 'Hello (50%) {x} + y^2 ~ it\'s “fine”.\nSecond line ' + 'z'.repeat(400);
    let r = await pc.run('type_text', { text }, e); t.diagnostic(`typed ${text.length} characters in ${Date.now() - t0} ms`);
    assert.equal(r.error, undefined); await sleep(400);
    assert.equal(state().text.replace(/\r\n/g, '\n'), text);
    r = await pc.run('press_keys', { keys: 'ctrl+a' }, e); assert.equal(r.error, undefined);
    r = await pc.run('scroll', { direction: 'down' }, e); assert.equal(r.error, undefined);
    r = await pc.run('click', { ...CENTER, double: true }, e); assert.equal(r.error, undefined); await sleep(300);
    assert.equal(state().clicks, 2);
  }));
  await t.test('another app coming to the front ends it', () => withWindow('other', null, async (pc, state) => {
    try {
      const r = await pc.run('type_text', { text: 'z'.repeat(600) }, e); await sleep(300);
      assert.match(r.error || '', /came to the front/); assert.ok(state().text.length < 600, state().text.length + ' keys');
    } finally { spawnSync('taskkill', ['/im', 'over.exe', '/f']); await sleep(300); }
  }, [path.join(dir, 'over.exe')]));
  await t.test('Stop ends a long text within about a second', () => withWindow('other', null, async (pc, state) => {
    let n = 0; const p = pc.run('type_text', { text: 'z'.repeat(2000) }, e);
    while (!(n = state().text.length)) await sleep(50);
    const t0 = Date.now(); pc.stopInput(); const r = await p; const ms = Date.now() - t0; await sleep(300);
    t.diagnostic(`stopped ${ms} ms after Stop, ${state().text.length - n} keys later`);
    assert.match(r.error || '', /pressed Stop/); assert.ok(ms < 2500, ms + ' ms'); assert.ok(state().text.length < 100);
  }));
  // the shortcut registered by Atlas can be pressed by synthetic keys (that's why pc.js refuses it by name)
  await t.test("Atlas's shortcut is not pressed even with another app in front", () => withWindow('other', null, async (pc, state) => {
    const r = await pc.run('press_keys', { keys: 'ctrl+shift+space' }, e); await sleep(400);
    t.diagnostic('shortcut registered: ' + state().reg);
    assert.equal(state().hot, 0); assert.match(r.error || '', /only the user/);
  }));
  for (const [title, name, own] of [["Atlas's own window (by process)", 'other', 'pid'], ['another copy of this Atlas (by its file)', 'other', 'exe'], ['the native Atlas (atlas.exe)', 'atlas', null]]) {
    await t.test(`${title} gets nothing`, () => withWindow(name, own, async (pc, state) => {
      const got = [];
      for (const [tool, args] of [['type_text', { text: 'yes' }], ['type_text', { text: '\n' }], ['press_keys', { keys: 'space' }], ['click', CENTER], ['click', { ...CENTER, double: true }], ['scroll', { direction: 'up' }]]) {
        const r = await pc.run(tool, args, e); got.push([tool, r.error || 'WENT THROUGH: ' + r.out]);
      }
      await sleep(400);
      assert.deepEqual({ clicks: state().clicks, text: state().text }, { clicks: 0, text: '' });
      for (const [tool, said] of got) assert.match(said, /only the user/, tool);
    }));
  }
});
