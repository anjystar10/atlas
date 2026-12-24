// Writes tools/mind-fixtures.json: what the Atlas Mind is made of (minddata.js, and build() of mind.js) and what Home
// puts first (homelist.js), as the PC's JavaScript answers. The Rust rules (rust/crates/atlas-rules: mind.rs, home.rs) are
// held to it.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { partsFrom, shapeOf, PARTS, MAX_NODES } from '../renderer/minddata.js';
import { homeItems, countLine } from '../renderer/homelist.js';
import { tokenOf } from '../renderer/bots.js';

const here = path.dirname(fileURLToPath(import.meta.url));

// mind.js draws, so it can't be loaded here; its build() needs nothing of that and is taken out of the file as it stands
const text = fs.readFileSync(path.join(here, '../renderer/mind.js'), 'utf8');
const from = text.indexOf('const mix = '), to = text.indexOf('// ------------------------------------------------------------------ how each state looks');
if (from < 0 || to < from) throw new Error("build() isn't where it was in mind.js");
const build = new Function('MAX_NODES', text.slice(from, to) + '\nreturn build;')(MAX_NODES);

const OPEN = new Set(['planned', 'confirmed']), WAITING = new Set(['awaiting_approval', 'awaiting_answer', 'needs_review']), RUNNING = 'running';
const many = (n) => Array.from({ length: n }, (_, i) => ({ text: 'Memory ' + i }));
const sources = [
  {},
  { memories: [{ text: 'Likes tea' }, { text: '  ' }, { text: 'Locker code\n is  on the\tfridge ' }, { text: 'x'.repeat(200) }],
    tasks: [{ title: 'Later', status: 'planned', startAt: 300, when: 'Friday' }, { title: 'No time', status: 'planned' }, { title: 'Soon', status: 'confirmed', startAt: 100, when: 'today 18:00' }, { title: 'Over', status: 'done', startAt: 1 }],
    bots: [{ id: 'mail', name: 'Inbox bot' }, { id: 'res', name: 'Research Bot' }, { id: 'idle', name: 'Planner' }],
    jobs: [{ specialist: 'mail', state: 'running' }, { specialist: 'mail', state: 'awaiting_approval' }, { specialist: 'res', state: 'running' }, { specialist: 'idle', state: 'running', parent: 'p' }],
    accounts: [{ name: 'Bybit', mode: 'demo' }, { name: 'Topstep', mode: 'live' }, { name: 'Bare' }],
    devices: [{ name: 'This PC', online: true }, { name: 'Phone' }], apps: [{ name: 'Gmail' }, { name: '' }] },
  { memories: many(5000), jobs: [{ specialist: 'x', state: 'running', parent: 'y' }] },
];
const parts = sources.map((s) => {
  const out = partsFrom({ ...s, openStates: OPEN, waiting: WAITING, running: RUNNING });
  return { src: { ...s, memories: s.memories && s.memories.length > 9 ? s.memories.length : (s.memories || []).map((m) => m.text) },
    out: out.map((p) => ({ id: p.id, count: p.count, items: p.items.slice(0, 5), busy: p.busy, needs: p.needs })), shape: shapeOf(out) };
});

// far too many numbers to keep: how many there are, one in 97, and the sum of each column
const round = (x) => Math.round(x * 1e4) / 1e4 || 0;
const sample = (a, w) => {
  const rows = a.length / w, sums = Array(w).fill(0), some = [];
  for (let i = 0; i < rows; i++) for (let k = 0; k < w; k++) sums[k] += a[i * w + k];
  for (let i = 0; i < rows; i += 97) some.push(Array.from(a.slice(i * w, i * w + w), round));
  return { rows, sums: sums.map((x) => Math.round(x * 10) / 10 || 0), every97: some };
};
const shapes = [[[0, 0, 0, 0, 0, 0], false], [[3, 2, 5, 1, 2, 4], false], [[5000, 12, 9, 2, 3, 30], false], [[0, 0, 0, 0, 0, 0], true], [[40, 8, 6, 1, 2, 11], true]].map(([counts, mini]) => {
  const s = build(PARTS.map((p, i) => ({ ...p, count: counts[i] })), mini);
  return { counts, mini, points: sample(s.pts, 10), lines: sample(s.seg, 15), places: s.places.map((p) => ({ at: p.at.map(round), nodes: p.nodes.length, last: (p.nodes.at(-1) || []).map(round) })) };
});

const NOW = 1_800_000_000_000, H = 3600e3;
const ask = (id, what, at = 0) => ({ id, state: 'awaiting_approval', goal: 'mail', updatedAt: NOW - at, specialist: 'b', approval: { req: 'r' + id, what, action: { name: 'email_send', args: { to: id } } } });
const task = (id, h, title = id) => ({ id, title, status: 'planned', ...(h === null ? {} : { startAt: NOW + h * H }) });
const homes = [
  { jobs: [], tasks: [] },
  { jobs: [1, 2, 3, 4, 5, 6].map((i) => ask('j' + i, 'Send email ' + i, i)), tasks: [task('t', 1)] },
  { jobs: [ask('a', 'Send it'), { id: 'd', state: 'completed', goal: 'Compare laptops', updatedAt: NOW - H }, { id: 'e', state: 'completed', goal: 'Newer', updatedAt: NOW - H / 2, specialist: 'b' }], tasks: [task('t', 2), task('u', 5)] },
  { jobs: [ask('a', 'word '.repeat(60)), { id: 'q', state: 'awaiting_answer', question: 'Which  one?', updatedAt: NOW - 9 }, { id: 'q2', state: 'awaiting_answer', updatedAt: NOW - 8 }, { id: 'r', state: 'needs_review', goal: 'Pay the bill', updatedAt: NOW - 7 }], tasks: [] },
  { jobs: [{ ...ask('h', 'no'), parent: 'x' }, { id: 'old', state: 'completed', goal: 'old', updatedAt: NOW - 20 * H }, { id: 'run', state: 'running', goal: 'busy', updatedAt: NOW }], tasks: [task('later', 30), task('soon', 2), task('late', -1), task('now', 0), task('none', null)] },
];
const home = homes.map((s) => ({
  jobs: s.jobs.map((j) => ({ ...j, who: j.specialist ? 'Inbox bot' : '', token: j.approval ? tokenOf(j.approval) : '' })), tasks: s.tasks, now: NOW,
  out: homeItems({ ...s, openStates: OPEN, nameOf: (j) => (j.specialist ? 'Inbox bot' : ''), when: (ms) => 'at ' + (ms - NOW) / H }, NOW),
}));

const out = { parts, shapes, home, counts: [0, 1, 3, 6, 7, 12].map((n) => [n, countLine(n)]) };
fs.writeFileSync(path.join(here, '../../tools/mind-fixtures.json'), JSON.stringify(out) + '\n');
console.log('wrote tools/mind-fixtures.json');
