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
    for (const c of F.request) assert.deepEqual(K.secretsIn(c.url, c.headers, c.asked), c.out);
    for (const c of F.saved) assert.deepEqual(JSON.parse(K.cleanSaved(JSON.stringify(c.file), c.keys, c.only || null)), c.out, c.name);
    const same = '[ {"text": "nothing here"} ]'; assert.equal(K.cleanSaved(same, [KEY]), same);
    assert.equal(K.cleanSaved('{not json ' + KEY, [KEY]), '{not json ' + KEY);
  });
}

test('an error is cut at 64 KB, never through a key, and hostile text is done quickly', () => {
  const t0 = Date.now(); const long = Array.from({ length: 3000 }, (_, i) => 'abcdefghijklmnopqrstuvwxyz0123456789'[(i * 7 + i * i) % 36]).join('');
  const hostile = [[KEY.slice(0, 31).repeat(20000), [KEY, KEY + 'x', 'z' + KEY]], [long.slice(0, 2990).repeat(400), [long]], ['ab..'.repeat(300000), [long]], ['<p>word... key x</p>'.repeat(50000), [KEY]], ['QUJD'.repeat(300000), [KEY]]];
  for (const [text, keys] of hostile) assert.ok(page.mask(text, keys).length <= 64 * 1024 + 1);
  assert.ok(Date.now() - t0 < 4000, `${Date.now() - t0} ms`);
  // the key at every place across the edge: whole, half or a single letter of it
  for (const before of ['-'.repeat(70000), 'word '.repeat(14000)]) for (let k = 0; k <= KEY.length + 1; k++) {
    const end = page.mask(before.slice(0, 64 * 1024 - k) + KEY + ' and more'.repeat(9000), [KEY]).slice(-80).replaceAll('[key]', '');
    assert.ok(!/ma|up-|q7|[A-Z0-9]/.test(end), `${k} before the edge: ${end}`);
  }
});

test('what a program is started with: what is surely secret, what may be, and what is ordinary', () => {
  const s = page.programSecrets({ DATABASE_URL: 'postgres://atlas:hunter2horse@db.example.test:5432/app', GH_PAT: 'onlyletterspat', SOMETHING: 'qwer-tyui-1234', API_KEY_FILE: '/home/me/key.pem',
    LOG_DIR: 'C:\\Users\\me\\logs-2026', NODE_ENV: 'production', MODE_OF_WORK: 'readonly', APP_PORT: '15432000', PGHOST: 'db.example.test', SERVICE_URL: 'https://api.example.test/v1', SHORT: 'abc12',
    AUTH: 'automatic', HEADERS: '{"Authorization":"Bearer hdr-9f8e7d6c5b4a","X-Page":"2"}' },
  ['-y', '@scope/some-server', '--token', 'arg-1a2b3c4d5e', '--api-key=eq-6f7a8b9c', '--verbose', 'mysql://root:toor-9z8y@localhost/x', '-e', 'MY_SECRET=set-5t6r7e8w', '--header', 'Authorization: Bearer head-1q2w3e4r', '--key-file', './k.pem', '--password', '--help']);
  assert.deepEqual(s.sure.sort(), ['arg-1a2b3c4d5e', 'Bearer hdr-9f8e7d6c5b4a', 'Bearer head-1q2w3e4r', 'eq-6f7a8b9c', 'hunter2horse', 'onlyletterspat', 'set-5t6r7e8w', 'toor-9z8y'].sort());
  assert.deepEqual(s.maybe.sort(), ['automatic', 'qwer-tyui-1234']);
});

