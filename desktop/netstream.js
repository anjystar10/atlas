// A web request whose answer is read while it is still coming (R34): the AI's words and the voice's sound. The page asks
// "net:stream"; each part goes to it as "net:data", and the answer to the request itself says how it ended. The same
// rules as netfetch.js: a key a service quotes back is out of the words before the page sees them. Words are passed on in
// whole lines only, so a key can't hide in the cut between two parts. (Between two *messages* of a stream it still can:
// the page looks for that, keyecho.js maskSoFar.)
'use strict';
const { mask, maskExact, secretsIn } = require('./keyecho');

/**
 * [onPart](string of whole lines | Uint8Array). Resolves like netFetch; an answer that was streamed has `streamed: true`
 * and no body. A service that didn't stream (its answer isn't an event stream) is answered whole, in `text`.
 * An answer that says it is finished ([DONE], message_stop) is, even if the service leaves the connection open.
 * [opts.timeout]: the longest wait for the start; [opts.idle] (else the same): for each next part ("still working" lines are no part).
 */
const DONE = /^data:\s*\[DONE\]\s*$|^event:\s*message_stop\s*$/m, REAL = /^data:(?!.*"type"\s*:\s*"ping").*\S/m;
async function netStream(url, opts = {}, onPart = () => {}, signal = null, doFetch = fetch) {
  const secrets = secretsIn(url, opts.headers), ctrl = new AbortController();
  let timer = 0, late = false;
  const wait = (ms) => { clearTimeout(timer); timer = setTimeout(() => { late = true; ctrl.abort(); }, ms); };
  const stop = () => ctrl.abort(); if (signal) { if (signal.aborted) stop(); else signal.addEventListener('abort', stop); }
  try {
    wait(opts.timeout || 120000);
    const asked = Date.now();
    const r = await doFetch(url, { method: opts.method || 'POST', headers: opts.headers || {}, body: opts.body, signal: ctrl.signal });
    const took = { head: Date.now() - asked };   // how long until the service said anything, and until the first part of its answer (R42)
    const type = r.headers.get('content-type') || '', sse = type.includes('event-stream');
    const base = { status: r.status, ok: r.ok, type, retryAfter: r.headers.get('retry-after'), at: took };
    if (!r.ok || !(opts.binary || sse) || !r.body) {
      const text = Buffer.from(await r.arrayBuffer()).toString('utf8');
      return { ...base, text: r.ok ? maskExact(text, secrets) : mask(text, secrets) };
    }
    const dec = new TextDecoder(); let held = '';
    const alive = () => wait(opts.idle || opts.timeout || 120000); alive();
    const parts = r.body[Symbol.asyncIterator]();
    for (;;) {
      const { value: part, done } = await parts.next(); if (done) break;
      if (took.first == null) took.first = Date.now() - asked;
      if (!sse) { alive(); onPart(new Uint8Array(part)); continue; }
      held += dec.decode(part, { stream: true });
      const at = held.lastIndexOf('\n') + 1; if (!at) continue;
      const now = held.slice(0, at); held = held.slice(at); if (REAL.test(now)) alive(); onPart(maskExact(now, secrets));
      if (DONE.test(now) && !/^event:\s*message_stop\s*$/m.test(now.trimEnd().split('\n').at(-1))) { held = ''; drain(parts, ctrl); break; }   // (its own data line is here too)
    }
    held += dec.decode(); if (held) onPart(maskExact(held, secrets) + '\n');
    return { ...base, streamed: true, text: null };
  } catch (err) {
    return { status: 0, ok: false, error: mask(late ? 'timed out' : err.name === 'AbortError' ? 'stopped' : (err.cause && err.cause.code) || require('./fastnet').codeOf(err) || err.message, secrets) };
  } finally { clearTimeout(timer); if (signal) signal.removeEventListener('abort', stop); }
}

/**
 * The answer is over, but the end of the transmission may still be on its way. Reading it, for at most a second and without anyone waiting,
 * lets the line be used again; breaking off there would close it, and the next question would pay for a new one (R42).
 */
function drain(parts, ctrl) {
  const t = setTimeout(() => ctrl.abort(), 1000);
  (async () => { try { while (!(await parts.next()).done); } catch {} clearTimeout(t); })();
}

/** The main process's side. [allowed](event, url): may this page ask for that address? [pick](opts): the fetch this request takes (fastnet.js), else [doFetch]. */
function serve(ipcMain, allowed, doFetch, pick = () => doFetch) {
  const live = new Map(), name = (e, id) => `${e.sender.id}:${id}`;
  ipcMain.handle('net:stream', async (e, id, url, opts = {}) => {
    if (!allowed(e, url)) return { status: 0, ok: false, error: 'not allowed', parts: 0 };
    const ctrl = new AbortController(), key = name(e, id); live.set(key, ctrl);
    let parts = 0;
    const r = await netStream(url, opts, (d) => { if (ctrl.signal.aborted || e.sender.isDestroyed()) return ctrl.abort(); parts++; e.sender.send('net:data', id, d); }, ctrl.signal, pick(opts));
    live.delete(key); return { ...r, parts };
  });
  ipcMain.on('net:stream-stop', (e, id) => { const c = live.get(name(e, id)); if (c) c.abort(); });
}

/** The page's side (preload.js): { stream(url, opts, onPart) → Promise, with its id given to [onId]; stop(id) }. */
function client(ipcRenderer) {
  const open = new Map(); let n = Math.floor(Math.random() * 2 ** 40);   // (a page that starts again mustn't be handed an old request's parts: R34-R8)
  ipcRenderer.on('net:data', (_e, id, d) => { const s = open.get(id); if (!s) return; s.got++; try { s.onPart(d); } finally { s.check(); } });
  return {
    stream(url, opts, onPart, onId) {
      const id = ++n; if (onId) onId(id);
      return new Promise((resolve, reject) => {
        let end = null;
        // the answer and the parts travel separately: it only counts as ended once every part is here
        const s = { onPart, got: 0, check: () => { if (end && s.got >= (end.parts || 0)) { open.delete(id); resolve(end); } } };
        open.set(id, s);
        ipcRenderer.invoke('net:stream', id, url, opts).then((r) => { end = r; s.check(); }, (err) => { open.delete(id); reject(err); });
      });
    },
    stop(id) { ipcRenderer.send('net:stream-stop', id); },
  };
}

module.exports = { netStream, serve, client };
