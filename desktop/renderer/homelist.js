// What Home puts first, with no screen in it: what waits for the user, then what is due, then what got finished.
import { S, WAITING_ON_USER, tokenOf } from './bots.js';
import { SHOWN } from './allowsize.js';
import { rule, strict } from './rules.js';

const DAY = 86400000;
const clean = (s) => String(s ?? '').replace(/\s+/g, ' ').trim();
const clip = (s, n) => { const t = clean(s); return t.length > n ? t.slice(0, n - 1).trimEnd() + '…' : t; };

/**
 * [src]: { jobs, tasks, openStates, nameOf(job), when(ms) }. Waiting things are never left out; the rest fills up to [max].
 * Each: { kind: 'approval' | 'question' | 'check' | 'late' | 'due' | 'done', id, title, note, token? }
 */
function homeItems(src, now, max = 4) {
  const top = (src.jobs || []).filter((j) => j && !j.parent), who = (j) => (src.nameOf && src.nameOf(j)) || 'A bot';
  const waiting = top.filter((j) => WAITING_ON_USER.has(j.state)).sort((a, b) => (a.updatedAt || 0) - (b.updatedAt || 0)).map((j) => {
    if (j.state === S.AWAITING_APPROVAL && j.approval) return { kind: 'approval', id: j.id, title: clip(j.approval.what, SHOWN), note: `${who(j)} is waiting for your OK`, token: tokenOf(j.approval) };
    if (j.state === S.AWAITING_ANSWER) return { kind: 'question', id: j.id, title: clip(j.question || 'It has a question', SHOWN), note: `${who(j)} is asking` };
    return { kind: 'check', id: j.id, title: clip(j.goal, SHOWN), note: `${who(j)} needs you to check this` };
  });
  const open = (src.tasks || []).filter((t) => t && src.openStates.has(t.status) && Number.isFinite(t.startAt) && t.startAt < now + DAY).sort((a, b) => a.startAt - b.startAt)
    .map((t) => ({ kind: t.startAt <= now ? 'late' : 'due', id: t.id, title: clip(t.title, SHOWN), note: src.when(t.startAt) }));
  const done = top.filter((j) => j.state === S.COMPLETED && now - (j.updatedAt || 0) < DAY / 2).sort((a, b) => b.updatedAt - a.updatedAt)
    .map((j) => ({ kind: 'done', id: j.id, title: clip(j.goal, SHOWN), note: `${who(j)} finished` }));
  return [...waiting, ...[...open, ...done].slice(0, Math.max(0, max - waiting.length))];
}

const WORDS = ['', 'One thing.', 'Two things.', 'Three things.', 'Four things.', 'Five things.', 'Six things.'];
/** The line under the greeting: how many there are, in words. */
const countLine = (n) => (n === 0 ? 'Nothing needs you.' : WORDS[n] || `${n} things.`);

// ------------------------------------------------------------------ Rust decides (rules.js)
//
// The functions above are the JavaScript copies; what the rest of the app imports is below: Rust first, the copy when Rust can't.
const homeItemsR = (src, now, max = 4) => strict('home.items', () => ({ now, max,
  jobs: (src.jobs || []).filter((j) => j && !j.parent).map((j) => ({ id: j.id, who: (src.nameOf && src.nameOf(j)) || '', goal: clean(j.goal), state: j.state, what: j.approval ? clean(j.approval.what) : undefined, token: j.state === S.AWAITING_APPROVAL && j.approval ? tokenOf(j.approval) : undefined, question: clean(j.question), updatedAt: j.updatedAt || 0 })),
  tasks: (src.tasks || []).filter((t) => t && src.openStates.has(t.status) && Number.isFinite(t.startAt)).map((t) => ({ id: t.id, title: clean(t.title), startAt: t.startAt })) }),
  () => homeItems(src, now, max), (_r, own) => own, (out) => out.map((x) => (x.kind === 'late' || x.kind === 'due' ? { ...x, note: src.when(Number(x.note)) } : x)));
const countLineR = (n) => rule('home.countLine', () => ({ n }), () => countLine(n));
export { homeItemsR as homeItems, countLineR as countLine };
