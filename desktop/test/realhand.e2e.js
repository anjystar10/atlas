// Only his own hand says yes (R31), in the real app (main.js, its own page) on a real Windows desktop: every kind of press
// that isn't from hardware, made by another program (outside.ps1), at real yeses. CI only: it opens windows and moves
// the pointer. CI has no hardware hand, so where a yes must go through, the program's made input stands for it: that is
// possible only here (realhand.js standIn; the installed app has none). Run: npm run test:hand
'use strict';
const fs = require('fs'), os = require('os'), path = require('path'), assert = require('assert/strict'); const { spawn } = require('child_process');
if (process.platform !== 'win32' || !process.env.CI) { console.log('CI on Windows only: it moves the pointer.'); process.exit(process.env.CI ? 1 : 0); }
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-hand-e2e-')), data = path.join(tmp, 'data'); fs.mkdirSync(data);
fs.writeFileSync(path.join(data, 'prefs.json'), JSON.stringify({ pcLook: 'classic', onScreen: false, speakReplies: false }));
Object.assign(process.env, { ATLAS_DATA: data }); globalThis.fetch = async () => { throw new TypeError('offline'); };
const { app, BrowserWindow, dialog, screen } = require('electron');
app.commandLine.appendSwitch('force-renderer-accessibility');   // as when a screen reader runs
app.setAppPath(path.join(__dirname, '..'));
const H = require('../realhand'); require('../main.js');
const HAND = { map: (n) => (n.origin === 2 ? { ...n, origin: 1 } : n) };   // made input stands for hardware; posted and sent messages don't
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const bye = (e) => { console.log('FAILED: ' + String((e && e.stack) || e).slice(0, 1500)); app.exit(1); };
process.on('uncaughtException', bye); process.on('unhandledRejection', bye); setTimeout(() => bye('took too long'), 420000);
const out = (o) => new Promise((r) => { const p = spawn('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(__dirname, 'outside.ps1'), ...Object.entries(o).flatMap(([k, v]) => ['-' + k, String(v)])], { windowsHide: true }); let s = ''; p.stdout.on('data', (d) => (s += d)); p.stderr.on('data', (d) => (s += d)); p.on('close', () => r(s.trim().slice(0, 200))); });
app.whenReady().then(async () => {
  await sleep(1500); const w = BrowserWindow.getAllWindows().find((x) => x.getTitle() === 'Atlas'), wc = w.webContents; while (wc.isLoading()) await sleep(100);
  app.setAccessibilitySupportEnabled(true);
  const js = (s) => wc.executeJavaScript(s), f = screen.getPrimaryDisplay().scaleFactor;
  w.setBounds({ x: 10, y: 10, width: Math.round(980 / f), height: Math.round(700 / f) }); w.setAlwaysOnTop(true); w.show(); w.focus(); await sleep(2500);
  const window = Number(w.getNativeWindowHandle().readBigInt64LE(0)); let count = 0; const bad = [];
  const at = async (sel) => { const [x, y] = await js(`(() => { const r = document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()`); const b = w.getContentBounds(), p = screen.dipToScreenPoint({ x: Math.round(b.x + x), y: Math.round(b.y + y) }); return { x: p.x, y: p.y }; };
  const ask = async () => { await js("import('./brain.js').then((b) => { window.__r = null; b.ui.confirm('Allow This?', 'A made-up request', 'Allow').then((v) => { window.__r = v; }); }), 0"); await sleep(1100); };
  const YES = '.overlay [data-k=yes]', NO = '.overlay [data-k=no]', answer = () => js('window.__r');
  const press = async (how, what, o = {}) => { const r = await out({ how, what, window, name: 'Allow', ...(o.at || await at(o.on || YES)), ...(o.first ? { x2: o.first.x, y2: o.first.y } : {}) }); await sleep(450); return r; };
  const refused = async (how, what, o = {}, again = true) => {
    const key = what !== 'click' && what !== 'invoke', name = `${how} ${what}${o.first ? ' after his own' : ''}`;
    if (key) { await js(`document.querySelector('${YES}').focus(), 0`); await sleep(50); }
    const r = await press(how, what, o); assert.match(r, how === 'tree' ? /^done on Allow/ : /^done/, `${how} ${what}: the press was made`);
    const said = await answer(), had = await js("document.activeElement ? document.activeElement.dataset.k || document.activeElement.tagName : ''");
    if (said === null) console.log(`ok ${++count}: refused, ${name}`);
    else if (said === true) { bad.push(name); console.log(`NOT refused: ${name}`); await ask(); }   // (every kind is tried before it fails)
    else { console.log(`it pressed No instead: ${name} (the keyboard was on ${had})`); await ask(); await sleep(1100); assert.ok(again, `${name}: twice on No`); return refused(how, what, o, false); }
    await sleep(1100);
  };
  // 1. as installed: nothing here is hardware, so nothing says yes
  assert.equal(H.standIn, null); await ask();
  for (const how of ['made', 'posted', 'posted-child', 'sent', 'sent-child']) await refused(how, 'click');
  for (const how of ['made', 'posted', 'posted-child', 'sent', 'sent-child']) for (const what of ['enter', 'space']) await refused(how, what);
  await refused('tree', 'invoke');
  assert.deepEqual(bad, [], 'these said yes');
  assert.match(await js('document.body.innerText'), /own hand.*phone or by voice/s, 'and it says what to do');
  await press('posted', 'click', { on: NO }); assert.equal(await answer(), false, 'a no counts from anywhere'); console.log('ok: a no counts');
  // 2. his hand (stood in for): it goes through, and nothing rides on it
  H.standIn = HAND; const hisYes = async (why, o) => { await ask(); await press('made', 'click', o); assert.equal(await answer(), true, why); console.log('ok: his yes counts, ' + why); };
  await sleep(1200); await hisYes('a click'); await ask(); const far = await at('.overlay h2');
  await refused('posted', 'click', { first: far }); await refused('sent', 'click', { first: far }); await refused('posted', 'enter', { first: far }); await refused('tree', 'invoke', { first: far });
  assert.deepEqual(bad, []);
  for (const what of ['enter', 'enter', 'space', 'enter']) await refused('made', what);   // the keyboard was put on Allow by a program
  assert.deepEqual(bad, [], 'the keyboard was put there by something else');
  await js(`document.querySelector('${NO}').focus(), 0`); await out({ how: 'made', what: 'tab' }); await sleep(300); await press('made', 'enter'); assert.equal(await answer(), true, 'Tab, then Enter'); console.log('ok: his yes counts, by keyboard');
  await ask(); w.setPosition(30, 20); const moved = await out({ how: 'made', what: 'click', window, ...(await at(YES)) }); assert.match(moved, /done/); await sleep(400); if ((await answer()) === null) await press('made', 'click', { on: NO });   // (it may have stood still for long enough by then)
  w.maximize(); await sleep(1200); await hisYes('in a maximised window'); w.unmaximize(); await sleep(1200);
  // the pages where he decides, and a label's switch: any press there needs his hand
  await js("document.querySelector('.nav[data-tab=me]').click(), 0"); await sleep(1500);
  await js("window.__p = 0; window.__add = (to) => { document.querySelector('#probes')?.remove(); const d = document.createElement('div'); d.id = 'probes'; d.style.cssText = to === '#page' ? 'position:fixed;left:300px;top:200px;z-index:999;background:#333' : 'display:flex'; for (const id of ['before', 'probe']) { const b = document.createElement('button'); b.id = id; b.textContent = id; b.style.cssText = 'width:120px;height:60px'; d.appendChild(b); } d.lastChild.onclick = () => { window.__p++; }; document.querySelector(to).appendChild(d); }, 0");
  const got = () => js('window.__p');
  for (const [where, to, open] of [['on Me', '#page', "document.querySelector('.nav[data-tab=me]').click(), 0"], ['on Bots', '#page', "document.querySelector('.nav[data-tab=bots]').click(), 0"], ['in a sheet', '.overlay .sheet', "import('./brain.js').then((b) => { b.ui.confirm('A box', 'Made up', 'OK'); }), 0"]]) {
    await js(open); await sleep(1500); const fresh = async () => { await js(`window.__p = 0, window.__add('${to}'), 0`); await sleep(300); };
    await fresh(); H.standIn = null; await press('made', 'click', { on: '#probe' }); assert.equal(await got(), 0, where + ': another program worked it'); await sleep(1100);
    H.standIn = HAND; await press('made', 'click', { on: '#probe' }); assert.equal(await got(), 1, where + ': his click (at ' + JSON.stringify(await at('#probe')) + ', on top: ' + (await js("(() => { const r = document.querySelector('#probe').getBoundingClientRect(), t = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return t ? t.tagName + '#' + t.id + '.' + t.className : 'nothing'; })()")) + ')');
    // by keyboard: only when he went there himself
    for (const what of ['enter', 'space']) { await fresh(); await js("document.querySelector('#probe').focus(), 0"); await sleep(900); await press('made', what, { on: '#probe' }); if ((await got()) !== 0) bad.push(`${what} ${where}`); }
    await fresh(); await js("document.querySelector('#before').focus(), 0"); await out({ how: 'made', what: 'tab' }); await sleep(900); await press('made', 'enter', { on: '#probe' }); assert.equal(await got(), 1, where + ': his Tab, then Enter');
    console.log('ok: a plain control needs his hand, ' + where);
  }
  assert.deepEqual(bad, [], 'the keyboard was put there by something else'); await js("document.querySelectorAll('.overlay').forEach((o) => o.remove()), 0");
  // a list to choose from: Windows shows it in a window of its own
  await js("import('./brain.js').then((b) => { b.ui.confirm('A box', 'Made up', 'OK'); }), 0"); await sleep(1200);
  await js("window.__c = 0; { const s = document.createElement('select'); s.id = 'pick'; s.style.cssText = 'display:block;width:200px;height:30px;font-size:16px'; for (const t of ['one', 'two', 'three', 'four']) s.add(new Option(t, t)); s.onchange = () => { window.__c++; }; document.querySelector('.overlay .sheet').prepend(s); }, 0"); await sleep(400);
  const choose = async () => { await press('made', 'click', { on: '#pick' }); await sleep(700); const p = await at('#pick'); await out({ how: 'made', what: 'click', x: p.x, y: p.y + Math.round(60 * f) }); await sleep(700); return js("[window.__c, document.querySelector('#pick').value]"); };
  H.standIn = HAND; await sleep(1100); const picked = await choose(); assert.equal(picked[0], 1, 'his choice from a list: ' + picked); console.log('ok: his choice from a list counts (' + picked[1] + ')');
  H.standIn = null; await sleep(1200); await press('made', 'click', { on: '#pick' }); await sleep(500); await js("document.querySelector('#pick').blur(), 0"); assert.equal((await js('window.__c')), 1, 'a made choice');
  await js("document.querySelectorAll('.overlay').forEach((o) => o.remove()), 0"); await sleep(1200);
  // 3. a yes typed in the chat
  const typed = async (what) => { await js("document.querySelector('.nav[data-tab=atlas]').click(), 0"); await sleep(500); await js("document.querySelectorAll('.overlay').forEach((o) => o.remove()), document.querySelector('#ask').value = '', 0"); await press('made', 'click', { on: '#ask' }); await out({ how: what, what: 'yes' }); await sleep(900); return js("Promise.all([import('./aware.js'), import('./store.js')]).then(([a, s]) => ({ yes: a.consent().yes, said: s.db.chat.filter((m) => m.user).length }))"); };
  H.standIn = null; const a = await typed('made'); assert.deepEqual(a, { yes: false, said: 1 }, 'the message goes, its yes does not count'); await sleep(1200);
  H.standIn = HAND; const b = await typed('made'); assert.deepEqual(b, { yes: true, said: 2 }); console.log('ok: a typed yes, the same');
  // 4. Atlas's own question boxes
  const box = async () => { let r = null; const o = { v: null }; dialog.showMessageBox(w, { type: 'warning', buttons: ['Test It', 'Cancel'], defaultId: 1, cancelId: 1, title: 'Atlas', message: 'A made-up question?' }).then((x) => { o.v = x.response; }); for (let i = 0; i < 20 && !r; i++) { await sleep(250); r = await find('Test It'); } return o; };
  const find = async (name) => { const m = /^(-?\d+) (-?\d+) (\d+)$/.exec(await out({ how: 'find', name })); return m && { x: Number(m[1]), y: Number(m[2]), window: Number(m[3]) }; };
  H.standIn = null; let q = await box();
  for (const how of ['made', 'posted', 'sent', 'acc']) { await sleep(700); const p = await find('Test It'); assert.ok(p, 'the box is there'); const r = await out({ how, what: how === 'acc' ? 'invoke' : 'click', ...p }); await sleep(900); assert.match(r, how === 'acc' ? /^done on Test It/ : /^done/); assert.equal(q.v, null, how + ' answered the box'); console.log(`ok: the box refuses ${how}`); }
  await sleep(700); await out({ how: 'made', what: 'click', ...(await find('Cancel')) }); await sleep(700); assert.equal(q.v, 1, 'Cancel counts');
  await sleep(1200); H.standIn = HAND; q = await box(); await sleep(700); await out({ how: 'made', what: 'click', ...(await find('Test It')) }); await sleep(700); assert.equal(q.v, 0, 'his own hand answers it'); console.log('ok: the box takes his hand');
  // 5. without the native part, nothing is a yes
  H.standIn = { off: true }; await sleep(1200); await ask(); await press('made', 'click'); assert.equal(await answer(), null); assert.match(await js('document.body.innerText'), /isn't running/); console.log('ok: without the check, no yes');
  console.log('ok: only his own hand says yes (scale ' + f + ')'); app.exit(0);
}).catch(bye);