test("a password of digits, a key that starts with / or ~, a numbered name, and what is still a folder or a count (R24-R8, R24-R9)", () => {
  const s = page.programSecrets({ DB_PASSWORD: '8461937520', GH_PAT: '/Ab3xY9kQmN7pLw2zR5t', AWS_SECRET_ACCESS_KEY: '/kQ7mN/pLw2zR5tXy9Ab3+c', API_SECRET: '~tilde-first-9x', PGPASSWORD: 'horsebattery', OPENAI_KEY1: 'numbered-key-a',
    TOKEN: '/run/secrets/token', SIGNING_KEY: 'D:\\Keys\\Atlas2026Key\\k', SSH_KEY: '~/.ssh/id_ed25519', KEY_PATH: '/k.pem', PASSWORD_MIN_LENGTH: '10000000', TOKEN_TTL: '86400000', PHONE_LINE: '8461937521', DATABASE_URL: 'postgres://postgres:postgres@localhost/x' },
  ['--password', '24681357', '--token', '/opt/atlas/token']);
  assert.deepEqual(s.sure.sort(), ['8461937520', '/Ab3xY9kQmN7pLw2zR5t', '/kQ7mN/pLw2zR5tXy9Ab3+c', '~tilde-first-9x', 'horsebattery', 'numbered-key-a', '24681357'].sort());
  assert.deepEqual(s.maybe, ['postgres']);
});

// ---- a service that quotes whatever it was sent, in the way the address asks for
const TOKEN = 'made-up-token-8Yb3nVc5Xz1Qw7Er';
const srv = http.createServer((q, s) => {
  let body = ''; q.on('data', (d) => { body += d; }); q.on('end', () => {
    const sent = q.headers.authorization || q.headers['x-api-key'] || q.headers['xi-api-key'] || q.headers['x-goog-api-key'] || JSON.parse(body || '{}').apiKey || q.headers['x-bapi-api-key'] || '';
    const bare = sent.replace(/^Bearer /, '');
    const say = (code, o, type = 'application/json') => { s.writeHead(code, { 'Content-Type': type }); s.end(typeof o === 'string' ? o : JSON.stringify(o)); };
    if (q.url.includes('/far')) return say(400, 'x '.repeat(97) + bare, 'text/plain');   // Atlas cuts this answer in the middle of the key
    if (q.url.includes('/plain')) return say(418, `refused ${sent}`, 'text/plain');
    if (q.url.includes('/cut')) return say(401, { error: { message: `Incorrect API key provided: ${bare.slice(0, 15)}` } });
    if (q.url.includes('/find')) return say(200, `<h1>Results for ${new URL(q.url, 'http://x').searchParams.get('key')}</h1>`, 'text/html');
    if (q.url.includes('/ok')) return say(200, { headers: { authorization: sent } });
    if (q.url.includes('/sound')) return say(401, { detail: { message: `bad key ${bare}` } }, 'audio/mpeg');
    if (q.url.endsWith('/loginKey') && q.url.includes('/late')) return say(200, { success: true, token: TOKEN });
    if (q.url.includes('/v5/')) return say(200, { retCode: 10003, retMsg: `API key ${bare} is invalid` });
    if (q.url.includes('/api/')) return say(200, { success: false, errorMessage: `no user with key ${bare || TOKEN}` });
    return say(401, { error: { message: `${'long words before it '.repeat(6)}Incorrect API key provided: ${bare}` } });
  });
});
await new Promise((r) => srv.listen(0, '127.0.0.1', r));
const at = `http://127.0.0.1:${srv.address().port}`;
after(() => srv.close());
const clean = (what, text, key = KEY) => { assert.ok(text, `${what}: nothing to check`); for (let i = 0; i + 6 <= key.length; i++) assert.ok(!text.includes(key.slice(i, i + 6)), `${what} still holds a piece of the key: ${text}`); };

