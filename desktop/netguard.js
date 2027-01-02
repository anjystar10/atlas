// Keeps a test off the internet, below everything that could go around it (docs/rewrite/netguard.md; after a CI run reached the real sync cloud: a stand-in
// had replaced one way to the network, and the app had just learned another).
//
// While it holds, every connection but to this machine is refused at the lowest place each way has. Node's sockets (fetch, https, IMAP, everything in this
// process) are refused here. Chromium (pages, the bots' browser, net.fetch) is sent to a door on this machine that opens to nobody and writes down who was asked for, and
// behind that finds no name but this machine's. Each refusal is said aloud, and a real address is noted in ATLAS_GUARD_LOG: CI fails when that file holds anything.
// ATLAS_GUARD_OK: names refused just the same, but expected (the update check).
//
// When it holds: for the app run from its source and for the tests, with made-up data (ATLAS_DATA), ATLAS_GUARD=on, or on a CI machine; ATLAS_GUARD=off is for a job that must
// download, never with made-up data. HIS INSTALLED APP looks at none of that: only a folder that carries the file MADE-UP-DATA turns it on, and then it's that folder
// Atlas opens, never his ([installedWith]). No program that sets a few variables can cut him off from his phone, and while it holds the page says so.
'use strict';
const fs = require('fs'), net = require('net'), path = require('path');

const MARK = 'MADE-UP-DATA', yes = (v) => /^(?:1|true)$/i.test(v || '');
/** [installed]: the packed app. Then [made]: does ATLAS_DATA name a marked folder? */
function wanted(installed = false, env = process.env, made = false) {
  if (installed) return made;
  if (env.ATLAS_DATA) return true;
  return env.ATLAS_GUARD !== 'off' && (env.ATLAS_GUARD === 'on' || yes(env.CI));
}
/** The packed app with ATLAS_DATA set: 'his' (not set: his own data, online), 'made-up' (a marked folder that isn't his), or 'refused' (it doesn't start: neither his data nor the internet is for it). */
function installedWith(dir, his) {
  if (!dir) return 'his';
  const real = (d) => { try { return fs.realpathSync.native(path.resolve(d)).toLowerCase(); } catch { return path.resolve(d).toLowerCase(); } };
  const a = real(dir), b = real(his), within = (x, y) => x === y || x.startsWith(y + path.sep);
  if (within(a, b) || within(b, a)) return 'refused';
  try { return fs.statSync(path.join(dir, MARK)).isFile() ? 'made-up' : 'refused'; } catch { return 'refused'; }
}
const plain = (host) => String(host || 'localhost').replace(/^\[|\]$/g, '').toLowerCase();
const local = (host) => { const h = plain(host); return h === 'localhost' || h === '::1' || /^(?:::ffff:)?127\.\d+\.\d+\.\d+$/.test(h); };
const under = (host, x) => host === x || host.endsWith('.' + x);
/** An address somebody could really have: not one of those set aside for tests (RFC 2606, RFC 5737). */
const real = (host) => { const h = plain(host); return !['invalid', 'test', 'example'].some((x) => under(h, x)) && !/^(?:192\.0\.2|198\.51\.100|203\.0\.113)\.\d+$/.test(h); };
const fine = (host) => String(process.env.ATLAS_GUARD_OK || '').split(',').map((x) => x.trim().toLowerCase()).filter(Boolean).some((x) => under(host, x));
const asked = [];
function refused(host) {
  const h = plain(host); asked.push(h);
  if (!fine(h)) { console.error(`[netguard] REFUSED ${h}`); if (real(h) && process.env.ATLAS_GUARD_LOG) try { fs.appendFileSync(process.env.ATLAS_GUARD_LOG, h + '\n'); } catch {} }
  return Object.assign(new Error(`a test may not reach ${h}`), { code: 'ENOTFOUND', guard: true });
}

