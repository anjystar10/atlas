// Speaking while the answer is still being written (R34): the shared cases both apps keep, and the promise behind them:
// however the words arrive, what is said is exactly what the finished answer sounds like, once, in order.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { settled, showable, seenEarly, beforeTool, Script, AGAIN, CLAUSE_AFTER, OPENER, OPENER_WAIT } from '../renderer/instep.js';
import { plainSpoken, plainReply } from '../renderer/plain.js';
import { asksAction, changes, neutralStart, planOnly, TOOL_LINE, lostWarning } from '../renderer/asks.js';
import { claims } from '../renderer/claims.js';
import { strongPauses } from '../renderer/pauses.js';
import { sentences, chunks, manner, timesLine, quietNote, fallbackNote, DANIEL_OFFER, DANIEL_DELETE } from '../renderer/speech.js';
import { noThinking, thinkerId, afterThinking, refusesQuick, afterMiss, mustThink, thinker, afterAnswer, wordsReady } from '../renderer/thinking.js';
import { reader } from '../renderer/streamread.js';
import { maskSoFar, maskExact } from '../renderer/keyecho.js';
const F = JSON.parse(readFileSync(new URL('../../tools/voice-stream.json', import.meta.url), 'utf8'));

test('the shared cases (tools/voice-stream.json)', () => {
  assert.deepEqual([F.again, F.clauseAfter, F.opener, F.openerWaitMs], [AGAIN, CLAUSE_AFTER, OPENER, OPENER_WAIT]);
  for (const c of F.pauses) { const at = strongPauses(c.s); assert.deepEqual([0, ...at].map((a, i) => c.s.slice(a, at[i] ?? c.s.length).trim()), c.pieces, c.s); }
  assert.deepEqual([F.daniel.offer, F.daniel.delete], [DANIEL_OFFER, DANIEL_DELETE]); for (const c of F.daniel.quiet) assert.equal(quietNote(c.why, c.problem, c.some), c.line); for (const c of F.daniel.spoke) assert.equal(fallbackNote(c.problem), c.line);
  for (const c of F.thinking.ask) { assert.deepEqual(noThinking(c.base, c.model), c.add, c.base); assert.equal(thinkerId(c.base, c.model), c.id); }
  const T = F.thinking; for (const c of T.refuses) assert.equal(refusesQuick(c.message), c.named); for (const c of T.thinkers) assert.equal(thinker(c.model), c.thinks);
  for (const c of T.misses) { let was = null; for (const named of c.list) was = afterMiss(was, named, c.now); assert.deepEqual([was, mustThink(was, 2000), mustThink(was, c.now + 24 * 3600_000)], [c.is, c.mustThink, c.aDayLater]); }
  for (const c of T.forms) assert.deepEqual(c.marks.reduce((was, x) => afterAnswer(was, x), null), c.is); for (const c of T.ready) assert.equal(wordsReady(c.was, c.model, c.text, c.apart), c.ready, JSON.stringify(c));
  assert.equal(manner(false), F.manner); for (const c of F.chunks) assert.deepEqual(chunks(c.t, c.limit, c.rest), c.out);
  for (const c of F.thinking.inText) assert.equal(afterThinking(c.t), c.answer);
  for (const c of F.thinking.streams) { const text = []; let thought = false; const r = reader('openai', [], (t) => text.push(t), () => { thought = true; }, 0); for (const x of c.chunks) r.part('data: ' + JSON.stringify(x) + '\n\n'); assert.deepEqual([text, thought, r.done().answer.choices[0].message.content], [c.text, c.thought, c.answer], c.about); }
  for (const c of F.times) assert.equal(timesLine(c.t), c.line);
  for (const c of F.split) assert.deepEqual(sentences(c.s), c.out); for (const c of F.said) assert.equal(plainSpoken(c.t), c.said);
  for (const c of F.settled) { const m = settled(c.raw).pop(); assert.equal(m ? m.text : '', c.say, c.raw); }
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
const BITS = ['It is five. ', 'Dr. Obi wants $3.50, i.e. too much. ', '**Bold.** ', 'Really? ', 'Wait... ', '\n- one\n- two. Then\n', '\n\n# Head\n', 'See [a. b](https://x.com/a.b) now. ', 'https://a.com/c. ', '\n```js\nlet a = 1. \n```\n',
  '<think>Hm. So. </think>', '\n| A | B |\n|---|---|\n| c. d | e |\n', 'wait(a bit). ', '\nremember(text="x. y")\n', '(What I did: a. b) ', 'Logged it [3f2a9c1e-1111-4222-8333-444455556666]. ', 'x — y – z. ', 'Up 5 %! ', '“Yes.” ', '1. Wake. 2. Eat.\n', 'He said: go. ', '\\*no\\* ', 'e.g. this. '];
const bare = (t) => t.replace(/[\s.]+/g, ' ').trim();
test('a sentence that says something was done or found is told from an ordinary one (R34-R13)', () => {
  for (const s of F.claims.done) assert.ok(claims(s), `not seen: ${s}`); for (const s of F.claims.fine) assert.ok(!claims(s), `held back: ${s}`);
  for (const c of F.claims.listed) assert.deepEqual([claims(c.s), claims(c.s, true)], [c.bare, c.listed], c.s);
  for (const c of F.claims.seen) assert.equal(seenEarly(c.raw), c.show, c.raw); for (const c of F.claims.beforeTool) assert.equal(beforeTool(c.t), c.left);
});
test('what he asked decides whether anything may be said early: an action or not (R34-R16)', () => {
  const A = F.asks; for (const s of A.action) assert.ok(asksAction(s), `an action: ${s}`); for (const s of A.none) assert.ok(!asksAction(s), `not an action: ${s}`);
  for (const c of A.after) assert.equal(asksAction(c.text, c.before), c.action, c.text); for (const c of A.starts) assert.equal(neutralStart(c.t), c.early, c.t); for (const c of A.plans) assert.equal(planOnly(c.t), c.say, c.t); for (const c of A.tools) assert.equal(changes(c.name), c.changes, c.name);
});
test('a request behind a question, or in his way of talking, is a request; a price, the news, a sum and the best of something are questions (R34-R19)', () => {
  for (const s of ['can the trade be closed', 'could the order be cancelled', 'im done with this trade', 'when it hits 21500 sell', 'is it possible to send bob the money', 'why is it still open close it', 'im late text bob', 'write a message to bob', 'say yes to bob']) assert.ok(asksAction(s), s);
  for (const [b, s] of [['Buy one NQ', 'one more?'], ['Buy one NQ', 'es?'], ['Send Bob the report.', 'tunde?']]) assert.ok(asksAction(s, b), `${s} after ${b}`);
  for (const s of ['gold price', 'nq price', 'news', '15% of 240', 'best pizza in lagos', 'how do I close it', 'did I buy one', 'should I sell it']) assert.ok(!asksAction(s), s);
});
test('of a plan before a tool call only the part before the first comma, dash or "and" is said (R34-R20)', () => {
  for (const [t, say] of [["I'll send it now — Bob has it.", "I'll send it now."], ["I'll close it, and that locks in two hundred pounds.", "I'll close it."], ["I'll need a minute, the order is working.", "I'll need a minute."], ["I'll check the Log and Bob has it.", "I'll check the Log."], ["I'll send it now.", "I'll send it now."], ['On it, sir.', 'On it, sir.']]) assert.equal(planOnly(t), say);
});
test('a warning about deleting or money that stood before a tool call is not lost, a claim there is (R34-R21)', () => {
  assert.match(lostWarning('This will delete all forty files.', '', 'The files are gone.'), /This will delete all forty files\./); assert.match(lostWarning('This will cost you $40 in fees.', '', 'Done.'), /\$40/);
  for (const [w, r] of [["I've deleted them.", 'No.'], ['Order filled at 21,400.', 'It was refused.'], ['It looks sunny.', 'Yes.'], ['This will delete all forty files.', 'This will delete all forty files. Shall I?']]) assert.equal(lostWarning(w, '', r), '', w);
  assert.equal(TOOL_LINE, F.asks.toolLine); assert.match(TOOL_LINE, /before a tool call/);
  for (const c of F.asks.warnings) assert.equal(lostWarning(c.wrote, c.said, c.reply), c.add, c.wrote);
});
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
  assert.ok(early > 950, `${early} started early`); assert.ok(whole < 15, `${whole} had to begin again`);
});
test('nor one that ends as it begins, in any capitals, or one that is the start of another (R34-R1)', () => {
  const abc = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz23456789'; const some = (n) => Array.from({ length: n }, () => abc[rnd(abc.length)]).join('');
  for (let n = 0; n < 400; n++) {
    const c = some(1), body = some(20 + rnd(20)), key = n % 3 === 0 ? c + body + c : n % 3 === 1 ? c.toLowerCase() + body + c.toUpperCase() : body + body.slice(0, 3), longer = key + some(8), raw = `It is ${n % 2 ? key : longer}, so. It is ${key}`;
    for (let a = 1; a <= raw.length; a++) { const seen = maskSoFar(raw.slice(0, a), [key, longer]).toLowerCase(); for (const k of [key, longer]) for (let at = 0; at + 6 <= k.length; at++) assert.ok(!seen.includes(k.slice(at, at + 6).toLowerCase()), `${key}: ${seen}`); }
    assert.equal(maskSoFar(raw + '. ', [key, longer]), maskExact(raw + '. ', [key, longer]));
  }
});
test('a key split anywhere is never shown, not even in part', () => {
  const key = 'zq9-Wk3Lm8Pt5Rv2Xy7Ab', raw = `Your key is ${key}, keep it safe.`;   // made up
  for (let a = 1; a < raw.length; a++) { const seen = maskSoFar(raw.slice(0, a), [`Bearer ${key}`]); for (let n = 4; n <= key.length; n++) assert.ok(!seen.includes(key.slice(0, n)), seen); }
  assert.equal(maskSoFar(raw, [key]), maskExact(raw, [key]));
});
