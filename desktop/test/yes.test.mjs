// Whose yes it is, and to what (renderer/yes.js): the cases the phone and Rust are held to as well, and that without Rust nothing is a yes.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import * as Y from '../renderer/yes.js';
import * as aware from '../renderer/aware.js';

const F = JSON.parse(fs.readFileSync(new URL('../../tools/yes-fixtures.json', import.meta.url), 'utf8')), real = globalThis.atlasRules, here = !!real;
const ways = { 'yes.judge': (a) => { const { yes, always, no, why } = Y.judge(a); return { yes, always, no, why }; }, 'yes.put': Y.put, 'yes.heard': Y.heard, 'yes.answers': (a) => Y.answers(a.can, a.waiting), 'yes.mayPassOn': Y.mayPassOn, 'yes.saysAll': (a) => Y.saysAll(a.text), 'yes.sure': (a) => Y.sure(a.trust), 'yes.reached': Y.reached };

test('the shared cases, asked as the app asks them', { skip: here ? false : 'needs Rust (Windows, after npm ci)' }, () => {
  let n = 0;
  for (const c of F.cases) { if (!ways[c.rule] || c.name.startsWith('nobody')) continue; n++; assert.deepEqual(ways[c.rule](c.args), c.out, c.name); }
  assert.ok(n > 30);
  for (const v of F.views) { if (v.steps.some((s) => s.id)) continue; const s = new Y.Seen(); for (const x of v.steps) assert.equal(s.add(x.w, x.h, v.from * x.h, (a, b) => !!x.span && a >= x.span[0] && b <= x.span[1]), x.all, `${v.name} ${JSON.stringify(x)}`); }
});
test('what the whole app makes of it: a yes needs his hand, all of the request, and nothing newer', { skip: here ? false : 'needs Rust' }, () => {
  aware.use({ bots: { jobs: () => [], approve: () => true } });
  const ref = aware.addAsk('Email Bob the invoice', async () => ({ out: 'sent' })), token = aware.listAsks()[0].token;
  const asked = async ({ hand = true, last = true, all = true, text = 'yes' } = {}) => { await aware.brief(); aware.finishReply(`Shall I? [${ref}]`, undefined, () => last, () => all); aware.heard(text, { hand }); return aware.consent().yes; };
  return asked().then(async (ok) => { assert.equal(ok, true); assert.equal(await asked({ hand: false }), false); assert.match(aware.consent().why, /their own hand/); assert.ok(token); });
});
test('when Rust is gone, breaks, or answers nonsense, nothing is a yes', async () => {
  const says = [() => { throw new Error('broken'); }, () => 'nonsense', () => 'null', () => '{}', () => '[]', () => '7', () => '"yes"'];
  const { execFileSync } = await import('node:child_process'), url = (f) => new URL(f, import.meta.url).href;
  const script = (made) => `globalThis.atlasRules = ${made}; const Y = await import(${JSON.stringify(url('../renderer/yes.js'))}), A = await import(${JSON.stringify(url('../renderer/aware.js'))});
    A.heard('yes'); const s = new Y.Seen();
    process.stdout.write(JSON.stringify([A.consent().yes, A.consent().always, Y.judge({ text: 'yes', hand: true, trust: 'typed' }).yes, Y.put({ told: ['a'], newest: true, reached: true }).can.length, Y.heard({ only: ['a'], now: { can: ['a'] } }).can.length,
      Y.answers(['a'], ['a']), Y.mayPassOn({ answer: 'fifty', text: 'fifty', trust: 'typed', hand: true }), Y.saysAll('hi'), Y.reached({ seen: true, saidAll: true, text: 'hi' }), s.add(10, 10, 0, () => true), Y.closing('Shall I?', [{ token: 't', ref: 'chat1', what: 'Email Bob' }], 't').told.length, Y.sure('typed')]));`;
  for (const made of ['{ ready: () => false }', 'undefined', ...says.map((f) => `{ ready: () => true, call: ${f} }`)]) {
    const out = JSON.parse(execFileSync(process.execPath, ['--no-warnings', '--input-type=module', '-e', script(made)], { encoding: 'utf8', windowsHide: true }));
    assert.deepEqual(out.map((x) => x || false).map((x) => (x === 0 ? false : x)), Array(12).fill(false), made);
  }
});
