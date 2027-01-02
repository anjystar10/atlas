// A whole small task on the screen (R48), in the real app on a real Windows desktop: main.js, its own page, a pretend AI on this PC and two made-up
// apps. From "Atlas fills the screen" to "done and back", with his hand in between, a question in the middle, Stop, and a window that won't change.
// CI only: it opens windows, types and moves the pointer. Made input stands for his hand, possible only here (realhand.js standIn). Run: npm run test:step
'use strict';
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http'); const { spawn, spawnSync } = require('child_process');
if (process.platform !== 'win32' || !process.env.CI) { console.log('CI on Windows only: it moves the pointer.'); process.exit(process.env.CI ? 1 : 0); }
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-step-e2e-')), data = path.join(dir, 'data'); fs.mkdirSync(data);
fs.writeFileSync(path.join(data, 'prefs.json'), JSON.stringify({ onScreen: true, speakReplies: false }));
process.env.ATLAS_DATA = data;
const said = []; for (const k of ['log', 'warn', 'error']) { const f = console[k]; console[k] = (...a) => { said.push(a.join(' ')); f(...a); }; }
const { app, BrowserWindow, screen, desktopCapturer } = require('electron'); app.setAppPath(path.join(__dirname, '..'));
const H = require('../realhand'); require('../main.js'); H.standIn = { map: (n) => (n.origin === 2 ? { ...n, origin: 1 } : n) };
const remote = require('../remote');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)), pics = path.join(__dirname, 'step-shots'); fs.mkdirSync(pics, { recursive: true });
let atlas = null; const bye = (e) => { console.log('FAILED: ' + String((e && e.stack) || e).slice(0, 1500)); for (const p of apps) p.kill(); app.exit(1); };
const apps = []; process.on('uncaughtException', bye); process.on('unhandledRejection', bye); setTimeout(() => bye('took too long'), 560000);
const out = (o) => new Promise((r) => { const p = spawn('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(__dirname, 'outside.ps1'), ...Object.entries(o).flatMap(([k, v]) => ['-' + k, String(v)])], { windowsHide: true }); let s = ''; p.stdout.on('data', (d) => (s += d)); p.stderr.on('data', (d) => (s += d)); p.on('close', () => r(s.trim().slice(0, 200))); });

// a made-up app with a text, a Save button and an empty place. It writes down what it got and where its parts are, in real pixels
const APP = `
using System; using System.Drawing; using System.IO; using System.Windows.Forms; using System.Runtime.InteropServices;
public class N : Form {
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  TextBox box = new TextBox(); Button save = new Button(); Panel empty = new Panel(); int saved = 0, blank = 0; string file, kept = ""; bool asks;
  string At(Control c) { Rectangle r = c.RectangleToScreen(c.ClientRectangle); return (r.X + r.Width / 2) + "," + (r.Y + r.Height / 2); }
  static string All(Rectangle r) { return r.X + "," + r.Y + "," + r.Width + "," + r.Height; }
  void Note() { Rectangle b = Bounds; try { File.WriteAllText(file, String.Join("|", new string[] { (GetForegroundWindow() == Handle).ToString(), WindowState.ToString(), b.X + "," + b.Y + "," + b.Width + "," + b.Height, At(box), At(save), At(empty), saved.ToString(), blank.ToString(), All(Screen.PrimaryScreen.Bounds), All(Screen.PrimaryScreen.WorkingArea), box.Text })); } catch {} }
  N(string[] a) {
    file = a[0]; Text = a[1]; asks = a[4] == "asks"; StartPosition = FormStartPosition.Manual; Bounds = new Rectangle(int.Parse(a[2]), int.Parse(a[3]), 460, 360);
    box.Multiline = true; box.Bounds = new Rectangle(10, 10, 420, 200); save.Bounds = new Rectangle(10, 240, 140, 50); save.Text = "Save"; empty.Bounds = new Rectangle(200, 220, 230, 90);
    save.Click += delegate { saved++; kept = box.Text; save.Text = "Saved " + saved; Note(); }; empty.MouseDown += delegate { blank++; Note(); };
    Controls.Add(box); Controls.Add(save); Controls.Add(empty);
    FormClosing += delegate(object o, FormClosingEventArgs e) { if (asks && box.Text != kept) { MessageBox.Show(this, "Save changes?", "Notes", MessageBoxButtons.YesNoCancel); e.Cancel = true; } else { try { File.Delete(file); } catch {} } };
    Timer t = new Timer(); t.Interval = 100; t.Tick += delegate { Note(); }; t.Start(); Shown += delegate { Activate(); Note(); };
  }
  [STAThread] public static void Main(string[] a) { SetProcessDPIAware(); Application.EnableVisualStyles(); Application.Run(new N(a)); }
}`;
const xy = (s) => { const [x, y, w, h] = s.split(',').map(Number); return { x, y, w, h }; };
const note = (f) => { for (let i = 0; i < 400; i++) { let p = null; try { p = fs.readFileSync(f, 'utf8').split('|'); } catch (e) { if (e.code === 'ENOENT' && i > 50) return null; } if (p && p.length >= 11) return { front: p[0] === 'True', is: p[1], at: xy(p[2]), box: xy(p[3]), save: xy(p[4]), empty: xy(p[5]), saved: +p[6], blank: +p[7], screen: xy(p[8]), free: xy(p[9]), text: p.slice(10).join('|') }; } return null; };
const start = async (exe, title, x, y, asks = '') => { const f = path.join(dir, title.replace(/\W/g, '') + '.txt'); const p = spawn(path.join(dir, exe), [f, title, String(x), String(y), asks || '-']); apps.push(p); for (let i = 0; i < 100 && !note(f); i++) await sleep(100); await sleep(500); return { look: () => note(f), kill: () => p.kill() }; };

// the pretend AI: it does the steps it was given, one for each time it's asked, seeing only what Atlas sends it
let steps = [], seen = [], shot = null, real = null;
const ai = http.createServer((q, r) => { let b = ''; q.on('data', (d) => (b += d)); q.on('end', async () => {
  const m = JSON.parse(b).messages, last = [...m].reverse().find((x) => x.role === 'tool'), told = last ? String(last.content) : '', size = /\((\d+)×(\d+)\)/.exec(told); if (size) shot = { w: +size[1], h: +size[2] };
  const strip = remote.bannerWindow && remote.bannerWindow('task'), orb = BrowserWindow.getAllWindows().find((x) => /orb/i.test(x.getTitle()));
  seen.push({ told, picture: JSON.stringify(m.at(-1)).includes('data:image/jpeg'), away: !atlas.isVisible() || atlas.isMinimized(), strip: !!strip && strip.isVisible(), orb: !!orb && orb.isVisible() });
  const step = steps.shift() || { say: 'Done.' }; if (step.first) await step.first(); const d = real;   // (from another program: what Atlas thinks of the screen isn't asked)
  let args = step.args || {}; if (step.click) { const p = step.click(); args = { x: Math.round((p.x - d.x) * shot.w / d.w), y: Math.round((p.y - d.y) * shot.h / d.h) }; }
  r.writeHead(200, { 'content-type': 'text/event-stream' }); const say = (delta, finish_reason = null) => r.write(`data: ${JSON.stringify({ choices: [{ index: 0, delta, finish_reason }] })}\n\n`);
  if (step.say) { say({ content: step.say }); say({}, 'stop'); } else { say({ tool_calls: [{ index: 0, id: 'c' + seen.length, type: 'function', function: { name: step.click ? 'click' : step.do, arguments: JSON.stringify(args) } }] }); say({}, 'tool_calls'); }
  r.end('data: [DONE]\n\n');
}); });
const LOOK = { do: 'look_at_screen' }, type = (text) => ({ do: 'type_text', args: { text } });

app.whenReady().then(async () => {
  fs.writeFileSync(path.join(dir, 'app.cs'), APP); const made = path.join(dir, 'Notes.exe');
  const c = spawnSync('powershell.exe', ['-NoProfile', '-Command', `Add-Type -Path '${path.join(dir, 'app.cs')}' -ReferencedAssemblies System.Windows.Forms,System.Drawing -OutputAssembly '${made}' -OutputType WindowsApplication`], { encoding: 'utf8', windowsHide: true }); if (!fs.existsSync(made)) throw new Error(c.stderr);
  fs.copyFileSync(made, path.join(dir, 'Lists.exe'));
  await new Promise((r) => ai.listen(0, '127.0.0.1', r)); await sleep(1500);
  const w = atlas = BrowserWindow.getAllWindows().find((x) => x.getTitle() === 'Atlas'), wc = w.webContents; while (wc.isLoading()) await sleep(100);
  const js = (s) => wc.executeJavaScript(s), f = screen.getPrimaryDisplay().scaleFactor, d = screen.getPrimaryDisplay().bounds;
  const bad = [], check = (what, good, saw) => { console.log(`${good ? 'ok' : 'NOT ok'}: ${what}${good ? '' : ' (' + JSON.stringify(saw) + ')'}`); if (!good) bad.push(what); };
  const click = async (sel) => { const [x, y] = await js(`(() => { const r = document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()`); const b = w.getContentBounds(), p = screen.dipToScreenPoint({ x: Math.round(b.x + x), y: Math.round(b.y + y) }); await out({ how: 'made', what: 'click', x: p.x, y: p.y }); await sleep(400); };
  const his = (p) => out({ how: 'made', what: 'click', x: p.x, y: p.y });
  const front = async () => { w.show(); w.focus(); await sleep(900); if (!(await js('document.hasFocus()'))) await click('#hudstate'); if (!(await js('document.hasFocus()'))) throw new Error('the window never got the keyboard'); };
  const until = async (good, ms = 30000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(150)) if (await good()) return true; return false; };
  const quiet = async (ms = 90000) => { await until(async () => !(await js('B.convo.busy')), ms); await sleep(600); };
  const shown = () => w.isVisible() && !w.isMinimized(), sheet = () => js("(() => { const s = [...document.querySelectorAll('.sheet')].at(-1); if (!s) return null; const r = s.getBoundingClientRect(); return { text: s.textContent, whole: r.top >= 0 && r.bottom <= innerHeight, pre: (s.querySelector('pre') || {}).textContent }; })()");
  const pic = async (name) => { try { const s = await desktopCapturer.getSources({ types: ['screen'], thumbnailSize: { width: 1280, height: 720 } }); fs.writeFileSync(path.join(pics, `${name}-${f}.png`), s[0].thumbnail.toPNG()); } catch {} };
  /** One request of his, with the steps the AI takes. Left running when [then] is given. */
  const ask = async (text, list, then) => { steps = list; seen = []; await js(`window.reply = null, B.send(${JSON.stringify(text)}, { hand: true }).then((r) => { window.reply = { text: r.text, source: r.source, steps: r.steps }; }), 0`); if (then) await then(); await quiet(); return js('window.reply'); };
  const answer = async (yes) => { await sleep(1500); await click(`.sheet [data-k=${yes ? 'yes' : 'no'}]`); await until(async () => !(await sheet()), 4000); };

  const TITLE = 'Shopping 7431', notes = await start('Notes.exe', TITLE, 40, 120), at = (k) => () => notes.look()[k]; real = notes.look().screen;
  await front(); await sleep(2000);
  await js(`(async () => { const at = (f) => import(new URL(f, location.href).href); Object.assign(window, { B: await at('brain.js'), A: await at('aware.js'), S: await at('store.js'), O: await at('onscreen.js'), paid: 0 }); const c = B.addCustom('Pretend', 'http://127.0.0.1:${ai.address().port}/v1', 'm'); B.addKey(c.id, 'pretend-key-for-the-test'); S.setPref('provider', c.id); })()`);

  // 1. he fills the whole screen; a small task behind it, and back
  w.setFullScreen(true); await sleep(1500); await front(); const page = await js("!!document.querySelector('#hud')");
  let r = await ask('Write milk and eggs in my notes and save them', [LOOK, { click: at('box') }, { ...type('milk and eggs'), first: () => pic('1-working') }, { click: at('save') }, { say: 'They say milk and eggs, and they are saved.' }]);
  let n = notes.look(); check('full screen: the task is done in the app behind it', n.text === 'milk and eggs' && n.saved === 1, { n, r, told: seen.map((s) => s.told.slice(0, 160)) });
  check('Atlas was away the whole time, the orb and the strip with Stop stayed', seen.length === 5 && seen.slice(1).every((s) => s.away && s.strip && s.orb), seen.map((s) => [s.away, s.strip, s.orb]));
  check('a fresh picture came with every action', seen.slice(1).every((s) => s.picture), seen.map((s) => s.picture));
  check('and it fills the screen again, same page, the keyboard in it, no strip', shown() && w.isFullScreen() && page === await js("!!document.querySelector('#hud')") && await js('document.hasFocus()') && !(remote.bannerWindow && remote.bannerWindow('task')), [shown(), w.isFullScreen(), await js('document.hasFocus()')]); await pic('1-back');

  check('the picture shows the whole screen, as large as it may be', shot.w === Math.min(1600, real.w) && Math.abs(shot.h - shot.w * real.h / real.w) < 2, { shot, real });

  // 2. an ordinary window
  w.setFullScreen(false); await sleep(1500); w.setBounds({ x: d.x + 30, y: d.y + 30, width: Math.max(760, Math.min(900, d.width - 60)), height: Math.max(560, Math.min(640, d.height - 60)) }); await sleep(600); await front(); const was = w.getBounds();
  r = await ask('Save once more', [LOOK, { click: at('save'), first: () => { seen.at(-1).min = w.isMinimized(); } }]); check('an ordinary window is minimised, the click lands', seen[1] && seen[1].min && notes.look().saved === 2, { n: notes.look(), told: seen.map((s) => s.told.slice(0, 160)) });
  check('and is back at the same place and size', shown() && JSON.stringify(w.getBounds()) === JSON.stringify(was), [was, w.getBounds()]);

  // 3. his hand
  for (const yes of [true, false]) {
    const b0 = notes.look(); await front();
    r = await ask('Save it again', [LOOK, { click: at('save'), first: async () => { await his(notes.look().empty); } }, { click: at('save') }, LOOK, { click: at('save') }], async () => {
      const there = await until(sheet); await sleep(500); const s = await sheet(); check('he used the mouse: nothing was clicked, and Atlas asks whether to go on, in its window', there && shown() && /Shall I go on/.test(s.text) && s.whole && notes.look().saved === b0.saved, { s, n: notes.look(), b0, shown: shown() });
      check('his own app keeps the keyboard', notes.look().front && !(await js('document.hasFocus()')), [notes.look().front, await js('document.hasFocus()')]); if (yes) await pic('3-asks'); if (there) await answer(yes);
    });
    const b1 = notes.look(); if (yes) check('he says go on: it looks first, then the rest is done', /Look first/.test((seen[3] || {}).told) && b1.saved === b0.saved + 1, { b0, b1, told: seen.map((s) => s.told.slice(0, 160)) });
    else check('he says no: nothing more is clicked', b1.saved === b0.saved && /not to go on/.test((seen[2] || {}).told), { b0, b1, told: seen.map((s) => s.told.slice(0, 160)) });
    check('the window is back', shown(), null);
  }

  // 4. a question in the middle, and one at the end
  const file = path.join(dir, 'list.txt'), LONG = Array.from({ length: 6 }, (_, i) => `Line ${i + 1} of the list.`).join('\n'), b2 = notes.look(); await front();
  r = await ask('Save my list to a file, then save the notes', [LOOK, { do: 'write_file', args: { path: file, text: LONG } }, { click: at('save') }], async () => {
    const there = await until(sheet), s = await sheet(); check('it needs his OK: the window is back and the whole question is in it', there && shown() && s.whole && s.pre.includes(LONG) && !fs.existsSync(file), s); await pic('4-ok'); if (there) await answer(true); });
  check('his yes counts, and the rest is done with the window away again', fs.existsSync(file) && notes.look().saved === b2.saved + 1 && (seen[3] || {}).away, { n: notes.look(), b2, away: seen.map((s) => s.away), told: seen.map((s) => s.told.slice(0, 160)) });
  await front(); const ref = await js("A.addAsk('Send the list to Bob', async () => { window.paid++; return 'sent'; }, 'Line 1 of the list.')");
  await ask('Look at it and send it', [LOOK, { say: `Shall I send it? [${ref}]` }]); await sleep(1500);
  const reached = await js('O.reached(S.db.chat.at(-1))'); check('a question at the end stands in front of him, in full', shown() && seen[1].away && reached, { shown: shown(), reached, focus: await js('document.hasFocus()') });
  await ask('yes', [{ do: 'answer_approval', args: { ref, yes: true } }]); check('so his yes counts, once', await js('window.paid') === 1, await js('window.paid'));

  // 5. he is writing something in Atlas (filling the screen: at 200 % an ordinary window is taller than it, and the box would be below its edge)
  w.setFullScreen(true); await sleep(1500); await front(); await js("(() => { const t = document.querySelector('#hudterm'); if (t && t.hidden) document.querySelector('[data-k=text]').click(); })(), 0"); await sleep(500); const box = await js("document.querySelector('#termin') ? '#termin' : '#ask'"); await click(box); await js(`window.host0 = document.querySelector('${box}'), 0`); await wc.insertText('a '); await sleep(300); let tries = null;
  r = await ask('Look at my screen', [LOOK], async () => { for (let i = 0; i < 12; i++) { await wc.insertText('a '); await sleep(300); } tries = { shown: shown(), box, at: await js('document.activeElement.id'), status: await js('B.convo.status'), text: await js('host0.value'), pictures: seen.length }; await js("host0.value = '', 0"); });
  check('while he types in Atlas the window stays and says so; his words are untouched', tries.shown && /typing/.test(tries.status || '') && tries.text.length >= 20 && tries.pictures === 1, tries); check('then it goes on', seen.length === 2 && seen[1].away && seen[1].picture, seen.map((s) => s.told.slice(0, 120)));

  w.setFullScreen(false); await sleep(1500);

  // 6. nothing changes
  const b3 = notes.look(); await front(); await ask('Press there', [LOOK, ...Array(5).fill({ click: at('empty') })]); const b4 = notes.look();
  const nothing = seen.filter((s) => /^Clicked.*(?:Nothing on the screen changed|Three tries)/.test(s.told)).length, went = seen.filter((s) => /^Clicked/.test(s.told)).length, last = seen.at(-1).told;   // (the first may change something: the app comes to the front)
  check('three tries that change nothing, then no more', nothing === 3 && b4.blank - b3.blank === went && went < 5 && /^Error: Three tries/.test(last) && seen.find((s) => /^Clicked.*Three tries/.test(s.told)).picture, { clicks: b4.blank - b3.blank, told: seen.map((s) => s.told.slice(0, 200)) });

  // 7. Stop on the strip, while it types
  await front(); const b5 = notes.look().text.length; r = await ask('Write a long text', [LOOK, { click: at('box') }, type('z'.repeat(1200))], async () => {
    await until(() => notes.look().text.length > b5 + 20, 40000); const b = remote.bannerWindow && remote.bannerWindow('task'); if (!b) return js('B.stop(), 0'); const q = b.getBounds(); await his(screen.dipToScreenPoint({ x: q.x + q.width - 40, y: q.y + 23 })); });
  const b6 = notes.look().text.length - b5; check('Stop on the strip stops it, and the window is back', b6 > 0 && b6 < 1200 && r.source === 'Stopped' && shown(), { told: seen.map((s) => s.told.slice(0, 200)), typed: b6, r, shown: shown() }); await sleep(1500); check('and nothing follows', notes.look().text.length - b5 === b6, null);

  // 8. other apps' windows
  const lists = await start('Lists.exe', 'Plans 5520', 200, 200, 'asks'), win = (action, window) => js(`B.runTool({ name: 'pc_windows', args: ${JSON.stringify({ action, window })} }, { task: B.convo.stopFlag })`);
  const all = await win('list'); check('the open windows, by app and name, without Atlas', all.out.includes(`Notes: "${TITLE}"`) && all.out.includes('Lists: "Plans 5520"') && !/: "Atlas"/.test(all.out), all);
  const state = (x, is) => until(() => x.look() && x.look().is === is, 4000);
  await win('minimise', 'Notes'); check('minimise', await state(notes, 'Minimized'), notes.look()); await win('restore', 'Notes'); check('restore', await state(notes, 'Normal'), notes.look());
  await win('maximise', 'Lists'); check('maximise', await state(lists, 'Maximized'), lists.look());
  const free = notes.look().free;
  for (const side of ['left', 'right']) { const o = await win(side, 'Lists'), a = (await state(lists, 'Normal')) && lists.look().at, mid = a && a.x + a.w / 2, want = free.x + free.w * (side === 'left' ? 0.25 : 0.75); check(`on the ${side} half`, !!a && Math.abs(mid - want) < 8 && Math.abs(a.w - free.w / 2) < 24 && Math.abs(a.h - free.h) < 16, { a, free, o }); }
  await front(); const fw = await win('front', 'Notes'); check('brought to the front, from behind Atlas', await until(() => notes.look().front, 3000), fw); await pic('8-front');
  check('Atlas\'s own window is not among them', /No open window/.test((await win('minimise', 'Atlas')).out) && shown(), null);
  const closing = async (x, yes) => { await front(); await js(`window.didClose = null, B.runTool({ name: 'pc_windows', args: { action: 'close', window: ${JSON.stringify(x)} } }, { task: B.convo.stopFlag }).then((r) => { window.didClose = r.out; }), 0`); if (!(await until(sheet, 6000))) return 'not asked'; await answer(yes); await until(() => js('!!window.didClose'), 8000); return js('window.didClose'); };
  let o = await closing('Lists', false); check('closing asks; no leaves it open', /said no/.test(o) && !!lists.look(), o);
  o = await closing('Lists', true); check('yes closes it', /^Closed/.test(o) && await until(() => !fs.existsSync(path.join(dir, 'Plans5520.txt')), 3000), o);
  const unsaved = await start('Lists.exe', 'Plans 5521', 200, 200, 'asks'); await his(unsaved.look().box); await out({ how: 'made', what: 'yes' }); await sleep(300);
  o = await closing('Lists', true); check('one that asks whether to save stays open, and that is said', /still open/.test(o) && !!unsaved.look(), o); unsaved.kill(); await sleep(500);

  // 9. "minimise yourself", "come back"
  await front(); await ask('Minimise yourself', [{ do: 'atlas_window', args: { action: 'away' } }, { say: 'Out of the way.' }]); check('"minimise yourself": away, and it stays away', w.isMinimized(), seen.map((s) => s.told));
  await ask('Come back', [{ do: 'atlas_window', args: { action: 'back' } }, { say: 'Here.' }]); check('"come back": back, with the keyboard', shown() && await js('document.hasFocus()'), [shown(), await js('document.hasFocus()')]);

  await sleep(800); const kept = fs.readdirSync(data).filter((x) => /\.json$/.test(x)).map((x) => fs.readFileSync(path.join(data, x), 'utf8')).join('\n');
  check('no window\'s name in the logs or in what Atlas keeps', !/7431|552[01]/.test(said.filter((l) => !/^(?:NOT )?ok: |^\[/.test(l) || /^\[screen\]/.test(l)).join('\n')) && !/7431|552[01]/.test(kept), null);
  for (const p of apps) p.kill();
  if (bad.length) throw new Error(bad.length + ' wrong: ' + bad.join(' | ')); console.log(`ok: a task on the screen, away and back (scale ${f})`); app.exit(0);
}).catch(bye);
