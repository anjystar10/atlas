// Atlas's connections to outside services: MCP servers (programs on this PC, or remote ones over HTTP) and plain
// web APIs. This runs in the app's main process; the pages only ever see names, statuses and tool lists, never the
// secrets (tokens, environment values), which are stored encrypted on this PC and are not synced.
'use strict';

const { checkConnections } = require('./settingsfile');
const { mask, maskExact, secretsIn, programSecrets, OWN_FROM } = require('./keyecho');   // a token a service quotes back
const NAME = /^[A-Za-z0-9_-]{1,32}$/;
const TRUST = ['ask', 'reads', 'all'];
const MAX_OUT = 12000;
const cap = (s) => { s = String(s ?? ''); return s.length > MAX_OUT ? s.slice(0, MAX_OUT) + '\n(cut short: the answer was longer)' : s; };
/** Whether a server config is a program on this PC ('stdio') or an address ('http'): the one rule both the saving and
 *  main.js's "this runs a program" question use, so a config can't be asked about as one kind and saved as the other. */
const kindOf = (cfg) => (cfg && (cfg.kind === 'http' || (!cfg.kind && cfg.url)) ? 'http' : 'stdio');
const withTimeout = (p, ms, what) => { let t; return Promise.race([p, new Promise((_, rej) => { t = setTimeout(() => rej(new Error(what + ' took too long')), ms); })]).finally(() => clearTimeout(t)); };

/**
 * deps: load(): string|null and save(text): the connections file (load throws when it's there but can't be read);
 * keepAside(): copies a damaged file out of the way before it's replaced; encrypt(text) → string and decrypt(string) → text
 * for the secrets; changed(): called when a status or list changes; fetch (defaults to the global one).
 */
