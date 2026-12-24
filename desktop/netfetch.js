// One web request for the page, without the browser's limits (main.js, "net:fetch"). Every AI, voice and hearing call goes
// through here, so this is also where a key the service quotes back is taken out of its answer, before the page can show,
// save, sync or log it (keyecho.js, review P3-R20).
'use strict';
const { mask, maskExact, secretsIn } = require('./keyecho');

async function netFetch(url, opts = {}, doFetch = fetch) {
  const secrets = secretsIn(url, opts.headers, opts.page === true);   // [page]: a page the AI opens, not a service
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), opts.timeout || 120000);
  try {
    const init = { method: opts.method || 'GET', headers: opts.headers || {}, signal: ctrl.signal };
    if (opts.body != null) init.body = opts.bodyBase64 ? Buffer.from(opts.body, 'base64') : opts.body;
    if (opts.form) {
      const fd = new FormData();
      for (const [k, v] of Object.entries(opts.form)) {
        if (v && typeof v === 'object' && v.base64) fd.append(k, new Blob([Buffer.from(v.base64, 'base64')], { type: v.type }), v.name || 'file');
        else if (Array.isArray(v)) v.forEach((x) => fd.append(k, String(x)));   // a list: the same field once per item (e.g. keywords[])
        else fd.append(k, String(v));
      }
      init.body = fd;
    }
    const r = await doFetch(url, init);
    const buf = Buffer.from(await r.arrayBuffer());
    const type = r.headers.get('content-type') || '';
    // an error is words even where sound was asked for: as text, a key in it can be found
    const binary = r.ok && (opts.binary || /^(audio|image|video)\//.test(type) || type.includes('octet-stream'));
    const text = binary ? null : buf.toString('utf8');
    return { status: r.status, ok: r.ok, type, retryAfter: r.headers.get('retry-after'), text: text === null ? null : r.ok ? maskExact(text, secrets) : mask(text, secrets), base64: binary ? buf.toString('base64') : null };
  } catch (err) {
    // the network library quotes a header it can't send, key and all ("Bearer … is an invalid header value")
    return { status: 0, ok: false, error: mask(err.name === 'AbortError' ? 'timed out' : (err.cause && err.cause.code) || err.message, secrets) };
  } finally { clearTimeout(timer); }
}

module.exports = { netFetch };
