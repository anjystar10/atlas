// A service that turns a request down sometimes quotes the key it was sent ("Incorrect API key provided: …"). That
// sentence is shown in the chat, saved, synced and logged, so the key must be out of it first. scrubKeys (brain.js)
// knows keys by their shape (sk-…, AIza…), but Mistral's, Cohere's and most custom services' keys have no telling shape.
// Here the exact key that was sent is known, so that text is what gets replaced with [key] (review P3-R20):
//   - mask(text, secrets): for an error text. The whole key in any form it may come back in (as it is, URL-encoded, with
//     JSON's "\/", in another case, after "Bearer "), and pieces of it: cut short, "abcd…wxyz", "ending in wxyz".
//   - maskExact(text, secrets): for an answer that worked, where only a whole, long key is worth looking for.
//   - secretsIn(url, headers): what in a request is secret. cleanSaved(text, keys): a saved JSON file from an older Atlas.
// The same rules as KeyEcho.kt on the phone; tools/key-echo-fixtures.json holds both to the same answers. The main
// process uses this very file too (../keyecho.js reads it), so it imports nothing and touches nothing outside itself.

export const MASK = '[key]';
/** Shorter than this isn't treated as a secret at all; shorter than WORDY only counts as a word of its own. */
const LEAST = 4, WORDY = 8;
/** A key at least this long is also looked for in pieces; a piece this long (PIECE) is enough by itself. */
const PIECES_FROM = 12, PIECE = 8;
/** In an answer that worked, and in saved chats, only whole keys this long are replaced: "local" may be a word. */
const LONG = 16;

const esc = (s) => s.replace(/[\\^$.*+?()[\]{}|/-]/g, '\\$&');
const alnum = (c) => c !== undefined && /[A-Za-z0-9]/.test(c);
/** Every byte that isn't a letter, digit or - _ . ~ as %XX (the strictest URL encoding; hex is matched in either case). */
const pct = (s) => [...new TextEncoder().encode(s)].map((b) => (/[A-Za-z0-9_.~-]/.test(String.fromCharCode(b)) ? String.fromCharCode(b) : '%' + b.toString(16).toUpperCase().padStart(2, '0'))).join('');
const unpct = (s) => { try { return decodeURIComponent(s.replace(/\+/g, '%20')); } catch { return s; } };

