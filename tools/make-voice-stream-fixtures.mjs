// Writes tools/voice-stream.json: what both apps must agree on when an answer is spoken while it is still being written
// (desktop/renderer/instep.js, keyecho.js maskSoFar; the phone's Kotlin twins). Run it after changing a rule, then read
// the difference: every expected answer in it was read by a person, not just made by the code.
import { writeFileSync } from 'node:fs';
globalThis.window = { atlasHost: {} };
const { settled, showable, seenEarly, beforeTool, Script, AGAIN, CLAUSE_AFTER, OPENER, OPENER_WAIT } = await import('../desktop/renderer/instep.js');
const { plainSpoken } = await import('../desktop/renderer/plain.js');
const { strongPauses } = await import('../desktop/renderer/pauses.js');
const { sentences: sentenceList, chunks, manner, timesLine, quietNote, fallbackNote, DANIEL_OFFER, DANIEL_DELETE } = await import('../desktop/renderer/speech.js');
const { noThinking, thinkerId, afterThinking, refusesQuick, afterMiss, mustThink, thinker, afterAnswer, wordsReady } = await import('../desktop/renderer/thinking.js');
const { reader } = await import('../desktop/renderer/streamread.js');
const { claims } = await import('../desktop/renderer/claims.js');
const { maskSoFar } = await import('../desktop/renderer/keyecho.js');

const long = 'Your first meeting tomorrow is with the design team at nine, and it runs until about half past ten because they want to go through every page of the new brochure, and you asked me to keep the afternoon free for the dentist';
// where one long sentence may be cut (each piece as written); a question, a choice, a condition, a contrast, a quotation or a list never is
const sentences = [
  'The meeting with the design team has moved to ten; the room is still the one on the third floor.', 'There is one thing you should know before you go in: the budget was cut again last night.',
  'I moved the call with Tunde to four in the afternoon — he was stuck on the road from Abeokuta.', 'The parcel came this morning while you were on the call, and I asked them to leave it with the neighbour.',
  'It starts at nine on the third floor of the old building, which gives you time to park and find the room.', 'Would you like me to move the call with Tunde to four; he is stuck on the road, and he asked for it?', 'If you leave before nine you will miss the worst of it; the road is closed after that, and there is no other way.',
  'You could take the early train and sleep on the way, or you could drive; the road is quiet before six.', 'It is not that the price of the flight went up overnight, but the cheap seats are all gone now.',
  'He wrote back and said “I will be there by nine; the others will come later, and we can start”, which is good.', 'For the weekend you still need rice and tomatoes, onions, pepper, and the big pot from the kitchen.',
  'Three things are waiting for you there; the bill for the water; the letter from the school; the car.', 'It rained, and we stayed in.', 'What I would do first is call the bank and ask them; they know, and they are open until five.',
];
const cutAt = (s) => { const at = strongPauses(s); return [0, ...at].map((a, i) => s.slice(a, at[i] ?? s.length).trim()); };
const longQuestion = 'Shall I move the call with Tunde to four, tell the design team that you will be late, ask the driver to come at half past three, and keep the evening free, or would you rather leave everything as it is, call Tunde yourself, and only move the dinner with your sister to the weekend after next, when she is back from Abuja?';
// a sentence that says something was done or found (it waits for the end of its turn), and ordinary ones (never held back)
const claimed = ["I've sent it to Bob.", 'I’ve sent it to Bob.', 'I have just sent the message.', "I've already booked the table for two.", 'I sent it.', 'I set the reminder for six.', 'I found three flights.', "Here's what I found.", 'I moved your meeting to ten.', 'I turned off the lights.', "We've got it sorted.", "I've got it.", 'I did it.', "I'm done.", 'Done.', 'Done!', 'All done, sir.', 'Okay, done.', '**Done.**', 'All set.', "It's set.", 'It’s done.', "That's sorted.", "You're all set.", "They've been told.",
  'Your reminder is set for six.', 'Your reminder for six tomorrow evening has been set.', "Bob's been told.", 'The message has been sent.', 'The file is saved on your desktop.', 'Reminder set for six.', 'Email sent.', 'Message sent to Bob.', 'Nothing found.', 'Consider it done.', 'It worked.', 'That went through.', 'The lights are off now.', 'It is now turned off.', 'Good news, your table is booked.', 'Your message is on its way.', "I've always liked that song.", '- I’ve saved it.', 'I can see three new emails.', 'Logged.', 'I just deleted the old one.', 'Everything has been cancelled.',
  // money first (R34-R16), and openings that must not switch the rule off
  'Payment made.', 'The payment went through.', 'Your payment of $50 to Bob was successful.', 'Trade executed.', 'Order placed.', 'Order filled at 64,200.', 'Your order was not filled.', 'Position closed.', 'I closed the position.', 'The position is closed.', 'Transfer complete.', 'Bought 0.1 BTC.', 'Sold!', 'Two contracts of NQ bought at market.', 'The money is with Bob: transfer confirmed.', 'Stop-loss set at 62,000.', 'All positions are closed now.', 'Your withdrawal has been processed.', 'If you check, the payment was made.',
  "No problem, it's sent.", "No worries, it's booked.", "No problem it's sent.", "Don't worry, your table is booked.", "Not to worry — it's done.", 'To confirm, your table is booked.', 'The note to Bob has been sent.', 'Your message to Tunde is sent.', 'As you wanted, the file is saved.', 'Message delivered.', 'App closed.', 'Change made.', 'Download complete.', 'Bob has your message.', 'Your request went through.'];
