import { consent, refused } from './crew.js';   // pure too

// How far something heard can be trusted, and what that lets it do (board item R22). Pure: no app imports, no clock,
// no microphone. The phone's copy is HearSure.kt; both are held to tools/hearing-fixtures.json.
//
// The rule: an unsure hearing never approves anything. A "no" or "stop" always counts, however unsure.
// Every message carries one of these:
//   typed   he typed it or tapped a button: his words are certain
//   sure    the speech engine scored its own words, and every part scored well
//   none    the engine gives no score (Gemini, the phone's recogniser on some phones): nobody knows how sure it was
//   unsure  the engine scored some part badly, two engines disagreed, or it's an old recording written down late
// With "none", only a short, plain yes with nothing else in it counts ("yes", "yes, go ahead"). A lone "okay" doesn't:
// speech models write "okay" for a cough. For the same reason a sound of under 0.7 s is never better than "none". Neither does a yes inside a longer sentence, where one wrong word ("now" for
// "not") turns it round. And "none" never grants "always": that has to be tapped, typed, or heard surely.

export const TYPED = 'typed', SURE = 'sure', NONE = 'none', UNSURE = 'unsure';

/** Whisper's and OpenAI's scores are log-probabilities: -0.7 is about an even chance that the words are right. */
export const LOW = -0.7;
/** Punctuation tokens say nothing about the words. */
const wordy = (t) => /[\p{L}\p{N}]/u.test(String(t || ''));

/**
 * A part of the answer that says how sure it was is there but can't be read: a part that is nothing, a score that is text, a
 * word without one. Then nobody knows what it said, which is never "sure" (014-R10).
 */
export function damaged(o) {
  const there = (x) => x !== undefined && x !== null, thing = (x) => there(x) && typeof x === 'object' && !Array.isArray(x);
  const s = o && o.segments, l = o && o.logprobs;
  if (there(s) && (!Array.isArray(s) || s.some((g) => !thing(g) || ['avg_logprob', 'compression_ratio', 'no_speech_prob'].some((k) => there(g[k]) && !Number.isFinite(g[k]))))) return true;
  return there(l) && (!Array.isArray(l) || l.some((t) => !thing(t) || typeof t.token !== 'string' || ((wordy(t.token) || there(t.logprob)) && !Number.isFinite(t.logprob))));
}

/** How far an OpenAI-style answer (Groq's Whisper, OpenAI) can be trusted: by its worst part, not its average. */
export function trustOf(o) {
  if (damaged(o)) return UNSURE;
  const segs = Array.isArray(o && o.segments) ? o.segments : [];
  const scored = segs.filter((g) => g && typeof g.avg_logprob === 'number');
  if (scored.length) {
    const bad = scored.some((g) => g.avg_logprob < LOW || (g.compression_ratio ?? 1) > 2.4 || (g.no_speech_prob ?? 0) >= 0.6);
    return bad || scored.length < segs.length ? UNSURE : SURE;
  }
  const toks = (Array.isArray(o && o.logprobs) ? o.logprobs : []).filter((t) => t && typeof t.logprob === 'number' && wordy(t.token));
  if (toks.length) return toks.some((t) => t.logprob < LOW) ? UNSURE : SURE;
  return NONE;
}
/** OpenAI's word scores say it may have misheard as a whole (for the note to the brain, as Whisper's average does). */
export function unsureTokens(o) {
  const toks = (Array.isArray(o && o.logprobs) ? o.logprobs : []).filter((t) => t && typeof t.logprob === 'number' && wordy(t.token));
  return toks.length > 0 && toks.reduce((s, t) => s + t.logprob, 0) / toks.length < LOW;
}
/** Gemini sometimes gives an average score. A bad one counts; a good one doesn't make it sure (it's a chat model's score for its own writing, not for its hearing). */
export const geminiTrust = (candidate) => (candidate && typeof candidate.avgLogprobs === 'number' && candidate.avgLogprobs < LOW ? UNSURE : NONE);

/** Qwen3-ASR on the laptop: a bad score counts; a good one doesn't make it sure (measured 2026-12-24: wrong words scored as well as right ones). Anything but a clear "not unsure" is unsure. */
export const laptopTrust = (r) => (r && r.unsure === false ? NONE : UNSURE);

const YES_WORDS = /\b(yes|yeah|yep|yup|go ahead|approved?|confirm(?:ed)?|allow it|do it|send it|proceed|do am|send am|carry go|oya)\b/g;
const POLITE = /\b(atlas|please|okay|ok|sure|now|thanks|thank you|of course|definitely|absolutely|alright|sir|abeg|oh?)\b/g;
/** The whole message is a short plain yes and nothing else. */
export function plainYes(text) {
  const t = String(text || '').toLowerCase().replace(/’/g, "'").replace(/[.,!…\s]+/g, ' ').trim();
  if (!t || !new RegExp(YES_WORDS.source).test(t)) return false;
  return t.replace(YES_WORDS, ' ').replace(POLITE, ' ').trim() === '';
}
/** May a yes in [text] count, heard with [trust]? (Whether it says yes at all is crew.js consent's business.) */
export const mayApprove = (trust, text) => trust === TYPED || trust === SURE || (trust === NONE && plainYes(text));
/** May it also grant "always"? */
export const mayAlways = (trust) => trust === TYPED || trust === SURE;
/** Why it didn't count, for the brain. */
export const whyNot = (trust) => (trust === UNSURE ? "their message was spoken and the speech engine wasn't sure it heard it right"
  : "their message was spoken through a speech engine that can't say how sure it is, so only a short, plain yes counts");