function createConnections(deps) {
  const sdk = {
    Client: require('@modelcontextprotocol/sdk/client/index.js').Client,
    Stdio: require('@modelcontextprotocol/sdk/client/stdio.js'),
    Http: require('@modelcontextprotocol/sdk/client/streamableHttp.js').StreamableHTTPClientTransport,
    Sse: require('@modelcontextprotocol/sdk/client/sse.js').SSEClientTransport,
  };
  const doFetch = deps.fetch || fetch;
  const live = new Map();   // server name → { client, transport, status, error, tools, stderr }
  let data = { servers: [], apis: [] };
  // connections.json also holds every connection's sealed token. If it was there but couldn't be read (a file Windows
  // or an antivirus held for a moment, or damage), this run must not write its empty list over it (0.12.2).
  // It's tried again at each use and every few seconds, and comes back by itself; a damaged one is kept aside before a
  // new list replaces it (R13).
  let problem = 'unread';   // null once the list has been read (or replaced)
  let retry = null;   // (data.aside: the copy a damaged list was kept as, until the user has seen it)
  const NOTICE = { unread: "Atlas couldn't read your saved connections just now, so nothing was changed. The file is kept as it is and tried again.",
    damaged: 'Your saved connections are damaged, so none can be used. Atlas keeps the damaged file. To go on, add your connections again.' };
  function readList() {
    let t; try { t = deps.load(); } catch { problem = 'unread'; return; }
    try { const d = t == null ? { servers: [] } : JSON.parse(t); checkConnections(d); data = { servers: d.servers, apis: d.apis || [], ...(typeof d.aside === 'string' ? { aside: d.aside } : {}) }; problem = null; } catch { problem = 'damaged'; }
  }
  /** Tries the list again when it couldn't be read before; once it's there, its servers come back on. */
  function again() {
    if (!problem) return;
    readList();
    if (!problem) { clearTimeout(retry); setImmediate(() => { changed(); connectAll(); }); } else later();
  }
  function later() { clearTimeout(retry); if (problem === 'unread') { retry = setTimeout(again, 5000); if (retry.unref) retry.unref(); } }
  readList(); later();
  const decrypts = (t) => { try { deps.decrypt(t); return true; } catch { return false; } };
  /** Before anything is changed: throws while the list can't be read. */
  const mayChange = () => { again(); if (problem === 'unread') throw new Error(NOTICE.unread); };
  /** Makes a change and saves it; when it can't be saved, the list is as it was. */
  const change = (f) => { const was = structuredClone(data); try { f(); persist(); } catch (e) { data = was; throw e; } };
  const persist = () => {
    if (problem === 'unread') throw new Error(NOTICE.unread);
    if (problem === 'damaged' && deps.keepAside) { try { data.aside = deps.keepAside(); } catch { throw new Error("Atlas couldn't keep a copy of the damaged list of connections, so nothing was changed."); } }
    // a token kept from before the user replaced it ("held", see sealedFor) goes only once it decrypts again: by then
    // the user's newer one stands, and nothing that couldn't be read is ever deleted
    for (const rec of [...data.servers, ...data.apis]) if (Array.isArray(rec.held)) { rec.held = rec.held.filter((t) => !decrypts(t)); if (!rec.held.length) delete rec.held; }
    deps.save(JSON.stringify(data, null, 1)); problem = null;
  };
  const changed = () => { try { deps.changed && deps.changed(); } catch {} };
  // A record's secret that can't be decrypted now (Windows refusing, or this user's protection changed) is never replaced
  // by an empty one: a save that doesn't give new values keeps the sealed text exactly as it is, and connecting or calling
  // says so instead of going without the token (0.12.2; before, editing such a connection saved it with no token).
  const opened = (rec) => {
    if (!rec || !rec.secret) return { ok: true, v: {} };
    for (let i = 0; i < 2; i++) { try { return { ok: true, v: JSON.parse(deps.decrypt(rec.secret)) || {} }; } catch {} }   // a second try, in case it only hiccupped
    return { ok: false, v: {} };
  };
  const secret = (rec) => opened(rec).v;
  const LOCKED = "Atlas couldn't unlock this connection's saved token just now (it's kept). Try again in a moment.";
  /**
   * What a save stores ({ secret, held? }): the old sealed text as it is when it can't be opened and nothing new was
   * given for what this kind uses; else the new values, sealed. When those replace a token that can't be opened, the
   * old sealed text is kept in "held" (never used) until it decrypts again.
   */
  const sealedFor = (old, kind, cfg, fields) => {
    const o = opened(old);
    const held = [...((old && old.held) || [])];
    if (old && !o.ok && fields.every((f) => cfg[f] === undefined)) return { secret: old.secret, ...(held.length ? { held } : {}) };
    const v = {};
    for (const f of fields) v[f] = cfg[f] !== undefined ? clean(cfg[f]) : o.v[f] || {};
    if (old && !o.ok) held.push(old.secret);
    return { secret: seal(v), ...(held.length ? { held } : {}) };
  };
  const seal = (obj) => deps.encrypt(JSON.stringify(obj));
  const server = (name) => data.servers.find((s) => s.name === name);
  const clean = (o) => { const out = {}; if (o && typeof o === 'object') for (const [k, v] of Object.entries(o)) if (typeof k === 'string' && k.trim() && v != null) out[k.trim()] = String(v); return out; };

  /** What the pages may see: everything but the secret values. */
  function list() {
    again();
    return {
      notice: problem ? NOTICE[problem] : data.aside ? `Your earlier list of connections was damaged and is kept aside (${data.aside}). Add the ones you still need again.` : null, asideNotice: !problem && !!data.aside,
      servers: data.servers.map((s) => {
        const l = live.get(s.name) || {}; const sec = secret(s);
        return { name: s.name, kind: s.kind, command: s.command || '', args: s.args || [], url: s.url || '', envKeys: Object.keys(sec.env || {}), headerKeys: Object.keys(sec.headers || {}), locked: !opened(s).ok,
          trust: s.trust || 'reads', chat: s.chat !== false, bots: s.bots !== false, on: s.on !== false, status: l.status || 'off', error: l.error || '', tools: l.tools || [] };
      }),
      apis: data.apis.map((a) => ({ name: a.name, base: a.base, description: a.description || '', headerKeys: Object.keys(secret(a).headers || {}), locked: !opened(a).ok, chat: a.chat !== false, bots: a.bots !== false })),
    };
  }

  /** Adds or changes a server. env / headers left out keep what was stored. */
  async function saveServer(cfg) {
    const name = String(cfg.name || '').trim();
    if (!NAME.test(name)) throw new Error('Give it a short name: letters, numbers, - or _ (no spaces).');
    const kind = kindOf(cfg);
    if (kind === 'http' && !/^https?:\/\//i.test(String(cfg.url || ''))) throw new Error('The address must start with https:// (or http://).');
    if (kind === 'stdio' && !String(cfg.command || '').trim()) throw new Error('Give the command that starts the server.');
    mayChange();
    await disconnect(name, true);
    const old = server(name);   // only now: another save of the same one may have finished meanwhile
    const rec = { name, kind, command: kind === 'stdio' ? String(cfg.command).trim() : '', args: kind === 'stdio' && Array.isArray(cfg.args) ? cfg.args.map(String) : [], cwd: cfg.cwd ? String(cfg.cwd) : '',
      url: kind === 'http' ? String(cfg.url).trim() : '', trust: TRUST.includes(cfg.trust) ? cfg.trust : (old && old.trust) || 'reads',
      chat: cfg.chat ?? (old ? old.chat !== false : true), bots: cfg.bots ?? (old ? old.bots !== false : true), on: cfg.on ?? true,
      ...sealedFor(old, kind, cfg, kind === 'stdio' ? ['env', 'headers'] : ['headers', 'env']) };
    change(() => { if (old) data.servers[data.servers.indexOf(old)] = rec; else data.servers.push(rec); });
    changed();
    return name;
  }
  function setServer(name, patch) {
    mayChange();
    const s = server(name); if (!s) throw new Error('No connection called ' + name);
    change(() => {
      if (TRUST.includes(patch.trust)) s.trust = patch.trust;
      if (typeof patch.chat === 'boolean') s.chat = patch.chat;
      if (typeof patch.bots === 'boolean') s.bots = patch.bots;
    });
    changed();
  }
  async function removeServer(name) {
    mayChange(); if (problem) throw new Error(NOTICE[problem]);
    await disconnect(name, true); change(() => { data.servers = data.servers.filter((s) => s.name !== name); }); changed();
  }

  async function connect(name) {
    again();
    const s = server(name); if (!s) throw new Error('No connection called ' + name);
    await disconnect(name, true);
    const st = { status: 'connecting', error: '', tools: [], client: null, transport: null, stderr: '' };
    live.set(name, st); s.on = true; persist(); changed();
    const o = opened(s);
    if (!o.ok) { st.status = 'error'; st.error = LOCKED; changed(); return; }
    const sec = o.v;
    // taken out of everything it says; [doubtful]: out of its errors only (see programSecrets)
    const own = programSecrets(sec.env, s.args);
    st.own = own.sure; st.secrets = [...secretsIn(s.url, sec.headers), ...own.sure]; st.doubtful = [...st.secrets, ...own.maybe];
    const open = async (make) => {
      const client = new sdk.Client({ name: 'atlas', version: '1' }, { capabilities: {} });
      const transport = make();
      try { await withTimeout(client.connect(transport), 30000, 'Connecting'); return { client, transport }; }
      catch (e) { try { await transport.close(); } catch {} throw e; }
    };
    try {
      let c;
      if (s.kind === 'http') {
        const url = new URL(s.url); const requestInit = { headers: sec.headers || {} };
        try { c = await open(() => new sdk.Http(url, { requestInit })); }
        catch (first) {
          // older servers speak the earlier SSE way
          try { c = await open(() => new sdk.Sse(url, { requestInit, eventSourceInit: { fetch: (u, init) => doFetch(u, { ...init, headers: { ...(init && init.headers), ...(sec.headers || {}) } }) } })); }
          catch { throw first; }
        }
      } else {
        c = await open(() => {
          const t = new sdk.Stdio.StdioClientTransport({ command: s.command, args: s.args || [], env: { ...sdk.Stdio.getDefaultEnvironment(), ...(sec.env || {}) }, stderr: 'pipe', ...(s.cwd ? { cwd: s.cwd } : {}) });
          if (t.stderr) t.stderr.on('data', (d) => { st.stderr += d; if (st.stderr.length > 4000) st.stderr = st.stderr.slice(-4000).replace(/^\S+/, ''); /* never from the middle of a word: it may be a key */ });
          return t;
        });
      }
      if (live.get(name) !== st) { try { await c.client.close(); } catch {} return list(); }   // removed or restarted meanwhile
      st.client = c.client; st.transport = c.transport;
      c.client.onclose = () => { if (live.get(name) === st && st.status === 'connected') { st.status = 'error'; st.error = 'The connection closed.' + (st.stderr ? ' ' + mask(st.stderr.trim().split('\n').pop(), st.doubtful) : ''); st.tools = []; changed(); } };
      st.tools = await readTools(c.client);
      st.status = 'connected';
    } catch (e) {
      if (live.get(name) === st) { st.status = 'error'; st.error = explain(e, st.stderr, st.doubtful); }
    }
    changed();
    return list();
  }
  function explain(e, stderr, secrets) {
    const m = mask((e && e.message) || e, secrets);
    if (/ENOENT/.test(m)) return "Couldn't start it: that command wasn't found on this PC.";
    if (/fetch failed|ECONNREFUSED|ENOTFOUND|EAI_AGAIN|ETIMEDOUT|ECONNRESET/i.test(m + ' ' + ((e && e.cause && e.cause.code) || ''))) return "Couldn't reach it. Check the address, that the server is running, and this PC's internet.";
    if (/401|403|Unauthorized/i.test(m)) return 'The server turned Atlas down (401/403). Check the token.';
    const tail = stderr && stderr.trim() ? ' — ' + mask(stderr.trim().split('\n').pop(), secrets).slice(0, 160) : '';
    return m.slice(0, 200) + tail;
  }
  async function readTools(client) {
    const out = []; let cursor;
    for (let page = 0; page < 20; page++) {
      const r = await withTimeout(client.listTools(cursor ? { cursor } : undefined), 30000, 'Listing tools');
      for (const t of r.tools || []) {
        const a = t.annotations || {};
        out.push({ name: t.name, description: String(t.description || a.title || t.title || '').slice(0, 1024), inputSchema: t.inputSchema || { type: 'object', properties: {} }, readOnly: a.readOnlyHint === true, destructive: a.destructiveHint === true });
      }
      cursor = r.nextCursor; if (!cursor) break;
    }
    return out.slice(0, 200);
  }
  async function disconnect(name, quiet) {
    const st = live.get(name); live.delete(name);
    if (st && st.client) { try { await withTimeout(st.client.close(), 5000, 'Closing'); } catch {} }
    if (!quiet) { const s = server(name); if (s) { s.on = false; persist(); } changed(); }
  }
  /** At start: the servers that were on come back on (one failing doesn't stop the others). */
  async function connectAll() { await Promise.all(data.servers.filter((s) => s.on !== false).map((s) => connect(s.name).catch(() => {}))); }
  async function close() { clearTimeout(retry); await Promise.all([...live.keys()].map((n) => disconnect(n, true))); }

  /** Calls one tool. → { out, image? } or { error }. */
  async function call(name, tool, args, timeoutMs = 120000) {
    const no = require('./ownfolder').argsRefusal(args, String(tool)); if (no) return { error: no };   // a file server the user added could be pointed at Atlas's own folders
    const st = live.get(name);
    if (!st || st.status !== 'connected') return { error: problem ? NOTICE[problem] : `${name} isn't connected. The user can connect it in Me → Connections.` };
    if (!st.tools.some((t) => t.name === tool)) return { error: `${name} has no tool called ${tool}.` };
    try {
      const r = await st.client.callTool({ name: tool, arguments: args && typeof args === 'object' ? args : {} }, undefined, { timeout: timeoutMs });
      let text = '', image = null;
      for (const c of r.content || []) {
        if (c.type === 'text') text += (text ? '\n' : '') + c.text;
        else if (c.type === 'image' && !image && c.data && String(c.data).length < 6_000_000) image = { mime: c.mimeType || 'image/png', base64: c.data };
        else if (c.type === 'resource' && c.resource && c.resource.text) text += (text ? '\n' : '') + c.resource.text;
        else if (c.type === 'resource_link') text += (text ? '\n' : '') + `(link: ${c.uri})`;
      }
      if (!text && r.structuredContent) text = JSON.stringify(r.structuredContent);
      if (r.isError) return { error: cap(mask(text, st.doubtful) || 'The tool reported an error.') };
      return { out: cap(maskExact(maskExact(text, st.own, OWN_FROM), st.secrets) || (image ? '(a picture)' : 'Done.')), image };
    } catch (e) { return { error: mask((e && e.message) || e, st.doubtful).slice(0, 400) }; }
  }

  // ---- plain web APIs

  async function saveApi(cfg) {
    const name = String(cfg.name || '').trim();
    if (!NAME.test(name)) throw new Error('Give it a short name: letters, numbers, - or _ (no spaces).');
    if (!/^https?:\/\//i.test(String(cfg.base || ''))) throw new Error('The address must start with https:// (or http://).');
    mayChange();
    const old = data.apis.find((a) => a.name === name);
    const rec = { name, base: String(cfg.base).trim().replace(/\/+$/, ''), description: String(cfg.description || '').slice(0, 600), chat: cfg.chat ?? true, bots: cfg.bots ?? true,
      ...sealedFor(old, 'http', cfg, ['headers']) };
    change(() => { if (old) data.apis[data.apis.indexOf(old)] = rec; else data.apis.push(rec); });
    changed(); return name;
  }
  function removeApi(name) { mayChange(); if (problem) throw new Error(NOTICE[problem]); change(() => { data.apis = data.apis.filter((a) => a.name !== name); }); changed(); }

  /** The address a call goes to; throws when [path] would leave the API's own address. */
  function apiUrl(base, path, query) {
    const b = new URL(base.replace(/\/+$/, '') + '/');
    const p = String(path || '').trim();
    if (/^[a-z][a-z0-9+.-]*:/i.test(p) || p.startsWith('//') || p.includes('\\')) throw new Error('Give a path inside the API, like /v1/items, not a whole address.');
    // encoded dots and slashes: some servers decode them after routing, which would step outside the API
    if (/%2e|%2f|%5c/i.test(p)) throw new Error("That path has encoded dots or slashes in it; write them plainly.");
    const u = new URL(p.replace(/^\/+/, ''), b);
    if (u.origin !== b.origin || !u.pathname.startsWith(b.pathname)) throw new Error('That path leaves the API.');
    if (query && typeof query === 'object') for (const [k, v] of Object.entries(query)) if (v != null) u.searchParams.set(k, String(v));
    return u.toString();
  }
  async function callApi(name, method, path, body, query) {
    again();
    const a = data.apis.find((x) => x.name === name);
    if (!a) return { error: problem ? NOTICE[problem] : `There's no API connection called ${name}.` };
    const m = String(method || 'GET').toUpperCase();
    if (!['GET', 'POST', 'PUT', 'PATCH', 'DELETE'].includes(m)) return { error: 'Method must be GET, POST, PUT, PATCH or DELETE.' };
    let url; try { url = apiUrl(a.base, path, query); } catch (e) { return { error: e.message }; }
    const o = opened(a);
    if (!o.ok) return { error: LOCKED };
    const headers = { Accept: 'application/json, text/plain;q=0.9, */*;q=0.5', ...(o.v.headers || {}) };
    const secrets = secretsIn(url, o.v.headers, true);
    const init = { method: m, headers, redirect: 'error' };
    if (body != null && m !== 'GET') { init.body = typeof body === 'string' ? body : JSON.stringify(body); if (!Object.keys(headers).some((k) => k.toLowerCase() === 'content-type')) headers['Content-Type'] = 'application/json'; }
    try {
      const r = await withTimeout(doFetch(url, init), 60000, 'The API');
      const text = r.ok ? maskExact(await r.text(), secrets) : mask(await r.text(), secrets);
      return { out: cap(`HTTP ${r.status}\n${text}`), status: r.status };
    } catch (e) { return { error: mask((e && e.cause && e.cause.code) || (e && e.message) || e, secrets).slice(0, 300) }; }
  }

  /** The user has seen that a damaged list was kept aside. */
  function seen() { if (!problem && data.aside) { change(() => { delete data.aside; }); changed(); } }

  return { list, seen, saveServer, setServer, removeServer, connect, disconnect, connectAll, close, call, saveApi, removeApi, callApi, apiUrl };
}

module.exports = { createConnections, NAME, kindOf };
