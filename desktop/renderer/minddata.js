// What the Atlas Mind (mind.js) is made of, with no screen in it, so it can be tested: six clusters, and in each of
// them only things that are really in Atlas. A cluster with nothing in it stays a single faint point: the Mind never
// shows made-up memories or bots.

export const MAX_NODES = 90;   // drawn per cluster; the count shown is always the true one

const clean = (s) => String(s ?? '').replace(/\s+/g, ' ').trim().slice(0, 90);
const list = (xs, f) => (Array.isArray(xs) ? xs : []).map(f).filter((x) => x && x.title);

/** The clusters, in the order they sit around the core. [tab]: where "Open" goes. */
export const PARTS = [
  { id: 'memories', name: 'Memories', tab: 'me', color: [0.62, 0.42, 1], angle: 127, depth: 0.35, about: 'What you asked Atlas to remember.', none: 'Nothing remembered yet. Say "remember that…".' },
  { id: 'reminders', name: 'Reminders', tab: 'log', color: [1, 0.36, 0.62], angle: 49, depth: -0.3, about: 'What is coming up.', none: 'No reminders waiting.' },
  { id: 'bots', name: 'Bots', tab: 'bots', color: [0.2, 0.86, 1], angle: 7, depth: 0.4, about: 'Your team, and what it is doing.', none: 'No bots yet.' },
  { id: 'trading', name: 'Trading', tab: 'me', color: [0.22, 1, 0.62], angle: -44, depth: -0.25, about: 'The trading accounts you connected.', none: 'No trading account connected.' },
  { id: 'devices', name: 'Devices', tab: 'me', color: [0.32, 0.5, 1], angle: -124, depth: 0.3, about: 'The devices Atlas runs on.', none: 'Only this PC.' },
  { id: 'apps', name: 'Apps', tab: 'me', color: [1, 0.52, 0.34], angle: 174, depth: -0.35, about: 'Services Atlas can use for you.', none: 'Nothing connected yet.' },
];

/**
 * [src]: { memories, tasks, openStates, bots, jobs, waiting, running, accounts, devices, apps }, each as Atlas keeps it.
 * Returns PARTS with items ({ title, note }), their true count, and whether something in them is working or needs you.
 */
export function partsFrom(src = {}) {
  const open = src.openStates || new Set(), waiting = src.waiting || new Set();
  const jobs = (Array.isArray(src.jobs) ? src.jobs : []).filter((j) => j && !j.parent);
  const items = {
    memories: list([...(src.memories || [])].reverse(), (m) => ({ title: clean(m && m.text) })),
    reminders: list((src.tasks || []).filter((t) => t && open.has(t.status)).sort((a, b) => (a.startAt ?? Infinity) - (b.startAt ?? Infinity)), (t) => ({ title: clean(t.title), note: t.when || '' })),
    bots: list(src.bots, (b) => {
      const mine = jobs.filter((j) => j.specialist === (b && b.id));
      return { title: clean(b && b.name), note: mine.some((j) => waiting.has(j.state)) ? 'Needs you' : mine.some((j) => j.state === src.running) ? 'Working' : '' };
    }),
    trading: list(src.accounts, (a) => ({ title: clean(a && (a.name || a.label || a.id)), note: a && a.mode ? String(a.mode).toUpperCase() : '' })),
    devices: list(src.devices, (d) => ({ title: clean(d && d.name), note: d && d.online ? 'Online' : '' })),
    apps: list(src.apps, (a) => ({ title: clean(a && a.name) })),
  };
  const needs = jobs.some((j) => waiting.has(j.state)), works = jobs.some((j) => j.state === src.running);
  return PARTS.map((p) => ({ ...p, items: items[p.id], count: items[p.id].length, busy: p.id === 'bots' && works, needs: p.id === 'bots' && needs }));
}

/** Changes only when the picture has to be built again (not when a bot starts or stops). */
export const shapeOf = (parts) => parts.map((p) => `${p.id}:${Math.min(p.count, MAX_NODES)}`).join('|');
