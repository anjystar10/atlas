// Screens B reference: today's Electron app on the pages R8 rebuilds (Bots list, a bot's conversation and Details,
// New Bot, New Group; Me → Trading, Email, Your Devices; the Connect sheets). Fresh data, two trading accounts.
// Run under xvfb:  xvfb-run -s "-screen 0 1280x900x24" npx electron --no-sandbox test/r8.shots.js <out-folder>
'use strict';
const path = require('path'), fs = require('fs'), os = require('os');
const { app } = require('electron');
const out = path.resolve(process.argv.find((a, i) => i > 1 && !a.startsWith('-') && !a.endsWith('.js')) || path.join(os.tmpdir(), 'r8-electron-shots'));
fs.mkdirSync(out, { recursive: true });
const data = fs.mkdtempSync(path.join(os.tmpdir(), 'r8shots-'));
fs.writeFileSync(path.join(data, 'prefs.json'), JSON.stringify({ pcLook: 'classic', speakReplies: false, onScreen: false }));
fs.writeFileSync(path.join(data, 'trading.json'), JSON.stringify({ accounts: [
  { id: 'acct-demo', name: 'Bybit demo', broker: 'bybit', mode: 'paper' },
  { id: 'acct-topstep', name: 'Topstep 50K', broker: 'projectx', mode: 'live', base: 'https://api.topstepx.com', remoteId: 8812, limits: { symbols: ['MNQ', 'MES'], hours: { start: '14:30', end: '20:00', days: [] } } },
] }));
process.env.ATLAS_DATA = data;
process.env.ATLAS_SHOT = path.join(out, 'r8.png');
process.env.ATLAS_WAIT = '1800';
app.on('browser-window-created', (_e, w) => { setTimeout(() => { if (!w.isDestroyed() && w.getTitle() === 'Atlas') w.setSize(1180, 820); }, 50); });
const click = (sel, text) => `(() => { const els = [...document.querySelectorAll(${JSON.stringify(sel)})]; const el = ${text ? `els.find((e) => e.textContent.trim().startsWith(${JSON.stringify(text)}))` : 'els[0]'}; if (el) el.click(); else console.warn('[r8] not found ${sel} ${text || ''}'); })()`;
const nth = (sel, n) => `(() => { const el = document.querySelectorAll(${JSON.stringify(sel)})[${n}]; if (el) el.click(); })()`;
const scrollTo = (text) => `(() => { const e = [...document.querySelectorAll('.eyebrow')].find((x) => x.textContent.trim() === ${JSON.stringify(text)}); if (e) e.scrollIntoView({ block: 'start' }); })()`;
const closeSheet = `(() => { document.querySelectorAll('.overlay').forEach((o) => o.remove()); })()`;
process.env.ATLAS_STEPS = JSON.stringify([
  click('.nav[data-tab=bots]'),                       // 1 bots home
  nth('.brow', 1),                                      // 2 a bot's conversation (Research Bot)
  click('button', 'Details'),                           // 3 its Details
  click('.nav[data-tab=bots]') + ';' + click('#cnewb'), // 4 New Bot
  click('.nav[data-tab=bots]') + ';' + click('#cnewg'), // 5 New Group
  click('.nav[data-tab=me]') + ';' + scrollTo('Trading'), // 6 Me → Trading
  click('button', 'Connect an Account'),                // 7 the account sheet
  closeSheet + ';' + click('button', 'Limits'),         // 8 limits
  closeSheet + ';' + scrollTo('Email'),                 // 9 Me → Email
  click('button', 'Connect Email'),                     // 10 the connect sheet
  closeSheet + ';' + scrollTo('Your Devices'),          // 11 Me → Your Devices
]);
console.log('screenshots →', out);
require('../main.js');