test("every request of the page: the answer comes back without the key", async () => {
  const h = { Authorization: 'Bearer ' + KEY };
  for (const p of ['/', '/plain', '/cut', '/ok', '/sound']) { const r = await netFetch(at + p, { headers: h, binary: p === '/sound' }); clean(p, r.text); assert.equal(r.base64, null); }
  // the subject of a page the AI opens stays; a key in its address doesn't, and a service's own address keeps the strict rule (R24-R10)
  const find = (v) => `${at}/find?key=${v}`;
  assert.match((await netFetch(find('environment-variables'), { page: true })).text, /Results for environment-variables/);
  clean('a key in a page address', (await netFetch(find(KEY), { page: true })).text); assert.match((await netFetch(find('environment-variables'))).text, /Results for \[key\]/);
  // the network library itself quotes a header it can't send: one with a line break in it (a key pasted over two lines)
  const split = `Bearer ${KEY.slice(0, 16)}\n${KEY.slice(16)}`; const lib = await fetch(at, { headers: { Authorization: split } }).then(() => '', (e) => e.message);
  assert.ok(lib.includes(KEY.slice(0, 16)), 'this is what the library says: ' + lib);
  const bad = await netFetch(at, { headers: { Authorization: split } }); assert.equal(bad.ok, false); clean("a header that can't be sent", bad.error);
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
  // no answer at all, and the reason quotes the key
  window.atlasHost.fetch = async () => ({ status: 0, ok: false, error: `bad header Bearer ${KEY}` });
  const off = await brain.session({ id: 'c_test', name: 'Mistral', style: 'openai', base: at, model: 'm', custom: true }, KEY, [], 'hello', [], []).call('system').catch((x) => x);
  assert.ok(off.offline); clean("couldn't reach", off.message);
  clean("the key's line in Me", 'x' + brain.problemOf({ key: KEY, problem: `turned the key down: ${KEY}` }));
  window.atlasHost.fetch = raw;
});

test("a broker's refusal keeps the key out of the chat and the trading log", async () => {
  const brokers = req('../brokers.js');
  const by = brokers.bybit({ key: KEY, secret: 'another-made-up-secret-77', base: at }); const e1 = await by.account().then(() => null, (x) => x); clean('Bybit', e1.message); assert.equal(e1.code, 'auth');
  const px = brokers.projectx({ userName: 'atlas', apiKey: KEY, base: at }); const e2 = await px.accounts().then(() => null, (x) => x); clean('ProjectX', e2.message);
  const late = brokers.projectx({ userName: 'atlas', apiKey: KEY, base: at + '/late' }); const e3 = await late.accounts().then(() => null, (x) => x); assert.match(e3.message, /The prop firm said/); clean('ProjectX, signed in', e3.message, TOKEN);
});

test('each natural voice says why it failed without the key', async () => {
  const store = await import('../renderer/store.js'); const voice = await import('../renderer/voice.js');
  const was = store.db.prefs; store.db.prefs = { ...was, keys: { elevenlabs: [{ key: KEY }], gemini: [{ key: KEY }], openai: [{ key: KEY }] } };
  // an answer nothing has cleaned yet, cut short as each voice cuts it
  window.atlasHost.fetch = async () => ({ status: 401, ok: false, text: JSON.stringify({ detail: { message: `bad key ${KEY}` }, error: { message: `${'x '.repeat(74)}bad ${KEY}` } }) });
  window.atlasHost.orbState = () => {}; globalThis.speechSynthesis = globalThis.window.speechSynthesis = { cancel() {}, getVoices: () => [], speaking: false };
  try { const said = await voice.testAll(); assert.match(said, /ElevenLabs[^\n]*failed — ElevenLabs 401/); assert.match(said, /Gemini[^\n]*failed — Gemini voice: 401/); clean('the voices', said); } finally { store.db.prefs = was; }
});

test('an upload Gemini turns down', async () => {
  const https = req('https'); const real = https.request; const dir = fs.mkdtempSync(new URL('./tmp-upload-', import.meta.url).pathname.replace(/^\/(\w:)/, '$1'));
  const Module = req('module'); const load = Module._load; Module._load = (n, ...a) => (n === 'electron' ? { app: { getPath: () => dir } } : load(n, ...a));
  try {
    const attach = req('../attach.js'); fs.writeFileSync(`${dir}/a.pdf`, 'x');
    https.request = (url, o, cb) => http.request(at + '/far', o, cb);
    clean('refused', await attach.geminiUpload(KEY, `${dir}/a.pdf`, 'application/pdf', 'a.pdf').catch((e) => e.message));
    https.request = (url, o) => { throw new TypeError(`Invalid value "${o.headers['x-goog-api-key']}" for header`); };
    clean('not even sent', await attach.geminiUpload(KEY, `${dir}/a.pdf`, 'application/pdf', 'a.pdf').catch((e) => e.message));
  } finally { https.request = real; Module._load = load; fs.rmSync(dir, { recursive: true, force: true }); }
});

