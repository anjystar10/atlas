// Speaking while the answer is still being written (R34): the shared cases both apps keep, and the promise behind them:
// however the words arrive, what is said is exactly what the finished answer sounds like, once, in order.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { settled, showable, Script, AGAIN, CLAUSE_AFTER, OPENER, OPENER_WAIT } from '../renderer/instep.js';
import { plainSpoken, plainReply } from '../renderer/plain.js';
import { strongPauses } from '../renderer/pauses.js';
import { sentences, timesLine, quietNote, fallbackNote, DANIEL_OFFER, DANIEL_DELETE } from '../renderer/speech.js';
import { noThinking, thinkerId, afterThinking } from '../renderer/thinking.js';
import { reader } from '../renderer/streamread.js';
import { maskSoFar, maskExact } from '../renderer/keyecho.js';
const F = JSON.parse(readFileSync(new URL('../../tools/voice-stream.json', import.meta.url), 'utf8'));

test('the shared cases (tools/voice-stream.json)', () => {
  assert.deepEqual([F.again, F.clauseAfter, F.opener, F.openerWaitMs], [AGAIN, CLAUSE_AFTER, OPENER, OPENER_WAIT]);
  for (const c of F.pauses) { const at = strongPauses(c.s); assert.deepEqual([0, ...at].map((a, i) => c.s.slice(a, at[i] ?? c.s.length).trim()), c.pieces, c.s); }
  assert.deepEqual([F.daniel.offer, F.daniel.delete], [DANIEL_OFFER, DANIEL_DELETE]); for (const c of F.daniel.quiet) assert.equal(quietNote(c.why, c.problem, c.some), c.line); for (const c of F.daniel.spoke) assert.equal(fallbackNote(c.problem), c.line);
  for (const c of F.thinking.ask) { assert.deepEqual(noThinking(c.base, c.model), c.add, c.base); assert.equal(thinkerId(c.base, c.model), c.id); }
  for (const c of F.thinking.inText) assert.equal(afterThinking(c.t), c.answer);
  for (const c of F.thinking.streams) { const text = []; let thought = false; const r = reader('openai', [], (t) => text.push(t), () => { thought = true; }); for (const x of c.chunks) r.part('data: ' + JSON.stringify(x) + '\n\n'); assert.deepEqual([text, thought, r.done().answer.choices[0].message.content], [c.text, c.thought, c.answer], c.about); }
  for (const c of F.times) assert.equal(timesLine(c.t), c.line);
  for (const c of F.split) assert.deepEqual(sentences(c.s), c.out); for (const c of F.said) assert.equal(plainSpoken(c.t), c.said);
  for (const c of F.settled) { const m = settled(c.raw, { clause: c.clause }).pop(); assert.equal(m ? m.text : '', c.say, c.raw); }
  for (const c of F.shown) assert.equal(showable(c.raw), c.show, c.raw);
  for (const c of F.keys) c.chunks.forEach((_, i) => assert.equal(maskSoFar(c.chunks.slice(0, i + 1).join(''), [c.key]), c.shown[i]));
  for (const c of F.scripts) {
    const s = new Script(); let last = null; const out = [];
    for (const [op, a] of c.ops) {
      if (op === 'take') { const p = s.take(220, 900); last = p || last; out.push(p ? p.text : null); }
      else if (op === 'restart') s.restart(a === 'all' ? s.taken : last ? last.from : 0);
      else if (op === 'end') out.push(s.end(a)); else s[op](a);
    }
    assert.deepEqual(out, c.out, c.about);
  }
});

let seed = 7; const rnd = (n) => { seed = (Math.imul(seed, 1103515245) + 12345) >>> 0; return (seed >>> 8) % n; };
const BITS = ['It is five. ', 'Dr. Obi paid $3.50, i.e. too much. ', '**Bold.** ', 'Really? ', 'Wait... ', '\n- one\n- two. Then\n', '\n\n# Head\n', 'See [a. b](https://x.com/a.b) now. ', 'https://a.com/c. ', '\n```js\nlet a = 1. \n```\n',
  '<think>Hm. So. </think>', '\n| A | B |\n|---|---|\n| c. d | e |\n', 'wait(a bit). ', '\nremember(text="x. y")\n', '(What I did: a. b) ', 'Logged it [3f2a9c1e-1111-4222-8333-444455556666]. ', 'x — y – z. ', 'Up 5 %! ', '“Yes.” ', '1. Wake. 2. Eat.\n', 'He said: go. ', '\\*no\\* ', 'e.g. this. '];
const bare = (t) => t.replace(/[\s.]+/g, ' ').trim();
test('however the words arrive, what is said is the finished answer: nothing twice, nothing dropped', () => {
  let early = 0, whole = 0;
  for (let n = 0; n < 1500; n++) {
    const raw = Array.from({ length: 1 + rnd(8) }, () => BITS[rnd(BITS.length)]).join('').trim(), s = new Script(); let said = '';
    const take = () => { for (let p; (p = s.take(220, 900));) said += (said ? ' ' : '') + p.text; };
    for (let i = 0; i < raw.length; i += 1 + rnd(9)) { s.feed(raw.slice(0, i)); take(); }
    if (said) early++;
    if (!s.end(plainReply(raw))) { s.restart(s.taken); assert.ok(s.end(plainReply(raw))); whole++; }
    take(); const want = plainSpoken(plainReply(raw));
    if (s.redo) assert.ok(bare(said).endsWith(bare(want)), raw);
    else assert.equal(bare(said), bare(want), JSON.stringify(raw));
  }
  assert.ok(early > 1000, `${early} started early`); assert.ok(whole < 15, `${whole} had to begin again`);
});
test('a key split anywhere is never shown, not even in part', () => {
  const key = 'zq9-Wk3Lm8Pt5Rv2Xy7Ab', raw = `Your key is ${key}, keep it safe.`;   // made up
  for (let a = 1; a < raw.length; a++) { const seen = maskSoFar(raw.slice(0, a), [`Bearer ${key}`]); for (let n = 4; n <= key.length; n++) assert.ok(!seen.includes(key.slice(0, n)), seen); }
  assert.equal(maskSoFar(raw, [key]), maskExact(raw, [key]));
});
