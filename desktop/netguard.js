// Keeps a test off the internet, below everything that could go around it (R42, after a CI run reached the real sync cloud: a stand-in had replaced
// one way to the network, and the app had just learned another).
//
// On made-up data (ATLAS_DATA) and in any CI run, every connection but to this machine is refused at the lowest place each way has: Node's sockets
// (fetch, https, IMAP, everything in this process) and Chromium's own name lookup (pages, the bots' browser, net.fetch). Each refusal is said aloud and noted
// in ATLAS_GUARD_LOG, and CI fails when that file holds anything. ATLAS_GUARD_OK: names that are refused just the same, but expected (the update check).
// On his PC neither variable is set, and this file does nothing. ATLAS_GUARD=off, for the few jobs that must download: never on made-up data.
'use strict';
const fs = require('fs'), net = require('net');

const wanted = (env = process.env) => !!env.ATLAS_DATA || (/^(?:1|true)$/i.test(env.CI || '') && env.ATLAS_GUARD !== 'off');
const local = (host) => { const h = String(host || 'localhost').replace(/^\[|\]$/g, '').toLowerCase(); return h === 'localhost' || h === '::1' || /^(?:::ffff:)?127\.\d+\.\d+\.\d+$/.test(h); };
const fine = (host) => String(process.env.ATLAS_GUARD_OK || '').split(',').map((x) => x.trim().toLowerCase()).filter(Boolean).some((x) => host === x || host.endsWith('.' + x));
function refused(host) {
  const h = String(host).toLowerCase(), line = `[netguard] REFUSED ${h}`;
  if (!fine(h)) { console.error(line); if (process.env.ATLAS_GUARD_LOG) try { fs.appendFileSync(process.env.ATLAS_GUARD_LOG, h + '\n'); } catch {} }
  return Object.assign(new Error(`a test may not reach ${h}`), { code: 'ENOTFOUND', guard: true });
}

let on = false;
/** As the first thing the process does. [app]: Electron's. Returns whether it holds. */
function install(app = null) {
  if (on || !wanted()) return on;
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
module.exports = { install, wanted, local, refused };
