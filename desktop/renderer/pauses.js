// Where a sentence may be cut when it is too long to say in one piece (R34). Each piece is made on its own, and the voice
// makes its tune from the words it has: half a question sounds like a statement, half a list like a finished one. So a
// piece ends where a sentence ends; and only a very long sentence is cut, where a speaker would really stop. Pure text;
// the voices' process reads this same file (voices/pauses.js). tools/voice-stream.json holds the phone to it too.

const ASKS = /^["“'‘(*_]*(who|whom|whose|what|when|where|why|how|which|is|are|am|was|were|do|does|did|can|could|shall|should|will|would|may|might|have|has|had|isn't|aren't|don't|doesn't|didn't|can't|won't)\b/i;
/** Two halves that lean on each other: a condition, a choice, a contrast. */
const LEANS = /\b(if|unless|whether|either|neither|not only|or|the (?:more|less|sooner|longer))\b|\bnot\b[^.;:]*,\s+but\b/i;
const CLAUSE = /,\s+(?=(?:which|where)\s+\p{Ll}|(?:and|but|so|yet|because|then)\s+(?:I|you|he|she|it|we|they|there|this|that|these|those|the|your|my|his|her|our|their|nobody|everyone|nothing|everything|[A-Z]\p{Ll}+)\b)/gu;
export const PAUSE_LEAST = 30;

/** The places in [s], one sentence (it may still be being written), where it may be cut: offsets just after the pause. */
export function strongPauses(s) {
  const t = String(s || ''); if (ASKS.test(t.trimStart()) || /\?["')”’*_]*\s*$/.test(t)) return [];
  const semis = (t.match(/;\s/g) || []).length > 1;   // "a; b; and c" is a list
  const at = [...t.matchAll(/[;:]\s+|\s+[—–]\s+|—/g)].filter((m) => !(semis && m[0][0] === ';')).map((m) => m.index + m[0].length);
  for (const m of t.matchAll(CLAUSE)) if (!/,(?!\d)/.test(t.slice(Math.max(0, m.index - 30), m.index))) at.push(m.index + m[0].length);   // another comma just before: a list (but not the one in 21,400)
  const even = (x) => (x.match(/["*]/g) || []).length % 2 === 0 && (x.match(/“/g) || []).length === (x.match(/”/g) || []).length && (x.match(/\(/g) || []).length === (x.match(/\)/g) || []).length;
  return at.filter((n) => n >= PAUSE_LEAST && n < t.length && even(t.slice(0, n)) && !LEANS.test(t.slice(0, n)) && !/^(?:if|unless|or)\b/i.test(t.slice(n))
    && !(/,\s*$/.test(t.slice(0, n)) && /\bnot\b/i.test(t.slice(0, n)) && /^but\b/i.test(t.slice(n)))).sort((a, b) => a - b);
}
