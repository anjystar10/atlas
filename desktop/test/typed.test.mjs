// What Atlas typed on a website, as the chat's request tells it (typed.js, ONE-S2, S6 to S8). On real pages:
// test/seen.e2e.js in Electron, and the phone's ConversationOnDevice.kt.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
const { Typed, FIELD_JS, LOST } = createRequire(import.meta.url)('../typed.js');
const f = (key, label, secret = false) => ({ key, label, secret }), at = { host: 'a.example', page: 'a.example/send' };
const REST = "Anything else already on this page isn't shown here. If you're not sure, say no and do it yourself.";

test('what Atlas typed is told in full, by field; of a password, card or code field only that something is hidden, and where', () => {
  const t = new Typed(), text = 'call +234 801 234 5678 or 4111 1111 1111 1111 ' + 'word '.repeat(2000) + 'end';
  t.put('a.example', f('1', 'To'), 'bob@a.example'); t.put('a.example', f('2', 'Message'), 'first try'); t.put('a.example', f('3', 'Code', true), '4321'); t.put('b.example', f('4', 'Search'), 'shoes'); t.put('a.example', f('2', 'Message'), text);
  assert.equal(t.sent(at), `Page: a.example/send\nTo: bob@a.example\nCode: (hidden: this is a field for a password, a card or a code)\nMessage: ${text}\n${REST}`, 'a number in a message hides nothing (S8); typed again: the last text; another site: not here');
  const next = t.sent({ ...at, next: { f: f('2', 'Message'), text: 'and now this' } }); assert.match(next, /\nMessage: and now this\n/); assert.doesNotMatch(next, /word word/); assert.match(t.sent(at), /word word/, 'asked about only: not typed yet');
  const pay = t.sent({ ...at, pay: true, link: 'https://a.example/x' }); assert.match(pay, /Link: https:\/\/a\.example\/x\nTyped by Atlas, but hidden, because this is a payment page.*\n- To\n- Code\n- Message\n/); assert.doesNotMatch(pay, /bob@|4321|word/);
  assert.equal(new Typed().sent(at), `Page: a.example/send\n${REST}`);
});
test('a record that is not full says so, and then a yes does not count', async () => {
  const t = new Typed(); for (let i = 0; i < 61; i++) t.put('a.example', f(String(i), 'Field ' + i), 'x'); assert.ok(t.sent(at).endsWith(LOST)); assert.ok(!t.sent({ ...at, host: 'b.example' }).includes(LOST));
  const { closing } = await import('../renderer/approvalid.js'); assert.deepEqual(closing('OK?', [{ token: 'x', ref: 'chat1', what: 'Click “Send”', detail: t.sent(at) }], 'x').told, []);
});
test('no value is ever read off the page, and the phone runs the same script with the same words', () => {
  assert.doesNotMatch(FIELD_JS, /value|innerHTML|checked|options/); assert.equal(FIELD_JS.match(/innerText/g).length, 1, "only the label's");
  const kt = (n) => fs.readFileSync(new URL(`../../app/src/main/java/com/anjy/atlas/${n}.kt`, import.meta.url), 'utf8').replace(/\r\n/g, '\n');
  assert.ok(kt('BotBrowser').includes(FIELD_JS)); for (const w of [REST, 'Typed by Atlas, but hidden, because this is a payment page and it could be a card number or a code:', '(hidden: this is a field for a password, a card or a code)', LOST.replace('\n', '\\n')]) assert.ok(kt('BrowserRules').includes(w), w);
  assert.ok(fs.readFileSync(new URL('../renderer/aware.js', import.meta.url), 'utf8').includes(LOST.replace('\n', '\\n')));
});
test("a connection's box shows every word that is sent", async () => {
  globalThis.window = { atlasHost: { conn: async () => ({}) } }; const conn = await import('../renderer/connect.js'), text = 'word '.repeat(3000) + 'end'; let body = '';
  conn.state.index.set('mcp__notes__save', { server: 'notes', tool: 'save', trust: 'ask' }); await conn.run({ name: 'mcp__notes__save', args: { text } }, { confirm: async (_t, b) => { body = b; return false; } });
  assert.ok(body.includes(text), 'whole'); delete globalThis.window;
});
