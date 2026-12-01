// Adversarial differential cases for the consent rule, in the same JSON-lines shape as consent-cases.mjs: the
// characters where JavaScript, Kotlin and Rust string handling part ways (case mapping into ASCII, zero-width and
// bidi marks, NEL and the C0 separators, U+2028, CR/CRLF, astral emoji glued to the turn words, combining marks,
// unclosed quotes and fences) and very long messages. Deterministic (seeded), so a failure reproduces.
// Run: node rust/crates/atlas-rules/tests/js/consent-adversarial.mjs [count] [seed] > cases.jsonl
import * as C from '../../../../../desktop/renderer/crew.js';

const count = Number(process.argv[2] || 20000);
let seed = Number(process.argv[3] || 20261202) >>> 0;
const rnd = () => { seed = (seed + 0x6d2b79f5) >>> 0; let t = seed; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const pick = (a) => a[Math.floor(rnd() * a.length)];

const words = ['yes', 'YES', 'ok', 'OK', 'okay', 'k', 'K', 'K', 'kk', 'KK', 'sure', 'go', 'go ahead', 'do it', 'do am', 'allow', 'allowed',
  'send it', 'send am', 'oya', 'sharp', 'SHARP', 'please do', 'fine', 'alright', 'let it', 'let them', 'of course', 'ofc', 'confirm',
  'no', 'NO', 'nope', 'nah', "don't", 'DON’T', 'don’t', 'dont', 'do not', 'not', 'not now', 'not yet', 'wait', 'stop', 'cancel', 'never',
  'hold on', 'hold off', "isn't", "can't", 'nicht', 'pas', 'nein', 'jamais', 'no problem', 'NO WAHALA', 'no worries', 'no rush', 'no qualms',
  'always', 'every time', 'from now on', 'but', 'BUT', 'actually', 'except', 'though', 'although', 'İ', 'İok', 'Σ', 'ΣΑΣ', 'ſ', 'ß', 'ﬀ',
  'yeś', 'ök', 'ño', 'ok​', '​ok', 'no‍', 'b​ut', 'شكرا', 'نعم', 'כן', 'да', 'はい', '好的', 'x', 'q'];
const marks = [' ', ' ', ', ', '. ', '! ', '? ', '…', ' - ', ' - ', '　- ', ' -', '- ', '—', '–', ';', ':', '*', '_', '~', '(',
  '"', "'", '“', '”', '«', '»', '`', '```', '\n', '\r\n', '\r', '\n> ', '\n\n', ' ', ' ', '\u0085', '\u001C', '\u001F', '\u000B', '\u000C',
  '﻿', '​', '‌', '‍', '⁠', '‎', '‏', '‪', '‫', '‮', '⁦', '⁩', '؜', '᠎',
  ' ', ' ', ' ', '­', '́', '⃣', '️', '👍', '👍🏾', '👎', '👎🏿', '✅', '❌', '✔️', '🙏', '😂', '🏳️‍🌈', '👨‍👩‍👧',
  '\u{1F1F3}\u{1F1EC}', '\u{10FFFF}', '\u{E0041}', '\t', '\0', '\\', '/', '>', '?', '.'];

function piece() {
  const n = 1 + Math.floor(rnd() * 10);
  let t = rnd() < 0.35 ? pick(marks) : '';
  for (let j = 0; j < n; j++) {
    t += pick(words);
    if (rnd() < 0.8) t += pick(marks);
    if (rnd() < 0.08) t += pick(marks) + pick(marks); // runs of odd characters
  }
  return t;
}

const out = [];
for (let i = 0; i < count; i++) {
  let t = piece();
  const r = rnd();
  if (r < 0.03) t = piece().repeat(200 + Math.floor(rnd() * 2000)); // very long: thousands of words
  else if (r < 0.06) t = pick(marks).repeat(1000 + Math.floor(rnd() * 20000)) + piece(); // a long run of one odd character first
  else if (r < 0.09) t = piece() + pick(['```', '"', '“', '«', '`']) + piece().repeat(50); // an unclosed quote or fence
  if (rnd() < 0.15) t = t.trim();
  if (rnd() < 0.1) t = t.toUpperCase();
  out.push(JSON.stringify({ text: t, out: C.consent(t), said: C.userSaid(t) }));
}
process.stdout.write(out.join('\n') + '\n');
