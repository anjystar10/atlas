// Erase Atlas in the real app: started on made-up data in a temporary folder, pressed through every step, cancelled once,
// then for real; Atlas closes, starts again by itself and is new. In dark and in light, with pictures of each step in
// test/erase-shots. It opens windows, so it runs in CI (Compile check, Windows), not on a PC someone is using.
import { spawn } from 'node:child_process';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path';
const require = createRequire(import.meta.url), here = import.meta.dirname, electron = require('electron'), { known } = require('../eraselist.js');
const shots = path.join(here, 'erase-shots'); fs.rmSync(shots, { recursive: true, force: true }); fs.mkdirSync(shots);
if (!process.env.CI && !process.argv.includes('--here')) { console.log('This opens Atlas windows on the screen. In CI, or with --here.'); process.exit(1); }
const put = (f, t) => { fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, typeof t === 'string' ? t : JSON.stringify(t)); };
const now = Date.now(), many = (n, f) => Array.from({ length: n }, (_, i) => f(i));

async function run(theme, { blocked = false, onlyStart = false } = {}) {
  // dark: linked with a phone that synced an hour ago. light: "Start a New Link Here Instead", so nobody else has the code. No real cloud: erase.main.js
  const code = 'ATLS-MADE-WPCQ-DEFG-HJKM-NPQR', phone = theme === 'dark', online = !blocked;
  const says = [phone ? 'If Atlas there is still linked' : 'No other device has synced. Without your link code nobody can open the cloud copy again, you included.', 'only your link code opens it', ...(online ? [] : ['gone up yet'])];
  const out = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-erase-e2e-')), data = path.join(out, 'Atlas'), docs = path.join(out, 'Documents'), copy = path.join(out, 'usb', 'Atlas copy.json'); fs.mkdirSync(path.dirname(copy));
  put(path.join(out, 'plan.json'), { theme, blocked, onlyStart, code, online, says });
  put(path.join(data, 'sync-state.json'), { v: 3, cursor: 0, device: 'old-device', skew: 0, base: 0, said: now, lastAt: now - 7e6, sent: {}, dirty: online ? {} : { 'task:t0': { at: now, fp: 'x' } }, devices: phone ? { 'the-phone': { platform: 'android', name: 'Phone', app: '0.12.5', proto: 3, said: now - 36e5 } } : {} });
  put(path.join(data, 'prefs.json'), { theme, pcLook: 'classic', onScreen: false, speakReplies: false, syncCode: code, keys: { gemini: [{ key: 'AIzaSyMADE-UP-KEY-0001' }, { key: 'AIzaSyMADE-UP-KEY-0002' }] } });
  put(path.join(data, 'state.json'), { schema: 3, deviceId: 'old-device', settings: { name: 'Ada' }, tasks: many(14, (i) => ({ id: 't' + i, title: 'Reminder ' + i, status: 'done', startAt: now - 9e7, createdAt: now, updatedAt: now })), memories: many(23, (i) => ({ id: 'm' + i, text: 'Memory ' + i, createdAt: now })), log: many(212, (i) => ({ id: 'l' + i, at: now, type: 'note', title: 'x', detail: '' })) });
  put(path.join(data, 'chat.json'), many(187, (i) => ({ id: 'c' + i, user: i % 2 === 0, text: i ? 'Message ' + i : 'my key is AIzaSyMADE-UP-KEY-0001', source: i % 2 ? 'Gemini' : 'You', at: now - 1e6 + i, steps: [], media: [] })));
  put(path.join(data, 'bots.json'), blocked ? [{ id: 'j1', goal: 'Check my inbox', state: 'awaiting_answer', question: 'Which inbox?', createdAt: now, updatedAt: now, history: [], plan: [], notes: [], steps: [], sources: [], recent: [], toolCalls: 0, workMs: 0, inbox: [], children: [], depth: 0 }] : []);
  put(path.join(data, 'atlas-voice', 'big.bin'), 'v'.repeat(3e6));
  // what he keeps: the hearing engine with its plain model, and a voice of the real list; with something of his in both
  const H = path.join(data, 'atlas-hearing'), M = path.join(H, 'Qwen3-ASR-1.7B'), V = path.join(data, 'voices', 'kokoro-bm_george');
  put(path.join(H, 'venv', 'pyvenv.cfg'), 'home = x'); put(path.join(H, 'config.json'), { installed: true, model: 'anjy-tuned', at: 1, owner: 'PLANTED' }); put(path.join(M, 'config.json'), {}); put(path.join(M, 'model.safetensors'), 'm'); put(path.join(H, 'anjy-tuned', 'model.safetensors'), 'PLANTED'); put(path.join(H, 'words.txt'), 'PLANTED');
  put(path.join(V, 'bm_george.bin'), 'g'.repeat(522240)); put(path.join(V, 'note.txt'), 'PLANTED'); put(path.join(data, 'voices', 'incoming', 'wanted.json'), '["PLANTED"]'); put(path.join(docs, 'Atlas Bot', 'Trip (abc)', 'Report.pdf'), 'r'.repeat(9e5)); put(path.join(docs, 'Atlas Projects', 'app', 'index.html'), 'x');
  const home = path.join(out, 'user'), wav = Buffer.alloc(9e4); wav.write('RIFF', 0, 'latin1'); wav.write('WAVEfmt ', 8, 'latin1'); wav.writeUInt16LE(1, 20); wav.writeUInt16LE(1, 22); wav.writeUInt32LE(16000, 24); wav.writeUInt16LE(16, 34);
  for (let i = 1; i <= 50; i++) { const f = path.join(docs, 'Atlas voice test', `t${i}.wav`); fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, wav); }
  put(path.join(home, 'atlas-hear-tune', 'runs', 'first', 'model', 'piece-001.safetensors'), 'm'.repeat(2e6)); put(path.join(home, 'atlas-hear-tune', 'venv', 'pyvenv.cfg'), 'x'); put(path.join(docs, 'Atlas voice clips', 'K1.wav'), 'x');
  if (onlyStart) put(path.join(data, '.erasing'), { v: 1, files: false });
  const env = { ...process.env, ATLAS_E2E: out, ATLAS_DATA: data, ATLAS_DOCS: docs, ATLAS_HOME: home, ATLAS_COPY: copy, ATLAS_HELLO: 'Verified' }; delete env.ATLAS_SHOT;
  // the one that must be seen (in CI): started hidden, Windows hides Atlas's own window too, and a press in it doesn't count
  const p = spawn(electron, ['--no-sandbox', path.join(here, 'erase.main.js')], { env, stdio: 'inherit' }), res = path.join(out, 'result.json'), end = Date.now() + 150000;
  while (!fs.existsSync(res)) { if (Date.now() > end) { p.kill(); throw new Error('took too long: ' + fs.readdirSync(out)); } await new Promise((r) => setTimeout(r, 250)); }
  await new Promise((r) => setTimeout(r, 1500)); const r = JSON.parse(fs.readFileSync(res, 'utf8')); for (const f of fs.readdirSync(out)) if (f.endsWith('.png')) fs.copyFileSync(path.join(out, f), path.join(shots, f));
  assert.ok(!r.failed, r.failed);
  if (!blocked) { const left = (d) => fs.readdirSync(d, { recursive: true, withFileTypes: true }).filter((e) => e.isFile()).map((e) => path.relative(data, path.join(e.parentPath, e.name)).replace(/\\/g, '/')).sort();
    assert.deepEqual([...left(H), ...left(path.join(data, 'voices'))], ['atlas-hearing/Qwen3-ASR-1.7B/config.json', 'atlas-hearing/Qwen3-ASR-1.7B/model.safetensors', 'atlas-hearing/config.json', 'atlas-hearing/venv/pyvenv.cfg', 'voices/kokoro-bm_george/bm_george.bin'], 'what it needs stays, nothing of his'); assert.deepEqual(JSON.parse(fs.readFileSync(path.join(H, 'config.json'), 'utf8')), { installed: true, model: 'Qwen/Qwen3-ASR-1.7B' }); assert.ok(!fs.existsSync(path.join(data, 'atlas-voice'))); }
  return { r, out, data, docs, copy, home };
}

