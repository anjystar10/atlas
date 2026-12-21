// Two-device interoperability test (AT-08):
// Real 0.12 PC JavaScript (desktop/renderer/store.js + desktop/renderer/sync.js)
// syncing against the real Rust phone core (atlas-core SQLite Store + atlas-sync engine)
// through a local HTTP stand-in implementing the exact Supabase RPC semantics.
import test, { after } from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { fileURLToPath } from 'node:url';

const execFileAsync = promisify(execFile);

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..', '..');
const exeExt = process.platform === 'win32' ? '.exe' : '';
const cliPath = path.join(repoRoot, 'rust', 'target', 'debug', 'examples', `phone_sync_cli${exeExt}`);

assert.ok(
  fs.existsSync(cliPath),
  `Missing ${cliPath}. Build it first: cargo build --locked -p atlas-sync --example phone_sync_cli`,
);

// Local HTTP stand-in implementing sync_time / sync_pull / sync_push2 / sync_claim.
const cloud = { rows: new Map(), rev: 0, offline: false, claims: new Map() };
const nowMs = () => Date.now();

function push2(owner, items) {
  if (items.length > 500) {
    const err = new Error('send at most 500 records at a time');
    err.status = 400;
    throw err;
  }
  const n = nowMs();
  const rejected = [];
  for (const it of items) {
    if ((it.payload || '').length > 1500000) {
      const err = new Error('bad record');
      err.status = 400;
      throw err;
    }
    const ms = Math.min(Math.max(Number(it.updated_ms) || 0, 0), n);
    const k = `${owner}|${it.kind}|${it.id}`;
    const prev = cloud.rows.get(k);
    if (!prev || prev.updated_ms < ms || (prev.updated_ms === ms && prev.device <= (it.device || ''))) {
      cloud.rev += 1;
      cloud.rows.set(k, {
        owner,
        kind: it.kind,
        id: it.id,
        updated_ms: ms,
        deleted: !!it.deleted,
        payload: it.payload || '',
        device: it.device || '',
        rev: cloud.rev,
      });
    } else {
      rejected.push({ kind: it.kind, id: it.id });
    }
  }
  return { now: n, rejected, rev: cloud.rev };
}

function pull(owner, since, limit) {
  return [...cloud.rows.values()]
    .filter((r) => r.owner === owner && r.rev > since)
    .sort((a, b) => a.rev - b.rev)
    .slice(0, Math.min(Math.max(limit, 1), 1000))
    .map(({ kind, id, updated_ms, deleted, payload, device, rev }) => ({
      kind, id, updated_ms, deleted, payload, device, rev,
    }));
}

const server = http.createServer((req, res) => {
  const chunks = [];
  req.on('data', (c) => chunks.push(c));
  req.on('end', () => {
    if (cloud.offline) {
      res.writeHead(503, { 'Content-Type': 'text/plain' });
      res.end('offline');
      return;
    }
    const fn = (req.url || '').split('/').pop();
    const raw = Buffer.concat(chunks).toString('utf8');
    const body = raw ? JSON.parse(raw) : {};
    try {
      let out;
      if (fn === 'sync_time') out = String(nowMs());
      else if (fn === 'sync_pull') out = JSON.stringify(pull(body.p_owner, body.p_since, body.p_limit));
      else if (fn === 'sync_push2') out = JSON.stringify(push2(body.p_owner, body.p_items || []));
      else if (fn === 'sync_claim') {
        const n = nowMs();
        const k = `${body.p_owner}|${body.p_id}`;
        const lease = Math.min(Math.max(Number(body.p_lease_ms) || 0, 0), 3600000);
        const cur = cloud.claims.get(k);
        let holder = null;
        let until = 0;
        if (cur && cur.until > n && cur.holder !== body.p_device) {
          holder = cur.holder;
          until = cur.until;
        } else if (lease === 0) {
          cloud.claims.delete(k);
        } else {
          holder = body.p_device;
          until = n + lease;
          cloud.claims.set(k, { holder, until });
        }
        out = JSON.stringify({ holder, mine: holder === body.p_device, until_ms: until });
      } else {
        res.writeHead(404, { 'Content-Type': 'text/plain' });
        res.end('Could not find the function');
        return;
      }
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(out);
    } catch (e) {
      res.writeHead(e.status || 500, { 'Content-Type': 'text/plain' });
      res.end(e.message);
    }
  });
});

await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const { port } = server.address();
const rpcBase = `http://127.0.0.1:${port}`;

// Point the real 0.12 PC JS sync module at our local HTTP stand-in.
const files = new Map();
globalThis.window = {
  addEventListener() {},
  atlasHost: {
    read: async (n) => files.get(n) ?? null,
    write: async (n, t) => { files.set(n, t); return true; },
    info: async () => ({ version: '0.12.1-pc' }),
    fetch: async (url, opts) => {
      const fn = url.split('/').pop();
      try {
        const resp = await fetch(`${rpcBase}/${fn}`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: opts?.body || '{}',
        });
        return { ok: resp.ok, status: resp.status, text: await resp.text() };
      } catch (e) {
        return { ok: false, status: 0, text: String(e) };
      }
    },
  },
};

const store = await import('../renderer/store.js');
const sync = await import('../renderer/sync.js');
await store.load();
store.db.state.deviceId = 'pc-js';
const CODE = sync.newCode();
await sync.link(CODE);
await new Promise((r) => setTimeout(r, 0));

