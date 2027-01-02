// Electron's own network, guarded (netguard.js): the page's, a session's, a name and an address. Every way must come to the door and be written down there: a
// failure by itself proves nothing. CI only: electron --no-sandbox test/netguard.e2e.js
'use strict';
process.env.ATLAS_GUARD_LOG = require('path').join(require('fs').mkdtempSync(require('path').join(require('os').tmpdir(), 'atlas-guard-')), 'log');
require('./offline.js'); const { asked } = require('../netguard'), { app, session, net, BrowserWindow } = require('electron'), fs = require('fs');
app.on('window-all-closed', () => {});
app.whenReady().then(async () => {
  const srv = require('http').createServer((q, r) => r.end('hi')); await new Promise((r) => srv.listen(0, '127.0.0.1', r)); const here = `http://127.0.0.1:${srv.address().port}/`, bad = [];
  const win = new BrowserWindow({ show: false }), part = new BrowserWindow({ show: false, webPreferences: { partition: 'persist:guard' } });
  // (names nobody has; example.com is set aside for this, so should the guard fail no service of his is reached)
  const tries = { 'a.example.com': (u) => net.fetch(u), 'b.example.com': (u) => session.fromPartition('x').fetch(u), 'c.example.com': (u) => win.loadURL(u), 'd.example.com': (u) => part.loadURL(u), 'e.example.com': (u) => fetch(u),
    'f.example.com': (u) => win.loadURL(here).then(() => win.webContents.executeJavaScript(`fetch('${u}')`)), '192.0.2.1': (u) => net.fetch(u), 'g.example.com': (u) => net.fetch(u.replace('https', 'http')).then((r) => { if (r.status === 403) throw new Error('403'); }) };
  for (const [host, f] of Object.entries(tries)) { const n = asked.length, e = await f(`https://${host}/`).then(() => 'through', (x) => String(x.message).slice(0, 80)); const noted = asked.slice(n).includes(host); console.log(`${host}: ${e}${noted ? ', noted' : ', NOT noted'}`); if (e === 'through' || !noted) bad.push(host); }
  const list = fs.readFileSync(process.env.ATLAS_GUARD_LOG, 'utf8'); if (!list.includes('a.example.com') || !list.includes('c.example.com') || list.includes('192.0.2.1')) bad.push('the list: ' + list);
  const n = asked.length; if ((await (await net.fetch(here)).text()) !== 'hi' || (await (await fetch(here)).text()) !== 'hi' || asked.length !== n) bad.push('this machine');
  console.log(bad.length ? 'not ok: ' + bad : 'ok: nothing gets out, and every try is written down'); app.exit(bad.length ? 1 : 0);
}).catch((e) => { console.error(e); app.exit(1); });
