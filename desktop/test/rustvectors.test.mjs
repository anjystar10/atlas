// The Rust core's sync crypto, opened by the PC's real code (renderer/sync.js): every payload in
// tools/rust-crypto-vectors.json (written by rust/crates/atlas-sync/tests/vectors.rs) must open to its plain text with
// the link code, and the owner hash must be the same. The other direction (Rust opens what the PC seals) is
// tools/sync-fixtures.json's fromPc, checked by the Rust test. Run: node --test test/rustvectors.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

globalThis.window = { atlasHost: { read: async () => null, write: async () => true } };
const sync = await import('../renderer/sync.js');
const fx = JSON.parse(readFileSync(new URL('../../tools/rust-crypto-vectors.json', import.meta.url), 'utf8'));

test('the PC opens every payload the Rust core sealed', async () => {
  assert.equal(await sync.owner(fx.code), fx.owner, 'the same owner hash');
  assert.ok(fx.cases.length >= 5);
  for (const c of fx.cases) assert.equal(await sync.decrypt(fx.code, c.payload), c.plain);
});

test('a payload sealed by the PC now opens with the same key the Rust vectors use', async () => {
  const p = await sync.encrypt(fx.code, fx.cases[0].plain);
  assert.equal(await sync.decrypt(fx.code, p), fx.cases[0].plain);
});

// The Rust sync knows a bots' conversation that 0.12.5's PC noted with an empty `links` (SY-R5, SY-R8). The same shared cases,
// worked out with this app's own canonical form, and the line in sync.js that does it here.
test("a conversation noted by 0.12.5 is known again, on the same cases as the Rust core", async () => {
  const { createHash } = await import('node:crypto');
  const fp = (o) => createHash('sha1').update(sync.canonical(o), 'utf8').digest('hex');
  const cases = JSON.parse(readFileSync(new URL('../../tools/sync-fixtures.json', import.meta.url), 'utf8')).threadNotes;
  assert.ok(cases.some((c) => c.same) && cases.some((c) => !c.same));
  for (const c of cases) {
    const t = JSON.parse(c.json);
    assert.equal(fp(t), c.fp, c.name);
    assert.equal(c.sent !== fp(t) && c.sent === fp({ ...t, links: null }), c.same, c.name);
  }
  assert.match(readFileSync(new URL('../renderer/sync.js', import.meta.url), 'utf8'), /sent\[k\] === await fp\(\{ \.\.\.byKey\[k\]\.json, links: null \}\)/);
});
