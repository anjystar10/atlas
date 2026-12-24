// Voices on this PC (voices/): the list, reading text aloud, pronunciation, downloads, the voice process's manager, and
// who may ask for any of it. The model itself isn't run here (it's 140 MB); test/voices.e2e.js does that.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import http from 'node:http';
import crypto from 'node:crypto';
import { EventEmitter } from 'node:events';
import { createRequire } from 'node:module';

globalThis.window = globalThis.window || { atlasHost: { read: async () => null, write: async () => true } };
const require = createRequire(import.meta.url);
const say = require('../voices/say.js'), g2p = require('../voices/g2p.js'), shelves = require('../voices/shelf.js'), voices = require('../voices/index.js'), engine = require('../voices/engine.js');
const voice = await import('../renderer/voice.js'), ui = await import('../renderer/voicesui.js');
const root = path.join(import.meta.dirname, '..'), src = (f) => fs.readFileSync(path.join(root, f), 'utf8');
const sha = (b) => crypto.createHash('sha256').update(b).digest('hex');
const tmp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-voices-'));

// ---------------------------------------------------------------- the list
const listFile = path.join(root, '..', 'tools', 'voices.json');
test('the list: fixed addresses, sizes, checksums, a licence and a credit for every voice; George is the default', () => {
  const l = shelves.readList(listFile);
  assert.equal(l.default, 'kokoro-bm_george'); assert.equal(l.voices[0].id, l.default);
  const files = [...Object.values(l.parts), ...l.voices].flatMap((x) => x.files);
  for (const f of files) assert.ok(/\/resolve\/[0-9a-f]{40}\/|@\d+\.\d+\.\d+\/|\/[0-9a-f]{40}\//.test(f.url), 'not a fixed revision: ' + f.url);
  const free = ['Apache-2.0', 'MIT', 'CC0-1.0', 'CC-BY-4.0', 'CC-BY-SA-4.0'];
  for (const x of [...Object.values(l.parts), ...l.voices]) { assert.ok(free.includes(x.licence.id), x.licence.id); assert.match(x.licence.source, /^https:/); assert.ok(x.credit.length > 10); }
  assert.ok(!l.voices.some((v) => /alan|lessac|ryan|hfc|semaine|l2arctic|jarvis/i.test(v.id)), 'voices whose licence or subject rules them out');
  for (const v of l.voices) { const b = fs.readFileSync(path.join(root, '..', 'tools', 'voice-samples', v.sample.path)); assert.equal(b.length, v.sample.size); assert.equal(sha(b), v.sample.sha256); }
});
test('a list with a bad entry is refused: a path that climbs out, plain http, a missing checksum', () => {
  const dir = tmp(), l = JSON.parse(fs.readFileSync(listFile, 'utf8'));
  const refuses = (change) => { const c = structuredClone(l); change(c); const f = path.join(dir, 'l.json'); fs.writeFileSync(f, JSON.stringify(c)); assert.throws(() => shelves.readList(f)); };
  refuses((c) => { c.voices[0].files[0].path = '../../main.js'; }); refuses((c) => { c.voices[0].files[0].url = 'http://x/y'; });
  refuses((c) => { delete c.voices[0].files[0].sha256; }); refuses((c) => { c.voices[0].id = '..'; }); refuses((c) => { c.format = 2; });
});

// ---------------------------------------------------------------- reading text aloud
test('numbers, times, money and dates are said the way a person says them', () => {
  const is = (a, b) => assert.equal(say.toWords(a), b);
  is('It costs £3.50 at 7:05 am.', 'It costs three pounds and fifty pence at seven oh five a m.');
  is('BTC is at $64,231.07, up 2.4%.', 'BTC is at sixty-four thousand two hundred and thirty-one dollars and seven cents, up two point four percent.');
  is('₦1,250,000 or 20 USDT', 'one million two hundred and fifty thousand naira or twenty Tether');
  is('$1.5 million, -$20, $1', 'one point five million dollars, minus twenty dollars, one dollar');
  is('At 6pm, 18:30, 9:00 and 0:00.', "At six p m, eighteen thirty, nine o'clock and midnight.");
  is('Version 0.12.5 on 2026-12-24', 'Version zero point twelve point five on the twenty-fourth of December twenty twenty-six');
  is('24/12/2026, Dec 24', 'the twenty-fourth of December twenty twenty-six, December the twenty-fourth');
  is('Read it before 24 December. Then rest.', 'Read it before the twenty-fourth of December. Then rest.');
  is('In 1999, 2005 and the 1990s, 1500 people', 'In nineteen ninety-nine, two thousand and five and the nineteen nineties, one thousand five hundred people');
  is('Call 08031234567', 'Call zero eight zero three one two three four five six seven');
  is('5-10 mins at -3°C, 1/2 a cup', 'five to ten minutes at minus three degrees Celsius, half a cup');
  is('1,000,005 files; 21st; 16GB', 'one million and five files; twenty-first; sixteen gigabytes');
  is('Dr. Smith & co 😀 **now**', 'Doctor Smith and co now');
  assert.ok(!/\d/.test(say.toWords('3x 7.5km 12:61 99999999999999999999 007 v2 A4 1st 5/7 #9')), 'no digit is ever left for the voice');
});
test('speech is made in pieces: a short first one, none cut inside a title, nothing lost', () => {
  const t = 'Good evening, Anjy. You have three reminders tonight: call Tunde at seven, pay the water bill, and read the contract before Friday. Dr. Bello rang twice about the results and would like you to call him back before the end of the day if you can.';
  const p = say.pieces(t);
  assert.equal(p[0], 'Good evening, Anjy.'); assert.equal(p.join(' '), t);
  for (let i = 1; i < p.length; i++) assert.ok(p[i].length <= Math.max(110, Math.round(p[i - 1].length * 2.5)), 'each piece is ready before the one before it ends');
  assert.ok(!p.some((x) => /\bDr\.$/.test(x)));
  assert.equal(say.pieces(say.toWords('Bitcoin is at $64,231, up 2.4% since this morning.'))[0], 'Bitcoin is at sixty-four thousand two hundred and thirty-one dollars,', 'never cut inside a number');
  assert.deepEqual(say.pieces('Good evening, Anjy. You have three reminders tonight.'), ['Good evening, Anjy.', 'You have three reminders tonight.']); assert.deepEqual(say.pieces('Done.'), ['Done.']);
  assert.equal(say.pieces('a'.repeat(500)).join(''), 'a'.repeat(500)); assert.deepEqual(say.pieces(''), []);
});

// ---------------------------------------------------------------- pronunciation (a handful of real dictionary entries)
const gold = { good: 'ɡˈʊd', evening: 'ˈiːvnɪŋ', record: { DEFAULT: 'ɹˈɛkɔːd', VERB: 'ɹɪkˈɔːd' }, read: { DEFAULT: 'ɹˈiːd', VBD: 'ɹˈɛd' }, close: { DEFAULT: 'klˈQs', VERB: 'klˈQz', NOUN: 'klˈQz' }, meeting: 'mˈiːtɪŋ', apple: 'ˈapᵊl', pear: 'pˈɛː', have: { DEFAULT: 'hav', None: 'hˈav' }, will: 'wɪl', to: 'tuː', go: 'ɡˌQ', me: 'mˌiː', it: 'ɪt', app: 'ˈap', stop: 'stˈɒp', all: 'ˈɔːl', now: 'nˈW', trading: 'tɹˈAdɪŋ', angie: 'ˈanʤi',
  A: 'ˈA', G: 'ʤˈiː', P: 'pˈiː', U: 'jˈuː', M: 'ˈɛm', am: 'am', the: 'ðə', window: 'wˈɪndQ', used: { DEFAULT: 'jˈuːzd', VBD: 'jˈuːst' } };
const gb = g2p.create({ gold, silver: {}, oov: null, british: true });
test('words are said by how they are used', () => {
  const s = (t) => gb.phonemes(t);
  assert.equal(s('I will record the record'), 'ˌI wɪl ɹɪkˈɔːd ðə ɹˈɛkɔːd');
  assert.equal(s('I have read it. Read it to me.'), 'ˌI hav ɹˈɛd ɪt. ɹˈiːd ɪt tə mˌiː.');
  assert.equal(s('Close the window'), 'klˈQz ðə wˈɪndQ');
  assert.equal(s('the apple, the pear, to apple, to go'), 'ði ˈapᵊl, ðə pˈɛː, tʊ ˈapᵊl, tə ɡˌQ');
  assert.equal(s('GPU apps'), 'ʤˌiːpˌiːjˈuː ˈaps'); assert.equal(s('STOP ALL TRADING NOW'), 'stˈɒp ˈɔːl tɹˈAdɪŋ nˈW');
  assert.equal(s('constructor'), '');   // a word that is also a JavaScript property name must not break the lookup
});
test('names are said the way his list says: syllables, a word that sounds the same, or sounds', () => {
  const n = voice.parseNames('Anjy = AN-jee\nTunde=TOON-day\n\nnonsense\nBola = /bˈɒlə/');
  assert.deepEqual(n, { anjy: 'AN-jee', tunde: 'TOON-day', bola: '/bˈɒlə/' });
  assert.equal(gb.phonemes("Good evening, Anjy. Tunde. Anjy's app", n), 'ɡˈʊd ˈiːvnɪŋ, ˈanʤi. tˈuːndA. ˈanʤiz ˈap');
  assert.equal(gb.saidAs('Angie'), 'ˈanʤi'); assert.equal(gb.saidAs('/bˈɒlə/'), 'bˈɒlə');
  assert.equal(voice.parseNames(voice.NAMES_DEFAULT).anjy, 'AN-jee');
});
test("Kokoro's sounds become the ones Piper's voices know, double vowels as one symbol", () => {
  const map = Object.fromEntries([...'^_$ abdefhiklmnoprstuvwzæðŋɑɒɔəɛɜɡɪɹʃʊʌʒθˈˌːɚɾj,.'].map((c, i) => [c, [i]])); for (const d of ['aɪ', 'aʊ', 'eɪ', 'oʊ', 'ɔɪ']) map[d] = [200];
  assert.deepEqual(engine.piperSounds('ʤˈI hˈQ kˈat', true, map), ['d', 'ʒ', 'ˈ', 'aɪ', ' ', 'h', 'ˈ', 'ə', 'ʊ', ' ', 'k', 'ˈ', 'æ', 't']);
  assert.deepEqual(engine.piperSounds('ɡˈO hˈɜɹ', false, map), ['ɡ', 'ˈ', 'oʊ', ' ', 'h', 'ˈ', 'ɜ', 'ː']);
});
test('a piece is trimmed to a natural pause, never clicks and never clips', () => {
  const x = new Float32Array(24000); for (let i = 8000; i < 16000; i++) x[i] = Math.sin(i / 5) * 1.4;
  const y = engine.finishPiece(x, 24000, ',', false);
  assert.ok(y.length > 8000 && y.length < 8000 + 24000 * 0.3); assert.equal(y[0], 0); assert.equal(y[y.length - 1], 0); assert.ok(Math.max(...y) <= 32767 && Math.max(...y) > 30000);
});

// ---------------------------------------------------------------- downloads, against a real web server on this machine
const A = crypto.randomBytes(300_000), B = crypto.randomBytes(200_000), C = crypto.randomBytes(50_000), D = crypto.randomBytes(50_000);
async function shop() {
  const o = { asked: [], cut: 0, bad: null, slow: false, noRange: false };
  const server = http.createServer((q, r) => {
    const name = q.url.slice(1), full = { a: A, b: B, c: C, d: D }[name]; o.asked.push([name, q.headers.range || null]);
    if (!full) { r.writeHead(404); return r.end(); }
    let body = o.bad === name ? Buffer.from(full).fill(7, 100, 200) : full; const m = !o.noRange && /bytes=(\d+)-/.exec(q.headers.range || ''); const from = m ? +m[1] : 0; body = body.subarray(from);
    r.writeHead(m ? 206 : 200, { 'Content-Length': body.length });
    if (o.cut) { o.cut--; r.write(body.subarray(0, 100_000)); return setTimeout(() => r.destroy(), 50); }
    if (o.slow) { r.write(body.subarray(0, 60_000)); return; }
    r.end(body);
  });
  await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
  server.unref();   // (a failing test must not keep the run open)
  const get = (url, opt) => fetch(url.replace('https://shop/', `http://127.0.0.1:${server.address().port}/`), opt);
  const f = (p, b) => ({ path: p + '.bin', url: 'https://shop/' + p, size: b.length, sha256: sha(b) });
  const list = { format: 1, default: 'one', parts: { engine: { platforms: ['windows'], files: [f('a', A)] }, model: { platforms: ['windows'], files: [f('b', B)] }, phone: { platforms: ['android'], files: [f('z', A)] } },
    voices: [{ id: 'one', name: 'One', needs: ['engine', 'model', 'phone'], files: [f('c', C)] }, { id: 'two', name: 'Two', needs: ['engine'], files: [f('d', D)] }] };
  for (const x of [...Object.values(list.parts), ...list.voices]) Object.assign(x, { credit: 'Someone.', licence: { id: 'MIT' } });
  const home = path.join(tmp(), 'voices');
  const shelf = (more = {}) => shelves.create({ home, list, get, wait: async () => {}, ...more });
  return Object.assign(o, { list, home, shelf, close: () => { server.closeAllConnections(); server.close(); } });
}
const never = new AbortController().signal;

test('a voice downloads whole, with progress, and shared parts are fetched once', async () => {
  const s = await shop(), h = s.shelf(), seen = [];
  assert.equal(h.installed('one'), false); assert.deepEqual(h.need('one'), { total: 550_000, got: 0 });
  await h.download('one', never, (p) => seen.push(p.got));
  assert.equal(h.installed('one'), true); assert.equal(seen.at(-1), 550_000); assert.ok(seen.every((g, i) => !i || g >= seen[i - 1]), 'the bar never goes back');
  s.asked.length = 0; assert.deepEqual(h.need('two'), { total: 50_000, got: 0 }); await h.download('two', never); assert.deepEqual(s.asked.map((x) => x[0]), ['d']);
  assert.ok(!s.asked.some((x) => x[0] === 'z'), "the phone's parts are not fetched");
  h.remove('one'); assert.equal(h.installed('one'), false); assert.equal(h.installed('two'), true, 'a part another voice needs stays'); assert.ok(!fs.existsSync(h.dirOf('model')));
  h.remove('two'); assert.ok(!fs.existsSync(h.dirOf('engine'))); s.close();
});
test('stopping keeps what came; carrying on asks only for the rest', async () => {
  const s = await shop(), h = s.shelf(), ctl = new AbortController(); s.slow = true;
  const d = h.download('one', ctl.signal); await new Promise((r) => { const t = setInterval(() => { if (h.need('one').got >= 60_000) { clearInterval(t); r(); } }, 10); });
  ctl.abort(); await assert.rejects(d, (e) => e.stopped === true);
  assert.equal(h.installed('one'), false); assert.ok(!fs.existsSync(h.dirOf('engine')), 'nothing half finished is where voices are used from');
  s.slow = false; s.asked.length = 0; await h.download('one', never);
  assert.equal(s.asked[0][1], 'bytes=60000-'); assert.equal(h.installed('one'), true); s.close();
});
test('a dropped connection carries on by itself, also from a server that cannot resume', async () => {
  for (const noRange of [false, true]) { const s = await shop(), h = s.shelf(); s.cut = 2; s.noRange = noRange; await h.download('one', never); assert.equal(sha(fs.readFileSync(path.join(h.dirOf('engine'), 'a.bin'))), sha(A)); s.close(); }
});
test('a damaged file is thrown away and never used', async () => {
  const s = await shop(), h = s.shelf(); s.bad = 'b';
  await assert.rejects(h.download('one', never), /damaged/);
  assert.equal(h.installed('one'), false); assert.ok(!fs.existsSync(h.dirOf('model'))); assert.ok(!fs.existsSync(path.join(s.home, 'incoming', 'model', 'b.bin'))); assert.ok(!fs.existsSync(path.join(s.home, 'incoming', 'model', 'b.bin.part')));
  s.bad = null; await h.download('one', never); assert.equal(h.installed('one'), true); s.close();
});
test('no download without room on the disk, and never into the program folder', async () => {
  const s = await shop(), h = s.shelf({ space: () => 200 * 1024 * 1024 });
  await assert.rejects(h.download('one', never), /disk space/); assert.equal(s.asked.length, 0);
  assert.throws(() => shelves.create({ home: path.join(root, 'voices-here'), list: s.list, programDirs: [root] }), /program folder/);
  assert.equal(shelves.inside('C:/Users/x/AppData/Roaming/Atlas/voices', 'C:/Users/x/AppData/Local/Programs/Atlas'), false); s.close();
});

// ---------------------------------------------------------------- the manager and its process
async function manager(behave) {
  const s = await shop(); s.list.voices[0].engine = 'kokoro'; s.list.parts = { 'engine-x': s.list.parts.engine, 'kokoro-x': s.list.parts.model, 'say-en-gb': { ...s.list.parts.engine, platforms: ['windows'], files: [{ ...s.list.parts.engine.files[0] }] } };
  s.list.voices = [{ ...s.list.voices[0], needs: ['engine-x', 'kokoro-x', 'say-en-gb'] }];
  const dir = tmp(), listFile2 = path.join(dir, 'list.json'); fs.writeFileSync(listFile2, JSON.stringify(s.list));
  const procs = []; const spawn = () => { const p = new EventEmitter(); p.sent = []; p.killed = false; p.kill = () => { p.killed = true; }; p.postMessage = (m) => { p.sent.push(m); setImmediate(() => behave(p, m)); }; procs.push(p); return p; };
  return { s, dir, procs, make: (o = {}) => voices.create({ dataDir: dir, listFile: listFile2, samplesDir: dir, programDirs: [], spawn, ...o }) };
}
const talker = (p, m) => { if (m.load) p.emit('message', { ready: true }); if (m.say) p.emit('message', { piece: m.say.id, pcm: new Uint8Array(96_000), rate: 24000, ms: 500 }); };
async function ready(behave, o = {}) {
  const m = await manager(behave); const bytes = { a: A, b: B, c: C };
  const v = m.make({ get: async (url) => new Response(bytes[url.split('/').pop()]), ...o }); await v.download('one'); return { ...m, v };
}
test('the voice process starts when needed, answers, and is closed when quiet', async () => {
  const m = await ready(talker, { quiet: 60 });
  assert.equal(m.procs.length, 0, 'nothing is loaded by downloading or looking');
  const r = await m.v.say('one', 'hello'); assert.equal(r.rate, 24000); assert.equal(m.procs.length, 1); assert.equal(m.v.status().speed.times, 4);
  assert.ok(m.procs[0].sent[0].load.files.every((f) => /^[0-9a-f]{64}$/.test(f.sha256)), 'every file is checked again before use');
  await new Promise((ok) => setTimeout(ok, 120)); assert.equal(m.procs[0].killed, true, 'its memory is given back'); m.s.close();
});
test('stopping ends it at once: what was being made is never delivered', async () => {
  const m = await ready((p, x) => { if (x.load) p.emit('message', { ready: true }); });
  const one = m.v.say('one', 'a'); one.catch(() => {}); await new Promise((r) => setTimeout(r, 20)); m.v.stop();
  await assert.rejects(one, /stopped/); assert.ok(m.procs[0].sent.some((x) => x.stop)); m.v.close(); m.s.close();
});
test('a voice that crashes or is damaged says so, so another voice can take over', async () => {
  const crash = await ready((p, x) => { if (x.load) p.emit('message', { ready: true }); if (x.say) p.emit('exit', 1); });
  await assert.rejects(crash.v.say('one', 'a'), /stopped working/); crash.s.close();
  const bad = await ready((p, x) => { if (x.load) p.emit('message', { failed: 'load', error: 'x', damaged: 'kokoro-x' }); });
  await assert.rejects(bad.v.say('one', 'a'), /damaged/); const st = bad.v.status().voices[0]; assert.equal(st.installed, false); assert.match(st.problem, /download it again/); bad.s.close();
});

test('the voice process itself refuses files that don\'t match the list, before any of them is run', async () => {
  const dir = tmp(), code = path.join(dir, 'onnxruntime_binding.node');
  fs.writeFileSync(code, 'not the file on the list');
  const { fork } = await import('node:child_process'); const p = fork(path.join(root, 'voices', 'worker.js'), { stdio: 'ignore' });
  const said = await new Promise((ok) => { p.on('message', ok); p.send({ load: { files: [{ item: 'engine-x', file: code, sha256: sha('the real one') }], kind: 'kokoro', engineDir: dir, modelDir: dir } }); });
  p.kill(); assert.equal(said.failed, 'load'); assert.equal(said.damaged, 'engine-x');
});

// ---------------------------------------------------------------- which voice speaks, and who may ask
test("today's voice stays until he presses Use; then the downloaded one speaks, and the others stand behind it", () => {
  const have = ['atlas', 'gemini', 'device'];
  assert.equal(voice.chooseEngine(have, '', false), 'atlas'); assert.equal(voice.chooseEngine(['gemini', 'device'], '', false), 'gemini');
  assert.equal(voice.chooseEngine(['device'], '', false), null, "Windows' voice still speaks: downloading isn't choosing");
  assert.equal(voice.chooseEngine(have, 'device', false), 'device'); assert.equal(voice.chooseEngine(['gemini'], 'device', false), 'gemini');
  assert.equal(voice.ENGINES.at(-1), 'device');
});
test('the section shows George first, and what is here or on its way', () => {
  const v = (id, more) => ({ id, grade: null, installed: false, busy: false, waiting: 0, size: 140e6, got: 0, total: 140e6, ...more });
  const l = ui.shortList([v('george', { grade: 'C' }), v('b', { grade: 'A' }), v('c'), v('d'), v('e'), v('f', { waiting: 5 }), v('g', { installed: true })], 'george').map((x) => x.id);
  assert.equal(l[0], 'george'); for (const x of ['b', 'f', 'g']) assert.ok(l.includes(x)); assert.ok(l.length <= 5);
  assert.equal(ui.standing(v('x')), '140 MB to download'); assert.equal(ui.standing(v('x', { waiting: 43e6 })), 'Stopped at 43 MB of 140 MB'); assert.equal(ui.standing(v('x', { busy: true, got: 7e6 })), 'Downloading: 7 MB of 140 MB');
});
test("Atlas's AI has no way to start or delete a download: only the section's own buttons ask, and only for a real press", () => {
  const asks = /deviceAsk|atlasHost\.voices|host\.voices/;
  for (const f of fs.readdirSync(path.join(root, 'renderer')).filter((x) => x.endsWith('.js') && !['voice.js', 'voicesui.js'].includes(x))) assert.ok(!asks.test(src('renderer/' + f)), f + ' reaches the voices');
  assert.ok(!/deviceAsk\('(download|remove|discard)/.test(src('renderer/voice.js')));
  assert.match(src('renderer/voicesui.js'), /b\.onclick = \(e\) => \{ if \(e\.isTrusted\)/);
  assert.match(src('main.js'), /ipcMain\.handle\('voices', async \(e, op, \.\.\.args\) => \{\s+if \(!fromMain\(e\)/);
  for (const f of ['pc.js', 'mcp.js', 'remote.js', 'renderer/linkwire.js']) assert.ok(!/require\('\.\/voices'\)|voiceShelf/.test(src(f)), f);
});
test('there is no way to add a voice from a recording', () => {
  const ops = /const VOICE_OPS = \{([\s\S]*?)\n\};/.exec(src('main.js'))[1];
  assert.deepEqual([...ops.matchAll(/(\w+): \(v/g)].map((m) => m[1]).sort(), ['cancel', 'discard', 'download', 'parts', 'remove', 'sample', 'say', 'status', 'stop', 'warm']);
});