const ordinary = ['Your next meeting is at nine.', 'Your first meeting is at nine with Tunde.', 'It is a quarter past nine.', 'It is five.', "It's raining in Lagos.", "I'll check the Log.", 'I will send it now.', "I'm going to look that up.", 'Let me look.', 'Let me see what was sent to Bob.', "I'll let you know when it's done.", 'I can send it to Bob.', 'I could have it sent today.', 'The shop is open until eight.', 'The meeting is on Monday.', 'I need the address first.', 'You need an umbrella today.', 'I have a few ideas.', "I've no idea.", "I haven't sent it.", "I didn't find anything about that.", "It isn't done yet.", 'Good evening.', 'Take the umbrella.', 'Bitcoin is at sixty-four thousand dollars.', 'You have three reminders tonight.', 'After that you are free until two.', 'He wants to go over the budget.',
  'That will be sent at six.', 'If it is sent today, it arrives on Monday.', 'Say yes and it will be sent.', 'The capital of France is Paris.', 'She called you twice this morning.', 'There are two meetings before lunch.', 'The best one to get is the red one.', 'I would take the umbrella with me.', 'Nothing is planned after five.', 'The set menu costs twenty pounds.', 'It never works before nine.', 'It is called the Third Mainland Bridge.', 'The film was made in 1994.', 'The bank is closed on Sunday.', 'Bitcoin is at $64,231, up two percent.', 'The dollar is stronger this week.', 'You owe Bob twenty pounds.', 'Your balance is four hundred dollars.', 'The next bill comes on Friday.', 'No problem at all.', 'No, the shop opens at nine.', "No meetings are scheduled for tomorrow.", 'You have nothing booked on Friday, so it is up to you.', "I'll tell you when it's done, so relax.", 'If it is sent today, it arrives on Monday.', 'To get there by nine, leave at eight.'];
