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
  // <<<
  end('');
})().catch((e) => end(String((e && e.stack) || e)));
require('./crawl-main.js');
