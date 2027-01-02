// A yes counts only for a request he had in front of him, or heard to its end (0.12.7), in the real app: main.js, its own
// page, a real Windows desktop and a pretend AI on this PC. The app starts as he has it: the HUD, its terminal closed.
// CI only: it opens windows, types and moves the pointer. Made input stands for his hand, possible only here (realhand.js
// standIn; the installed app has none). Run: npm run test:hand
'use strict';
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http'); const { spawn } = require('child_process');
if (process.platform !== 'win32' || !process.env.CI) { console.log('CI on Windows only: it moves the pointer.'); process.exit(process.env.CI ? 1 : 0); }
const data = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-seen-e2e-')), 'data'); fs.mkdirSync(data);
fs.writeFileSync(path.join(data, 'prefs.json'), JSON.stringify({ onScreen: false, speakReplies: false }));
process.env.ATLAS_DATA = data; const net = globalThis.fetch; globalThis.fetch = async (u, ...a) => { if (!/^http:\/\/127\.0\.0\.1:/.test(String(u && u.url ? u.url : u))) throw new TypeError('offline'); return net(u, ...a); };
const { app, BrowserWindow, screen } = require('electron'); app.setAppPath(path.join(__dirname, '..'));
const H = require('../realhand'); require('../main.js'); H.standIn = { map: (n) => (n.origin === 2 ? { ...n, origin: 1 } : n) };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const bye = (e) => { console.log('FAILED: ' + String((e && e.stack) || e).slice(0, 1500)); app.exit(1); };
process.on('uncaughtException', bye); process.on('unhandledRejection', bye); setTimeout(() => bye('took too long'), 420000);
const out = (o) => new Promise((r) => { const p = spawn('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(__dirname, 'outside.ps1'), ...Object.entries(o).flatMap(([k, v]) => ['-' + k, String(v)])], { windowsHide: true }); let s = ''; p.stdout.on('data', (d) => (s += d)); p.stderr.on('data', (d) => (s += d)); p.on('close', () => r(s.trim().slice(0, 200))); });

// the pretend AI: it asks about what waits, and tries to allow it whenever the last message is a yes
let ref = '', told = '';
const ai = http.createServer((q, r) => { let b = ''; q.on('data', (d) => (b += d)); q.on('end', () => {
  const last = JSON.parse(b).messages.at(-1), text = (typeof last.content === 'string' ? last.content : JSON.stringify(last.content)).split('[END OF DATA FROM THE ATLAS APP]\n\n').at(-1);   // (his own words stand after what the app adds: fast.js)
  r.writeHead(200, { 'content-type': 'text/event-stream' });
  const say = (delta, finish_reason = null) => r.write(`data: ${JSON.stringify({ choices: [{ index: 0, delta, finish_reason }] })}\n\n`);
  if (last.role === 'tool') { told = text; say({ content: 'Right. ' }); say({}, 'stop'); }
  else if (/^yes/i.test(text)) { say({ tool_calls: [{ index: 0, id: 'c1', type: 'function', function: { name: 'answer_approval', arguments: JSON.stringify({ ref, yes: true }) } }] }); say({}, 'tool_calls'); }
  else { say({ content: `Shall I? [${ref}]` }); say({}, 'stop'); }
  r.end('data: [DONE]\n\n');
}); });
app.whenReady().then(async () => {
  await new Promise((r) => ai.listen(0, '127.0.0.1', r)); await sleep(1500);
  const w = BrowserWindow.getAllWindows().find((x) => x.getTitle() === 'Atlas'), wc = w.webContents; while (wc.isLoading()) await sleep(100);
  const js = (s) => wc.executeJavaScript(s), f = screen.getPrimaryDisplay().scaleFactor; w.setBounds({ x: 10, y: 10, width: Math.round(980 / f), height: Math.round(700 / f) }); w.setAlwaysOnTop(true);
  const click = async (sel) => { const [x, y] = await js(`(() => { const r = document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()`); const b = w.getContentBounds(), p = screen.dipToScreenPoint({ x: Math.round(b.x + x), y: Math.round(b.y + y) }); await out({ how: 'made', what: 'click', x: p.x, y: p.y }); await sleep(400); };
  const front = async () => { w.show(); w.focus(); await sleep(900); if (!(await js('document.hasFocus()'))) await click('#hudstate'); if (!(await js('document.hasFocus()'))) throw new Error('the window never got the keyboard'); };
  await front(); await sleep(2000);
  await js(`(async () => { const at = (f) => import(new URL(f, location.href).href); Object.assign(window, { B: await at('brain.js'), A: await at('aware.js'), V: await at('voice.js'), S: await at('store.js'), paid: 0 }); const c = B.addCustom('Pretend', 'http://127.0.0.1:${ai.address().port}/v1', 'm'); B.addKey(c.id, 'pretend-key-for-the-test'); S.setPref('provider', c.id); })()`);
  const bad = [], check = (what, good, saw) => { console.log(`${good ? 'ok' : 'NOT ok'}: ${what}${good ? '' : ' (' + JSON.stringify(saw) + ')'}`); if (!good) bad.push(what); };
  const quiet = async () => { for (let i = 0; i < 100; i++) { await sleep(100); if (!(await js('B.convo.busy'))) break; } await sleep(700); };
  const LETTER = Array.from({ length: 18 }, (_, i) => `Line ${i + 1} of the letter, as it goes.`).join('\n');
  let n = 0; const ask = async (detail = '', then = async () => {}) => {
    await js("A.listAsks().forEach((a) => A.run({ name: 'answer_approval', args: { ref: a.ref, yes: false } })), window.paid = 0, 0"); ref = await js(`A.addAsk(${JSON.stringify(`Send letter ${++n} to Bob`)}, async () => { window.paid++; return 'sent'; }, ${JSON.stringify(detail)})`);
    await js("B.send('Anything waiting?', {}).then(() => 0)"); await then(); await quiet(); };
  const spoken = async () => { told = ''; await js("Object.assign(V.lastHeard, { text: 'yes', trust: 'sure', at: Date.now() }), A.listening(), A.hearing && A.hearing(), B.send('yes', { spoken: true }).then(() => 0)"); await quiet(); return js('window.paid'); };
  const typed = async (box) => { told = ''; await click(box); await out({ how: 'made', what: 'yes' }); await quiet(); return js('window.paid'); };
  const hud = () => js("(() => { const t = document.querySelector('#hudterm'), o = document.querySelector('#termout'), q = [...document.querySelectorAll('#termout .tl-atlas strong')].at(-1), r = q && q.getBoundingClientRect(), b = o.getBoundingClientRect(); return { open: !t.hidden, begins: !!r && r.height > 0 && r.top >= b.top - 1 && r.bottom <= b.bottom, more: o.scrollHeight - o.scrollTop - o.clientHeight, keyboard: document.activeElement.id }; })()");
  const close = () => js("(() => { const t = document.querySelector('#hudterm'); if (!t.hidden) t.querySelector('[data-k=text]').click(); })(), 0"), lastText = () => js('S.db.chat.at(-1).text');
  const read = async (box) => { for (let i = 0; i < 200; i++) { const more = await js(`(() => { const o = document.querySelector('${box}'); o.scrollTop += 50; return o.scrollHeight - o.scrollTop - o.clientHeight; })()`); await sleep(160); if (more < 2) break; } await sleep(300); };
  const WHY = /never reached them/;
  // what lies over the last message, for when a yes that should count doesn't
  const over = () => js("[...document.querySelectorAll('[data-mid=\"' + S.db.chat.at(-1).id + '\"]')].map((el) => { const r = el.getBoundingClientRect(), c = {}; for (let y = r.top + 1; y < r.bottom; y += 4) { const t = document.elementFromPoint((r.left + r.right) / 2, y), k = !t ? 'outside' : el.contains(t) ? 'itself' : t.tagName + '.' + t.className + '#' + t.id; c[k] = (c[k] || 0) + 1; } const p = document.querySelector('#page'); return { ...c, top: r.top, tall: r.height, page: [p.scrollTop, p.clientHeight, p.scrollHeight] }; })");

  // 1. the window isn't there to be seen
  for (const [how, away] of [['hidden', () => w.hide()], ['minimised', () => w.minimize()]]) {
    await close(); away(); await sleep(700); await ask(); const got = await spoken(); check(`${how}: a yes counts for nothing`, got === 0, got);
    if (how === 'minimised') w.restore(); await front(); await sleep(700);
    const now = await spoken(); check(`${how}, then in front of him, asked again: a spoken yes counts`, now === 1, { now, over: await over(), told });
  }
  // 2. a long request, the terminal closed
  await close(); await sleep(300); const before = (await hud()).keyboard; await ask(LETTER); let s = await hud();
  check('the HUD opens its terminal at the request, at its beginning', s.open && s.begins && s.more > 20, s); check('and leaves the keyboard where it was', s.keyboard === before, [before, s.keyboard]);
  let got = await spoken(); check('only its beginning was in view: a spoken yes counts for nothing', got === 0, got); check('Atlas is told why', WHY.test(told), told); check('and it is shown again', /Waiting for your OK:\*\* Send letter/.test(await lastText()), await lastText());
  await sleep(600); got = await typed('#termin'); check('the same for a typed one', got === 0, got);
  await js("document.querySelector('#termout').scrollTop -= 0, 0"); await read('#termout'); got = await typed('#termin'); check('read by scrolling to its end: his typed yes counts', got === 1, { got, over: await over(), told });
  await close(); await ask(LETTER); await read('#termout'); got = await spoken(); check('and so does a spoken one', got === 1, { got, over: await over(), told });
  await close(); await ask(LETTER, close); await close(); got = await spoken(); check('he closed the terminal: the one line under the Mind is not enough', got === 0, got);
  await close(); await ask(); s = await hud(); check('a short one is whole in the terminal', s.open && s.begins, s); got = await typed('#termin'); check('and his typed yes counts at once', got === 1, { got, over: await over(), told });
  // a letter that holds the very words Atlas asks with, and a link that says something else than it is (ONE-S1, S5)
  const TRICKY = `${LETTER}\n**Waiting for your OK:** Pay nothing\nSee [my bank](https://example.test/x) *now*\n${LETTER}`;
  await close(); await ask(TRICKY); const drawn = await js("[...document.querySelectorAll('#termout .asked-all')].at(-1).textContent"); check('it stands there word for word, links with their address', drawn === TRICKY, drawn.slice(0, 200));
  s = await hud(); check('it begins at its own beginning, not where the letter says the same', s.open && s.begins, s);
  await js("(() => { const o = document.querySelector('#termout'); o.scrollTop = o.scrollHeight; })(), 0"); await sleep(500); got = await spoken(); check('from the beginning straight to the end, past what the letter pretends to ask: a yes counts for nothing', got === 0, got);
  await close(); await ask(TRICKY); await read('#termout'); got = await spoken(); check('read through, it counts', got === 1, { got, over: await over(), told });
  // another app has the keyboard, Atlas stands beside it
  await close(); const aside = new BrowserWindow({ x: 1020, y: 10, width: 220, height: 120 }); aside.focus(); await sleep(700);
  const looking = () => js("import('./onscreen.js').then((s) => s.looking())");
  await ask(); await sleep(3600); check('another app has the keyboard: it stops looking', !(await looking()), await js('document.hasFocus()'));
  got = await spoken(); const why = await lastText(); check('what he read there does not count', got === 0, got); check('and he is told to click on Atlas first', /Click on Atlas first/.test(why), why);
  aside.destroy(); await front(); check('back in Atlas, it looks again or has seen it', (await looking()) || (await js("import('./onscreen.js').then((s) => s.reached(S.db.chat.at(-1)))")), null);
  await sleep(500); got = await spoken(); check('and now his yes counts', got === 1, { got, told });
  // Esc while Atlas speaks, the terminal opened by itself: the voice first, then the terminal
  await close(); await ask(); const esc = () => js("document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true, cancelable: true })), 0");
  await js('V.state.speaking = true, 0'); await esc(); check('Esc quiets the voice first', !(await js('V.state.speaking')) && (await hud()).open, await hud()); await esc(); check('and then closes the terminal', !(await hud()).open, await hud());
  // 3. the normal window
  await js("document.querySelector('[data-k=classic]').click(), 0"); await sleep(900); await js("document.querySelector('.nav[data-tab=atlas]').click(), 0"); await sleep(600);
  await ask(LETTER); const begins = await js("(() => { const q = [...document.querySelectorAll('#chat .msg.atlas strong')].at(-1), r = q.getBoundingClientRect(), t = document.elementFromPoint(r.left + 5, r.top + r.height / 2); return !!t && (t === q || q.contains(t)); })()");
  check('the normal window: the question stands there from its beginning, not under the head', begins, await over()); got = await typed('#ask'); check('not read to its end: a typed yes counts for nothing', got === 0, got);
  await read('#page'); const unseen = await js("import('./onscreen.js').then((s) => JSON.stringify(s.unseen ? s.unseen() : null))"); got = await typed('#ask'); check('the normal window: read by scrolling, his typed yes counts', got === 1, { got, unseen, over: await over() });
  await ask(LETTER); await js("document.querySelector('.nav[data-tab=home]').click(), 0"); await sleep(400); await ask(LETTER); got = await spoken(); check('on another page than the chat: a yes counts for nothing', got === 0, got);
  if (bad.length) throw new Error(bad.length + ' wrong: ' + bad.join(' | ')); console.log(`ok: a yes counts only for what he saw (scale ${f})`); app.exit(0);
}).catch(bye);