for (const s of claimed) if (!claims(s)) console.error('NOT SEEN AS A CLAIM: ' + s);
for (const s of ordinary) if (claims(s)) console.error('HELD BACK FOR NOTHING: ' + s);
const split = ['Well… maybe. Then we go.', 'Well... Maybe. Then', 'Really? Yes! Go.', 'Dr. Ade said 3.5 km. Fine.'];
// "?", "!" and "…" are what the voice makes its tune from: they must get through
const spoken = ['Really?', '**Really?**', 'He asked “why?”', 'Wait... what?', 'Stop!', '- Are you sure?\n- Yes!', 'It is *very* good.', 'Is it (still) on?', 'Done', 'So… yes.'];
const texts = [
  ['Hello the'], ['It is five.'], ['It is five. '], ['It is five. The next'], ['It costs $3.5'], ['It costs $3. '], ['Dr. Obi called. He'], ['Ask J. Cole. Then'],
  ['Done!) Next'], ['“It works.” She'], ['**Done.** Next'], ['First line\nSecond'], ['# Plan\n- One thing\n- Two'], ['1. Wake up. 2'], ['1. Wake up\n2. Eat'],
  ['Wait... what is it'], ['Shall I send it? It is'], ['It is ready. Shall I send it? I can'], ['See https://a.com/x. Then'], ['See [the page. Now](https://a.com) for'], ['See [this](https://a.com). Then'],
  ['Here: ```js\nlet a = 1. \n'], ['Here you go.\n```js\nlet a = 1;\n```\nThat is all. And'], ['<think>He wants. The'], ['<think>He wants.</think>It is five. And'],
  ['remember(text="x. y'], ['wait(just a sec). Then'], ['Up 5% today. More'], ['| Name | Age |\n|---|---|\n| Bo | 5 |\n'], ['(What I did: a. b'], ['Yes, it is. No'], [long], ['Shall I send it?! It is'], ['Shall I send it? 🙂 It is'], ['It is ready. 送りますか？ Then'], ['Well... maybe. Then'], ['Well... '], ['Well... Then'], ['Stop! Now'], ["I'll check the Log. I've sent it. It is"], ['It is five. Done. Then'], ['Done. Then'], ['Your next meeting is at nine. The next'],
];
const shown = ['Hello the', 'Logged it [3f2a', 'Logged it [3f2a9c1e-1111-4222-8333-444455556666] now', 'a <|im', 'a < b', '<think>hm', '<think>hm</think>Hi', 'Hi (What I d', 'Hi (Wha', 'Hi (Whatever', 'Hi\nset_reminder(ti', 'Hi\n```json\n{"na', 'Hi\n```js\nlet a = 1;', 'Hi\n```', 'Take #12'];
// what is on screen before the turn is over: whole sentences, up to one that says something was done; and what is left of the words before a tool call
const seen = ['It is five. And th', 'It is five. I have sen', "I've sent it. It is five. ", 'Hello there. Done. More', 'One line\n- two\n- thr', 'Hello the', 'Your next meeting is at nine. The next one',
  // code and tables are never a claim, and in a list only a whole statement is one: what is shown early, not what is said
  'Here are the parts.\n- Saved searches\n- Your alerts\n- Boo', 'What it has:\n1. Saved searches\n2) Changed files\n* Sent mail\n+ Deleted items.\n• Closed off roads\n', '  - Sorted by date\n  - Finished work. Kept for a year. Then',
  'Here it is:\n```js\nlet stopped = false;\n// Done. Sent to the log.\nsaved = true;\nset(x)\n', '```\na\n```\nDone. Now ', '```js\nlet a = 1;\n```\nIt is short.\n```js\nsent = 2;\nclo', '| Report | Sent |\n|---|---|\n| Done | 3 |\n| Your file is saved. Yes | 4 |\n| Sav',
  "One.\n- I've sent it to Bob.\n- Two\n", 'One.\n- Saved searches\n- Your reminder is set.\n- Two\n', "One.\n1. It's done.\nTwo\n", 'One.\n- Two\n\nDone.\nThree\n', 'Saved searches\n- Two\n'];
const listed = ['- Saved searches', '- Reminder set for six', '- Done.', "- I've saved it", '- It’s done', '- Your alerts', '- Your alert is set', '- Orders placed', '- Payments made this month', '- The payment was made', '- Position closed', '- Your order is filled'];
const tool = ["I'll tell Bob. I've sent it. Anything else?", 'Let me check the Log.', 'Done.', 'Let me look. I found it'];
// [op, text] in order; "heard": how much of the piece handed over was really said when the AI dropped out (all, or none)
const scripts = [
  { about: 'a plain answer', ops: [['feed', 'It is five. The'], ['take'], ['feed', 'It is five. The shop is open. '], ['end', 'It is five. The shop is open.'], ['take']] },
  { about: 'words before a tool call, then the answer', ops: [['feed', 'Let me check. '], ['take'], ['close', 'Let me check.'], ['feed', 'It is sunny. And'], ['take'], ['end', 'It is sunny. And warm.'], ['take']] },
  { about: 'the answer opens with the words already said before the tool', ops: [['feed', 'Let me check. '], ['take'], ['close', 'Let me check.'], ['feed', 'Let me check. It'], ['take'], ['end', 'Let me check. It is sunny.'], ['take']] },
  { about: 'a claim before a tool call is not said', ops: [['feed', "I'll tell Bob. I've sent it. "], ['take'], ['close', "I'll tell Bob. I've sent it."], ['take'], ['feed', 'Bob could not be reached. '], ['take'], ['end', 'Bob could not be reached.'], ['take']] },
  { about: 'what is said stays strict: bare words in a list still wait', ops: [['feed', 'Here are the parts.\n- Saved searches\n- Your alerts\n'], ['take'], ['end', 'Here are the parts.\n- Saved searches\n- Your alerts'], ['take']] },
  { about: 'a claim with no tool call after it is said at the end', ops: [['feed', "I've sent it. It is"], ['take'], ['end', "I've sent it. It is with Bob."], ['take']] },
  { about: 'a question before a tool call is not said', ops: [['close', 'I can look. Shall I?'], ['end', 'It is sunny.'], ['take']] },
  { about: 'the AI drops out and says the same again', ops: [['feed', 'It is five. The'], ['take'], ['restart', 'all'], ['feed', 'It is'], ['take'], ['end', 'It is five. The shop is open.'], ['take']] },
  { about: 'the AI drops out and another says it differently', ops: [['feed', 'It is five. The'], ['take'], ['restart', 'all'], ['feed', 'Five o’clock. The'], ['take'], ['end', 'Five o’clock. The shop is open.'], ['take']] },
  { about: 'the AI drops out before any of it was heard', ops: [['feed', 'It is five. The'], ['take'], ['restart', 'none'], ['end', 'Five o’clock.'], ['take']] },
  { about: 'the finished answer is not what was being said', ops: [['feed', 'It is five. The'], ['take'], ['end', 'It is six.'], ['restart', 'all'], ['end', 'It is six.'], ['take']] },
  { about: 'what his yes would allow comes whole, at the end', ops: [['feed', 'I wrote to Bob. '], ['take'], ['end', 'I wrote to Bob.\n\n**Waiting for your OK:** Send “hi” to Bob'], ['take']] },
];
const times = [{ end: 1000, closed: 2300, words: 3100, ai: 3812, sentence: 3956, sound: 4699, gap: 10, requests: 2 }, { end: 1000, ai: 1712, sentence: 1856, sound: 2599, gap: 640, requests: 3 }, { end: 1000, ai: 1712, gap: 0 }, { end: 1000, closed: 2300, words: 3100, think: 3900, ai: 9100, sentence: 9250, sound: 10000, gap: 0, requests: 2 }];
const bases = [['https://openrouter.ai/api/v1', 'nvidia/nemotron-3-ultra-550b-a55b'], ['https://integrate.api.nvidia.com/v1', 'nvidia/nemotron-3-ultra-550b-a55b'], ['https://integrate.api.nvidia.com/v1', 'meta/another-model'], ['https://my-own-server.example/v1', 'nvidia/nemotron-3-ultra-550b-a55b'],
  ['https://openrouter.ai.evil.example/v1', 'x'], ['http://openrouter.ai/api/v1', 'x'], ['http://localhost:11434/v1', 'nemotron'], ['', 'x']];
