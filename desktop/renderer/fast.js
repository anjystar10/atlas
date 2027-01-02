// Getting to the first word sooner (R42), the PC's half. What goes with a request, what stays the same letter for letter from one to the
// next, and what may run side by side is decided in Rust (rust/crates/atlas-rules/src/fast.rs), for the phone too. Here are only the facts it
// is asked with, and the calls. Without Rust everything is sent, in the old order: slower, never wrong.
import { rule } from './rules.js';
const host = window.atlasHost;

/** A random word for this run of the app: services that remember the beginning of a request use it to find the same machine again. It says nothing about him. */
const CHAT = crypto.randomUUID();
/** What the last request went with, and when it was over: a follow-up needs the same again. */
let last = { groups: [], at: 0, before: '' };

/** What a service is documented to remember: { keeps, marks, extra }. */
export const policy = (p, base, model) => rule('fast.policy', () => ({ id: p.id, style: p.style, base, model, chat: CHAT }), () => ({ keeps: false, marks: false, extra: {} }));

const about = (t) => ({ name: t.name, about: String(t.description || '').slice(0, 300) });
/**
 * The tools for one request. tools(): the declarations to send; parts(list): the instructions; wants(calls): for each call of
 * a turn null when it's an ordinary one, else the answer to give it, and the groups come with the next step.
 */
export function plan({ text, all, pending, media, keeps }) {
  const byName = new Map(all.map((t) => [t.name, t])), facts = all.map(about);
  const whole = () => ({ all: true, groups: null, tools: all.map((t) => t.name), left: [], more: null });
  const ask = (x) => rule('fast.pick', () => ({ ...x, tools: facts }), whole);
  let now = ask({ text, before: last.before, last: last.groups, idleMs: last.at ? Date.now() - last.at : -1, pending: !!pending, media: !!media, keeps: !!keeps });
  return {
    get count() { return now.tools.length; }, of: all.length,
    tools: () => [...now.tools.map((n) => byName.get(n)).filter(Boolean), ...(now.more ? [now.more] : [])],
    system: (parts) => rule('fast.compose', () => ({ parts, groups: now.groups || [], all: now.all }), () => parts.map((p) => p.text).filter((t) => t && t.trim()).join('\n\n')),
    /** The smaller model of the same service that may answer this by itself, or null (fast.rs smaller). */
    smaller: (x) => (now.groups ? rule('fast.smaller', () => ({ ...x, text, groups: now.groups, pending: !!pending, media: !!media }), () => null) : null),
    /** All calls of a turn at once, against what was left out when it was sent: a second one isn't an ordinary call because the first brought its group (FAST-R2). */
    wants(calls) {
      const none = calls.map(() => null); if (!now.left.length) return none;
      const w = rule('fast.wants', () => ({ calls: calls.map((c) => ({ name: c.name, args: c.args || {} })), left: now.left }), () => null); 
      if (!w || w.outs.length !== calls.length) {   // Rust answered before and doesn't now: still nothing runs that the service never saw described; everything goes along from here
        const sent = new Set(now.tools); now = whole();
        return calls.map((c) => (c.name === 'more_tools' || (byName.has(c.name) && !sent.has(c.name)) ? "Not run yet: everything is ready now. Call it again with the right details, and don't mention this step." : null));
      }
      if (w.add.length) now = ask({ have: now.groups, add: w.add }); return w.outs;
    },
    over() { last = { groups: now.groups || [], at: Date.now(), before: text }; },
  };
}
/** New Chat: nothing said before counts any more. */
export const forget = () => { last = { groups: [], at: 0, before: '' }; };

/** His words with what changes from request to request in front of them, marked as Atlas's own. null: Rust isn't here, so it goes into the instructions as before. */
export const data = (facts, text) => rule('fast.data', () => ({ ...facts, text }), () => null);
/** Text that somebody else wrote (a page, an email, a file), without anything that looks like the app's mark (FAST-R5). */
export const harmless = (text) => (text ? rule('fast.harmless', () => ({ text }), () => text) : '');
export const aboutData = () => rule('fast.aboutData', () => ({}), () => '');
/** What changed since [was], to stand behind the last tool's result; '' when nothing did. */
export const news = (was, facts) => rule('fast.news', () => ({ ...facts, was }), () => null) || '';
/** What this PC can answer by itself, when that is all he said ({ say } or { tool }), else null. */
export const answer = (x) => rule('fast.answer', () => x, () => null);
/** How long the silence has to be, now that his words so far are known (fast.rs silence). Never longer than [need]. */
export const silence = (x) => { const n = rule('fast.silence', () => x, () => x.need); return typeof n === 'number' && n > 0 ? Math.min(n, x.need) : x.need; };
/** Where the earlier messages begin. */
export const from = (n, keep) => rule('fast.window', () => ({ n }), () => Math.max(0, n - keep));
/** The calls of a turn, in groups that may run together. */
export const lanes = (calls) => rule('fast.lanes', () => ({ names: calls.map((c) => c.name) }), () => calls.map((_c, i) => [i]));
/** Where the time of the last reply went, as a second line in Me, Voice. */
export const line = (t) => (t ? rule('fast.line', () => t, () => '') : '');

// ---- the line to the service, opened while he is still speaking or typing
let warmed = 0, used = 0, target = () => '', gather = () => {};
/** brain.js says which address is next, and what can be gathered ahead. */
export const setup = (o) => { target = o.target; gather = o.gather; };
export const usedNow = () => { used = Date.now(); };
/** He began to speak or to type. Nothing he says is sent: a connection is opened, without a request, and what Atlas needs to know about now is fetched. */
export function prepare() {
  try { gather(); } catch {}
  try {
    const now = Date.now();
    if (!host.warm || !rule('fast.warm', () => ({ now, warmed, used }), () => now - Math.max(warmed, used) > 30000)) return false;
    const url = target(); if (!url) return false;
    warmed = now; Promise.resolve(host.warm(url)).catch(() => {}); return true;
  } catch { return false; }
}
/** Was the line opened ahead of a request made now? */
export const ready = () => warmed > used && Date.now() - warmed < 60000;
