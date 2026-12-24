// A service that quotes a key back (review P3-R20): no trace of it may reach the chat, a step, the Log or a log file.
// The rules against the shared cases (tools/key-echo-fixtures.json, the same as the phone's KeyEchoTest), then the real
// paths: a stand-in service on this machine that shows the key it got, reached through the app's own request code.
import { test, after } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import http from 'node:http';
import { createRequire } from 'node:module';

const req = createRequire(import.meta.url);
const main = req('../keyecho.js');
const page = await import('../renderer/keyecho.js');
const { netFetch } = req('../netfetch.js');
const F = JSON.parse(fs.readFileSync(new URL('../../tools/key-echo-fixtures.json', import.meta.url), 'utf8'));
const KEY = 'made-up-key-q7Zt4mXvB2nRk9LsWd3F';   // made up, and no telling shape

for (const [where, K] of [['the page', page], ['the main process', main]]) {
  test(`the shared cases, in ${where}`, () => {
    for (const c of F.mask) assert.equal(K.mask(c.text, c.secrets), c.out, c.name);
    for (const c of F.exact) assert.equal(K.maskExact(c.text, c.secrets), c.out);
    for (const c of F.request) assert.deepEqual(K.secretsIn(c.url, c.headers), c.out);
    for (const c of F.saved) assert.deepEqual(JSON.parse(K.cleanSaved(JSON.stringify(c.file), c.keys)), c.out, c.name);
    const same = '[ {"text": "nothing here"} ]'; assert.equal(K.cleanSaved(same, [KEY]), same);
    assert.equal(K.cleanSaved('{not json ' + KEY, [KEY]), '{not json ' + KEY);
  });
}

test('a huge error page is masked quickly', () => {
  const t0 = Date.now(); const out = page.mask(('<p>word... key x</p>' + 'abc def '.repeat(40)).repeat(3000) + KEY, [KEY]);
  assert.ok(out.endsWith('[key]')); assert.ok(Date.now() - t0 < 3000, `${Date.now() - t0} ms`);
});

// ---- a service that quotes whatever it was sent, in the way the address asks for
const srv = http.createServer((q, s) => {
  let body = ''; q.on('data', (d) => { body += d; }); q.on('end', () => {
    const sent = q.headers.authorization || q.headers['x-api-key'] || q.headers['xi-api-key'] || q.headers['x-goog-api-key'] || JSON.parse(body || '{}').apiKey || q.headers['x-bapi-api-key'] || '';
    const bare = sent.replace(/^Bearer /, '');
    const say = (code, o, type = 'application/json') => { s.writeHead(code, { 'Content-Type': type }); s.end(typeof o === 'string' ? o : JSON.stringify(o)); };
    if (q.url.includes('/plain')) return say(418, `refused ${sent}`, 'text/plain');
    if (q.url.includes('/cut')) return say(401, { error: { message: `Incorrect API key provided: ${bare.slice(0, 15)}` } });
    if (q.url.includes('/ok')) return say(200, { headers: { authorization: sent } });
    if (q.url.includes('/sound')) return say(401, { detail: { message: `bad key ${bare}` } }, 'audio/mpeg');
    if (q.url.includes('/v5/')) return say(200, { retCode: 10003, retMsg: `API key ${bare} is invalid` });
    if (q.url.includes('/api/')) return say(200, { success: false, errorMessage: `no user with key ${bare}` });
    return say(401, { error: { message: `${'long words before it '.repeat(6)}Incorrect API key provided: ${bare}` } });
  });
});
await new Promise((r) => srv.listen(0, '127.0.0.1', r));
const at = `http://127.0.0.1:${srv.address().port}`;
after(() => srv.close());
const clean = (what, text) => { assert.ok(text, `${what}: nothing to check`); for (let i = 0; i + 6 <= KEY.length; i++) assert.ok(!text.includes(KEY.slice(i, i + 6)), `${what} still holds a piece of the key: ${text}`); };

