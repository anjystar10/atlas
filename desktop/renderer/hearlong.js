// Long talk: one recording cut into overlapping pieces, each small enough for every speech service, and their words
// joined again without doubling or losing any (board item R22). Pure: frames in, frames out. The phone's copy is
// HearLong.kt; both are held to tools/hearing-fixtures.json.
//
// Where to cut: in the longest pause between 35 and 55 seconds. Both pieces then share up to a second of that quiet, so
// no word is cut or heard twice, and the words are simply put one after the other. When he never paused, the pieces
// share 3 seconds of speech instead, and the words both of them have are kept once.

export const FRAME_MS = 20;
/** The most he can say at once. He's told a minute before, and when it's reached. */
export const LONGEST_MS = 10 * 60_000;
const PIECE = 55_000 / FRAME_MS, EARLIEST = 35_000 / FRAME_MS, PAUSE = 300 / FRAME_MS, QUIET_SHARE = 500 / FRAME_MS, VOICE_SHARE = 3000 / FRAME_MS;

/** [loud]: per frame, whether it was voice. The pieces of [from, to): { from, to, voiced } (voiced: it starts with speech the last piece has too). */
export function pieces(loud, from = 0, to = loud.length) {
  const out = []; let s = from, voiced = false;
  while (to - s > PIECE) {
    let best = 0, at = 0, run = 0;
    for (let i = s + EARLIEST; i < s + PIECE; i++) { run = loud[i] ? 0 : run + 1; if (run > best) { best = run; at = i + 1 - run; } }
    if (best >= PAUSE) {
      const mid = at + (best >> 1), half = Math.min(best >> 1, QUIET_SHARE);
      out.push({ from: s, to: mid + half, voiced }); s = mid - half; voiced = false;
    } else { out.push({ from: s, to: s + PIECE, voiced }); s = s + PIECE - VOICE_SHARE; voiced = true; }
  }
  out.push({ from: s, to, voiced });
  return out;
}

const norm = (w) => w.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '');
const REACH = 24, EDGE = 3;
/**
 * [a] then [b]. [voiced]: they share about 3 seconds of speech, so the words both have are kept once. At the edge of a
 * piece a word can be cut in half; up to 3 such words are dropped, because the other piece heard them whole.
 * Returns { text, doubt }: doubt when the shared words weren't the same in both, or couldn't be found (then both are
 * kept: a word twice is better than a word lost).
 */
export function join(a, b, voiced) {
  const A = String(a || '').trim().split(/\s+/).filter(Boolean), B = String(b || '').trim().split(/\s+/).filter(Boolean);
  if (!A.length || !B.length) return { text: (A.length ? A : B).join(' '), doubt: voiced };
  if (!voiced) return { text: [...A, ...B].join(' '), doubt: false };
  const x = A.map(norm), y = B.map(norm); let best = null;
  for (let i = Math.max(0, x.length - REACH); i < x.length; i++) for (let j = 0; j <= Math.min(EDGE, y.length - 1); j++) {
    let k = 0; while (i + k < x.length && j + k < y.length && k < REACH && x[i + k] && x[i + k] === y[j + k]) k++;
    const spare = x.length - i - k + j;
    if (!k || x.length - i - k > EDGE || (k === 1 && (spare > 1 || x[i].length < 4))) continue;
    if (!best || k > best.k || (k === best.k && spare < best.spare)) best = { i, j, k, spare };
  }
  if (!best) return { text: [...A, ...B].join(' '), doubt: true };
  return { text: [...A.slice(0, best.i + best.k), ...B.slice(best.j + best.k)].join(' '), doubt: best.spare > 0 };
}
/** The words of every piece as one text: { text, doubt }. [parts]: [{ text, voiced }]. */
export function joinAll(parts) {
  let text = '', doubt = false;
  parts.forEach((p, i) => { if (!i) { text = String(p.text || '').trim(); return; } const r = join(text, p.text, p.voiced); text = r.text; doubt = doubt || r.doubt; });
  return { text, doubt };
}

export const OPENING = 'Getting the microphone ready…', LISTENING = 'Listening…', STILL = 'Still listening…',
  LAST_MINUTE = 'Still listening… less than a minute left', FULL = "That's 10 minutes, the most I can hear at once. Writing it down…", AGAIN = 'That didn’t get through. Trying again…';
const CUES = [OPENING, LISTENING, STILL, LAST_MINUTE, FULL, AGAIN];
/** What to show while the microphone is open: [ms] since it opened, [pausing]: he has paused mid-sentence. */
export const cue = (ms, pausing) => (ms >= LONGEST_MS - 60_000 ? LAST_MINUTE : pausing || ms >= 45_000 ? STILL : LISTENING);
/** One of these lines, not words he said. */
export const isCue = (t) => CUES.includes(t);
