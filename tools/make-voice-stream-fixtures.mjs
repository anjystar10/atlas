// Writes tools/voice-stream.json: what both apps must agree on when an answer is spoken while it is still being written
// (desktop/renderer/instep.js, keyecho.js maskSoFar; the phone's Kotlin twins). Run it after changing a rule, then read
// the difference: every expected answer in it was read by a person, not just made by the code.
import { writeFileSync } from 'node:fs';
globalThis.window = { atlasHost: {} };
const { settled, showable, Script, AGAIN, CLAUSE_AFTER, CLAUSE_LEAST } = await import('../desktop/renderer/instep.js');
const { maskSoFar } = await import('../desktop/renderer/keyecho.js');

const long = 'Your first meeting tomorrow is with the design team at nine, and it runs until about half past ten because they want to go through every page';
const texts = [
  ['Hello the'], ['It is five.'], ['It is five. '], ['It is five. The next'], ['It costs $3.5'], ['It costs $3. '], ['Dr. Obi called. He'], ['Ask J. Cole. Then'],
  ['Done!) Next'], ['“It works.” She'], ['**Done.** Next'], ['First line\nSecond'], ['# Plan\n- One thing\n- Two'], ['1. Wake up. 2'], ['1. Wake up\n2. Eat'],
  ['Wait... what is it'], ['Shall I send it? It is'], ['It is ready. Shall I send it? I can'], ['See https://a.com/x. Then'], ['See [the page. Now](https://a.com) for'], ['See [this](https://a.com). Then'],
  ['Here: ```js\nlet a = 1. \n'], ['Here you go.\n```js\nlet a = 1;\n```\nThat is all. And'], ['<think>He wants. The'], ['<think>He wants.</think>It is five. And'],
  ['remember(text="x. y'], ['wait(just a sec). Then'], ['Up 5% today. More'], ['| Name | Age |\n|---|---|\n| Bo | 5 |\n'], ['(What I did: a. b'], ['Yes, it is. No'], [long], [long, true], [long.slice(0, 100), true], ['Shall I, ' + long, true],
];
const shown = ['Hello the', 'Logged it [3f2a', 'Logged it [3f2a9c1e-1111-4222-8333-444455556666] now', 'a <|im', 'a < b', '<think>hm', '<think>hm</think>Hi', 'Hi (What I d', 'Hi (Wha', 'Hi (Whatever', 'Hi\nset_reminder(ti', 'Hi\n```json\n{"na', 'Hi\n```js\nlet a = 1;', 'Hi\n```', 'Take #12'];
// [op, text] in order; "heard": how much of the piece handed over was really said when the AI dropped out (all, or none)
const scripts = [
  { about: 'a plain answer', ops: [['feed', 'It is five. The'], ['take'], ['feed', 'It is five. The shop is open. '], ['end', 'It is five. The shop is open.'], ['take']] },
  { about: 'words before a tool call, then the answer', ops: [['feed', 'Let me check. '], ['take'], ['close', 'Let me check.'], ['feed', 'It is sunny. And'], ['take'], ['end', 'It is sunny. And warm.'], ['take']] },
  { about: 'the answer opens with the words already said before the tool', ops: [['feed', 'Let me check. '], ['take'], ['close', 'Let me check.'], ['feed', 'Let me check. It'], ['take'], ['end', 'Let me check. It is sunny.'], ['take']] },
  { about: 'a question before a tool call is not said', ops: [['close', 'I can look. Shall I?'], ['end', 'It is sunny.'], ['take']] },
  { about: 'the AI drops out and says the same again', ops: [['feed', 'It is five. The'], ['take'], ['restart', 'all'], ['feed', 'It is'], ['take'], ['end', 'It is five. The shop is open.'], ['take']] },
  { about: 'the AI drops out and another says it differently', ops: [['feed', 'It is five. The'], ['take'], ['restart', 'all'], ['feed', 'Five o’clock. The'], ['take'], ['end', 'Five o’clock. The shop is open.'], ['take']] },
  { about: 'the AI drops out before any of it was heard', ops: [['feed', 'It is five. The'], ['take'], ['restart', 'none'], ['end', 'Five o’clock.'], ['take']] },
  { about: 'the finished answer is not what was being said', ops: [['feed', 'It is five. The'], ['take'], ['end', 'It is six.'], ['restart', 'all'], ['end', 'It is six.'], ['take']] },
  { about: 'what his yes would allow comes whole, at the end', ops: [['feed', 'I wrote to Bob. '], ['take'], ['end', 'I wrote to Bob.\n\n**Waiting for your OK:** Send “hi” to Bob'], ['take']] },
];
const run = (ops) => {
  const s = new Script(); let last = null; const out = [];
  for (const [op, a] of ops) {
    if (op === 'take') { const p = s.take(220, 900); last = p || last; out.push(p ? p.text : null); }
    else if (op === 'restart') s.restart(a === 'all' ? s.taken : last ? last.from : 0);
    else if (op === 'end') out.push(s.end(a)); else s[op](a);
  }
  return out;
};
const key = 'sk-test-ABCDEFGH12345678';   // made up
const keys = [
  { chunks: ['Your key is sk-te', 'st-ABCDEFGH12', '345678, keep it. '] }, { chunks: ['Your key is sk-te', 'a time'] }, { chunks: ['SK-TEST-abcdefgh1234', '5678'] }, { chunks: ['no key here. '] },
].map(({ chunks }) => ({ key, chunks, shown: chunks.map((_, i) => maskSoFar(chunks.slice(0, i + 1).join(''), [key])) }));

writeFileSync(new URL('./voice-stream.json', import.meta.url), JSON.stringify({
  about: 'Speaking while the answer is being written. settled: raw (so far) -> what may already be said. shown: raw -> what may already be on screen. scripts: Script ops; each take gives the next piece (or null), each end says whether it continued what was said. keys: a key split over chunks -> the text after each chunk.',
  again: AGAIN, clauseAfter: CLAUSE_AFTER, clauseLeast: CLAUSE_LEAST,
  settled: texts.map(([raw, clause = false]) => { const m = settled(raw, { clause }).pop(); return { raw, clause, say: m ? m.text : '' }; }),
  shown: shown.map((raw) => ({ raw, show: showable(raw) })),
  scripts: scripts.map((s) => ({ ...s, out: run(s.ops) })), keys,
}, null, 1) + '\n');
