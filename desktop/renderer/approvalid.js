// Which request a "yes" answers (R17). Every request for the user's OK has a number of its own and a fingerprint of
// exactly what was shown; an answer carries both, and counts only if they match the request waiting at that moment, once.
// Without it a yes that arrives late (from the other device, an old notification, a card drawn a moment ago) approves
// whatever the job happens to be asking by then, a payment included.
//
// Pure: no app imports, no clock. The phone's copy is ApprovalId.kt; both are held to tools/link-fixtures.json ("approvals").

/** Longest detail that is stored, shown and sent; what's cut still counts through the arguments' own hash. */
export const DETAIL_MAX = 6000;
/** A notification or small card may offer Allow only when it shows all of it: up to this many characters. */
export const NOTE_MAX = 600;

const K = new Uint32Array(64), H0 = new Uint32Array(8);
{ // the first 64 primes' cube roots and the first 8's square roots, as SHA-256 defines them
  const frac = (x) => ((x - Math.floor(x)) * 4294967296) >>> 0; let n = 2, i = 0;
  while (i < 64) { let prime = true; for (let d = 2; d * d <= n; d++) if (n % d === 0) { prime = false; break; } if (prime) { if (i < 8) H0[i] = frac(Math.sqrt(n)); K[i++] = frac(Math.cbrt(n)); } n++; }
}
/** SHA-256 of a text (as UTF-8), in hex. Here because the browser's own is only available asynchronously. */
export function sha256(text) {
  const src = new TextEncoder().encode(String(text)), len = src.length, b = new Uint8Array(((len + 72) >> 6) << 6);
  b.set(src); b[len] = 0x80; const v = new DataView(b.buffer); v.setUint32(b.length - 8, Math.floor(len / 536870912)); v.setUint32(b.length - 4, (len << 3) >>> 0);
  const h = Uint32Array.from(H0), w = new Uint32Array(64), r = (x, n) => (x >>> n) | (x << (32 - n));
  for (let o = 0; o < b.length; o += 64) {
    for (let i = 0; i < 16; i++) w[i] = v.getUint32(o + i * 4);
    for (let i = 16; i < 64; i++) { const x = w[i - 15], y = w[i - 2]; w[i] = w[i - 16] + (r(x, 7) ^ r(x, 18) ^ (x >>> 3)) + w[i - 7] + (r(y, 17) ^ r(y, 19) ^ (y >>> 10)); }
    let [a, c, d, e, f, g, i2, j] = h;
    for (let i = 0; i < 64; i++) {
      const t1 = (j + (r(f, 6) ^ r(f, 11) ^ r(f, 25)) + ((f & g) ^ (~f & i2)) + K[i] + w[i]) | 0, t2 = ((r(a, 2) ^ r(a, 13) ^ r(a, 22)) + ((a & c) ^ (a & d) ^ (c & d))) | 0;
      j = i2; i2 = g; g = f; f = (e + t1) | 0; e = d; d = c; c = a; a = (t1 + t2) | 0;
    }
    [a, c, d, e, f, g, i2, j].forEach((x, i) => { h[i] += x; });
  }
  return [...h].map((x) => x.toString(16).padStart(8, '0')).join('');
}

/** A value as text that is the same whatever order its fields came in. */
export function canonical(v) {
  if (Array.isArray(v)) return '[' + v.map(canonical).join(',') + ']';
  if (v && typeof v === 'object') return '{' + Object.keys(v).sort().filter((k) => v[k] !== undefined).map((k) => JSON.stringify(k) + ':' + canonical(v[k])).join(',') + '}';
  return v === undefined ? 'null' : JSON.stringify(v);
}
/** The action itself (the tool and every argument), as a hash. */
export const actionHash = (tool, args) => sha256(canonical([tool || null, args || {}]));

// these only point at something on a page or screen, or at a draft; the sentence and [extra] say what it is
const POINTERS = new Set(['target', 'element', 'draft_id']);
/**
 * What the sentence [what] leaves out: every argument in full (the whole command, the whole text), one per line.
 * [extra]: said instead, where the arguments only name the thing (an email draft: who to, the subject, the text). [max]: how much of it.
 */
export function detailOf(tool, args, what, extra = '', max = DETAIL_MAX) {
  let d = String(extra || '');
  if (!d && tool && !String(tool).startsWith('trade_')) {
    const vals = Object.keys(args || {}).sort().filter((k) => !POINTERS.has(k) && args[k] != null && args[k] !== '').map((k) => [k, typeof args[k] === 'string' ? args[k] : canonical(args[k])]);
    if (vals.some(([, v]) => !String(what).includes(v))) d = vals.map(([k, v]) => `${k}: ${v}`).join('\n');
  }
  return d.length > max ? d.slice(0, max) + `\n…(${d.length - max} more characters)` : d;
}
/** The fingerprint of what was shown: the sentence, the detail and the action's hash. */
export const fingerprint = (what, detail, action) => sha256([what, detail, action].map((s) => { const t = String(s || ''); return t.length + ':' + t; }).join('|'));
/** All that was shown fits in a notification or a small card. */
export const fits = (what, detail) => String(what || '').length + String(detail || '').length <= NOTE_MAX;

