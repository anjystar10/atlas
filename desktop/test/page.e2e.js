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
  // Atlas changes its own settings, through the tool its AI calls, in the real page (settingswire.js): Me shows it, and it goes back
  const own = await js(`(async () => {
    const brain = await import('./brain.js'), aware = await import('./aware.js'), rules = await import('./settingsrules.js');
    const tool = (args) => brain.runTool({ name: 'change_setting', args }), root = document.documentElement;
    const row = () => [...document.querySelectorAll('#page .setting')].find((r) => /^Light Look/.test(r.textContent))?.querySelector('.switch').classList.contains('on');
    document.querySelector('[data-tab="me"]').click();
    aware.heard('turn on the HUD'); await tool({ action: 'change', setting: 'hud', value: 'on' });   // (on already, in a new app)
    aware.heard('light mode please'); const inHud = (await tool({ action: 'change', setting: 'theme', value: 'light' })).out; aware.heard('put it back'); await tool({ action: 'undo' });
    aware.heard('turn off the HUD'); await tool({ action: 'change', setting: 'hud', value: 'off' }); const left = !document.querySelector('#hudmute'); document.querySelector('[data-tab="me"]').click();
    const was = root.dataset.theme, other = was === 'light' ? 'dark' : 'light';
    aware.heard('summarise this page'); await tool({ action: 'change', setting: 'theme', value: other }); const kept = root.dataset.theme === was;
    aware.heard(other + ' mode please'); const say = (await tool({ action: 'change', setting: 'theme', value: other })).out; const changed = root.dataset.theme === other && row() === (other === 'light');
    aware.heard('put it back'); await tool({ action: 'undo' }); const back = root.dataset.theme === was && row() === (was === 'light');
    aware.heard('turn on live trading'); const no = (await tool({ action: 'change', setting: 'live trading', value: 'on' })).out;
    const list = (await tool({ action: 'list' })).out, missing = rules.idsOn('pc').filter((id) => !list.includes('- ' + id + ' ('));
    return { left, toldOfHud: /HUD itself stays dark/.test(inHud), kept, changed, back, refused: /can't change LIVE Trading myself/.test(no), missing, unknown: list.split('\\n').filter((l) => l.includes('not known')), say };
  })()`);
  console.log('its own settings: ' + JSON.stringify(own));
  if (!own.left || !own.toldOfHud || !own.kept || !own.changed || !own.back || !own.refused || own.missing.length || own.unknown.length) return end("Atlas's own settings don't work in the page");
  end('');
})().catch((e) => end(String((e && e.stack) || e)));
require('./crawl-main.js');