/** The secrets themselves: trimmed, without "Bearer " before them, and the password out of a "Basic …" header. */
function cores(secrets) {
  const out = new Set();
  for (const s of secrets || []) {
    const raw = String(s ?? '').trim();
    const m = /^(bearer|basic|token|apikey|api-key|key|bot)\s+(.+)$/i.exec(raw);
    const core = m ? m[2].trim() : raw;
    out.add(core);
    if (m && m[1].toLowerCase() === 'basic') {
      try { const plain = atob(core); const at = plain.indexOf(':'); if (at >= 0) { out.add(plain); out.add(plain.slice(at + 1) || plain.slice(0, at)); } } catch {}
    }
  }
  return [...out].filter((c) => c.length >= LEAST).sort((a, b) => b.length - a.length || (a < b ? -1 : 1));
}
const formsOf = (core) => [...new Set([core, pct(core), core.replace(/\//g, '\\/')])];

function whole(text, list, least) {
  const forms = [...new Set(list.filter((c) => c.length >= least).flatMap(formsOf))].sort((a, b) => b.length - a.length || (a < b ? -1 : 1));
  let t = text;
  for (const f of forms) t = t.replace(new RegExp(f.length < WORDY ? `(?<![A-Za-z0-9])${esc(f)}(?![A-Za-z0-9])` : esc(f), 'gi'), () => MASK);
  return t;
}

/** "abcd…wxyz", "abcd****wxyz", "...wxyz": what stands on either side of the gap, when it's the key's own start or end. */
function gaps(text, key) {
  const GAP = /(?:\[?(?:\.{2,}|\u2026)\]?|\*+|\u2022+|[xX]{4,}|#{3,})+/g;
  let out = '', last = 0;
  for (let m; (m = GAP.exec(text));) {
    const s = m.index, e = s + m[0].length;
    let head = 0, tail = 0;
    for (let n = Math.min(key.length, s - last); n >= 2; n--) if (key.startsWith(text.slice(s - n, s)) && !alnum(text[s - n - 1])) { head = n; break; }
    for (let n = Math.min(key.length, text.length - e); n >= 2; n--) if (key.endsWith(text.slice(e, e + n)) && !alnum(text[e + n])) { tail = n; break; }
    if (!(head && tail) && Math.max(head, tail) < 4) continue;
    out += text.slice(last, s - head) + MASK; last = e + tail; GAP.lastIndex = last;
  }
  return out + text.slice(last);
}

/** "ending in wxyz", "the key abcd": a short piece named as one, when it is the key's own start or end. */
function named(text, key) {
  const NAMED = /\b(ending|ends|end|last|starting|starts|begins|beginning|prefix|suffix|key|token|secret|password|provided|credentials?)\b([^A-Za-z0-9]{0,4}(?:(?:in|with|is|are|was|of|by|characters?|digits?|four|4)\b[^A-Za-z0-9]{1,4}){0,3})([A-Za-z0-9_-]{4,})/gi;
  let out = '', last = 0;
  for (let m; (m = NAMED.exec(text));) {
    const at = m.index + m[1].length + m[2].length;
    if (!key.startsWith(m[3]) && !key.endsWith(m[3])) { NAMED.lastIndex = m.index + m[1].length; continue; }
    out += text.slice(last, at) + MASK; last = at + m[3].length; NAMED.lastIndex = last;
  }
  return out + text.slice(last);
}

/** Any run of PIECE or more characters that is part of the key: a key that was cut in part. */
function runs(text, key) {
  if (key.length < PIECE) return text;
  const grams = new Set(); for (let i = 0; i + PIECE <= key.length; i++) grams.add(key.slice(i, i + PIECE));
  let out = '', last = 0;
  for (let i = 0; i + PIECE <= text.length;) {
    if (!grams.has(text.slice(i, i + PIECE))) { i++; continue; }
    let e = i + PIECE; while (e < text.length && key.includes(text.slice(i, e + 1))) e++;
    out += text.slice(last, i) + MASK; last = i = e;
  }
  return out + text.slice(last);
}

/** An error text with every trace of [secrets] out of it. Mask first, shorten after: a cut key is harder to recognise. */
export function mask(text, secrets) {
  let t = String(text ?? '');
  const list = cores(secrets);
  if (!t || !list.length) return t;
  t = whole(t, list, LEAST);
  for (const c of list) {
    if (c.length < PIECES_FROM) continue;
    for (const f of formsOf(c)) t = runs(named(gaps(t, f), f), f);
  }
  return t;
}

/** An answer that worked, with whole keys out of it (a service that shows back the request it got). */
export function maskExact(text, secrets) {
  const t = String(text ?? '');
  return t ? whole(t, cores(secrets), LONG) : t;
}

const SECRET_NAME = /auth|key|token|secret|pass|cookie|credential|session|signature|\bsig\b/i;
const PLAIN_NAME = /^(accept.*|content-.*|user-agent|referer|origin|host|http-referer|x-title)$/i;
/**
 * What is secret in a request: headers named like one (or holding a long mixed value, for a service's own header name),
 * and in the address a password or a key in the query.
 */
export function secretsIn(url, headers) {
  const out = [];
  for (const [k, v] of Object.entries(headers || {})) {
    const s = String(v ?? '');
    if (PLAIN_NAME.test(k)) continue;
    if (/cookie/i.test(k)) for (const part of s.split(';')) { const v2 = part.slice(part.indexOf('=') + 1).trim(); if (v2.length >= PIECE) out.push(v2); }
    else if (SECRET_NAME.test(k) || (s.length >= 20 && !/\s|\\|:\/\/|^\//.test(s) && /[0-9]/.test(s) && /[A-Za-z]/.test(s))) out.push(s);
  }
  const u = String(url ?? '');
  const who = /^[a-z][a-z0-9+.-]*:\/\/([^/?#@]*)@/i.exec(u);
  if (who) { const at = who[1].indexOf(':'); out.push(unpct(at < 0 ? who[1] : who[1].slice(at + 1))); }
  const q = u.indexOf('?');
  if (q >= 0) for (const part of u.slice(q + 1).split('#')[0].split('&')) { const at = part.indexOf('='); if (at > 0 && SECRET_NAME.test(part.slice(0, at))) out.push(unpct(part.slice(at + 1))); }
  return out.filter((s) => s.trim());
}

/**
 * A saved JSON file (a chat, the bots' journal) as an older Atlas may have left it: a whole key quoted in a reply, a step
 * or a report becomes [key]. The user's own messages stay as he wrote them, and a file with no key in it, or one that
 * isn't JSON, comes back untouched.
 */
export function cleanSaved(text, keys) {
  const list = cores(keys);
  if (!text || !list.length || whole(text, list, LONG) === text) return text;
  let touched = false;
  const walk = (v) => {
    if (typeof v === 'string') { const n = whole(v, list, LONG); if (n !== v) touched = true; return n; }
    if (Array.isArray(v)) return v.map(walk);
    if (v && typeof v === 'object') { if (v.user === true || v.from === 'user') return v; for (const k of Object.keys(v)) v[k] = walk(v[k]); }
    return v;
  };
  try { const out = JSON.stringify(walk(JSON.parse(text))); return touched ? out : text; } catch { return text; }
}
