// Device Link between the 0.12 PC's real code (renderer/linkcore.js + sync.js's crypto) and the phone's Rust core
// (atlas_sync::link through examples/phone_link_cli.rs), over HTTP to the relay stand-in (fixtures/relay.js: the
// link_* functions' rules). Build first: cargo build -p atlas-sync --example phone_link_cli
import test, { after } from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import path from 'node:path';
import readline from 'node:readline';
import { spawn } from 'node:child_process';
import { createRelay } from './fixtures/relay.js';

globalThis.window = { addEventListener() {}, atlasHost: { read: async () => null, write: async () => true } };
const sync = await import('../renderer/sync.js');
const { createLink } = await import('../renderer/linkcore.js');

const relay = createRelay();
const wire = [];                                     // everything the relay was sent, to check it only saw ciphertext
const srv = http.createServer((req, res) => {
  let body = ''; req.on('data', (d) => (body += d)); req.on('end', async () => {
    wire.push(body);
    try { const out = await relay.rpc(req.url.slice(1), JSON.parse(body || '{}')); res.writeHead(200, { 'content-type': 'application/json' }); res.end(JSON.stringify(out)); }
    catch (e) { res.writeHead(400); res.end(String(e.message)); }
  });
});
await new Promise((r) => srv.listen(0, '127.0.0.1', r));

const CODE = sync.newCode();
const got = [];
const pc = createLink({ rpc: relay.rpc, encrypt: (t) => sync.encrypt(CODE, t), decrypt: (p) => sync.decrypt(CODE, p), owner: await sync.owner(CODE), me: 'pc-js', info: () => ({ name: 'MSI', platform: 'windows', caps: ['tasks'] }), onMessage: (m) => got.push(m) });

const exe = path.join(import.meta.dirname, '..', '..', 'rust', 'target', 'debug', 'examples', 'phone_link_cli' + (process.platform === 'win32' ? '.exe' : ''));
const child = spawn(exe, [`http://127.0.0.1:${srv.address().port}`, CODE, 'phone-rust'], { stdio: ['pipe', 'pipe', 'inherit'] });
const answers = readline.createInterface({ input: child.stdout })[Symbol.asyncIterator]();
async function phone(cmd) {
  child.stdin.write(JSON.stringify(cmd) + '\n');
  const a = JSON.parse((await answers.next()).value);
  assert.ok(!a.error, a.error);
  return a.ok;
}
after(() => { child.kill(); srv.close(); });

test('each sees the other online, by the name it gave', async () => {
  await phone({ do: 'beat', info: { name: 'My phone ✓', platform: 'android', caps: ['tasks'] } });
  const seen = (await pc.beat()).find((p) => p.device === 'phone-rust');
  assert.equal(seen?.name, 'My phone ✓'); assert.ok(seen.online);
  assert.deepEqual(await phone({ do: 'beat', info: { name: 'My phone ✓', platform: 'android' } }), [{ device: 'pc-js', name: 'MSI', platform: 'windows', online: true }]);
});

test('messages go both ways once, with every field; the relay sees only ciphertext', async () => {
  await pc.pullOnce(0); await phone({ do: 'pull', wait: 0 });          // both start at the relay's head
  const sent = await phone({ do: 'send', to: 'pc-js', k: 'task', fields: { tid: 't1', text: 'SECRET-WORDS héllo 🚀', nested: { a: [1, null] } } });
  await pc.pullOnce(500);
  const m = got.find((x) => x.k === 'task');
  assert.deepEqual(m, sent, 'the PC reads exactly what the phone sent');
  assert.deepEqual(m.nested, { a: [1, null] });
  await pc.send('phone-rust', 'task_ack', { tid: 't1', note: 'ünïcødé' });
  await pc.send('someone-else', 'task_ack', { tid: 'not-ours' });
  const in1 = await phone({ do: 'pull', wait: 2000 });
  assert.equal(in1.length, 1); assert.equal(in1[0].note, 'ünïcødé'); assert.equal(in1[0].from, 'pc-js');
  assert.deepEqual(await phone({ do: 'pull', wait: 0 }), [], 'never the same message twice');
  assert.ok(!wire.join('').includes('SECRET-WORDS'));
});

test('the phone\'s own calls can carry on from the Rust client\'s place: nothing missed, nothing twice', async () => {
  const at = await phone({ do: 'cursor' });
  assert.ok(at > 0);
  await pc.send('phone-rust', 'task_update', { tid: 't1', after: 'the handover' });
  const rows = await relay.rpc('link_pull', { p_owner: await sync.owner(CODE), p_device: 'phone-rust', p_since: at, p_wait_ms: 0 });
  assert.equal(rows.length, 1);
  assert.equal(JSON.parse(await sync.decrypt(CODE, rows[0].payload)).after, 'the handover');
});

test('screen frames both ways: the newest, and nothing when there is none newer', async () => {
  await phone({ do: 'framePut', seq: 1, frame: { sid: 's', jpg: 'old' } });
  await phone({ do: 'framePut', seq: 2, frame: { sid: 's', jpg: 'new' } });
  const f = await pc.getFrame('phone-rust', 0, 0);
  assert.equal(f.seq, 2); assert.equal(f.frame.jpg, 'new');
  await pc.putFrame(7, { sid: 's', jpg: 'pc' });
  assert.deepEqual(await phone({ do: 'frameGet', device: 'pc-js', after: 6, wait: 0 }), { seq: 7, frame: { sid: 's', jpg: 'pc' } });
  assert.equal(await phone({ do: 'frameGet', device: 'pc-js', after: 7, wait: 0 }), null);
});
