// What test/erase.e2e.mjs starts: the real app (main.js) on made-up data, with a hand that moves a real pointer over its
// page (Electron's input events, which the page can't tell from a mouse) and takes pictures. Never run by itself.
'use strict';
const path = require('path'), fs = require('fs');
const { app, BrowserWindow, clipboard } = require('electron');
const out = process.env.ATLAS_E2E, data = process.env.ATLAS_DATA;
if (!out || !data || !data.includes('atlas-erase-e2e')) { console.log('only through erase.e2e.mjs'); process.exit(2); }
const how = JSON.parse(fs.readFileSync(path.join(out, 'plan.json'), 'utf8'));
const second = fs.existsSync(path.join(out, 'pressed.json')) || how.onlyStart;
const say = (o) => fs.writeFileSync(path.join(out, second ? 'result.json' : 'pressed.json'), JSON.stringify(o));
const fail = (e) => { fs.writeFileSync(path.join(out, 'result.json'), JSON.stringify({ failed: (second ? 'after: ' : '') + (e.stack || e) })); app.exit(1); };
process.on('uncaughtException', fail); process.on('unhandledRejection', fail);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
// no network at all: what the app sends to the sync cloud ends here, in a stand-in that has nothing; everything else fails as offline
const cloud = { sync_time: () => Date.now(), sync_pull: () => [], sync_push2: () => ({ now: Date.now(), rejected: [], rev: 1 }) };
globalThis.fetch = async (url) => { const f = cloud[String(url).split('/rpc/')[1]]; if (!how.online || !f) throw new TypeError('offline'); return new Response(JSON.stringify(f()), { status: 200, headers: { 'content-type': 'application/json' } }); };
const names = fs.readdirSync(data);   // before anything of Atlas's runs in this start
require('../realhand').standIn = { all: true };   // CI has no hand: these presses stand for it (never in the installed app)
require('../main.js');
if (second) names.after = fs.readdirSync(data);
app.whenReady().then(async () => {
  await sleep(1500); const w = BrowserWindow.getAllWindows().find((x) => x.getTitle() === 'Atlas'); if (!w) throw new Error('no window'); const wc = w.webContents;
  while (wc.isLoading()) await sleep(100); await sleep(2500);
  const js = (s) => wc.executeJavaScript(s), shot = async (n) => { await sleep(500); fs.writeFileSync(path.join(out, `${how.theme}-${n}.png`), (await wc.capturePage()).toPNG()); };
  const until = async (s, ms = 15000) => { const end = Date.now() + ms; while (!(await js(s))) { if (Date.now() > end) throw new Error('never: ' + s + '\nlast presses: ' + (await js('JSON.stringify((window.__seen || []).slice(-12)) + " toast: " + (document.querySelector(".toast")?.textContent || "none")')) + ' window: ' + JSON.stringify({ shown: w.isVisible(), min: w.isMinimized(), focus: w.isFocused() }) + '\n' + (await js('document.querySelector(".erase-box")?.innerText'))); await sleep(100); } };
  const press = async (sel, wait = 900) => {
    await js(`document.querySelector(${JSON.stringify(sel)}).scrollIntoView({ block: 'center', behavior: 'instant' }), 0`); await sleep(wait);
    const [x, y] = await js(`(() => { const r = document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect(); return [Math.round(r.left + r.width / 2), Math.round(r.top + r.height / 2)]; })()`);
    wc.sendInputEvent({ type: 'mouseMove', x, y }); for (const type of ['mouseDown', 'mouseUp']) wc.sendInputEvent({ type, x, y, button: 'left', clickCount: 1 }); await sleep(150);
  };
  if (second) { await shot('8-new-again'); return say({ names, after: names.after, toast: await js('document.querySelector(".toast")?.textContent || ""'), left: fs.readdirSync(data), state: await js("import('./store.js').then((m) => JSON.parse(JSON.stringify(m.db.state)))") }), app.exit(0); }
  // what really arrives at the page, for when a press does nothing
  await js(`window.__seen = []; for (const n of ['mousedown', 'mouseup', 'click', 'blur', 'focus']) window.addEventListener(n, (e) => window.__seen.push([n, Math.round(performance.now()), e.isTrusted, e.detail, e.clientX, e.clientY, (e.target.dataset && (e.target.dataset.k || e.target.id)) || e.target.className || '']), true); 0`);
  if (!w.isVisible()) throw new Error('the window is hidden: no press would count');
  const unknown = fs.readdirSync(data).filter((n) => !require('../eraselist').known(n));
  await press('.nav[data-tab=me]', 100); await until('!!document.querySelector("#erase-atlas")'); await sleep(1200);
  await js('document.querySelector("#erase-atlas").click(), 0'); await sleep(400); if (await js('!!document.querySelector(".erase")')) throw new Error("the page's own code opened it");
  await press('#erase-atlas'); await until('document.querySelectorAll(".erase-row").length > 5');
  const text = await js('document.querySelector(".erase-box").innerText'); if (!how.says.every((x) => text.includes(x)) || /keeps everything|synced things back/.test(text)) throw new Error('what it says about the other device:\n' + text);
  if (how.blocked) {
    await js('document.querySelector("#ewaits").scrollIntoView(), 0'); await shot('0-has-to-wait');
    const waits = await js('document.querySelector("#ewaits").innerText'), on = await js('!!document.querySelector("[data-k=on]")'); await press('[data-k=no]');
    fs.writeFileSync(path.join(out, 'result.json'), JSON.stringify({ waits, on, unknown })); return app.exit(0);
  }
  if (await js('document.querySelector(".erase-box").scrollTop')) throw new Error('it opens in the middle');
  await shot('1-what-goes-and-stays');
  await press('[data-k=link]'); await until(`document.querySelector('#elink').textContent === ${JSON.stringify(how.code)}`); await shot('7-link-code');
  await press('[data-k=copy]'); await until('/Saved and read back/.test(document.querySelector("#ecopy").textContent)'); await press('#efiles');
  await js('document.querySelector("#ewaits").scrollIntoView(), 0'); await shot('2-copy-saved');
  await press('[data-k=on]', 1000); await until('!!document.querySelector("#eword")'); await shot('3-type-it');
  const type = async (t) => { for (const c of t) { wc.sendInputEvent({ type: 'char', keyCode: c }); await sleep(30); } };
  const go = async () => { await type('ERASE ATLA'); if (!(await js('document.querySelector("[data-k=go]").disabled'))) throw new Error('it can be pressed too early'); await type('S'); await sleep(900); };
  // pasted, it doesn't count: it has to be typed
  const held = clipboard.readText(); clipboard.writeText('ERASE ATLAS'); await js('document.querySelector("#eword").focus(), 0'); wc.paste(); await sleep(400); clipboard.writeText(held); if (await js('document.querySelector("#eword").value')) throw new Error('it can be pasted');
  await go(); await shot('4-typed');
  await js('document.querySelector("[data-k=go]").click(), 0'); await sleep(300); if (!(await js('!!document.querySelector("#eword")'))) throw new Error("the page's own code pressed it");
  const before = Object.fromEntries(['state.json', 'secrets.json'].map((n) => [n, fs.existsSync(path.join(data, n))]));
  await press('[data-k=go]'); await until('!!document.querySelector(".erase-ring")'); await sleep(2300); await shot('5-countdown');
  // main.js really has the guard in place: what the AI's tools go through is refused now
  for (const s of ['atlasHost.pc("list_apps", {})', 'atlasHost.conn("call", "x", "y", {})', 'atlasHost.mail("list", {})']) { const r = await js(s); if (!/about to be erased/.test(r.error)) throw new Error(s + ' was let through: ' + JSON.stringify(r)); }
  const focus = await js('document.activeElement.dataset.k'); await press('.erase [data-k=no]', 100); await sleep(11000);   // Cancel: nothing goes
  if (fs.existsSync(path.join(data, '.erasing')) || !fs.existsSync(path.join(data, 'chat.json'))) throw new Error('Cancel did not stop it');
  await press('#erase-atlas'); await until('!!document.querySelector("[data-k=on]")'); await press('#efiles'); await press('[data-k=on]', 1000); await until('!!document.querySelector("#eword")'); await go(); await press('[data-k=go]');
  await until('!!document.querySelector(".erase-ring")'); say({ unknown, before, focus });   // from here main.js closes the app, and starts it again
  await sleep(8800); await shot('6-last-second').catch(() => {});
}).catch(fail);
