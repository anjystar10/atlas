// The line to the AI and voice services (R42). Node's own fetch, which carried these calls before, lets a line go four seconds after the
// last answer and speaks only HTTP/1.1, so nearly every question paid for a new connection: about half a second from Lagos to NVIDIA.
// Electron's fetch uses the same network code as the Chrome browser: lines stay open for minutes, HTTP/2 where the service has it, a quicker
// second handshake, and [warm], which opens a line ahead of time with a bare "HEAD /": no key, no path, nothing of what he says. NVIDIA's load balancer answers that
// one itself (measured 2027-01-02: 404 from "awselb"), so it never reaches the AI service. (Chrome's own preconnect opens a line the question then doesn't use:
// it keeps requests without cookies on lines of their own. The bench, tools/fastbench, showed that.)
//
// Its own session, in memory only: no cookies, no cache, nothing shared with the browser the bots use.
//
// It trusts no more than Node's line did (FAST-R7). Left alone, Chrome's network code would take Windows' proxy settings and any certificate Windows
// trusts, so a program that opens secure connections (some antivirus, a company's filter) could read the calls, key included. Here: no proxy, and only
// certificates from the publicly known authorities ([known]). Anything else goes to Node, which decides as it always did.
'use strict';

/** Chromium's names for what went wrong, as the codes the rest of Atlas knows from Node. */
const CODES = { NAME_NOT_RESOLVED: 'ENOTFOUND', INTERNET_DISCONNECTED: 'ENOTFOUND', ADDRESS_UNREACHABLE: 'EHOSTUNREACH', CONNECTION_REFUSED: 'ECONNREFUSED', CONNECTION_RESET: 'ECONNRESET',
  CONNECTION_CLOSED: 'ECONNRESET', CONNECTION_ABORTED: 'ECONNRESET', EMPTY_RESPONSE: 'ECONNRESET', NETWORK_CHANGED: 'ECONNRESET', CONNECTION_TIMED_OUT: 'ETIMEDOUT', TIMED_OUT: 'ETIMEDOUT' };
/** What went wrong, as a code the rest of Atlas knows; a name of Chromium's that isn't in the list means that the line broke. '' for anything else. */
const codeOf = (e) => { const n = nameOf(e); return n ? CODES[n] || 'ECONNRESET' : ''; };
const nameOf = (e) => (/net::ERR_([A-Z0-9_]+)/.exec(String((e && e.message) || e)) || [])[1] || '';
/** It never got a line, so nothing of the request was sent: Node may try, which looks at proxies and certificates in its own way. */
const unsent = (e) => /^(?:CERT_|SSL_|PROXY_|TUNNEL_|NO_SUPPORTED_PROXIES|MANDATORY_PROXY)/.test(nameOf(e));
/** For setCertificateVerifyProc: Chrome's own verdict (-3), and on top of it only publicly known authorities; else "unknown authority" (-202), which [unsent] hands to Node. */
const known = (q, done) => done(q.isIssuedByKnownRoot === true ? -3 : -202);
const ASIDE_MS = 10 * 60_000;
/** A program on this PC (Ollama, a stand-in of the tests). */
const here = (url) => { try { return /^(?:localhost|127\.\d+\.\d+\.\d+|\[::1\])$/i.test(new URL(url).hostname); } catch { return true; } };

/**
 * [session]: Electron's `session` module; [node]: the fetch that stands behind it, looked up at each call: a test that keeps the app off the internet
 * replaces it, and must not be gone around. For the same reason this line is off altogether on made-up data ([off]: netguard.js).
 * Only a request that says so takes it ([pick], opts.line: the calls to the AI). Sync, the Device Link and everything else stay with Node's fetch.
 */
function make(session, node = (...a) => globalThis.fetch(...a), off = require('./netguard').holds(), trust = known) {
  let ses = null, tried = false, set = null; const aside = new Map();   // services this line can't reach: with Node for ten minutes, without trying here first each time
  const resting = (url) => { const o = new URL(url).origin; if (!(Date.now() < (aside.get(o) || 0))) { aside.delete(o); return false; } return true; };
  const line = () => {
    if (off) return null;
    if (!tried) { tried = true; try { ses = session.fromPartition('atlas-ai', { cache: false }); ses.setUserAgent('Atlas'); ses.setCertificateVerifyProc(trust); set = ses.setProxy({ mode: 'direct' }); set.catch(() => { ses = null; }); } catch { ses = null; } }
    return ses;
  };
  const it = {
    pick: (opts) => (opts && opts.line === true ? it.fetch : node),
    /** Like fetch. */
    async fetch(url, init = {}) {
      if (here(url) || resting(url) || !line()) return node(url, init);
      await set.catch(() => {}); const s = line(); if (!s) return node(url, init);
      try { return await s.fetch(String(url), { ...init, credentials: 'omit', cache: 'no-store' }); } catch (e) {
        if (e.name === 'AbortError' || (init.signal && init.signal.aborted)) throw e;
        if (unsent(e)) { aside.set(new URL(url).origin, Date.now() + ASIDE_MS); return node(url, init); }
        const code = codeOf(e); if (code) throw Object.assign(new Error('fetch failed'), { cause: { code } });
        throw e;
      }
    },
    /** Opens a line to the service behind [url], so the next request finds it ready. True when it was asked for. */
    warm(url) {
      let u; try { u = new URL(String(url)); } catch { return false; }
      if (u.protocol !== 'https:' || here(url) || resting(url)) return false;
      if (!line()) return false;
      // (read to its end, or the line would be closed again)
      set.then(() => ses.fetch(u.origin + '/', { method: 'HEAD', credentials: 'omit', cache: 'no-store', redirect: 'manual', signal: AbortSignal.timeout(8000) })).then((r) => r.arrayBuffer())
        .catch((e) => { if (unsent(e)) aside.set(u.origin, Date.now() + ASIDE_MS); });
      return true;
    },
    /** The PC was asleep: whatever line was open is dead by now, though nothing here may have noticed. Let go of all, so the next question opens its own. */
    async fresh() { if (ses && ses.closeAllConnections) await ses.closeAllConnections().catch(() => {}); },
  };
  return it;
}
module.exports = { make, here, unsent, known, codeOf, CODES };
