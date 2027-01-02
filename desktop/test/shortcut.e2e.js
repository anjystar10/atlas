// Real Windows shortcuts, read by the real Electron: one that starts something in Atlas's folder is refused, others aren't.
// Everything is in a made-up folder; nothing is opened. Run by check.yml: npm run test:shortcut
'use strict';
require('./offline.js');
const { app, shell } = require('electron');
const fs = require('fs'), os = require('os'), path = require('path'), assert = require('assert');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-r18-lnk-')), data = path.join(tmp, 'data'); fs.mkdirSync(data);
Object.assign(process.env, { APPDATA: path.join(tmp, 'Roaming'), LOCALAPPDATA: path.join(tmp, 'Local') });
app.setPath('userData', data);
app.whenReady().then(() => {
  const pc = require('../pc.js'); const theirs = path.join(tmp, 'mine.txt'); fs.writeFileSync(theirs, 'x'); fs.writeFileSync(path.join(data, 'Uninstall Atlas.exe'), 'x');
  const make = (name, o) => { const p = path.join(tmp, name); assert.ok(shell.writeShortcutLink(p, 'create', o)); return pc.ownRefusal('open_path', { path: p }); };
  assert.ok(make('a.lnk', { target: path.join(data, 'Uninstall Atlas.exe') }));
  assert.ok(make('b.lnk', { target: process.env.ComSpec, args: `/c del "${path.join(data, 'prefs.json')}"` }));
  assert.ok(make('c.lnk', { target: path.join(tmp, 'a.lnk') }), 'a shortcut to that shortcut');
  assert.strictEqual(make('d.lnk', { target: theirs }), null);
  console.log('ok: real shortcuts are judged by what they start');
  app.exit(0);
}).catch((e) => { console.error(e); app.exit(1); });
