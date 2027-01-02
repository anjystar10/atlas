// Voices on this PC (voices/): the list, reading text aloud, pronunciation, downloads, the voice process's manager, and
// who may ask for any of it. The model itself isn't run here (it's 134 MB); test/voices.e2e.js does that, by hand.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import http from 'node:http';
import crypto from 'node:crypto';
import { EventEmitter } from 'node:events';
import { createRequire } from 'node:module';

const host = { read: async () => null, write: async () => true, on() {}, voices: async () => ({ error: 'none' }) };
globalThis.window = { atlasHost: host };
const require = createRequire(import.meta.url);
const { createLine } = require('../voices/line.js');
const say = require('../voices/say.js'), g2p = require('../voices/g2p.js'), shelves = require('../voices/shelf.js'), voices = require('../voices/index.js'), engine = require('../voices/engine.js');
const { plainSpoken } = await import('../renderer/plain.js');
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
  assert.ok(l.voices.every((v) => v.engine === 'kokoro'), 'no voice trained on one real, identifiable person (R21-R6)');
  assert.match(l.parts['kokoro-v1.0-q8'].credit, /Koniwa \(CC BY 3\.0\) and SIWIS \(CC BY 4\.0\)/);
  assert.match(fs.readFileSync(path.join(root, 'voices', 'LICENSE-misaki.txt'), 'utf8'), /Apache License/);
  assert.ok(!l.voices.some((v) => /alan|lessac|ryan|hfc|semaine|l2arctic|jarvis/i.test(v.id)), 'voices whose licence or subject rules them out');
  for (const v of l.voices) { const b = fs.readFileSync(path.join(root, '..', 'tools', 'voice-samples', v.sample.path)); assert.equal(b.length, v.sample.size); assert.equal(sha(b), v.sample.sha256); }
});
test('a list with a bad entry is refused: a path that climbs out, plain http, a missing checksum', () => {
  const dir = tmp(), l = JSON.parse(fs.readFileSync(listFile, 'utf8'));
  const refuses = (change) => { const c = structuredClone(l); change(c); const f = path.join(dir, 'l.json'); fs.writeFileSync(f, JSON.stringify(c)); assert.throws(() => shelves.readList(f)); };
  refuses((c) => { c.voices[0].files[0].path = '../../main.js'; }); refuses((c) => { c.voices[0].files[0].url = 'http://x/y'; });
  refuses((c) => { delete c.voices[0].files[0].sha256; }); refuses((c) => { c.voices[0].id = '..'; }); refuses((c) => { c.parts['../x'] = c.parts['say-en-gb']; }); refuses((c) => { c.format = 2; });
});