const d = (delta, finish_reason = null) => ({ choices: [{ index: 0, delta, finish_reason }] });
const streams = [
  { about: 'thinking in "reasoning" (OpenRouter)', chunks: [d({ role: 'assistant', content: '' }), d({ content: '', reasoning: 'He wants the time.', reasoning_details: [{ type: 'reasoning.text', text: 'He wants the time.', index: 0 }] }), d({ content: 'It is ' }), d({ content: 'five.' }, 'stop')] },
  { about: 'only "reasoning_details", encrypted', chunks: [d({ reasoning_details: [{ type: 'reasoning.encrypted', data: '[REDACTED]' }] }), d({ content: 'It is five.' }, 'stop')] },
  { about: 'thinking in "reasoning_content" (NVIDIA)', chunks: [d({ reasoning_content: 'He wants the time.' }), d({ content: 'It is five.' }, 'stop')] },
  { about: 'no thinking', chunks: [d({ content: 'It is five.' }, 'stop')] },
];
const streamed = (chunks) => { const text = []; let thought = false; const r = reader('openai', [], (t) => text.push(t), () => { thought = true; }, 0); for (const c of chunks) r.part('data: ' + JSON.stringify(c) + '\n\n'); return { text, thought, answer: r.done().answer.choices[0].message.content }; };
const inText = ['He wants the time.</think>It is five.', '<think>He wants the time.</think>It is five.', 'It is five.', 'Hm.</think>\n\nIt is five.', 'Hm.</think>'];
const run = (ops) => {
  const s = new Script(); let last = null; const out = [];
  for (const [op, a] of ops) {
    if (op === 'take') { const p = s.take(220, 900); last = p || last; out.push(p ? p.text : null); }
    else if (op === 'restart') s.restart(a === 'all' ? s.taken : last ? last.from : 0);
    else if (op === 'end') out.push(s.end(a)); else s[op](a);
  }
  return out;
};
const key = 'sk-test-ABCDEFGH12345678', same = 'q9Wk3Lm8Pt5Rv2Xy7AbQ';   // made up; the second ends as it begins
const keys = [
  { chunks: ['Your key is sk-te', 'st-ABCDEFGH12', '345678, keep it. '] }, { chunks: ['Your key is sk-te', 'a time'] }, { chunks: ['SK-TEST-abcdefgh1234', '5678'] }, { chunks: ['no key here. '] },
 { key: same, chunks: ['Your key is q9Wk3Lm8Pt5Rv2Xy7Ab', 'Q', ', keep it. '] },
].map(({ key: k = key, chunks }) => ({ key: k, chunks, shown: chunks.map((_, i) => maskSoFar(chunks.slice(0, i + 1).join(''), [k])) }));

