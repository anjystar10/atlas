// Whose yes it is, and to what: asked of Rust (rust/crates/atlas-rules/src/yes.rs), the one source for the PC and the phone. Here are only the
// facts and the way to ask. There is no copy of these rules in JavaScript: when Rust can't answer, the answer is no ([only], rules.js), and he can
// still press Allow on a card. The cases: tools/yes-fixtures.json, test/yes.test.mjs.
import { only } from './rules.js';

const list = (x) => (Array.isArray(x) ? x.filter((v) => typeof v === 'string') : []);
const NOTHING = () => ({ can: [], missed: false });
const toPut = (o) => ({ can: list(o.can), missed: o.missed === true });

/** May his latest message give a yes? { yes, always, no: null | 'words' | 'hand' | 'unsure' | 'off', why }. 'off': nobody could tell. */
export const judge = ({ text, hand, trust }) => only('yes.judge', () => ({ text: String(text || ''), hand: hand === true, trust }), () => ({ yes: false, always: false, no: 'off', why: OFF }),
  (o) => ({ yes: o.yes === true && o.no == null, always: o.yes === true && o.always === true, no: o.yes === true ? null : o.no || 'off', why: o.why || '' }));
export const OFF = "the part of Atlas that checks a yes isn't running, so a written or spoken one doesn't count now. They can press Allow on its card, or restart Atlas";
/** Typed, or heard with a good score: sure enough to act on as a request of his own (his settings). */
export const sure = (trust) => only('yes.sure', () => ({ trust }), () => false, (o) => o === true);
/** What the last finished reply put to him: { can, missed }. */
export const put = ({ told, newest, reached }) => only('yes.put', () => ({ told, newest: newest === true, reached: reached === true }), NOTHING, toPut);
/** What a message that just came in can answer. */
export const heard = ({ only: one, spoken, listened, now }) => only('yes.heard', () => ({ only: one || null, spoken: !!spoken, listened: listened || null, now }), NOTHING, toPut);
/** The one request a plain yes answers, or null. */
export const answers = (can, waiting) => only('yes.answers', () => ({ can: list(can), waiting: list(waiting) }), () => null, (o) => (list(can).includes(o) && list(waiting).includes(o) ? o : null));
/** May this answer go to the bot that asked? (A no always may; without Rust nothing goes, and the bot waits.) */
export const mayPassOn = ({ answer, text, trust, hand, others = false }) => only('yes.mayPassOn', () => ({ answer: String(answer || ''), text: String(text || ''), trust, hand: hand === true, others }), () => false, (o) => o === true);
export const saysAll = (text) => only('yes.saysAll', () => ({ text: String(text || '') }), () => false, (o) => o === true);
export const reached = ({ seen, saidAll, text }) => only('yes.reached', () => ({ seen: seen === true, saidAll: saidAll === true, text: String(text || '') }), () => false, (o) => o === true);

/** The end of a reply: its text with what it asks shown in full, and the requests it told. Without Rust: as it is, and nothing told. */
export const closing = (reply, items, must = null, raw = reply) => only('yes.closing', () => ({ reply: String(reply || ''), items: (items || []).map((x) => ({ token: x.token, ref: x.ref, what: String(x.what || ''), detail: String(x.detail || '') })), must, raw: String(raw || '') }),
  () => ({ text: String(reply || ''), told: [] }), (o) => { if (typeof o.text !== 'string') throw new Error('no answer'); return { text: o.text, told: list(o.told) }; });

/** What he has seen so far of one drawn message, strip by strip. */
export class Seen {
  constructor() { this.had = null; this.missing = []; this.h = 0; }
  ask(w, h, from, strips) {
    return only('yes.seen', () => ({ had: this.had, id: '', w, h, from: h > 0 ? from / h : 0, slack: 1, strips }), () => false, (o) => {
      if (!Array.isArray(o.missing) || typeof o.all !== 'boolean') throw new Error('no answer');
      this.had = o.seen; this.missing = o.missing; this.h = h; return o.all && !o.missing.length; });
  }
  /** [w], [h]: how it's drawn; [from]: where what it asks begins; [sees](top, bottom): is that strip in view now? True once all of it from [from] on was. */
  add(w, h, from, sees) {
    if (this.ask(w, h, from, [])) return true;   // (first: is it still drawn as it was, and what is missing?)
    const now = this.missing.filter((i) => sees(i * h / STRIPS, (i + 1) * h / STRIPS));
    return now.length > 0 && this.ask(w, h, from, now);
  }
}
export const STRIPS = 200;
