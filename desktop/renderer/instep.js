// Speaking while the answer is still being written (R34). The AI's words arrive a few at a time; this decides, from the
// text so far, what can already be said and in which pieces, so the voice starts with the first sentence instead of
// waiting for the whole answer. Plain logic: no clock, no network, no sound (voice.js has those).
//
// The rule everything here keeps: what has been said is always the start of what the finished answer would have sounded
// like. So a piece is only handed over once nothing that may still come can change how it reads (settled), and if the
// finished answer turns out different after all, it is said again from the start, after a word of warning (Script).
// The phone follows the same rules (tools/voice-stream.json holds both to the same answers).
import { plainSpoken, plainReply, TOOL_START } from './plain.js';
import { chunks, sentences, sentenceEnds } from './speech.js';
import { strongPauses } from './pauses.js';
import { claims } from './claims.js';

/** Said before an answer that replaces one he has already heard part of (the AI dropped out, or the words changed). */
export const AGAIN = 'Let me start again.';
/**
 * A first sentence longer than this may be cut where a speaker would stop (pauses.js), for a voice that sends nothing until
 * all of a piece is made; any shorter one is said whole. Only a finished sentence is ever cut: before its end it may still
 * turn out to be a question, and half a question is never said.
 */
export const CLAUSE_AFTER = 75;
/** An opener shorter than this ("Sure.") waits this long (ms) for the next sentence, so they're said in one breath. */
export const OPENER = 25, OPENER_WAIT = 400;

