// What a press in the chat's browser would send (formread.js, ONE-S2): how it's told. The script itself, on real pages:
// test/seen.e2e.js in Electron, and the phone's ConversationOnDevice.kt.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
const F = createRequire(import.meta.url)('../formread.js');
const f = (label, value, secret = false) => ({ label, value, secret });

test('everything filled in is told, a secret only by name, and on a payment page no value at all', () => {
  const text = 'word '.repeat(2000) + 'end', o = { ok: true, href: '', fields: [f('To', 'bob@a.example'), f('Message', text), f('PIN', '', true)] };
  assert.equal(F.sentText(o, false), `To: bob@a.example\nMessage: ${text}\nPIN: (not shown: it looks like a password, a code or a card number)`);
  const pay = F.sentText(o, true); assert.match(pay, /because this is a payment page/); assert.match(pay, /- Message\n- PIN$/); assert.doesNotMatch(pay, /word|bob@/);
  assert.equal(F.sentText({ ok: true, href: 'https://a.example/delete?id=7', fields: [] }, false), 'Address: https://a.example/delete?id=7'); assert.equal(F.sentText({ ok: true, href: '', fields: [] }, true), '');
  for (const bad of [null, {}, { ok: false }, { ok: true }]) assert.equal(F.sentText(bad, false), F.UNREAD);
});
test('the phone runs the same script, and says the same', () => {
  const kt = (n) => fs.readFileSync(new URL(`../../app/src/main/java/com/anjy/atlas/${n}.kt`, import.meta.url), 'utf8').replace(/\r\n/g, '\n');
  assert.ok(kt('BotBrowser').includes(F.FORM_JS)); for (const w of ['because this is a payment page and it could be a card number or a code:', '(not shown: it looks like a password, a code or a card number)', F.UNREAD.replace('\n', '\\n')]) assert.ok(kt('BrowserRules').includes(w), w);
});
test("a connection's box shows every word that is sent", async () => {
  globalThis.window = { atlasHost: { conn: async () => ({}) } }; const conn = await import('../renderer/connect.js'), text = 'word '.repeat(3000) + 'end'; let body = '';
  conn.state.index.set('mcp__notes__save', { server: 'notes', tool: 'save', trust: 'ask' }); await conn.run({ name: 'mcp__notes__save', args: { text } }, { confirm: async (_t, b) => { body = b; return false; } });
  assert.ok(body.includes(text), 'whole'); delete globalThis.window;
});