test('a mail server that quotes the password, through the real mail engine', async () => {
  const net = req('net'); const { createMail } = req('../mail.js');
  const imap = net.createServer((sock) => {
    sock.on('error', () => {}); sock.write('* OK [CAPABILITY IMAP4rev1] ready\r\n');
    sock.on('data', (d) => { for (const l of d.toString().split('\r\n').filter(Boolean)) { const [tag, cmd] = l.split(' '); sock.write(({ CAPABILITY: '* CAPABILITY IMAP4rev1\r\n', STATUS: '* STATUS INBOX (UNSEEN 0)\r\n' }[cmd.toUpperCase()] || '') + `${tag} OK done\r\n`); } });
  });
  // it takes the sign-in, then turns the letter down and repeats what it was sent: the password as it is, and inside base64
  const smtp = net.createServer((sock) => {
    let auth = ''; sock.on('error', () => {}); sock.write('220 ready\r\n');
    sock.on('data', (d) => { for (const l of d.toString().split('\r\n').filter(Boolean)) {
      if (/^EHLO/i.test(l)) sock.write('250-here\r\n250 AUTH PLAIN\r\n'); else if (/^AUTH/i.test(l)) { auth = l; sock.write('235 ok\r\n'); }
      else if (/^MAIL/i.test(l)) sock.write(`550 no letters after ${auth} (${Buffer.from(auth.split(' ').pop(), 'base64').toString().split('\0').pop()})\r\n`); else sock.write('250 ok\r\n');
    } });
  });
  for (const s of [imap, smtp]) await new Promise((r) => s.listen(0, '127.0.0.1', r));
  const mail = createMail({ load: () => null, save: () => {}, encrypt: (t) => 'enc:' + Buffer.from(t).toString('hex'), decrypt: (t) => Buffer.from(t.slice(4), 'hex').toString(), attachmentsDir: () => '.', forceSecure: false, smtpOptions: { ignoreTLS: true } });
  try {
    const ok = await mail.op('setup', { email: 'me@mail.example.test', password: KEY, imapHost: '127.0.0.1', imapPort: imap.address().port, smtpHost: '127.0.0.1', smtpPort: smtp.address().port }); assert.ok(ok.ok, ok.error);
    const d = await mail.op('draft', { to: 'you@mail.example.test', subject: 'x', body: 'x' });
    const r = await mail.op('send', { draft_id: d.ok.id }); assert.match(r.error, /no letters after AUTH PLAIN \[key\] \(\[key\]\)/); clean('mail', r.error);
  } finally { await mail.close(); imap.close(); smtp.close(); }
});

test('a mail error is understood before anything is masked (review R24-R5)', () => {
  const T = req('../mailtext.js');
  assert.match(T.friendlyError(new Error('Username and Password not accepted'), null, ['password']), /turned down the password/);
  assert.match(T.friendlyError(new Error('LOGIN failed for you'), null, ['myPasswordfailed']), /turned down the password/);
  const said = T.friendlyError(new Error(`BAD AUTH PLAIN ${Buffer.from(`\0atlas\0${KEY}`).toString('base64')}`), null, [KEY]); assert.match(said, /BAD AUTH PLAIN \[key\]/);
});