/** A row of a table: read out, its cells run together ("Email to Bob, Sent."), so it's never said early. */
const TABLE = /^\s*\|/;
/** Something is still open at the end of [t] that may yet swallow or change it: thinking, code, a tool call, a link. */
function open(t) {
  if ((t.match(/```/g) || []).length % 2) return true;
  if (t.lastIndexOf('<think>') > t.lastIndexOf('</think>') || /<\|[^|>]{0,40}$/.test(t)) return true;
  if (/\(What I did:[^)]*$/.test(t)) return true;
  const line = t.slice(t.lastIndexOf('\n') + 1);
  return TOOL_START.test(line) || line.lastIndexOf('[') > line.lastIndexOf(']') || /\]\([^)]*$/.test(line);
}
/** How [t] sounds when more follows it, or null when that can't be told yet. [gap]: what stood after it (a space, or a new line). */
function steady(t, gap, clean) {
  if (open(t)) return null;
  const s = clean(t + gap + 'Zq');
  return s.endsWith(' Zq.') ? s.slice(0, -4) : null;
}

/**
 * Where [raw], an answer still being written, can be said up to: [{ raw, say, text }] for each sentence that is
 * finished: [raw] counts the characters as written, [say] those spoken, and [text] is everything spoken so far. It stops before the first question: a question may
 * be one his "yes" would answer, so it is only said once the whole answer is known. [clean]: how text becomes speech.
 */
export function settled(raw, { clean = plainSpoken, from = [] } = {}) {
  const out = from.slice(); const t = String(raw || ''); const start = out.length ? out[out.length - 1].raw : 0; let was = start;
  for (const end of sentenceEnds(t)) {
    if (end <= start) continue;
    if (/[?？؟]/.test(t.slice(was, end)) || claims(t.slice(was, end)) || TABLE.test(t.slice(t.lastIndexOf('\n', Math.max(0, end - 1)) + 1, end))) return out;   // (nor a word that something was done, before it's known: claims.js)
    was = end;
    const s = steady(t.slice(0, end), t[end] === '\n' ? '\n' : ' ', clean);
    if (s && (!out.length || s.length > out[out.length - 1].say)) out.push({ raw: end, say: s.length, text: s });
  }
  return out;
}

/**
 * What of an answer still being written may be on screen before its turn is over: its finished sentences and lines, up to the
 * first that says something was done or found. An unfinished one isn't shown: how it ends may make it such a claim.
 */
export function seenEarly(raw) {
  const t = String(raw || ''); let was = 0, fences = 0;
  for (const end of sentenceEnds(t)) {
    // code and tables say nothing about what Atlas did ("stopped = false", "| Done | 3 |"): they show as they're written
    const now = t.slice(was, end), row = t.slice(t.lastIndexOf('\n', Math.max(0, end - 1)) + 1, end).trimStart(); fences += (now.match(/```/g) || []).length;
    const code = fences % 2 === 1 || row.startsWith('```');
    if (!code && !row.startsWith('|') && claimed(now, ITEM.test(row))) break;
    was = end;
  }
  return showable(t.slice(0, was));
}
/** claims(), each sentence worked out once: a long answer is looked at again every time more of it comes. */
const known = new Map();
function claimed(s, listed) { const k = (listed ? '1' : '0') + s; let v = known.get(k); if (v === undefined) { if (known.size > 4000) known.clear(); known.set(k, v = claims(s, listed)); } return v; }
const ITEM = /^(?:[-*•+]|\d+[.)])\s/;
/** The words before a tool call, without a claim and what follows it. */
export function beforeTool(text) {
  const t = String(text || ''); let was = 0;
  for (const end of [...sentenceEnds(t), t.length]) { if (claims(t.slice(was, end))) return t.slice(0, was).trimEnd(); was = end; }
  return t;
}
/** What may be shown of an answer still being written: never half a tool call, an id, a token, or the AI's thinking. */
export function showable(raw) {
  let t = String(raw || '');
  const cut = (at) => { if (at >= 0) t = t.slice(0, at); };
  if (t.lastIndexOf('<think>') > t.lastIndexOf('</think>')) cut(t.lastIndexOf('<think>'));
  cut(t.search(/<[|/a-z_]{0,45}$/)); cut(t.search(/<\|[^|>]{0,40}$/));
  const did = t.lastIndexOf('('), DID = '(What I did:'; if (did >= 0 && !t.includes(')', did) && (DID.startsWith(t.slice(did)) || t.startsWith(DID, did))) cut(did);
  if ((t.match(/```/g) || []).length % 2) { const at = t.lastIndexOf('```'); if (/^```(?:tool_\w*|[a-z]*)?\n?\s*(?:$|[{[]|\w*\(?$)/.test(t.slice(at)) || TOOL_START.test(t.slice(at).replace(/^```\w*\n?/, ''))) cut(at); }
  cut(t.search(/\s*(?:\[\s*|\(\s*(?:id[:\s]+)?|#)[0-9a-fA-F-]{0,36}$/));
  const nl = t.lastIndexOf('\n') + 1; if (TOOL_START.test(t.slice(nl))) cut(nl);
  return plainReply(t);
}

/**
 * The answer as it will be said, growing as the AI writes: feed() with the text so far, take() for the next piece.
 *   feed(raw): this turn's text so far.   close(raw): the turn ended with a tool call; what it said stands, the answer follows.
 *   restart(heard): the AI dropped out and begins again; only the first [heard] characters were really said.
 *   end(text): the finished answer, as shown.
 * Nothing is said twice: an answer that opens with words already said goes on after them.
 */
export class Script {
  constructor({ clean = plainSpoken, again = AGAIN } = {}) { Object.assign(this, { clean, again, line: '', taken: 0, done: '', before: '', redo: false, marks: [], ended: false, held: false, shift: 0 }); }
  get left() { const l = this.line.slice(this.taken).trim(); return /[\p{L}\p{N}]/u.test(l) ? l : ''; }
  /** [say]: this turn as speech so far. Returns false when it doesn't continue what was already handed over. */
  #put(say, whole) {
    let s = say; this.shift = 0;
    const b = this.before;
    if (b) {
      if (s === b || s.startsWith(b + ' ')) { this.shift = -b.length; s = s.slice(b.length).trim(); if (s) this.shift--; }
      else if (b.startsWith(s) && (!whole || !this.redo)) s = '';   // maybe the same words again: wait and see
      else if (this.redo && this.again) { s = `${this.again} ${s}`; this.shift = this.again.length + 1; }
    }
    const line = this.done && s ? `${this.done} ${s}` : this.done + s;
    if (!line.startsWith(this.line.slice(0, this.taken))) return false;
    this.line = line; return true;
  }
  feed(raw) {
    if (this.ended || this.held) return true;
    const t = String(raw || '');
    this.marks = settled(t, { clean: this.clean, from: this.marks });
    const m = this.marks[this.marks.length - 1]; if (!m) return true;
    if (this.#put(m.text, false)) return true;
    this.held = true; return false;   // it reads differently now: nothing more until the whole answer is known
  }
  close(raw) {
    const table = String(raw || '').search(/^\s*\|/m), all = sentences(this.clean(table < 0 ? raw : String(raw).slice(0, table))), q = all.findIndex((s) => /[?？؟]/.test(s) || claims(s));
    if (!this.held) this.#put((q < 0 ? all : all.slice(0, q)).join(' '), true);
    const said = this.line.slice(this.done.length).trim();
    this.before = said; this.done = this.line; this.redo = false; this.marks = []; this.held = false;
  }
  restart(heard = this.taken) {
    this.held = false;
    const at = Math.max(heard, this.done.length);
    this.taken = Math.min(this.taken, heard); this.marks = [];
    if (at > this.done.length) { this.before = this.line.slice(this.done.length, at).trim(); this.redo = true; this.done = this.line.slice(0, at); }
    this.line = this.done;
  }
  /** The finished answer. Returns false when it isn't the one being said: restart(heard), then end() again. */
  end(text) {
    const say = this.clean(text);
    if (!this.#put(say, true)) return false;
    this.marks = [...this.marks.filter((m) => m.say < say.length && m.raw < text.length), { raw: String(text).length, say: say.length, text: say }];
    this.ended = true; return true;
  }
  /** The next piece to say, of at most [limit] characters where sentences allow, or null. [whole]: this voice sends a piece only once it's all made. { text, from, to, last } */
  take(limit, rest = limit, whole = false) {
    if (!this.left) return null;
    this.taken += /^[\s.,;:!?]*/.exec(this.line.slice(this.taken))[0].length;   // a full stop a line's end added after what was already said
    const lead = this.line.slice(this.taken), full = chunks(lead, limit, rest)[0];
    // a voice that sends nothing until all of it is made: a very long first sentence is cut here too
    const cut = whole && !this.taken && full.length > CLAUSE_AFTER && sentences(full).length === 1 ? strongPauses(full)[0] : 0;
    const text = cut ? full.slice(0, cut).trim() : full;
    const from = this.taken + lead.indexOf(text); this.taken = from + text.length;
    return { text, from, to: this.taken, last: this.ended && !this.left };
  }
  /** How many characters of this turn's text, as written, go with the first [at] characters of what is said. */
  rawAt(at) {
    const s = at - (this.done ? this.done.length + 1 : 0) - this.shift; let a = { raw: 0, say: 0 }; if (s <= 0) return 0;
    for (const m of this.marks) { if (s <= m.say) return Math.round(a.raw + (m.raw - a.raw) * (s - a.say) / Math.max(1, m.say - a.say)); a = m; }
    return a.raw;
  }
  /** Only an opener is there yet ("Sure."), and more is on its way. */
  get opener() { return !this.ended && !this.taken && this.left.length < OPENER; }
  /** Gives back everything from [at] on: it will be handed over again. */
  back(at) { this.taken = Math.min(this.taken, at); }
}