const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-two-device-'));
const dbPath = path.join(tmpDir, 'atlas.db');
const statePath = path.join(tmpDir, 'sync-state.json');
const mirrorPath = path.join(tmpDir, 'atlas-state.json');

async function phone(extraArgs) {
  const { stdout } = await execFileAsync(
    cliPath,
    ['--db', dbPath, '--state', statePath, '--url', rpcBase, '--code', CODE, '--device', 'phone-rust', ...extraArgs],
    { encoding: 'utf8' },
  );
  return stdout.trim() ? JSON.parse(stdout.trim()) : null;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

test('initial bidirectional sync between 0.12 PC JS and Rust SQLite phone core', async () => {
  const t = nowMs();
  // Phone adds a memory and a task in SQLite.
  await phone([
    '--put', 'memory', 'm-phone', JSON.stringify({ id: 'm-phone', text: 'From Rust phone', createdAt: t - 500 }),
    '--put', 'task', 't-phone', JSON.stringify({ id: 't-phone', title: 'Walk dog', updatedAt: t - 400 }),
    '--sync',
  ]);
  // PC adds a memory and a task in JS.
  store.db.state.memories.push({ id: 'm-pc', text: 'From JS PC', createdAt: t - 300 });
  store.db.state.tasks.push({ id: 't-pc', title: 'Read docs', updatedAt: t - 200 });

  const pcRes = await sync.runOnce();
  assert.match(pcRes, /^Synced/, pcRes);
  assert.equal(store.db.state.memories.find((m) => m.id === 'm-phone')?.text, 'From Rust phone');
  assert.equal(store.db.state.tasks.find((x) => x.id === 't-phone')?.title, 'Walk dog');

  const phoneRes = await phone(['--sync', '--dump']);
  assert.equal(phoneRes.sync.problem, null);
  assert.equal(phoneRes.state.memories.find((m) => m.id === 'm-pc')?.text, 'From JS PC');
  assert.equal(phoneRes.state.tasks.find((x) => x.id === 't-pc')?.title, 'Read docs');
  assert.ok(phoneRes.sync.devices['pc-js'], 'Rust phone sees PC presence');
  assert.ok(sync.status.others.find((d) => d.id === 'phone-rust'), 'JS PC sees Rust phone presence');
});

test('AT-08: disconnected edits on both sides converge with newest-edit-wins + valid mirror', async () => {
  // Both go offline: cloud returns 503.
  cloud.offline = true;

  // PC edits m-phone first (older) and deletes t-phone.
  const t1 = nowMs();
  store.db.state.memories.find((m) => m.id === 'm-phone').text = 'PC older edit';
  store.db.state.tasks = store.db.state.tasks.filter((x) => x.id !== 't-phone');
  await sync.runOnce();

  // Wait so the phone's conflicting edit carries a strictly newer timestamp.
  await sleep(25);
  const t2 = nowMs();
  await phone([
    '--put', 'memory', 'm-phone', JSON.stringify({ id: 'm-phone', text: 'Phone newer edit', createdAt: t2 }),
    '--put', 'task', 't-new-phone', JSON.stringify({ id: 't-new-phone', title: 'Offline phone task', updatedAt: t2 }),
    '--sync',
  ]);

  // PC adds a non-conflicting offline memory.
  store.db.state.memories.push({ id: 'm-new-pc', text: 'Offline PC memory', createdAt: t1 });
  await sync.runOnce();

  // Reconnect and run sync rounds until both devices converge.
  cloud.offline = false;
  await sync.runOnce();
  await phone(['--sync']);
  await sync.runOnce();
  const finalPhone = await phone(['--sync', '--mirror', mirrorPath, '--dump']);

  assert.equal(finalPhone.sync.problem, null);
  assert.equal(store.db.state.memories.find((m) => m.id === 'm-phone')?.text, 'Phone newer edit');
  assert.equal(finalPhone.state.memories.find((m) => m.id === 'm-phone')?.text, 'Phone newer edit');
  assert.equal(store.db.state.tasks.find((x) => x.id === 't-phone'), undefined, 'deleted on PC');
  assert.equal(finalPhone.state.tasks.find((x) => x.id === 't-phone'), undefined, 'deletion propagated to phone');
  assert.equal(store.db.state.tasks.find((x) => x.id === 't-new-phone')?.title, 'Offline phone task');
  assert.equal(finalPhone.state.memories.find((m) => m.id === 'm-new-pc')?.text, 'Offline PC memory');

  // Both devices end with exactly the same memories and tasks (every field, not just the ones checked above).
  const byId = (list) => Object.fromEntries((list || []).map((r) => [r.id, sync.canonical(r)]));
  assert.deepEqual(byId(finalPhone.state.memories), byId(store.db.state.memories), 'memories converge');
  assert.deepEqual(byId(finalPhone.state.tasks), byId(store.db.state.tasks), 'tasks converge');

  // Verify the Rust phone's legacy JSON mirror is valid and matches SQLite.
  const mirrored = JSON.parse(fs.readFileSync(mirrorPath, 'utf8'));
  assert.equal(mirrored.memories.find((m) => m.id === 'm-phone')?.text, 'Phone newer edit');
  assert.equal(mirrored.tasks.find((x) => x.id === 't-new-phone')?.title, 'Offline phone task');
  assert.equal(mirrored.tasks.find((x) => x.id === 't-phone'), undefined);
});

after(async () => {
  await sync.unlink();
  server.close();
  fs.rmSync(tmpDir, { recursive: true, force: true });
});