test('a program on this PC that quotes what it was started with (review R24-R2)', async () => {
  const { createConnections } = req('../mcp.js'); const file = new URL('./fixtures/quoting-mcp.js', import.meta.url).pathname.replace(/^\/(\w:)/, '$1');
  let saved = null; const c = createConnections({ load: () => saved, save: (t) => { saved = t; }, encrypt: (t) => Buffer.from(t).toString('base64'), decrypt: (t) => Buffer.from(t, 'base64').toString() });
  const PW = 'hunter2horsebattery9', PAT = 'onlylettersinthistoken', DOUBT = 'doubtful-value-7f3a9b', ARG = 'argument-token-1a2b3c4d';
  const env = { DATABASE_URL: `postgres://atlas:${PW}@db.example.test/app`, GH_PAT: PAT, SOMETHING: DOUBT, LOG_DIR: '/var/log/atlas-test', NODE_ENV: 'production', APP_PORT: '15432000' };
  const secret = (what, text, list = [PW, PAT, DOUBT, ARG]) => { for (const s of list) assert.ok(!text.includes(s.slice(0, 8)), `${what} still holds ${s}: ${text}`); };
  const errorOf = (n) => c.list().servers.find((s) => s.name === n).error;
  try {
    await c.saveServer({ name: 'quotes', kind: 'stdio', command: process.execPath, args: [file, 'run', '--token', ARG], env }); await c.connect('quotes');
    const works = await c.call('quotes', 'works', {});
    secret('a normal answer', works.out, [PW, PAT, ARG]); for (const plain of [DOUBT, '/var/log/atlas-test', 'production', '15432000']) assert.ok(works.out.includes(plain), `${plain} should stay: ${works.out}`);
    for (const t of ['fails', 'breaks']) { const r = await c.call('quotes', t, {}); secret(t, r.error); for (const plain of ['/var/log/atlas-test', 'production', '15432000']) assert.ok(r.error.includes(plain), `${plain} should stay: ${r.error}`); }
    await c.call('quotes', 'stops', {}); for (let i = 0; i < 50 && !errorOf('quotes'); i++) await new Promise((r) => setTimeout(r, 50));
    assert.match(errorOf('quotes'), /closed.*connected with/); secret('it stopped', errorOf('quotes'));
    await c.saveServer({ name: 'dies', kind: 'stdio', command: process.execPath, args: [file, 'die', '--token', ARG], env }); await c.connect('dies');
    assert.match(errorOf('dies'), /could not start with/); secret("it couldn't start", errorOf('dies'));
    // shorter ones, digits only, or starting with "/" (R24-R8, R24-R9): in a normal answer and in an error
    const DIGITS = '8461937520', SLASH = '/Ab3xY9kQ', SHORT = 'hunter2horse';
    await c.saveServer({ name: 'short', kind: 'stdio', command: process.execPath, args: [file, 'run', '--password', DIGITS], env: { ...env, DATABASE_URL: `postgres://atlas:${SHORT}@db.example.test/app`, GH_PAT: SLASH } }); await c.connect('short');
    for (const t of ['works', 'fails']) { const r = await c.call('short', t, {}); const said = r.out || r.error; assert.match(said, /connected with/); secret(t, said, [DIGITS, SLASH, SHORT]); assert.ok(said.includes('15432000') && said.includes('production'), said); }
  } finally { await c.close(); }
});

test("the app's own wiring: every request goes through netfetch.js, and saved words are cleaned as they're read", () => {
  const src = (f) => fs.readFileSync(new URL(`../${f}`, import.meta.url), 'utf8');
  const main = src('main.js');
  assert.match(main, /ipcMain\.handle\('net:fetch',[\s\S]{0,600}?return netFetch\(url, opts\);/); assert.equal((main.match(/\bfetch\(/g) || []).length, 0, 'main.js makes no request of its own');
  assert.match(src('renderer/brain.js'), /async function readPage\(url\) \{[\s\S]{0,400}?page: true \}\);/);
  assert.match(main, /return name in SAVED_WORDS \? cleanSaved\(text, secrets\.aiKeys\(\), SAVED_WORDS\[name\]\) : text;/);
  for (const f of ['chat.json', 'bots.json', 'threads.json', 'bot-mirror.json', 'botx.json']) assert.ok(main.includes(`'${f}':`), f);
  assert.match(src('renderer/app.js'), /e\.problem \? ': ' \+ brain\.problemOf\(e\)/);
});

test('connections: a web API that shows the token it got, whether it worked or not', async () => {
  const { createConnections } = req('../mcp.js');
  let saved = null; const c = createConnections({ load: () => saved, save: (t) => { saved = t; }, encrypt: (t) => Buffer.from(t).toString('base64'), decrypt: (t) => Buffer.from(t, 'base64').toString() });
  await c.saveApi({ name: 'shop', base: at, headers: { Authorization: 'Bearer ' + KEY } });
  for (const p of ['/ok', '/plain', '/cut']) { const r = await c.callApi('shop', 'GET', p); clean(p, r.out); }
  assert.match((await c.callApi('shop', 'GET', '/find?key=environment-variables')).out, /Results for environment-variables/);   // what the AI asked for (R24-R10)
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
