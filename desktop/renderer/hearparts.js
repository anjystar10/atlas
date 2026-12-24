// A recording from the phone, sent over the Device Link in slices (the relay takes about 1.5 MB at once), put together
// again. Pure, and strict: a slice that doesn't fit the rest is refused, and a recording never finished is forgotten.
export const PART = 900_000, MOST = 4, FORGET_MS = 60_000;
export function createParts(now = Date.now) {
  const open = new Map();
  return {
    /** The whole { wav, hint, language } once the last slice is in; null while some are missing; throws when they don't fit. */
    add(m) {
      for (const [k, v] of open) if (now() - v.at > FORGET_MS) open.delete(k);
      const n = m.parts, i = m.part, key = `${m.from}|${m.tid}`;
      if (!Number.isInteger(n) || n < 1 || n > MOST || !Number.isInteger(i) || i < 0 || i >= n || typeof m.wav !== 'string' || !m.wav || m.wav.length > PART) { open.delete(key); throw new Error("that recording didn't arrive whole"); }
      const r = open.get(key) || { got: Array(n).fill(null), at: now() };
      if (r.got.length !== n) { open.delete(key); throw new Error("that recording didn't arrive whole"); }
      r.got[i] = m.wav; open.set(key, r);
      if (!open.has(key) || r.got.some((x) => x === null)) { while (open.size > 4) open.delete(open.keys().next().value); return null; }
      open.delete(key);
      return { wav: r.got.join(''), hint: String(m.hint || '').slice(0, 2000), language: String(m.language || 'auto').slice(0, 20) };
    },
    get size() { return open.size; },
  };
}
