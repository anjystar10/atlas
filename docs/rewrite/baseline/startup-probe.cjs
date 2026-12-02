// Loaded with NODE_OPTIONS=--require before Atlas's main.js: writes wall-clock marks (ms since epoch) for app start,
// ready, and each window's first load/show. Changes nothing in the app. ('electron' only resolves once Electron's own
// bootstrap has run, so the hooks are attached on the first turn of the event loop, before any window exists.)
const fs = require('fs');
const out = process.env.PROBE_OUT;
const mark = (k) => { try { fs.appendFileSync(out, `${k} ${Date.now()}\n`); } catch {} };
mark('main-start');
setImmediate(() => {
  let app;
  try { ({ app } = require('electron')); } catch (e) { mark('probe-failed'); return; }
  if (app.isReady()) mark('app-ready(late)'); else app.on('ready', () => mark('app-ready'));
  app.on('browser-window-created', (_e, w) => {
    const id = w.id;
    w.webContents.once('did-finish-load', () => mark(`win${id}-did-finish-load`));
    w.once('ready-to-show', () => mark(`win${id}-ready-to-show`));
    w.once('show', () => mark(`win${id}-show`));
  });
});