// ---------------------------------------------------------------- reading text aloud
const pairs = JSON.parse(fs.readFileSync(path.join(root, '..', 'tools', 'voice-say.json'), 'utf8'));
test('numbers, times, money and conditions are said the way a person says them (the cases the phone uses too)', () => {
  assert.ok(pairs.length > 120);
  for (const [written, said] of pairs) assert.equal(say.toWords(written), said, written);
  assert.ok(!/[\d<>=≤≥≈±$£€₦%]/.test(say.toWords('3x 7.5km 12:61 99999999999999999999 007 v2 A4 1st 5/7 #9 <5 $1.2.3 €,5 $$5 5%% ₦ 1:2:3:4')), 'no digit or sign is ever left for the voice');
});
test('every shape of a range of sums is said rightly: both dashes, with and without spaces, every place for k, million and the sign', () => {
  // the expected words come from this table alone, not from say.js
  const money = [['$', 'dollars'], ['£', 'pounds'], ['€', 'euros'], ['₦', 'naira'], ['¥', 'yen'], ['₹', 'rupees'], ['USD', 'dollars'], ['GBP', 'pounds'], ['EUR', 'euros'], ['NGN', 'naira']];
  const scales = [['k', 'thousand'], [' thousand', 'thousand'], [' million', 'million'], ['bn', 'billion'], ['M', 'million']], numbers = [['60', 'sixty', '62', 'sixty-two'], ['1.5', 'one point five', '2', 'two'], ['1,200', 'one thousand two hundred', '1,500', 'one thousand five hundred']];
  const ear = (t) => say.toWords(plainSpoken(voice.forEar(t))).replace(/\.$/, ''); let n = 0;
  for (const [sign, word] of money) for (const [sc, scale] of scales) for (const [a, aw, b, bw] of numbers) for (const dash of ['-', '–', ' - ', ' – ']) for (const first of [false, true]) for (const second of [false, true]) for (const place of ['both', 'first', 'second', 'after both', 'after first', 'after second']) {
    if (!first && !second && sc !== 'k') continue;   // (the scale isn't in it)
    const spaced = dash.includes(' '), code = sign.length > 1, after = place.startsWith('after'), both = place.endsWith('both'), has1 = both || place.endsWith('first'), has2 = both || place.endsWith('second');
    const side = (x, s, has) => (!has ? x + s : after ? x + s + (code ? ' ' : '') + sign : sign + (code ? ' ' : '') + x + s), written = `${side(a, first ? sc : '', has1)}${dash}${side(b, second ? sc : '', has2)}`;
    const s1 = first || second ? ' ' + scale : '', s2 = second ? ' ' + scale : '', cents = a === '1.5' && both && !s1 && !['¥'].includes(sign);
    let want;
    const full = (x, s) => (cents && x === aw ? { dollars: 'one dollar and fifty cents', pounds: 'one pound and fifty pence', euros: 'one euro and fifty cents', naira: 'one naira and fifty kobo', rupees: 'one rupee and fifty paise' }[word] : `${x}${s} ${word}`);
    if (both) want = `${full(aw, s1)} ${first && !second && dash === ' - ' ? 'minus' : 'to'} ${full(bw, s2)}`;
    else if (first && !second && spaced) continue;   // "$60k – 62": no range, tested below
    else want = `${aw}${second ? '' : s1} to ${bw}${s2} ${word}`;
    assert.equal(say.toWords(written), want, written); assert.equal(ear(written), want, 'as a reply: ' + written); n++;
  }
  assert.ok(n > 5000, String(n));
  for (const [sign, word] of money.slice(0, 6)) { assert.equal(ear(`${sign}60k – 62`), `sixty thousand ${word}, sixty-two`.replace(',', ' —')); assert.equal(ear(`Sold at ${sign}64,000 – 3 left`), `Sold at sixty-four thousand ${word} — three left`); assert.equal(ear(`${sign}100-20=${sign}80`), `one hundred ${word} minus twenty ${word} equals eighty ${word}`); }
});
test('cutting a reply into pieces never changes what is said', () => {
  const long = pairs.map(([w]) => w).join(' and also '), dense = 'It opened at $60,000-$62,000 on 24 December 2026 at 7:05 pm in Lagos then moved 2.4% to $64,231.07 by 9:00 while Dr. Bello watched from 5 km away with 1,204 others';
  for (const t of [long, dense, dense.repeat(3), 'a b '.repeat(400)]) {
    const p = say.pieces(t), plain = (x) => x.replace(/[^\p{L}]+/gu, ' ').trim();
    assert.equal(p.join(' '), t.replace(/\s+/g, ' ').trim(), 'the written text is all there');
    assert.equal(plain(p.map(say.toWords).join(' ')), plain(say.toWords(t)));
    for (const x of p) assert.ok(say.toWords(x).length <= (/\?/.test(x) ? 420 : 330), 'no piece is longer than the model can say: ' + x);
  }
});
test('a question is never cut inside, as long as the voice can take it whole (R34-R6)', () => {
  for (const q of ['Would you like me to buy 3 tickets at $64.50 each for 24 December 2026 at 7:05 pm, or the 2 at $120.75 for 31 December 2026 at 9:30 pm, or wait until the price falls under $45.99?', 'Shall I move the call with Tunde to four, tell the design team that you will be late, ask the driver to come at half past three, and keep the evening free, or would you rather leave everything as it is, call Tunde yourself, and only move the dinner with your sister to the weekend after next?'])
    for (const t of [q, 'It is done. ' + q, q + ' Tell me.']) assert.ok(say.pieces(t).some((p) => p.includes(q)), JSON.stringify(say.pieces(t)));
});
test('speech starts with a short piece, and never ends one on a title', () => {
  const t = 'Good evening, Anjy. You have three reminders tonight: call Tunde at seven, pay the water bill, and read the contract before Friday. Dr. Bello rang twice about the results and would like you to call him back before the end of the day if you can.';
  const p = say.pieces(t); assert.equal(p[0], 'Good evening, Anjy.'); assert.equal(p.join(' '), t);
  for (let i = 1; i < p.length; i++) assert.ok(p[i].length <= Math.max(110, p[i - 1].length * 2.5 * 1.3), 'each piece is ready before the one before it ends');
  assert.ok(!p.some((x) => /\bDr\.$/.test(x)));
  // a sentence is said whole, so its tune is right (King Anjy, 2026-12-30); an opener takes a short next sentence with it
  for (const s of ['Bitcoin is at $64,231, up 2.4% since this morning.', 'Would you like me to call Tunde now, or shall I wait until he is back from Abeokuta?', 'If you leave before nine you will miss the worst of it, because the road is closed after that.', 'It is not the price of the flight that worries me, but the time it takes to get there and back.', 'For the weekend you still need rice, tomatoes, onions, pepper, and the big pot from the kitchen.']) assert.deepEqual(say.pieces(s), [s]);
  assert.deepEqual(say.pieces('Sure. I moved it to four. Then we can talk about the rest.')[0], 'Sure. I moved it to four.');
  const plain = 'Your first meeting is at nine with Tunde, and it should be over by half past ten.'; assert.equal(say.pieces(plain)[0], 'Your first meeting is at nine with Tunde,', 'from 75 characters it may stop at a strong pause');
  assert.deepEqual(say.pieces('I moved the call with Tunde to four, and he knows about it.'), ['I moved the call with Tunde to four, and he knows about it.'], 'a shorter one is said whole');
  const very = 'The meeting with the design team has moved to ten because two of them are flying in from Abuja in the morning; the room is still the one on the third floor next to the kitchen, and they have asked for the big screen and some water.'; assert.equal(say.pieces(very)[0], very.slice(0, very.indexOf(';') + 1));
  assert.deepEqual(say.pieces('Good evening, Anjy. You have three reminders tonight.'), ['Good evening, Anjy.', 'You have three reminders tonight.']); assert.deepEqual(say.pieces('Done.'), ['Done.']); assert.deepEqual(say.pieces(''), []);
  assert.equal(say.pieces('a'.repeat(500)).join(''), 'a'.repeat(500));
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
test('a word in another alphabet is reported, never dropped in silence; Latin letters with marks are read', () => {
  const lost = (t) => { const l = []; gb.phonemes(say.toWords(t), {}, l); return l.length; };
  for (const t of ['こんにちは。', 'Привет, как дела?', 'مرحبا بك.', 'Good evening, 世界.']) assert.ok(lost(t) > 0, t);
  assert.equal(lost('Good evening. Read it to me.'), 0);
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
  assert.equal(h.installed('one'), true); assert.deepEqual(h.wanted(), [], 'and is no longer "stopped"'); assert.equal(seen.at(-1), 550_000); assert.ok(seen.every((g, i) => !i || g >= seen[i - 1]), 'the bar never goes back');
  s.asked.length = 0; assert.deepEqual(h.need('two'), { total: 50_000, got: 0 }); await h.download('two', never); assert.deepEqual(s.asked.map((x) => x[0]), ['d']);
  assert.ok(!s.asked.some((x) => x[0] === 'z'), "the phone's parts are not fetched");
  await h.remove('one'); assert.equal(h.installed('one'), false); assert.equal(h.installed('two'), true, 'a part another voice needs stays'); assert.ok(!fs.existsSync(h.dirOf('model')));
  await h.remove('two'); assert.ok(!fs.existsSync(h.dirOf('engine'))); s.close();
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
  for (const noRange of [false, true]) { const s = await shop(), h = s.shelf(); s.cut = 2; s.noRange = noRange; await h.download('one', never); assert.equal(s.asked.filter(([f]) => f === 'a').length, 3, 'started again once per cut, never glued to what was there'); assert.equal(sha(fs.readFileSync(path.join(h.dirOf('engine'), 'a.bin'))), sha(A)); s.close(); }
});
test('a damaged file is thrown away and never used', async () => {
  const s = await shop(), h = s.shelf(); s.bad = 'b';
  await assert.rejects(h.download('one', never), /damaged/);
  assert.equal(h.installed('one'), false); assert.ok(!fs.existsSync(h.dirOf('model'))); assert.ok(!fs.existsSync(path.join(s.home, 'incoming', 'model', 'b.bin'))); assert.ok(!fs.existsSync(path.join(s.home, 'incoming', 'model', 'b.bin.part')));
  s.bad = null; await h.download('one', never); assert.equal(h.installed('one'), true); s.close();
});
test('only the voice he pressed says "stopped"; discarding it keeps parts another stopped download needs', async () => {
  const s = await shop(), h = s.shelf(), ctl = new AbortController(); s.slow = true;
  const stopAt = async (id, n) => { const c = new AbortController(), d = h.download(id, c.signal); while (h.need(id).got < n) await new Promise((r) => setTimeout(r, 5)); c.abort(); await d.catch(() => {}); };
  await stopAt('one', 60_000); assert.deepEqual(h.wanted(), ['one']); assert.ok(h.need('two').got > 0, 'they share a part');
  await stopAt('two', 60_000); assert.deepEqual(h.wanted(), ['one', 'two']);
  h.discard('two'); assert.deepEqual(h.wanted(), ['one']); assert.ok(h.need('one').got >= 60_000); h.discard('one'); assert.deepEqual(h.need('one'), { total: 550_000, got: 0 }); s.close();
});
test('a server that stops answering is given up on; a file that grows too large, or a full disk, is said plainly', async () => {
  const s = await shop(); s.slow = true; const t = Date.now(); await assert.rejects(s.shelf({ stall: 60 }).download('two', never), /no answer/); assert.ok(Date.now() - t < 3000);
  const silent = (_u, o) => new Promise((_r, no) => o.signal.addEventListener('abort', () => no(Object.assign(new Error('aborted'), { name: 'AbortError' }))));
  await assert.rejects(s.shelf({ stall: 60, get: silent }).download('two', never), /no answer/, 'also one that never answers at all');
  const short = async function* () { yield Buffer.alloc(10); };
  await assert.rejects(s.shelf({ get: async () => ({ ok: true, status: 200, body: short() }) }).download('two', never), /connection dropped/);
  const body = async function* () { yield Buffer.alloc(400_000); };
  await assert.rejects(s.shelf({ get: async () => ({ ok: true, status: 200, body: body() }) }).download('two', never), /larger than it should be/);
  const full = async function* () { throw Object.assign(new Error('x'), { code: 'ENOSPC' }); };
  await assert.rejects(s.shelf({ get: async () => ({ ok: true, status: 200, body: full() }) }).download('two', never), /ran out of disk space/); s.close();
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
  const procs = []; const spawn = () => { const p = new EventEmitter(); p.sent = []; p.killed = false; p.kill = () => { p.killed = true; if (!p.stuck) setTimeout(() => p.emit('exit', 0), 20); }; p.postMessage = (m) => { p.sent.push(m); setImmediate(() => behave(p, m)); }; procs.push(p); return p; };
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
  await assert.rejects(bad.v.say('one', 'a'), /damaged/); const st = bad.v.status().voices[0]; assert.equal(st.installed, false); assert.match(st.problem, /download it again/); assert.ok(st.frees > 0, 'and what is left can be deleted'); bad.s.close();
  const fatal = await ready((p, x) => { if (x.load) p.emit('error', new Error('FatalError')); });
  await assert.rejects(fatal.v.say('one', 'a'), /stopped working/); fatal.s.close();
});
test('a voice that hangs, loading or making a piece, is given up on, and its process ended', async () => {
  for (const [name, behave] of [['loading', () => {}], ['a piece', (p, x) => { if (x.load) p.emit('message', { ready: true }); }]]) {
    const m = await ready(behave, { limit: 80 }), t = Date.now();
    await assert.rejects(m.v.say('one', 'hello'), /took too long/, name); assert.ok(Date.now() - t < 1500); assert.equal(m.procs[0].killed, true); assert.match(m.v.status().voices[0].problem, /too long/); m.s.close();
  }
  const m = await ready(() => {}); const waits = m.v.say('one', 'hello'); await new Promise((r) => setTimeout(r, 20)); m.v.close(); await assert.rejects(waits, /stopped/, 'closing answers whoever waits for it to load'); m.s.close();
});
test('Delete waits for the process to let go of its files, then deletes the shared parts first', async () => {
  const order = []; let running = false;
  const clear = (dir) => { if (!dir.includes('incoming')) { assert.equal(running, false, 'deleted while its process still ran'); if (fs.existsSync(dir)) order.push(path.basename(dir)); } fs.rmSync(dir, { recursive: true, force: true }); };
  const m = await ready((p, x) => { if (x.load) { running = true; p.on('exit', () => { running = false; }); } talker(p, x); }, { clear }); order.length = 0;
  await m.v.say('one', 'hello'); assert.equal(running, true); await m.v.remove('one');
  assert.equal(order.at(-1), 'one'); assert.equal(order.length, 4); const st = m.v.status().voices[0]; assert.equal(st.frees, 0); assert.equal(st.installed, false); m.s.close();
});
test('a delete Windows refuses is tried again; if it still refuses, he is told and can press Delete again', async () => {
  let refuse = 3, off = false; const eperm = () => Object.assign(new Error('EPERM'), { code: 'EPERM' });
  const clear = (dir) => { if (off && dir.endsWith('engine-x') && refuse-- > 0) throw eperm(); fs.rmSync(dir, { recursive: true, force: true }); };
  const a = await ready(talker, { clear, wait: async () => {} }); off = true; await a.v.remove('one'); assert.equal(a.v.status().voices[0].frees, 0); a.s.close();
  off = false; const b = await ready(talker, { clear, wait: async () => {} }); off = true; refuse = 999;
  await assert.rejects(b.v.remove('one'), /Press Delete again/); const st = b.v.status().voices[0]; assert.ok(st.frees > 0); assert.match(st.problem, /still using/);
  refuse = 0; await b.v.remove('one'); assert.equal(b.v.status().voices[0].frees, 0); b.s.close();
});
test('one download at a time; nothing is deleted or discarded while one runs', async () => {
  const m = await manager(talker), bytes = { a: A, b: B, c: C }; let open; const gate = new Promise((r) => { open = r; });
  const v = m.make({ get: async (url) => { await gate; return new Response(bytes[url.split('/').pop()]); } }); const d = v.download('one');
  await assert.rejects(v.download('one'), /still downloading/); await assert.rejects(v.remove('one'), /Wait for the download/); assert.throws(() => v.discard('one'), /Wait for the download/);
  open(); assert.equal(await d, true); assert.equal(v.status().voices[0].installed, true); m.s.close();
});
test('with the real list: while George arrives, and after he is stopped, the eleven others only offer Download', async () => {
  let go; const v = voices.create({ dataDir: tmp(), listFile, samplesDir: '', programDirs: [], spawn: () => {}, space: () => 1e12, get: async () => ({ ok: true, status: 200, body: (async function* () { yield Buffer.alloc(24_000_000); await new Promise((r) => { go = r; }); throw new Error('cut'); })() }) });
  const d = v.download('kokoro-bm_george'); while (!go) await new Promise((r) => setTimeout(r, 5));
  const others = () => v.status().voices.filter((x) => x.id !== 'kokoro-bm_george'); assert.equal(others().length, 11);
  for (const x of others()) { assert.equal(x.stopped, false); assert.match(ui.standing(x), /to download$/); }
  v.cancel('kokoro-bm_george'); go(); assert.equal(await d, false);
  for (const x of others()) assert.equal(x.stopped, false); const g = v.status().voices[0]; assert.equal(g.stopped, true); assert.match(ui.standing(g), /^Stopped at 24 MB/);
});
test('cutting up a long text leaves the app awake, and a stop ends it', async () => {
  const t = 'It opened at $60,000-$62,000 on 24 December 2026 at 7:05 pm, moved 2.4% to $64,231.07 by 9:00. '.repeat(200); let turns = 0, on = true; (function tick() { turns++; if (on) setImmediate(tick); })();
  const p = await say.piecesGently(t); on = false; assert.deepEqual(p, say.pieces(t)); assert.ok(turns >= p.length, `other work ran ${turns} times in ${p.length} pieces`);
  await assert.rejects(say.piecesGently(t, () => true), /stopped/); assert.ok(!/[^s]pieces\(/.test(src('voices/index.js')), 'the main process only cuts gently');
  const m = await manager(talker), v2 = m.make(), cutting = v2.parts(t); v2.stop(); await assert.rejects(cutting, /stopped/); m.s.close();
});
test('after a delete, done or refused, a downloaded voice can speak again', async () => {
  let refuse = false; const clear = (dir) => { if (refuse && dir.endsWith('engine-x') && !dir.includes('incoming')) throw Object.assign(new Error('x'), { code: 'EPERM' }); fs.rmSync(dir, { recursive: true, force: true }); };
  const m = await ready(talker, { clear, wait: async () => {} }); refuse = true; await assert.rejects(m.v.remove('one'), /Press Delete again/); assert.equal((await m.v.say('one', 'hello')).rate, 24000);
  refuse = false; await m.v.remove('one'); await m.v.download('one'); assert.equal((await m.v.say('one', 'hello')).rate, 24000); m.v.close(); m.s.close();
});
test('a long text for this voice is made in pieces and joined, not cut short', async () => {
  const m = await ready(talker), r = await m.v.say('one', 'One two three four five six seven eight nine ten. '.repeat(20));
  const said = m.procs[0].sent.filter((x) => x.say).map((x) => x.say); assert.ok(said.length > 5); assert.equal(r.pcm.length, 96_000 * said.length); assert.deepEqual(said.map((x) => x.last), said.map((_, i) => i === said.length - 1));
  const long = await m.v.parts('Word after word. '.repeat(3000)); assert.equal(long.at(-1), 'The rest is on your screen.'); m.v.close(); m.s.close();
});
test('the waiting line: a stop drops what was asked for before it, and nothing after', () => {
  const made = [], later = []; const wait = (fn) => later.push(fn), line = createLine((m) => { made.push(m.id); return m; }, () => {}, { soon: wait, breath: wait });
  line.add({ id: 1, run: 1 }); line.add({ id: 2, run: 1 }); line.add({ id: 3, run: 2 }); later.shift()(); line.stop(1); while (later.length) later.shift()();
  assert.deepEqual(made, [1, 3]);
});
test('only the operations on the list are answered', async () => {
  const v = { status: () => 'st', constructor: 1 };
  assert.deepEqual(await voices.answer(() => v, 'status', []), { ok: 'st' });
  for (const op of ['close', 'constructor', '__proto__', 'toString', '', undefined, ['status']]) assert.deepEqual(await voices.answer(() => v, op, []), { error: 'not allowed' });
  assert.match(src('main.js'), /utilityProcess\.fork\([^\n]*stdio: 'ignore'/, 'nothing the voice process prints is kept');
});

test('the voice process itself refuses files that don\'t match the list, before any of them is run', async (t) => {
  const dir = tmp(), code = path.join(dir, 'onnxruntime_binding.node');
  fs.writeFileSync(code, 'not the file on the list');
  const { fork } = await import('node:child_process'); const p = fork(path.join(root, 'voices', 'worker.js'), { stdio: 'ignore', windowsHide: true }); t.after(() => p.kill());
  const said = await new Promise((ok) => { p.on('message', ok); p.send({ load: { files: [{ item: 'engine-x', file: code, sha256: sha('the real one') }], kind: 'kokoro', engineDir: dir, modelDir: dir } }); });
  p.kill(); assert.equal(said.failed, 'load'); assert.equal(said.damaged, 'engine-x');
});

/** The real worker.js in a process of its own, with a stand-in for the runtime: 40 ms of work and half a second of sound a piece. */
async function standIn(t) {
  const { fork } = await import('node:child_process'), dir = tmp(), put = (n, b) => { fs.writeFileSync(path.join(dir, n), b); return { item: 'x', file: path.join(dir, n), sha256: sha(fs.readFileSync(path.join(dir, n))) }; };
  const stub = path.join(dir, 'stub.js'); fs.writeFileSync(stub, `require('module')._extensions['.node'] = (m) => { m.exports = { initOrtOnce() {}, InferenceSession: class { loadModel() {} run() { const t = Date.now() + 40; while (Date.now() < t); return { waveform: { data: new Float32Array(12000).fill(0.5) } }; } } }; };`);
  const head = Buffer.alloc(8); head.writeBigUInt64LE(2n); const vocab = Object.fromEntries([...new Set(Object.values(gold).flatMap((x) => (typeof x === 'string' ? [...x] : Object.values(x).flatMap((y) => [...y]))))].concat([' ', '.', ',']).map((c, i) => [c, i + 1]));
  const files = [put('onnxruntime_binding.node', 'x'), put('model_quantized.onnx', 'x'), put('tokenizer.json', JSON.stringify({ model: { vocab } })), put('v.bin', Buffer.alloc(510 * 256 * 4)), put('gb_gold.json', JSON.stringify(gold)), put('gb_silver.json', '{}'), put('oov_gb.safetensors', Buffer.concat([head, Buffer.from('{}')]))];
  const p = fork(path.join(root, 'voices', 'worker.js'), { stdio: 'ignore', windowsHide: true, execArgv: ['--require', stub] }), got = []; let wake = () => {}; t.after(() => p.kill()); p.on('message', (m) => { got.push(m); wake(); });
  const until = async (fn) => { while (!fn()) await new Promise((r) => { wake = r; }); };
  p.send({ load: { files, threads: 1, engineDir: dir, modelDir: dir, voiceFile: path.join(dir, 'v.bin'), say: 'gb', sayDir: dir } }); await until(() => got.length); assert.equal(got[0].ready, true, JSON.stringify(got[0])); got.length = 0;
  return { got, until, send: (m) => p.send(m), say: (id, run, text) => p.send({ say: { id, run, text, names: {}, speed: 1, last: true } }), kill: () => p.kill() };
}
test('the voice process, really running: it speaks, refuses words it has no sounds for, and obeys a stop', async (t) => {
  const w = await standIn(t);
  w.say(1, 1, 'Good evening.'); await w.until(() => w.got.length === 1); assert.equal(w.got[0].piece, 1); assert.ok(w.got[0].pcm.length || Object.keys(w.got[0].pcm).length);
  w.say(2, 1, 'Good evening, 世界.'); w.say(3, 1, 'Привет.'); await w.until(() => w.got.length === 3); for (const m of w.got.slice(1)) assert.match(m.error, /only speaks English/);
  w.got.length = 0; for (let i = 10; i < 20; i++) w.say(i, 2, 'Good evening.'); await w.until(() => w.got.length >= 1); w.send({ stop: 2 }); w.say(99, 3, 'Good evening.'); await w.until(() => w.got.some((m) => m.piece === 99));
  assert.ok(w.got.length < 8, `only what was already being made still comes: ${w.got.length}`); w.kill();
});
test('the engine never cuts a piece short in silence', async () => {
  const dir = tmp(); fs.writeFileSync(path.join(dir, 'tokenizer.json'), JSON.stringify({ model: { vocab: { a: 1 } } })); fs.writeFileSync(path.join(dir, 'v.bin'), Buffer.alloc(510 * 256 * 4));
  const Module = require('node:module'), was = Module._extensions['.node']; fs.writeFileSync(path.join(dir, 'onnxruntime_binding.node'), 'x');
  Module._extensions['.node'] = (m) => { m.exports = { initOrtOnce() {}, InferenceSession: class { loadModel() {} run(f) { return { waveform: { data: new Float32Array(f.input_ids.data.length) } }; } } }; };
  try { const k = engine.kokoro({ engineDir: dir, modelDir: dir, voiceFile: path.join(dir, 'v.bin'), threads: 1 }); assert.equal(k.run('a'.repeat(508), 1).length, 510); assert.throws(() => k.run('a'.repeat(509), 1), /too long/); assert.equal(k.run('世', 1).length, 0); } finally { Module._extensions['.node'] = was; }
});
test('a voice being deleted cannot be started again meanwhile; one given up on is not listened to; a stop holds between pieces', async () => {
  let let_go; const slow = await ready((p, x) => { if (x.load) p.stuck = true; talker(p, x); }); await slow.v.say('one', 'hello'); const p0 = slow.procs[0]; let_go = () => p0.emit('exit', 0);
  const del = slow.v.remove('one'); await assert.rejects(slow.v.say('one', 'hello'), /being deleted/); assert.equal(slow.procs.length, 1); let_go(); await del; assert.equal(slow.v.status().voices[0].frees, 0); slow.s.close();
  const late = await ready(() => {}, { limit: 60 }); await assert.rejects(late.v.say('one', 'a'), /too long/); late.procs[0].emit('message', { ready: true }); late.procs[0].emit('message', { failed: 'load', error: 'x', damaged: 'engine-x' }); assert.equal(late.v.status().voices[0].installed, true, 'its late words change nothing'); late.s.close();
  let n = 0; const m = await ready((p, x) => { if (x.say && ++n === 2) m.v.stop(); talker(p, x); }); await assert.rejects(m.v.say('one', 'One two three four five six seven eight nine ten. '.repeat(20)), /stopped/); assert.equal(m.procs[0].sent.filter((x) => x.say).length, 2); m.v.close(); m.s.close();
});
test('a stop while the voice is still loading holds: nothing is made once it is ready', async () => {
  let start; const m = await ready((p, x) => { if (x.load) start = () => p.emit('message', { ready: true }); else talker(p, x); });
  const said = m.v.say('one', 'hello'); said.catch(() => {}); while (!start) await new Promise((r) => setTimeout(r, 5)); m.v.stop(); start(); await assert.rejects(said, /stopped/); assert.ok(!m.procs[0].sent.some((x) => x.say)); m.v.close(); m.s.close();
});
test('downloading a voice again first ends the process that has it open; a sample is only ever read from its own folder', async () => {
  const m = await ready(talker); await m.v.say('one', 'hello'); fs.rmSync(path.join(m.dir, 'voices', 'one'), { recursive: true }); assert.equal(m.procs[0].killed, false); await m.v.download('one'); assert.equal(m.procs[0].killed, true); m.s.close();
  const dir = tmp(), list = JSON.parse(fs.readFileSync(listFile, 'utf8')); fs.mkdirSync(path.join(dir, 's')); fs.writeFileSync(path.join(dir, 'secret'), 'x'); list.voices[0].sample.path = '../secret'; fs.writeFileSync(path.join(dir, 'l.json'), JSON.stringify(list));
  const v2 = voices.create({ dataDir: dir, listFile: path.join(dir, 'l.json'), samplesDir: path.join(dir, 's'), programDirs: [], spawn: () => {} }); assert.throws(() => v2.sample(list.voices[0].id), /No sample/);
});
test('the process ends when Atlas quits', () => { assert.match(src('main.js'), /app\.on\('will-quit', \(\) => \{ if \(voices\) voices\.close\(\); \}\)/); });

// ---------------------------------------------------------------- which voice speaks, and who may ask
test("today's voice is chosen exactly as in 0.12.5", () => {
  assert.equal(voice.chooseEngine(['atlas', 'gemini'], '', false), 'atlas'); assert.equal(voice.chooseEngine(['gemini'], '', false), 'gemini'); assert.equal(voice.chooseEngine([], '', false), null); assert.equal(voice.chooseEngine(['atlas'], 'gemini', true), 'atlas');
  assert.equal(voice.ENGINES.at(-1), 'device');
});
test('no voice is recommended over his own: none highlighted, George not put first, Heart, Bella and Nicole shown', () => {
  const real = shelves.readList(listFile).voices.map((x) => v(x.id, { name: x.name, grade: x.grade })), first = ui.shortList(real).map((x) => x.name);
  assert.deepEqual(first.slice(0, 2), ['Heart', 'Bella']); assert.ok(first.includes('Nicole')); assert.ok(!first.includes('George'));
  for (const x of [v('kokoro-bm_george'), v('kokoro-bm_george', { installed: true, frees: 1 }), v('kokoro-bm_george', { stopped: true })]) for (const b of Object.values(buttons(ui.row(x, page(), false, false)))) assert.ok(!/primary/.test(b.html), b.html);
  assert.ok(!shelves.readList(listFile).voices.some((x) => /best|recommend/i.test(x.about))); assert.ok(!/primary(?!:)/.test(src('renderer/voicesui.js').replace(/primary: '|--primary-[ab]/g, '')));
});
test('the section shows what is here or on its way first, and says plainly how each one stands', () => {
  const l = ui.shortList([v('george', { grade: 'C' }), v('b', { grade: 'A' }), v('c'), v('d'), v('e'), v('f', { stopped: true }), v('g', { installed: true })]).map((x) => x.id);
  assert.equal(l[0], 'g'); for (const x of ['b', 'f', 'g']) assert.ok(l.includes(x)); assert.ok(l.length <= 5);
  assert.equal(ui.standing(v('x')), '140 MB to download'); assert.equal(ui.standing(v('x', { stopped: true, waiting: 43e6 })), 'Stopped at 43 MB of 140 MB'); assert.equal(ui.standing(v('x', { busy: true, got: 7e6 })), 'Downloading: 7 MB of 140 MB');
  assert.equal(ui.standing(v('x', { got: 43e6 })), '140 MB to download', "another voice's download isn't this one's");
});
// a page just big enough for one row of the section
function v(id, more) { return { id, name: id, accent: 'British', gender: 'man', about: 'calm', grade: null, installed: false, busy: false, stopped: false, waiting: 0, size: 140e6, got: 0, total: 140e6, frees: 0, problem: null, sample: false, ...more }; }
const element = (html = '') => { const e = { html, kids: [], attrs: {}, parts: {}, appendChild(k) { e.kids.push(k); }, setAttribute(k, x) { e.attrs[k] = x; }, querySelector(q) { return (e.parts[q] = e.parts[q] || element()); }, get textContent() { return html.replace(/<[^>]+>/g, '').trim(); } }; return e; };
const buttons = (voiceRow) => Object.fromEntries(voiceRow.parts['.acts'].kids.map((b) => [b.textContent, b]));
const page = (answer = true) => { const o = { asked: [], sheets: [], h: element, esc: (x) => String(x), toast() {}, render() {}, sheet: async (x) => { o.sheets.push(x); return answer; } }; host.voices = async (op, ...a) => { o.asked.push([op, ...a]); return { ok: true }; }; return o; };
const press = (b) => b.onclick({ isTrusted: true }), settle = () => new Promise((r) => setTimeout(r, 20));
test('Delete asks first, as a deletion (its yes counts only once seen), and No deletes nothing', async () => {
  const no = page(false); press(buttons(ui.row(v('one', { installed: true, frees: 134e6 }), no, false, false)).Delete); await settle();
  assert.equal(no.sheets.length, 1); assert.equal(no.sheets[0].danger, true); assert.match(no.sheets[0].body, /134 MB/); assert.deepEqual(no.asked, []);
  const yes = page(true); press(buttons(ui.row(v('one', { installed: true, frees: 134e6 }), yes, false, false)).Delete); await settle(); assert.deepEqual(yes.asked, [['remove', 'one']]);
  let made; const slot = element(), o = { sheet: (x) => { made = x; }, h: element }; ui.offerDaniel(o); assert.equal(made.primary, '', 'the offer has no button of its own: only the row, which takes a real press'); void slot;
  const dan = page(false); press(buttons(ui.row(v('kokoro-bm_daniel', { installed: true, frees: 5e5 }), dan, false, false)).Delete); await settle(); assert.match(dan.sheets[0].body, /^Daniel is Atlas's backup voice\. Without him Atlas has none/); assert.deepEqual(dan.asked, []);
  const app = src('renderer/app.js'); assert.match(app, /const yes = safe \|\| danger \? ` data-yes=/);
  const fake = page(true); buttons(ui.row(v('one', { installed: true, frees: 1 }), fake, false, false)).Delete.onclick({ isTrusted: false }); await settle(); assert.equal(fake.sheets.length, 0);
});
test('while a voice downloads, no other row offers Discard or Delete; a half-deleted voice still offers Delete', () => {
  const b = (x, d) => Object.keys(buttons(ui.row(x, page(), false, d)));
  assert.deepEqual(b(v('one', { stopped: true, waiting: 5e6 }), true), ['Carry On']); assert.deepEqual(b(v('one', { stopped: true, waiting: 5e6 }), false), ['Carry On', 'Discard']);
  assert.deepEqual(b(v('one', { got: 24e6 }), true), ['Download']); assert.deepEqual(b(v('one', { frees: 9e6 }), false), ['Download', 'Delete']); assert.deepEqual(b(v('one', { installed: true, frees: 9e6 }), true), ['Use']); assert.deepEqual(b(v('one', { busy: true }), true), ['Stop']);
});
const { db, pref, setPref } = await import('../renderer/store.js');
// His own voice is settled. A downloaded one speaks only while he uses it, and his own settings are never touched by it.
const brain = await import('../renderer/brain.js');
const here = (...ids) => { voice.device.status = { voices: ids.map((id) => v(id, { installed: true, frees: 1 })) }; };
const HIS = ['voiceEngine', 'voiceLocalOff', 'voiceNatural'], his = () => HIS.map((k) => pref(k));
const start = (engine, off = false, natural = true) => { voice.hush(); for (const k of ['voiceDevice', 'voice_device']) delete db.prefs[k]; setPref('voiceEngine', engine); setPref('voiceLocalOff', off); setPref('voiceNatural', natural); here('george', 'emma'); return page(); };
const click = async (label, id, o, inUse = true) => { press(buttons(ui.row(v(id, { installed: true, frees: 1 }), o, inUse, false))[label]); await settle(); };
const withKeys = async (fn) => { brain.addKey('gemini', 'g'.repeat(39)); brain.addKey('elevenlabs', 'e'.repeat(39)); try { return await fn(); } finally { for (const k of ['gemini', 'elevenlabs']) for (const e of [...brain.keys(k)]) brain.removeKey(k, e.key); } };
test('Use, the chip, Stop Using and Delete never touch his own voice, whatever it was', async () => {
  for (const mine of [['gemini', true, true], ['elevenlabs', false, true], ['', false, true], ['gemini', false, false], ['', false, false]]) for (const out of ['Stop Using', 'Delete']) {
    const o = start(...mine), was = voice.engine(); ui.use(v('george'), o); assert.equal(voice.engine(), 'device'); assert.deepEqual(his(), mine);
    voice.stopDevice(); assert.equal(voice.engine(), was); voice.setEngine('device'); assert.equal(voice.deviceInUse().id, 'george', 'the chip goes back to the one he last used'); assert.deepEqual(his(), mine);
    await click(out, 'george', o); assert.deepEqual(his(), mine, out); assert.equal(voice.deviceInUse(), null); assert.equal(voice.engine(), was);
  }
  assert.match(src('renderer/app.js'), /c\.onclick = \(\) => \{ voice\.setEngine\(e\); render\(true\); \}/);
  for (const f of fs.readdirSync(path.join(root, 'renderer')).filter((x) => x.endsWith('.js') && x !== 'voice.js')) assert.ok(!/setPref\('voice(Engine|LocalOff|Natural|Device)'/.test(src('renderer/' + f)), f + ' changes the voice past voice.js');
});
test('the reported cases: Gemini, chip, Stop Using; and Gemini, George, ElevenLabs, chip, Stop Using', () => withKeys(async () => {
  let o = start('gemini', true); ui.use(v('george'), o); voice.stopDevice(); voice.setEngine('device'); await click('Stop Using', 'george', o); assert.equal(voice.engine(), 'gemini');
  o = start('gemini', true); ui.use(v('george'), o); voice.setEngine('elevenlabs'); assert.equal(voice.engine(), 'elevenlabs', 'picking a service stops the downloaded voice'); voice.setEngine('device'); await click('Stop Using', 'george', o); assert.equal(voice.engine(), 'elevenlabs');
}));
test("Gemini, George, Natural Voice off, Emma, Stop Using: Daniel, the backup, which is what he had", () => withKeys(async () => {
  const o = start('gemini', true); ui.use(v('george'), o); assert.equal(voice.naturalOn(), true); voice.setNatural(false); assert.equal(voice.engine(), null); assert.equal(voice.deviceInUse(), null);
  ui.use(v('emma'), o); assert.equal(voice.engine(), 'device'); assert.equal(voice.naturalOn(), true, 'the switch shows that a natural voice speaks'); await click('Stop Using', 'emma', o); assert.equal(voice.engine(), null); voice.setNatural(true); assert.equal(voice.engine(), 'gemini');
}));
test('no chip and no choice before a downloaded voice has been used; then it is that one, never the first in the list', () => {
  start('gemini'); assert.ok(!voice.choices().includes('device')); voice.setEngine('device'); assert.equal(voice.deviceInUse(), null); assert.equal(pref('voiceEngine'), 'gemini');
  voice.useDevice('emma'); voice.stopDevice(); assert.ok(voice.choices().includes('device')); voice.setEngine('device'); assert.equal(voice.deviceInUse().id, 'emma'); assert.equal(voice.current('device').id, 'emma');
  here('george'); assert.equal(voice.deviceInUse(), null, 'when it is gone, another never takes its place'); assert.ok(!voice.choices().includes('device')); voice.useDevice('nobody'); assert.equal(voice.deviceInUse(), null); assert.equal(pref('voice_device'), 'emma', 'a voice that is not here is not remembered either');
});
test('a voice deleted and downloaded again does not speak by itself; deleting another one changes nothing', async () => {
  const o = start('gemini'); ui.use(v('george'), o); await click('Delete', 'emma', o, false); assert.equal(voice.deviceInUse().id, 'george'); await click('Delete', 'george', o); here('emma'); here('george', 'emma'); assert.equal(voice.deviceInUse(), null); assert.equal(o.asked.filter(([op]) => op === 'remove').length, 2);
});
test('Stop Using deletes nothing; stopping when none is in use changes nothing, not even what is being said', async () => {
  const o = start('gemini'); ui.use(v('george'), o); await click('Stop Using', 'george', o); assert.ok(!o.asked.some(([op]) => op === 'remove'));
  o.asked.length = 0; const was = JSON.stringify(db.prefs); voice.state.busy = true; voice.stopDevice(); assert.equal(JSON.stringify(db.prefs), was); assert.equal(voice.state.busy, true); voice.hush();
});
test('twenty thousand random presses: a downloaded voice speaks only when he used that one last, and his own is always what he last chose', () => withKeys(async () => {
  const o = start('gemini', false); let seed = 7; const pick = (l) => l[(seed = (seed * 1103515245 + 12345) % 2147483648) % l.length]; let using = '', last = '', mine = { e: 'gemini', off: false, natural: true }, have = ['george', 'emma'];
  for (let i = 0; i < 20_000; i++) {
    const act = pick(['use', 'chip', 'service', 'natural', 'atlas', 'stop', 'come and go']);
    if (act === 'use') { const id = pick(['george', 'emma']); voice.useDevice(id); if (have.includes(id)) using = last = id; }
    if (act === 'chip') { voice.setEngine('device'); if (have.includes(last)) using = last; }
    if (act === 'service') { const e = pick(['gemini', 'elevenlabs', 'atlas']); voice.setEngine(e); using = ''; mine.e = e; if (voice.local.ready) mine.off = e !== 'atlas'; }
    if (act === 'natural') { const on = pick([true, false]); voice.setNatural(on); mine.natural = on; if (!on) using = ''; }
    if (act === 'atlas') voice.local.ready = pick([true, false]);
    if (act === 'stop') { voice.stopDevice(); using = ''; }
    if (act === 'come and go') { have = pick([['george', 'emma'], ['george'], ['emma'], []]); here(...have); }
    const speaks = using && have.includes(using) ? 'device' : !mine.natural ? null : voice.chooseEngine([...(voice.local.ready ? ['atlas'] : []), 'elevenlabs', 'gemini'], mine.e, mine.off);
    assert.equal(voice.engine(), speaks, `${i} ${act}`); if (speaks === 'device') assert.equal(voice.current('device').id, using); assert.deepEqual(his(), [mine.e, mine.off, mine.natural]);
  }
  voice.local.ready = false; void o;
}));

// ---------------------------------------------------------------- speaking, with stand-ins for sound
const backup = [], notes = []; let sounds = 0; voice.notices.show = (l) => notes.push(l);   // what Daniel said; the lines he was shown
globalThis.speechSynthesis = { getVoices: () => assert.fail(), cancel() {}, speak: () => assert.fail("Windows' own voice is gone") };
const DAN = voice.DANIEL, both = () => { voice.device.status = { voices: [v('one', { installed: true }), v(DAN, { installed: true })] }; };
globalThis.Audio = class { play() { sounds++; setTimeout(() => this.onended && this.onended(), 2); return Promise.resolve(); } pause() { if (this.onpause) this.onpause(); } };
URL.createObjectURL = () => 'blob:x'; let freed = 0; URL.revokeObjectURL = () => { freed++; };
const REPLY = 'Good evening, Anjy. You have three reminders tonight: call Tunde at seven, and pay the water bill. The price is $60,000-$62,000 now, and it was lower this morning. Shall I read you the news?';
function speaker(fail) {
  const said = [], ops = []; setPref('voiceNatural', true); setPref('voiceEngine', 'device'); setPref('voiceFinish', false); setPref('voiceEngine', ''); both(); voice.useDevice('one'); backup.length = 0; notes.length = 0;
  host.voices = async (op, ...a) => { ops.push(op); if (op === 'parts') return { ok: say.pieces(a[0]) }; if (op !== 'say') return { ok: true }; if (a[0] === DAN) { if (/[А-я]/.test(a[1])) return { error: 'this voice only speaks English' }; backup.push(a[1]); return { ok: { pcm: new Uint8Array(4800), rate: 24000 } }; } const why = await fail(said.length, a[1]); if (why) return { error: why }; said.push(a[1]); return { ok: { pcm: new Uint8Array(4800), rate: 24000 } }; };
  return { said, ops, speak: (t) => new Promise((done) => { voice.speak(t, done); }) };
}
test('a reply is said by the downloaded voice, whole and in order', async () => {
  const s = speaker(() => null); await s.speak(REPLY); assert.equal(s.said.join(' '), REPLY); assert.deepEqual(backup, []); assert.equal(voice.state.busy, false);
});
test("when it gives up part-way, another voice says the rest from that very piece: nothing twice, nothing lost", async () => {
  const s = speaker((n) => (n === 2 ? 'it took too long to answer' : null)); await s.speak(REPLY);
  assert.equal(s.said.length, 2); assert.equal([...s.said, ...backup].join(' '), REPLY);
  const again = speaker(() => null); both(); await again.speak('Done.'); assert.equal(again.said.length, 1, 'Use, or a while, wakes it again');
  const rest = speaker((n) => (n === 0 ? 'the voice stopped working' : null)); await rest.speak('Done.'); assert.deepEqual(backup, ['Done.']); await rest.speak('Again.'); assert.deepEqual(rest.said, []); assert.deepEqual(backup, ['Done.', 'Again.'], 'the next reply does not wait for a voice that just crashed');
});
test('the next natural voice takes the rest in its own longer pieces, and the failed one is not asked again in that reply', async () => {
  const other = []; host.atlasVoice = { speak: async (t) => { other.push(t); return { pcm: new Uint8Array(4800), rate: 24000 }; }, status: async () => null };
  const s = speaker((n) => (n === 1 ? 'x' : null)); voice.local.ready = true; await s.speak(REPLY); voice.local.ready = false;
  assert.equal(s.said.length, 1); assert.equal([...s.said, ...other].join(' '), REPLY); assert.ok(other.length < say.pieces(REPLY).length - 1); assert.equal(s.ops.filter((x) => x === 'say').length, 2); assert.deepEqual(backup, []);
});
test('when it fails, HIS voice is asked first, not the first in the list; if his was Daniel, nothing comes between', () => withKeys(async () => {
  const asked = []; host.fetch = async (u) => { asked.push(/elevenlabs/.test(u) ? 'elevenlabs' : /google/.test(u) ? 'gemini' : u); return { status: 500, text: '{}' }; };
  const run = async (engine, natural) => { const s = speaker(() => 'the voice stopped working'), fake = host.voices; start(engine, true, natural); both(); host.voices = fake; voice.useDevice('one'); asked.length = 0; backup.length = 0; await s.speak('Done.'); return asked[0]; };
  assert.equal(await run('gemini', true), 'gemini'); assert.equal(await run('elevenlabs', true), 'elevenlabs'); assert.equal(await run('gemini', false), undefined); assert.deepEqual(backup, ['Done.']);
}));
test("when all his own voices fail, Daniel speaks, never another downloaded one he isn't using", () => withKeys(async () => {
  host.fetch = async () => ({ status: 500, text: '{}' }); const s = speaker(() => null);
  const fake = host.voices; for (const used of [false, true]) { start('gemini', true); both(); host.voices = fake; if (used) { voice.useDevice('one'); voice.stopDevice(); } backup.length = 0; s.said.length = 0; assert.deepEqual(voice.engines(), ['elevenlabs', 'gemini'], 'nor does it count as one of his'); await s.speak('Done.'); assert.deepEqual(backup, ['Done.']); assert.deepEqual(s.said, []); }
  voice.useDevice('one'); await s.speak('Done.'); assert.ok(s.ops.includes('say'), '(and this test would see it)'); voice.stopDevice(); assert.deepEqual(s.said, ['Done.']); here('one'); s.said.length = 0; s.ops.length = 0; voice.warmUp(); assert.ok(!s.ops.includes('warm'), 'one he is not using is never loaded'); await s.speak('Done.'); assert.deepEqual(s.said, [], 'without Daniel nobody speaks'); assert.match(notes.at(-1), /^The answer is on your screen/);
  // and while one speaks, Atlas's own settings tool has no voice to choose and can't move to another service: only he chooses those
  both(); const { wire } = await import('../renderer/settingswire.js'); const { MAP } = wire({ voice, host: { autostart: async () => false }, brain: {}, aware: {}, store: { pref }, hud: {}, themes: {} });
  assert.ok(MAP.voice.names().length > 1, '(one of his own services speaks: there is a choice)'); voice.useDevice('one'); for (const id of ['voice', 'voice_service', 'natural_voice']) assert.match(MAP[id].blocked(), /downloaded voice is in use. You choose those by hand/); assert.deepEqual(MAP.voice.names(), []); assert.ok(voice.deviceInUse()); voice.stopDevice(); assert.equal(MAP.natural_voice.blocked(), '');
}));
test('hushing while a long text is still being cut stops the cutting', async () => {
  const s = speaker(() => null); let cut; const was = host.voices; host.voices = (op, ...a) => (op === 'parts' ? new Promise((r) => { cut = () => r({ error: 'stopped' }); }) : was(op, ...a)); voice.speak(REPLY); await settle(); voice.hush(); assert.ok(s.ops.includes('stop')); cut(); await settle(); assert.deepEqual(backup, []); assert.deepEqual(s.said, []);
});
test('an answer in another language that no voice here can say stays on the screen, with a line; this one stays ready for the next', async () => {
  const s = speaker((_n, t) => (/[А-я]/.test(t) ? 'this voice only speaks English' : null)); await s.speak('Привет, Анджи. У вас 3 встречи.'); assert.deepEqual(backup, []); assert.deepEqual(notes, ["The answer is on your screen: it isn't in English, the only language the voices here speak."]);
  await s.speak('Done.'); assert.deepEqual(s.said, ['Done.']);
});
test('hush stops the voice process too, at once', async () => {
  let open; const s = speaker(() => new Promise((r) => { open = r; })); voice.speak(REPLY); await settle(); const before = sounds; voice.hush();
  assert.equal(voice.state.busy, false); assert.ok(s.ops.includes('stop')); freed = 0; open(null); await settle(); assert.equal(sounds, before, 'what was being made is never played'); assert.equal(freed, 1, 'and its memory is given back'); assert.deepEqual(backup, []);
});
test('signs the reading rules would drop reach the voice as meant', () => {
  const heard = (t) => say.toWords(plainSpoken(voice.forEar(t))).replace(/\.$/, '');
  assert.equal(heard('$60,000–$62,000'), 'sixty thousand dollars to sixty-two thousand dollars'); assert.equal(heard('5%-6% or 5–10'), 'five percent to six percent or five to ten');
  assert.equal(heard('~$450'), 'about four hundred and fifty dollars'); assert.equal(heard('> $64,000: sell'), 'more than sixty-four thousand dollars: sell'); assert.equal(heard('$5 — good'), 'five dollars, good');
  const same = (x) => x.replace(/[^\p{L}]+/gu, ' ').trim();
  assert.equal(heard('> 70: sell'), 'more than seventy: sell'); assert.equal(heard('- >= target: sell'), 'at least target: sell'); assert.equal(heard('$20*3'), 'twenty dollars times three');
  for (const [w, said] of pairs) if (!/<b>|\*\*|https/.test(w)) assert.equal(same(heard(w)), same(said), w);
});
test("Atlas's AI has no way to start or delete a download: only the section's own buttons ask, and only for a real press", () => {
  const asks = /deviceAsk|atlasHost\.voices|host\.voices/;
  for (const f of fs.readdirSync(path.join(root, 'renderer')).filter((x) => x.endsWith('.js') && !['voice.js', 'voicesui.js'].includes(x))) assert.ok(!asks.test(src('renderer/' + f)), f + ' reaches the voices');
  assert.ok(!/deviceAsk\('(download|remove|discard)/.test(src('renderer/voice.js')));
  for (const f of fs.readdirSync(path.join(root, 'renderer')).filter((x) => x.endsWith('.js'))) assert.ok(!/speechSynthesis|SpeechSynthesisUtterance/.test(src('renderer/' + f)), f + " still uses Windows' own voice");
  const ring = src('renderer/app.js').match(/function ring\w*\([\s\S]*?\n\}/); assert.ok(ring && !/voice\./.test(ring[0]), 'an alarm rings without any voice');
  assert.match(src('renderer/voicesui.js'), /b\.onclick = \(e\) => \{ if \(e\.isTrusted\)/);
  assert.match(src('main.js'), /ipcMain\.handle\('voices', \(e, op, \.\.\.args\) => \(fromMain\(e\) \?/);
  for (const f of ['pc.js', 'mcp.js', 'remote.js', 'renderer/linkwire.js']) assert.ok(!/require\('\.\/voices'\)|voiceShelf/.test(src(f)), f);
});
test('there is no way to add a voice from a recording', () => {
  assert.deepEqual(Object.keys(voices.OPS).sort(), ['cancel', 'discard', 'download', 'parts', 'remove', 'sample', 'say', 'status', 'stop', 'warm']);
});
