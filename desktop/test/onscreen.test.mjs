// What counts as seen (renderer/onscreen.js): the rule by itself. In the real window: test/seen.e2e.js, on CI.
import { his } from './hisyes.mjs';
import test from 'node:test';
import assert from 'node:assert/strict';
import { reached, spokenBy } from '../renderer/onscreen.js';
import { Seen, saysAll } from '../renderer/yes.js';

/** A window [tall] high over a message, from [top] on. */
const window = (top, tall) => (a, b) => a >= top && b <= top + tall;
test('a request taller than the window counts once all of it was in view, in any order', () => {
  const s = new Seen(), at = (y) => s.add(500, 1000, 200, window(y, 300));
  assert.equal(at(0), false); assert.equal(at(700), false, 'its beginning and its end, not its middle'); assert.equal(at(250), false); assert.equal(at(450), true);
  assert.equal(new Seen().add(500, 200, 0, window(0, 300)), true, 'one that fits: at once'); assert.equal(new Seen().add(500, 1000, 800, window(800, 200)), true, 'only from where the question begins');
  assert.equal(new Seen().add(500, 0, 0, () => true), false, 'not drawn'); assert.equal(new Seen().add(500, 1000, 1000, () => false), false, 'its very end, at least');
});
test('drawn anew in another size, what was seen no longer counts', () => {
  const s = new Seen(); s.add(500, 1000, 0, window(0, 600)); assert.equal(s.add(400, 1200, 0, window(600, 600)), false); assert.equal(s.add(400, 1200, 0, window(0, 600)), true);
});
test('heard counts only when the voice said every word', () => {
  for (const t of ['Pay Bob 50 dollars', '**Waiting for your OK:** Send “hi”\nTo: bob@example.com']) assert.equal(saysAll(t), true, t);
  for (const t of ['Run ```rm```', 'Open https://a.example/x', 'Open www.example.com', 'See [this](https://a.example)']) assert.equal(saysAll(t), false, t);
  const m = { id: '1', text: 'Pay Bob?' }, live = { saidAll: false }; assert.equal(reached(m), false, 'nobody knows: no'); spokenBy(m, live); assert.equal(reached(m), false); live.saidAll = true; assert.equal(reached(m), true);
});
test('he read it while another app had the keyboard: the refusal says to click on Atlas first (V127-R6)', async () => {
  const aware = his(await import('../renderer/aware.js')), ref = aware.addAsk('Email Bob', async () => ({ out: 'sent' })); let away = true;
  const ask = () => { aware.finishReply(`Shall I? [${ref}]`, undefined, () => true, () => false, () => away); aware.heard('yes'); };
  const said = async () => { await aware.brief(); ask(); away = false; await aware.run({ name: 'answer_approval', args: { ref, yes: true } }); return aware.finishReply('Right.', undefined, () => true, () => false, () => false); };
  assert.match(await said(), /Click on Atlas first/, 'though Atlas has the keyboard again by now'); const plain = await said(); assert.match(plain, /read it to its end/); assert.doesNotMatch(plain, /Click on Atlas/);
});
