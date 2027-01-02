// Keeps a test off the internet, below everything that could go around it (docs/rewrite/netguard.md; after a CI run reached the real sync cloud: a stand-in had replaced
// one way to the network, and the app had just learned another).
//
// On made-up data (ATLAS_DATA), on a GitHub machine, and with ATLAS_GUARD=on, every connection but to this machine is refused at the lowest place each
// way has: Node's sockets (fetch, https, IMAP, everything in this process) and Chromium's own name lookup (pages, the bots' browser, net.fetch). Each refusal
// is said aloud, and a real address is noted in ATLAS_GUARD_LOG: CI fails when that file holds anything. ATLAS_GUARD_OK: names refused just the same, but
// expected (the update check). ATLAS_GUARD=off is for a job that must download, never on made-up data.
//
// It can't switch itself on in his installed app: that one looks at neither ATLAS_GUARD nor CI by itself. It takes his own data to be made up (ATLAS_DATA names
// the folder it would use instead of his), or a GitHub machine with all of GitHub's own marks and its work folder really there ([wanted], and its test).
'use strict';
const fs = require('fs'), net = require('net');

const yes = (v) => /^(?:1|true)$/i.test(v || ''), dir = (p) => { try { return !!p && fs.statSync(p).isDirectory(); } catch { return false; } };
/** [installed]: the packed app (Electron's app.isPackaged), not one run from its source. */
function wanted(installed = false, env = process.env) {
  if (env.ATLAS_DATA) return true;
  if (env.ATLAS_GUARD === 'off') return false;
  if (yes(env.CI) && yes(env.GITHUB_ACTIONS) && !!env.GITHUB_RUN_ID && dir(env.RUNNER_TEMP)) return true;
  return !installed && (env.ATLAS_GUARD === 'on' || yes(env.CI));
}
const plain = (host) => String(host || 'localhost').replace(/^\[|\]$/g, '').toLowerCase();
const local = (host) => { const h = plain(host); return h === 'localhost' || h === '::1' || /^(?:::ffff:)?127\.\d+\.\d+\.\d+$/.test(h); };
const under = (host, x) => host === x || host.endsWith('.' + x);
/** An address somebody could really have: not one of those set aside for tests (RFC 2606, RFC 5737). */
const real = (host) => { const h = plain(host); return !['invalid', 'test', 'example'].some((x) => under(h, x)) && !/^(?:192\.0\.2|198\.51\.100|203\.0\.113)\.\d+$/.test(h); };
const fine = (host) => String(process.env.ATLAS_GUARD_OK || '').split(',').map((x) => x.trim().toLowerCase()).filter(Boolean).some((x) => under(host, x));
function refused(host) {
  const h = plain(host);
  if (!fine(h)) { console.error(`[netguard] REFUSED ${h}`); if (real(h) && process.env.ATLAS_GUARD_LOG) try { fs.appendFileSync(process.env.ATLAS_GUARD_LOG, h + '\n'); } catch {} }
  return Object.assign(new Error(`a test may not reach ${h}`), { code: 'ENOTFOUND', guard: true });
}

let on = false;
/** As the first thing the process does. [app]: Electron's. Returns whether it holds. */
function install(app = null) {
  if (on || !wanted(!!(app && app.isPackaged))) return on;
  on = true;
  const connect = net.Socket.prototype.connect;
  net.Socket.prototype.connect = function guarded(...args) {
    // net.connect hands over its arguments already sorted into [options, callback]
    const o = Array.isArray(args[0]) ? args[0][0] : args[0];
    const host = o && typeof o === 'object' ? (o.path ? null : o.host || 'localhost') : typeof o === 'number' || /^\d+$/.test(String(o)) ? (typeof args[1] === 'string' ? args[1] : 'localhost') : null;   // (null: a pipe of this machine)
    if (host === null || local(host)) return connect.apply(this, args);
    const e = refused(host); process.nextTick(() => this.destroy(e)); return this;
  };
  if (app) app.commandLine.appendSwitch('host-resolver-rules', 'MAP * ~NOTFOUND , EXCLUDE localhost , EXCLUDE 127.0.0.1 , EXCLUDE [::1]');
  return on;
}
module.exports = { install, wanted, local, real };