/** The door Chromium is sent to: it reads who was asked for ("CONNECT host:443", "GET http://host/…"), notes it, and says no. */
function door(app) {
  const srv = net.createServer((s) => {
    s.on('error', () => {}); let head = '';
    s.on('data', (d) => { head += d.toString('latin1'); if (head.length < 8192 && !head.includes('\r\n')) return; s.removeAllListeners('data');
      const at = (head.split(' ')[1] || '').replace(/^\w+:\/\//, '').split('/')[0].replace(/:\d+$/, ''); refused(at || 'an address that could not be read'); s.end('HTTP/1.1 403 Not in a test\r\nContent-Length: 0\r\nConnection: close\r\n\r\n'); });
  });
  // (Chromium has to be told the number before it starts, and before a server could say which one it got: so one is picked, and another if that one is taken)
  let tries = 0;
  const open = () => { const port = 20000 + require('crypto').randomInt(40000); app.commandLine.appendSwitch('proxy-server', `http://127.0.0.1:${port}`); srv.listen(port, '127.0.0.1'); };
  srv.on('error', (e) => { if (++tries < 30 && !app.isReady()) return open(); console.error('[netguard] the door could not be opened: ' + e.message); app.exit(87); });   // no test without it
  open(); srv.unref();
  app.commandLine.appendSwitch('host-resolver-rules', 'MAP * ~NOTFOUND , EXCLUDE localhost , EXCLUDE 127.0.0.1 , EXCLUDE [::1]');
}

const REFUSED_TITLE = "Atlas can't start this way", REFUSED_TEXT = 'Your data is safe: nothing of it was opened or changed.\n\nAtlas was started with ATLAS_DATA set. That is a setting for testing Atlas on made-up data, left behind by a test or another program.\n\n' +
  'To start Atlas as usual: open Windows Settings, search for “environment variables”, choose “Edit environment variables for your account”, delete ATLAS_DATA, then restart Windows and open Atlas again.';
/** A message of Windows' own (not on a GitHub machine, where nobody could close it). [show]: Electron's dialog.showErrorBox, which may be used this early. */
function tellHim(show = (t, c) => require('electron').dialog.showErrorBox(t, c), env = process.env) { if (yes(env.GITHUB_ACTIONS) && env.RUNNER_ENVIRONMENT === 'github-hosted') return false; try { show(REFUSED_TITLE, REFUSED_TEXT); return true; } catch { return false; } }

let on = false, installed = false;
/** As the first thing the process does. [app]: Electron's. Returns whether it holds. */
function install(app = null) {
  if (on) return on;
  installed = app ? !!app.isPackaged : /[\\/]app\.asar(?:\.unpacked)?[\\/]/.test(__dirname + path.sep);
  let made = false;
  if (installed && app) {
    const what = installedWith(process.env.ATLAS_DATA, path.join(app.getPath('appData'), 'Atlas'));
    if (what === 'refused') { console.error(`[netguard] ${REFUSED_TITLE} ${REFUSED_TEXT}`); tellHim(); process.exit(88); }
    made = what === 'made-up';
  }
  if (!wanted(installed, process.env, made)) return on;
  on = true;
  const connect = net.Socket.prototype.connect;
  net.Socket.prototype.connect = function guarded(...args) {
    // net.connect hands over its arguments already sorted into [options, callback]
    const o = Array.isArray(args[0]) ? args[0][0] : args[0];
    const host = o && typeof o === 'object' ? (o.path ? null : o.host || 'localhost') : typeof o === 'number' || /^\d+$/.test(String(o)) ? (typeof args[1] === 'string' ? args[1] : 'localhost') : null;   // (null: a pipe of this machine)
    if (host === null || local(host)) return connect.apply(this, args);
    const e = refused(host); process.nextTick(() => this.destroy(e)); return this;
  };
  if (app) door(app);
  return on;
}
/** For the page: does the installed app run as a test, without the internet? */
const testMode = () => on && installed;
/** Does it hold in this process? (fastnet.js keeps its own line shut then) */
const holds = () => on;
module.exports = { install, wanted, installedWith, testMode, tellHim, holds, asked, local, real, MARK };
