// A yes counts only on a button he had time to see (R20-R1). When one request is answered, the next can slide into the same
// place, and the second click of a double click would allow that one too. So a button that says yes to a request carries
// data-yes="<where>:<which request>", and a press on it is dropped unless that button, for that request, has been in the
// same place for a moment. It is checked here, once, before any page's own code sees the press.

export const WAIT = 700;   // ms in one place
const NEAR = 3;            // px: a hover or a rounding isn't a move

/** Remembers how long each yes button has been where it is. [now] and the boxes are given, so it can be tested alone. */
export function tracker(wait = WAIT) {
  let seen = new Map();
  const near = (a, b) => a.every((v, i) => Math.abs(v - b[i]) <= NEAR);
  return {
    /** [boxes]: [key, [x, y]] of every yes button on screen now, by its middle (a pressed button shrinks around it). */
    look(boxes, now) {
      const next = new Map();
      for (const [key, box] of boxes) { const old = seen.get(key); next.set(key, old && near(old.box, box) ? old : { box, since: now }); }
      seen = next; return next.size;
    },
    /** Nothing has been seen yet: the window was put away. */
    clear() { seen = new Map(); },
    /** May a press on [key] count? [clicks]: which click of a quick row of clicks it is. */
    ok(key, now, clicks = 1) { const s = seen.get(key); return !!s && clicks <= 1 && now - s.since >= wait; },
  };
}

/** Starts watching this window's page. [say] is told when a press was dropped; [awake]: is the window on screen? Returns: start afresh. */
export function watch(say, awake = () => true, doc = document) {
  const t = tracker(); let timer = 0;
  const look = () => {
    const boxes = [], all = doc.querySelectorAll('[data-yes]');
    if (awake()) for (const el of all) {
      const r = el.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2, top = r.width && r.height ? doc.elementFromPoint(x, y) : null;
      if (top && el.contains(top)) boxes.push([el.dataset.yes, [x, y]]);   // really in view: not under the HUD, a box or the edge
    }
    t.look(boxes, performance.now()); const n = all.length;
    if (n && !timer) timer = setInterval(look, 100); else if (!n && timer) { clearInterval(timer); timer = 0; }
  };
  new MutationObserver(look).observe(doc.body, { childList: true, subtree: true });
  doc.addEventListener('click', (e) => {
    const b = e.target.closest && e.target.closest('[data-yes]'); if (!b) return;
    look();   // where it is at this very moment
    if (t.ok(b.dataset.yes, performance.now(), e.detail)) return;
    e.preventDefault(); e.stopImmediatePropagation(); say();
  }, true);
  look();
  return () => { t.clear(); look(); };
}