const rank = [TYPED, SURE, NONE, UNSURE];
/** The least trusted of several (messages sent together, pieces of one recording). */
export const worst = (list) => list.reduce((a, b) => (rank.indexOf(b) > rank.indexOf(a) ? b : a), TYPED);

/** Voice shorter than this may be a cough or a click that a speech model wrote down as a word. */
export const SHORT_MS = 700;
/** How far a whole recording can be trusted: as its worst piece, not at all when the pieces didn't fit ([doubt]), and never as "sure" when it was very short. */
export function whole(trusts, doubt, speechMs) {
  const t = doubt ? UNSURE : worst(trusts);
  return t === SURE && speechMs < SHORT_MS ? NONE : t;
}

const bare = (s) => String(s || '').toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
/** The first engine was unsure, so a second listened too: how far the second's words can be trusted. */
export function secondOpinion(first, second, trust) {
  if (bare(first) === bare(second)) return trust;
  if (trust !== SURE || (consent(second).yes && !consent(first).yes)) return UNSURE;   // a yes only one of them heard is no yes
  const had = wide(first);   // nor may only one of them have heard "always", "all" or a level
  return [...wide(second)].some((w) => !had.has(w)) ? UNSURE : SURE;
}
const wide = (t) => new Set(bare(t).match(/\b(always|every time|from now on|all|every(?:thing|one)?|both|them|autopilot|balanced|careful)\b/g) || []);
/** What to go by after both have listened: the second's words, unless only the first heard a no: a no is never lost. */
export function settle(first, second) {
  if (refused(first.text) && !refused(second.text)) return { ...first, unsure: true, trust: UNSURE };
  return { ...second, trust: secondOpinion(first.text, second.text, second.trust) };
}
/** A kept recording written down later: a "yes" said earlier never approves what's asked now. */
export const late = (got) => ({ ...got, unsure: true, trust: UNSURE });

// ---- "Atlas" misheard, without rewriting real words

// what a request to Atlas starts with; after a real phrase like "at last" only these show that the name was meant
const ASKS = "(?:what|whats|what's|when|when's|where|where's|who|who's|how|how's|why|which|(?:can|could|will|would|do|did|are) you|(?:can|should) i|is (?:it|there)|are there|please|set|remind|call|send|open|play|turn|tell|show|read|check|find|search|text|message|start|stop|cancel|add|make|create|write|wake|take|give|look|close|pause|resume|mute|schedule|remember|translate|summari[sz]e)\\b";
const STRONG_ASKS = "(?:what|whats|what's|when|where|who|how|why|(?:can|could|will|would) you|please|set|remind)\\b";
const HEY = /^(hey|hi|ok|okay|yo)[ ,]+(?:atlus|atlass|atlis|atless|at las)\b[,.!]?/i;
const HEY_REAL = new RegExp(`^(hey|hi|yo)(?:[ ,]+(?:at last|alas|outlast|atlas's)\\b[,.!]?(?=\\s+${ASKS})| (?:at last|alas|outlast)[.!]?$)`, 'i');
const NAME = /\b(atlus|atlass|atlis)\b/gi;
/**
 * "Hey Atlas" put right when it was written as something that isn't a word ("hey atlus"), or as a real phrase that is
 * then followed by a request ("hey at last what's the time"). "Okay, at last we can release it" stays as he said it: a
 * name left wrong costs nothing (the brain reads past it), a sentence changed costs its meaning.
 */
export function fixName(text) {
  const put = (_m, hey) => hey[0].toUpperCase() + hey.slice(1) + ' Atlas,';
  return String(text).replace(HEY, put).replace(HEY_REAL, put).replace(NAME, 'Atlas');
}
const LEFT = /^\s*(?:hey[ ,]+)?(?:atlas|at las)\b[,.!]?\s*/i;
const LEFT_REAL = new RegExp(`^\\s*(?:hey[ ,]+)?(?:las|lass|les|less|lis)(?:[,.!]\\s*(?=${ASKS})|\\s+(?=${STRONG_ASKS})|[,.!]?\\s*$)`, 'i');
/** What's left of "Hey Atlas" at the start of the words after it ("las, set a reminder" → "Set a reminder"); "Less than fifty dollars" stays. (Used by the phone, whose wake word leaves it; here so both have one rule.) */
export function dropWakeLeftover(text) {
  const t = String(text).replace(LEFT, '').replace(LEFT_REAL, '').trim();
  return t ? t[0].toUpperCase() + t.slice(1) : String(text).trim();
}
