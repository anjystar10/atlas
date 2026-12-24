// Differential cases for the consent rule: generated messages run through the PC's crew.js, written as JSON lines
// {text, out} for rust/crates/atlas-rules/tests/differential.rs. Deterministic (seeded), so a failure reproduces.
// Run: node rust/crates/atlas-rules/tests/js/consent-cases.mjs [count] [seed] > cases.jsonl
import * as C from '../../../../../desktop/renderer/crew.js';

const count = Number(process.argv[2] || 20000);
let seed = Number(process.argv[3] || 20261201) >>> 0;
const rnd = () => { seed = (seed + 0x6d2b79f5) >>> 0; let t = seed; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const pick = (a) => a[Math.floor(rnd() * a.length)];

// the words the rule cares about, the punctuation it splits on, and things it must not trip over
const words = ['yes', 'Yes', 'YES', 'yeah', 'yea', 'yh', 'yep', 'yup', 'ya', 'ok', 'OK', 'okay', 'k', 'kk', 'sure', 'go ahead', 'go for it', 'go',
  'do it', 'do am', 'approve', 'approved', 'allow it', 'allow', 'allowed', 'confirm', 'confirmed', 'send it', 'send am', 'proceed', 'alright',
  'fine', 'oya', 'carry go', 'of course', 'ofc', 'absolutely', 'definitely', 'sharp', 'sharp sharp', 'please do', 'let it', 'let them',
  'no', 'No', 'nope', 'nah', "don't", 'don’t', 'dont', 'do not', 'stop', 'cancel', 'deny', 'denied', 'reject', 'never', 'hold on', 'hold off',
  'wait', 'not now', 'not yet', 'not', "isn't", "can't", "won't", 'nicht', 'pas', 'no problem', 'no problems', 'no wahala', 'no worries',
  'no rush', 'no issue', 'always', 'every time', 'from now on', 'but', 'actually', 'except', 'though', 'although', 'butter', 'okra', 'kite',
  'gone', 'finest', 'sharpen', 'k8s', 'abeg', 'o', 'make you', 'i think', 'please', 'the', 'money', 'email', 'bot', 'it', 'that', 'send',
  'not that', 'not him', 'not sure', 'leave it', 'leave am', 'forget it', 'forget about', 'abeg no', 'maybe', 'maybelline', 'leave items',
  'and', 'or', 'then', 'just', 'Bob', 'not Bob', 'skip', 'skip that one', 'skip Bob', 'leave the rest', 'leave a', 'leave', 'forget Bob', 'forget', 'later', 'translate', 'apart from',
  'without', 'remove', 'not a problem', "don't forget", 'don’t worry', "couldn't", 'stopped',
  'everyone but', 'all of them but', 'anything', 'everyone', 'instead of', 'other than', 'unless', 'excluding', 'comot', 'make you no', 'no send', 'tomorrow', 'in a bit', 'leave Bob out',
  "won't", "shouldn't", "doesn't matter", 'why not', 'mind', '\n', '\nActually no', '\nnot Bob', '\nyes', '\n> no', '\nthanks'];
const marks = [' ', ' ', ' ', ' ', ', ', '. ', '! ', '? ', '…', '...', ' - ', ' – ', '—', ';', ':', '*', '_', '~', '"', "'", '“', '”', '«', '»',
  '`', '```', '\n', '\n> ', '(', ')', '👍', '👍🏾', '👎', '✅', '❌', '🙏', ' ', '　', '﻿', '\t', 'İ', 'Σ', 'Ẹ káàbọ̀', '😂'];

const out = [];
for (let i = 0; i < count; i++) {
  const n = 1 + Math.floor(rnd() * 9);
  let t = rnd() < 0.3 ? pick(marks) : '';
  for (let j = 0; j < n; j++) t += pick(words) + (rnd() < 0.85 ? pick(marks) : '');
  if (rnd() < 0.2) t = t.trim();
  out.push(JSON.stringify({ text: t, out: C.consent(t), said: C.userSaid(t) }));
}
process.stdout.write(out.join('\n') + '\n');