test("every request of the page: the answer comes back without the key", async () => {
  const h = { Authorization: 'Bearer ' + KEY };
  for (const p of ['/', '/plain', '/cut', '/ok', '/sound']) { const r = await netFetch(at + p, { headers: h, binary: p === '/sound' }); clean(p, r.text); assert.equal(r.base64, null); }
  // the network library itself quotes a header it can't send
  const bad = await netFetch(at, { headers: { Authorization: `Bearer ${KEY}\u2026` } }); assert.equal(bad.ok, false); clean('a header that can\'t be sent', bad.error);
  const ok = await netFetch(at + '/ok', { headers: { Accept: '*/*' }, binary: true }); assert.ok(ok.base64 && ok.text === null);   // sound still comes as sound
});

test('the brain says what went wrong without the key', async () => {
  // the page's own code, given an answer nothing has cleaned yet
  const raw = async (url, o = {}) => { const r = await fetch(url.replace(/^https:\/\/[^/]+/, at), { method: o.method, headers: o.headers, body: o.body }); return { status: r.status, ok: r.ok, text: await r.text(), base64: null }; };
  globalThis.window = globalThis.window || {}; globalThis.window.atlasHost = { read: async () => null, write: async () => true, fetch: raw };
  const brain = await import('../renderer/brain.js');
  for (const [style, path] of [['openai', ''], ['openai', '/cut'], ['openai', '/plain'], ['anthropic', ''], ['gemini', '/']]) {
    const s = brain.session({ id: 'c_test', name: 'Mistral', style, base: at + path, model: 'm', custom: true }, KEY, [], 'hello', [], []);
    const e = await s.call('system').then(() => null, (x) => x);
    assert.ok(e instanceof brain.Failure, String(e)); assert.ok(e.code >= 400); clean(`${style}${path}`, e.message); if (e.body) clean(`${style}${path} body`, e.body);
  }
});

test("a broker's refusal keeps the key out of the chat and the trading log", async () => {
  const brokers = req('../brokers.js');
  const by = brokers.bybit({ key: KEY, secret: 'another-made-up-secret-77', base: at }); const e1 = await by.account().then(() => null, (x) => x); clean('Bybit', e1.message); assert.equal(e1.code, 'auth');
  const px = brokers.projectx({ userName: 'atlas', apiKey: KEY, base: at }); const e2 = await px.accounts().then(() => null, (x) => x); clean('ProjectX', e2.message);
});

test('a mail server that quotes the password', () => {
  const T = req('../mailtext.js');
  clean('mail', T.friendlyError(new Error(`BAD command LOGIN atlas ${KEY}`), null, [KEY]));
});

test('connections: a web API that shows the token it got, whether it worked or not', async () => {
  const { createConnections } = req('../mcp.js');
  let saved = null; const c = createConnections({ load: () => saved, save: (t) => { saved = t; }, encrypt: (t) => Buffer.from(t).toString('base64'), decrypt: (t) => Buffer.from(t, 'base64').toString() });
  await c.saveApi({ name: 'shop', base: at, headers: { Authorization: 'Bearer ' + KEY } });
  for (const p of ['/ok', '/plain', '/cut']) { const r = await c.callApi('shop', 'GET', p); clean(p, r.out); }
});

test('the AI keys of this run, for cleaning what an older Atlas saved', () => {
  const { createSecrets } = req('../secrets.js'); const files = { 'prefs.json': JSON.stringify({ keys: { c_1: [{ key: KEY }] }, syncCode: 'made-up-code' }) };
  const dir = fs.mkdtempSync(new URL('./tmp-keyecho-', import.meta.url).pathname.replace(/^\/(\w:)/, '$1'));
  try {
    for (const [n, t] of Object.entries(files)) fs.writeFileSync(`${dir}/${n}`, t);
    const s = createSecrets({ file: (n) => `${dir}/${n}`, fs, log: () => {}, safeStorage: { isEncryptionAvailable: () => true, encryptString: (t) => Buffer.from('x' + t), decryptString: (b) => b.toString().slice(1) } });
    assert.deepEqual(s.aiKeys(), [KEY]);
    assert.ok(!main.cleanSaved(JSON.stringify([{ user: false, text: `Mistral said ${KEY}` }]), s.aiKeys()).includes(KEY));
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});