/**
 * What an answer from the other device means here. [waiting]: { req, fp } of the request waiting now, or null.
 * 'approve' only when the yes names exactly that request. 'unnamed': a yes from a version that can't say what it
 * answers. 'changed': a yes to something else. A no is safe, so it counts whatever it names. 'none': nothing waits.
 */
export function judge(waiting, m) {
  if (!waiting) return 'none';
  if (!m || m.allow !== true) return 'deny';
  if (typeof m.req !== 'string' || typeof m.fp !== 'string' || !m.req || !m.fp) return 'unnamed';
  return m.req === waiting.req && m.fp === waiting.fp ? 'approve' : 'changed';
}
export const UPDATE_BOTH = "Update Atlas on both devices: this yes didn't say what it was for, so it didn't count.";

// ---- a yes in the chat (typed or spoken): only for a request Atlas's last reply really put to the user (R16-R10)

const plain = (s) => String(s || '').replace(/[*_`“”"'‘’\\]/g, '').replace(/\s+/g, ' ').trim().replace(/[\s?.!:]+$/, '').toLowerCase();
/** Is [what] one whole line, or one whole quotation, of [reply]? Never just some of its words: "Pay 50" is not in "Pay 500 dollars". */
export function saysWhole(reply, what) {
  const t = plain(what); if (!t) return false;
  const parts = String(reply || '').split('\n').map((l) => l.replace(/^[\s>*#-]+/, '').replace(/^waiting for your ok:[\s*]*/i, ''));
  for (const re of [/“([^”]*)”/g, /"([^"]*)"/g]) for (const m of String(reply || '').matchAll(re)) parts.push(m[1]);
  return parts.some((x) => plain(x) === t);
}
const REF = /\[((?:bot|phone|laptop):[\w-]*|chat\d+)\]/g;
/**
 * All of a request is shown, whatever its length. Only one longer than this, or one whose detail was cut or couldn't be read
 * before it came here ([detailOf], formread.js), isn't whole, and then a yes doesn't count (V127-R4, ONE-S2).
 */
const ALL = 20000, CUT = /\n…\((?:\d+ more characters|not all of it could be read)\)$/, whole = (x) => String(x.detail || '').length <= ALL && !CUT.test(String(x.detail || ''));
/** A link is shown as it's written, so its address is there to be read, not only its words (ONE-S5). */
const withAddress = (s) => s.replace(/\]\((?=https?:\/\/)/gi, ']\\(');
/**
 * The end of a reply: what it put to the user. [items]: the requests in the brief it was written from that still wait,
 * [{ token, ref, what, detail }]. A request counts as put when the AI ends with its [ref] (in [raw], the reply as the AI
 * wrote it) or gives its whole sentence as a line or quotation of its own. [must]: the one it had to ask about (a yes was
 * turned down for it, or it was made just now). The app then shows each in full, word for word, and takes the refs out.
 * If any of them couldn't be shown whole, none is told: the text says so, and where it can be allowed.
 * Returns { text, told }: only [told] can be answered by the next plain yes, and only when it is one.
 */
export function closing(reply, items, must = null, raw = reply) {
  const refs = new Set([...String(raw || '').matchAll(REF)].map((m) => m[1]));
  let text = String(reply || '').replace(REF, '').replace(/[ \t]+$/gm, '').trim();
  const put = items.filter((x) => plain(x.what) && (x.token === must || (!must && refs.has(x.ref)) || saysWhole(text, x.what)));
  for (const x of put) {
    const d = String(x.detail || '');
    if (d || !saysWhole(text, x.what)) text += `${text ? '\n\n' : ''}**Waiting for your OK:** ${x.what}${d ? '\n' + d.slice(0, ALL) : ''}`;
    if (!whole(x)) text += "\n\n**This isn't all of it, so a yes here doesn't count.** " + (x.ref.startsWith('chat') ? "It can't be allowed from the chat like this." : 'Look at it on its card, and allow it there.');
  }
  return { text: put.length ? withAddress(text) : text, told: put.every(whole) ? put.map((x) => x.token) : [] };
}
/** Which request a plain yes answers: the only one that was put to the user, if it still waits ([waiting]: tokens). null: none, or unclear. */
export function answered(told, waiting) { return told.length === 1 && waiting.includes(told[0]) ? told[0] : null; }
/** The user's own words are about how freely Atlas acts: a plain "yes" to something else must not turn the level up. */
export const aboutLevel = (text) => /\b(careful|balanced|auto ?pilot|autonomy|permissions?|ask(ing)? (me )?less|without asking|stop asking|don'?t ask)\b/i.test(String(text || ''));
/** The user's own words are about a bot's budget. */
export const aboutBudget = (text) => /\bbudget\b|\bmore (time|calls|minutes)\b|\b(give|let|allow)\b.{0,40}\bmore\b/i.test(String(text || ''));
