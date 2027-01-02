// The PC app's own page, opened by the real Electron as it is installed (main.js unchanged): it loads, Home is drawn, and
// every page behind the tabs opens, with no error in the console (R13-R17). Run by check.yml: npm run test:page
// The data is a new temporary folder; crawl-main.js lets nothing reach the internet and answers any dialog with Cancel.
'use strict';
const fs = require('fs'), os = require('os'), path = require('path');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-page-e2e-'));
Object.assign(process.env, { ATLAS_DATA: path.join(tmp, 'data'), DEEP_LOG: path.join(tmp, 'main.log') }); delete process.env.DEEP_STUB; fs.mkdirSync(process.env.ATLAS_DATA);
const { app } = require('electron');
const errors = []; let page = null;
app.on('web-contents-created', (_e, wc) => {
  wc.on('console-message', (_x, level, text, line, src) => { if (level >= 3) errors.push(`${path.basename(String(src))}:${line} ${text}`); });
  wc.on('preload-error', (_x, p, e) => errors.push(`preload ${path.basename(p)}: ${e}`));
  wc.on('did-fail-load', (_x, code, why, url) => errors.push(`didn't load ${url}: ${why}`));
  wc.on('render-process-gone', (_x, d) => errors.push('the page crashed: ' + d.reason));
  wc.on('did-finish-load', () => { if (/renderer\/index\.html/.test(wc.getURL())) page = wc; });
});
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
function end(why) {
  try { for (const l of fs.readFileSync(process.env.DEEP_LOG, 'utf8').trim().split('\n').map((x) => JSON.parse(x))) if (/^main-uncaught|^main-unhandled|-gone$|^error-box$/.test(l.kind)) errors.push(`${l.kind}: ${l.detail}`); } catch {}
  for (const e of errors) console.error('ERROR ' + e);
  if (why) console.error(why); const bad = !!why || errors.length > 0;
  console.log(bad ? 'not ok: the app\'s page' : 'ok: the app\'s page loads, Home is drawn, every tab opens, no console error'); app.exit(bad ? 1 : 0);
}
(async () => {
  const js = (code) => page.executeJavaScript(code, true);
  let home = ''; for (let i = 0; i < 240 && !home && !errors.length; i++) { await wait(250); if (page) home = await js("(document.querySelector('.homelist h1') || {}).textContent || ''").catch(() => ''); }
  if (!home) return end('Home was never drawn');
  console.log('Home says: ' + home); await wait(3000);   // what starts after it: sync, the HUD, the bots' clocks
  const tabs = await js("[...document.querySelectorAll('[data-tab]')].map((x) => x.dataset.tab)"); if (tabs.length < 4) return end('the tabs are missing: ' + tabs);
  const seen = new Set();   // each page shows something of its own
  for (const t of new Set(tabs)) { const drawn = await js(`(async () => { document.querySelector('[data-tab="${t}"]').click(); await new Promise((r) => setTimeout(r, 700)); const p = document.querySelector('#page'); return { on: document.querySelector('.nav.on')?.dataset.tab, text: p.textContent.replace(/\\s+/g, ' ').trim().slice(0, 90) }; })()`);
    console.log(`${t}: ${JSON.stringify(drawn)}`); if (drawn.on !== t || !drawn.text || seen.has(drawn.text)) return end(`the ${t} page wasn't drawn`); seen.add(drawn.text); }
  // >>> an answer read while it's still coming, and sound played as it comes: the real processes and the real sound card's clock, with silence (R34)
  const srv = require('http').createServer((q, r) => {
    const sse = q.url === '/words'; r.writeHead(200, { 'content-type': sse ? 'text/event-stream' : 'audio/pcm' }); let n = 0;
    const t = setInterval(() => { if (++n > 10) { clearInterval(t); return r.end(); } r.write(sse ? `data: ${n}\n\n` : Buffer.alloc(9600)); }, 50);
  }); await new Promise((r) => srv.listen(0, '127.0.0.1', r));
  const got = await js(`(async () => {
    const at = 'http://127.0.0.1:${srv.address().port}', t0 = performance.now(); let words = '', first = 0;
    const w = await atlasHost.stream(at + '/words', { method: 'POST' }, (d) => { first = first || performance.now() - t0; words += d; });
    const whole = performance.now() - t0, { Clip } = await import(new URL('pcmplay.js', location.href).href), c = new Clip({ rate: 24000 }); let began = 0;
    const s = atlasHost.stream(at + '/sound', { method: 'POST', binary: true }, (b) => c.add(b)).then((r) => { c.end(); return r; });
    await c.ready; c.onstart = () => { began = performance.now(); }; const p = await Promise.race([c.play(), new Promise((r) => setTimeout(() => r({ slow: true }), 8000))]); await s;
    return { ok: w.ok && w.streamed, lines: words.split('\\n\\n').length - 1, first: Math.round(first), whole: Math.round(whole), played: p, took: Math.round(performance.now() - began), bytes: c.bytes };
  })()`);
  console.log('streaming: ' + JSON.stringify(got)); srv.close();
  if (!got.ok || got.lines !== 10 || got.first > got.whole - 200 || got.bytes !== 96000 || !got.played.ok || got.took < 1500) return end('an answer that streams was not read or played as it came');
  // a whole question in the real page, to a pretend AI on this PC: the words appear as they come; with replies read aloud and no voice at all, one line says so
  const ai = require('http').createServer((q, r) => { q.resume(); q.on('end', () => {
    r.writeHead(200, { 'content-type': 'text/event-stream' }); const words = 'It is five now. The shop is open until eight tonight. Take the umbrella.'.match(/.{1,6}/g); let n = 0;
    const t = setInterval(() => { if (n < words.length) return r.write(`data: ${JSON.stringify({ choices: [{ delta: { content: words[n++] } }] })}\n\n`); clearInterval(t); r.end(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: 'stop' }] })}\n\ndata: [DONE]\n\n`); }, 60);
  }); }); await new Promise((r) => ai.listen(0, '127.0.0.1', r));
  const chat = await js(`(async () => {
    const at = (f) => import(new URL(f, location.href).href), brain = await at('brain.js'), store = await at('store.js'), wait = (ms) => new Promise((r) => setTimeout(r, ms));
    const c = brain.addCustom('Pretend', 'http://127.0.0.1:${ai.address().port}/v1', 'm'); brain.addKey(c.id, 'pretend-key-for-the-test'); store.setPref('provider', c.id);
    document.querySelector('[data-tab="atlas"]').click(); await wait(400); const out = [];
    for (const aloud of [false, true]) {
      store.setPref('speakReplies', aloud); const box = document.querySelector('#ask'); box.value = 'When does the shop close?'; box.dispatchEvent(new Event('input')); box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
      const seen = new Set(); let line = ''; for (let i = 0; i < 80; i++) { await wait(50); const m = [...document.querySelectorAll('#chat .msg.atlas .reply')].pop(); if (m && brain.convo.busy) seen.add(m.textContent); const said = [...document.querySelectorAll('body *')].find((x) => !x.children.length && /^The answer is on your screen/.test(x.textContent)); if (said) line = said.textContent; if (i > 20 && !brain.convo.busy && (!aloud || line)) break; }
      await wait(300); out.push({ steps: seen.size, last: [...document.querySelectorAll('#chat .msg.atlas .reply')].pop()?.textContent, line });
    }
    brain.removeCustom(c.id); store.setPref('speakReplies', false); return out;
  })()`); ai.close(); console.log('a question: ' + JSON.stringify(chat));
  const FULL = 'It is five now. The shop is open until eight tonight. Take the umbrella.';
  if (chat.some((c) => c.last !== FULL) || chat.some((c) => c.steps < 2) || chat[0].line || !/Daniel, isn't downloaded/.test(chat[1].line)) return end('the answer did not appear as it was written, or nobody said why it was not read aloud');
  // <<<
  // Atlas changes its own settings, through the tool its AI calls, in the real page (settingswire.js): Me shows it, and it goes back
  const own = await js(`(async () => {
    const brain = await import('./brain.js'), aware = await import('./aware.js'), rules = await import('./settingsrules.js');
    const tool = (args) => brain.runTool({ name: 'change_setting', args }), root = document.documentElement;
    const row = () => [...document.querySelectorAll('#page .setting')].find((r) => /^Light Look/.test(r.textContent))?.querySelector('.switch').classList.contains('on');
    document.querySelector('[data-tab="me"]').click();
    aware.heard('turn on the HUD', { hand: true }); await tool({ action: 'change', setting: 'hud', value: 'on' });   // (on already, in a new app)
    aware.heard('light mode please', { hand: true }); const inHud = (await tool({ action: 'change', setting: 'theme', value: 'light' })).out; aware.heard('put it back', { hand: true }); await tool({ action: 'undo' });
    aware.heard('turn off the HUD', { hand: true }); await tool({ action: 'change', setting: 'hud', value: 'off' }); const left = !document.querySelector('#hudmute'); document.querySelector('[data-tab="me"]').click();
    const was = root.dataset.theme, other = was === 'light' ? 'dark' : 'light';
    aware.heard('summarise this page', { hand: true }); await tool({ action: 'change', setting: 'theme', value: other }); const kept = root.dataset.theme === was;
    aware.heard(other + ' mode please', { hand: true }); const say = (await tool({ action: 'change', setting: 'theme', value: other })).out; const changed = root.dataset.theme === other && row() === (other === 'light');
    aware.heard('put it back', { hand: true }); await tool({ action: 'undo' }); const back = root.dataset.theme === was && row() === (was === 'light');
    aware.heard('turn on live trading', { hand: true }); const no = (await tool({ action: 'change', setting: 'live trading', value: 'on' })).out;
    const list = (await tool({ action: 'list' })).out, missing = rules.idsOn('pc').filter((id) => !list.includes('- ' + id + ' ('));
    return { left, toldOfHud: /HUD itself stays dark/.test(inHud), kept, changed, back, refused: /can't change LIVE Trading myself/.test(no), missing, unknown: list.split('\\n').filter((l) => l.includes('not known')), say };
  })()`);
  console.log('its own settings: ' + JSON.stringify(own));
  if (!own.left || !own.toldOfHud || !own.kept || !own.changed || !own.back || !own.refused || own.missing.length || own.unknown.length) return end("Atlas's own settings don't work in the page");
  end('');
})().catch((e) => end(String((e && e.stack) || e)));
require('./crawl-main.js');
