// Electron's own network, guarded (netguard.js): the page's, a session's and the kept-open line's. CI only: electron --no-sandbox test/netguard.e2e.js
'use strict';
process.env.ATLAS_DATA = process.env.ATLAS_DATA || require('fs').mkdtempSync(require('path').join(require('os').tmpdir(), 'atlas-guard-'));
const { app, session, net, BrowserWindow } = require('electron'); require('../netguard').install(app);
app.whenReady().then(async () => {
  const srv = require('http').createServer((q, r) => r.end('hi')); await new Promise((r) => srv.listen(0, '127.0.0.1', r)); const here = `http://127.0.0.1:${srv.address().port}/`, bad = [];
  // (addresses nobody can have: should the guard fail, nobody is reached)
  const tries = { 'net.fetch': () => net.fetch('https://sync.invalid/'), 'a session': () => session.fromPartition('x').fetch('https://sync.invalid/'), 'an address': () => session.defaultSession.fetch('https://192.0.2.1/', { signal: AbortSignal.timeout(5000) }), node: () => fetch('https://sync.invalid/') };
  for (const [name, f] of Object.entries(tries)) { const e = await f().then(() => 'through', (x) => String(x.message) + ' ' + String((x.cause && x.cause.message) || '')); console.log(name + ': ' + e); if (!/NAME_NOT_RESOLVED|may not reach/.test(e)) bad.push(name); }
  if ((await (await net.fetch(here)).text()) !== 'hi') bad.push('this machine');
  const w = new BrowserWindow({ show: false }); const e = await w.loadURL('https://sync.invalid/').then(() => 'through', (x) => x.message); if (!/NAME_NOT_RESOLVED/.test(e)) bad.push('a page');
  console.log(bad.length ? 'not ok: ' + bad : 'ok: nothing gets out'); app.exit(bad.length ? 1 : 0);
}).catch((e) => { console.error(e); app.exit(1); });