for (const theme of ['dark', 'light']) {
  const b = await run(theme, { blocked: true });
  assert.match(b.r.waits, /A bot is still at work/); assert.equal(b.r.on, false); assert.deepEqual(b.r.unknown, [], 'the browser inside Atlas keeps something eraselist.js does not know');
  const { r, out, docs, copy, home } = await run(theme), first = JSON.parse(fs.readFileSync(path.join(out, 'pressed.json'), 'utf8'));
  assert.deepEqual(first.unknown, []); assert.deepEqual(first.before, { 'state.json': true, 'secrets.json': true }); assert.equal(first.focus, 'no', 'the countdown starts on Cancel');
  assert.ok(r.names.includes('.erasing') && r.names.includes('chat.json'), 'nothing was deleted before the new start'); assert.deepEqual(r.after.filter((n) => known(n)?.what !== 'lock').sort(), ['atlas-hearing', 'voices'], 'and nothing was left when Atlas opened');
  assert.ok(!r.left.includes('.erasing') && r.left.every((n) => known(n)), 'a new Atlas: ' + r.left); assert.notEqual(r.state.deviceId, 'old-device'); assert.equal(r.state.tasks.length + r.state.memories.length, 0); assert.match(r.toast, /new again/);
  assert.ok(!fs.existsSync(path.join(docs, 'Atlas Bot')) && fs.existsSync(path.join(docs, 'Atlas Projects', 'app', 'index.html')));
  assert.ok(!fs.existsSync(path.join(docs, 'Atlas voice test')) && !fs.existsSync(path.join(home, 'atlas-hear-tune', 'runs', 'first')), 'ticked at first: his voice goes'); assert.ok(fs.existsSync(path.join(home, 'atlas-hear-tune', 'venv', 'pyvenv.cfg')) && fs.existsSync(path.join(docs, 'Atlas voice clips', 'K1.wav')));
  const text = fs.readFileSync(copy, 'utf8'); const ids = new Set(JSON.parse(text).data.chat.map((m) => m.id)); for (let i = 0; i < 187; i++) assert.ok(ids.has('c' + i), 'message ' + i + ' is in the copy');   // (Atlas adds one of its own at its first start)
  assert.doesNotMatch(text, /MADE-UP-KEY/);
  console.log(`ok: ${theme}`);
}
const { r } = await run('dark', { onlyStart: true });   // the PC went off right after the countdown: the next start finishes
assert.equal(r.state.memories.length, 0); assert.deepEqual(r.after.filter((n) => known(n)?.what !== 'lock').sort(), ['atlas-hearing', 'voices']);
if (process.platform === 'win32' && process.env.CI) {   // Windows' own prompt, for real, where nobody can answer it: whatever it says, it isn't a yes
  const said = await new Promise((done) => { const p = spawn(process.execPath, ['-e', `const H = require(${JSON.stringify(path.join(here, '..', 'hello.js'))}); H.ask({ getNativeWindowHandle: () => Buffer.alloc(8) }, 'test').then((w) => console.log(w))`], { windowsHide: true }); let o = ''; p.stdout.on('data', (d) => { o += d; }); p.on('close', () => done(o.trim())); });
  console.log('Windows Hello here said: ' + said); assert.match(said, /^\w+$/); assert.notEqual(said, 'Verified');
}
console.log('ok: Erase Atlas, in the real app');