writeFileSync(new URL('./voice-stream.json', import.meta.url), JSON.stringify({
  about: 'Speaking while the answer is being written. settled: raw (so far) -> what may already be said. shown: raw -> what may already be on screen. scripts: Script ops; each take gives the next piece (or null), each end says whether it continued what was said. keys: a key split over chunks -> the text after each chunk.',
  again: AGAIN, clauseAfter: CLAUSE_AFTER, opener: OPENER, openerWaitMs: OPENER_WAIT,
  pauses: sentences.map((s) => ({ s, pieces: cutAt(s) })), split: split.map((s) => ({ s, out: sentenceList(s) })), said: spoken.map((t) => ({ t, said: plainSpoken(t) })),
  settled: texts.map(([raw]) => { const m = settled(raw).pop(); return { raw, say: m ? m.text : '' }; }),
  shown: shown.map((raw) => ({ raw, show: showable(raw) })),
  times: times.map((t) => ({ t, line: timesLine(t) })),
  daniel: { id: 'kokoro-bm_daniel', offer: DANIEL_OFFER, delete: DANIEL_DELETE, spoke: ['Gemini: 429', null].map((problem) => ({ problem, line: fallbackNote(problem) })),
    quiet: [['missing', ''], ['missing', 'Gemini: 429'], ['english', ''], ['failed', 'Gemini: 429'], ['english', '', true]].map(([why, problem, some = false]) => ({ why, problem, some, line: quietNote(why, problem, some) })) },
  claims: { done: claimed, fine: ordinary, seen: seen.map((raw) => ({ raw, show: seenEarly(raw) })), listed: listed.map((s) => ({ s, bare: claims(s), listed: claims(s, true) })), beforeTool: tool.map((t) => ({ t, left: beforeTool(t) })) },
  thinking: { ask: bases.map(([base, model]) => ({ base, model, add: noThinking(base, model), id: thinkerId(base, model) })), streams: streams.map((s) => ({ ...s, ...streamed(s.chunks) })), inText: inText.map((t) => ({ t, answer: afterThinking(t) })),
    refuses: ['Reasoning is mandatory for this endpoint and cannot be disabled.', 'Unsupported parameter: chat_template_kwargs', 'Provider returned error', '', '{"error":{"message":"Provider returned error","reason":"bad_request","code":400}}', '{"error":{"message":"Invalid request","details":{"reasoning":null}}}', 'I think the request is malformed', '{"error":{"message":"Unknown field: reasoning_effort"}}', '{"error":{"message":"Provider returned error","metadata":{"raw":"enable_thinking must be true with tools"}}}', '{"detail":"enable_thinking is not supported"}', '{"detail":[{"type":"extra_forbidden","loc":["body","chat_template_kwargs"],"msg":"Extra inputs are not permitted"}]}', '{"error":{"message":"maximum context length exceeded; reasoning tokens 0"}}', '{"error":{"message":"Invalid request: 9000 reasoning tokens is over the limit"}}', '{"error":"This model does not support thinking."}', 'The service stopped while reasoning. Unsupported image type.'].map((message) => ({ message, named: refusesQuick(message) })),
    misses: [[false], [false, false], [false, false, false], [true], [true, false]].map((list) => { let was = null; for (const named of list) was = afterMiss(was, named, 1000); return { list, now: 1000, is: was, mustThink: mustThink(was, 2000), aDayLater: mustThink(was, 1000 + 24 * 3600_000) }; }),
    thinkers: ['nvidia/nemotron-3-ultra-550b-a55b', 'deepseek-r1', 'gemini-3.8-flash', 'gpt-6-sol'].map((model) => ({ model, thinks: thinker(model) })),
    forms: [[false], [true], [true, false], [true, false, false, false, false], [true, false, false, false, false, false]].map((marks) => ({ marks, is: marks.reduce((was, x) => afterAnswer(was, x), null) })),
    ready: [[null, 'nemotron', 'hm', false], [null, 'nemotron', 'hm', true], [null, 'gpt-6', 'hm', false], [{ apart: true }, 'nemotron', 'hm', false], [{ text: true, clean: 0 }, 'x', 'hm', false], [{ text: true, clean: 0 }, 'x', 'hm</think>It', false]].map(([was, model, text, apart]) => ({ was, model, text, apart, ready: wordsReady(was, model, text, apart) })) },
  manner: manner(false), chunks: [longQuestion, longQuestion.replace('?', '.')].map((t) => ({ t, limit: 220, rest: 320, out: chunks(t, 220, 320) })),
  scripts: scripts.map((s) => ({ ...s, out: run(s.ops) })), keys,
}, null, 1) + '\n');
