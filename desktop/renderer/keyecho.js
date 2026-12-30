// A service that turns a request down sometimes quotes the key it was sent ("Incorrect API key provided: …"). That
// sentence is shown in the chat, saved, synced and logged, so the key must be out of it first. scrubKeys (brain.js)
// knows keys by their shape (sk-…, AIza…), but Mistral's, Cohere's and most custom services' keys have no telling shape.
// Here the exact key that was sent is known, so that text is what gets replaced with [key] (review P3-R20):
//   - mask(text, secrets): for an error text. The whole key in any form it may come back in (as it is, URL-encoded, with
//     JSON's or HTML's escapes, in groups of four, inside base64, after "Bearer "), and pieces of it: cut short,
//     "abcd…wxyz", "ending in wxyz". Capitals never matter. Only the first LIMIT characters are kept.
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
/** An error is cut here: nobody reads further, and a hostile answer must not keep the app busy (review R24-R7). */
const LIMIT = 64 * 1024;
/** What stands beside a gap ("abcd…") is looked at this far; longer pieces are found by themselves. */
const BESIDE = 64;

const esc = (s) => s.replace(/[\\^$.*+?()[\]{}|/-]/g, '\\$&');
const alnum = (c) => c !== undefined && /[A-Za-z0-9]/.test(c);
/** Small letters for A-Z only, so a text never changes its length. */
const lower = (s) => s.replace(/[A-Z]/g, (c) => c.toLowerCase());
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
const HTML = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };
/** The ways a service writes the same key: as it is, in a web address, in JSON (three habits), on an HTML page. */
const formsOf = (core) => {
  const json = core.replace(/["\\]/g, '\\$&');
  return [...new Set([core, pct(core), core.replace(/\//g, '\\/'), json, json.replace(/\//g, '\\/'),
    json.replace(/[&<>]/g, (c) => '\\u00' + c.charCodeAt(0).toString(16).padStart(2, '0')), core.replace(/[&<>"']/g, (c) => HTML[c])])];
};

function whole(text, list, least) {
  const forms = [...new Set(list.filter((c) => c.length >= least).flatMap(formsOf))].sort((a, b) => b.length - a.length || (a < b ? -1 : 1));
  let t = text;
  for (const f of forms) t = t.replace(new RegExp(f.length < WORDY ? `(?<![A-Za-z0-9])${esc(f)}(?![A-Za-z0-9])` : esc(f), 'gi'), () => MASK);
  return t;
}

/** The key in groups of four, as app passwords are shown ("abcd efgh ijkl mnop"), whichever way it was sent. */
function grouped(text, list) {
  let t = text;
  for (const c of list) {
    const bare = c.replace(/[ \t]/g, '');
    if (bare.length < PIECES_FROM) continue;
    t = t.replace(new RegExp(bare.match(/.{1,4}/gs).map(esc).join('[ \\u00a0\\t\\r\\n-]{0,2}'), 'gi'), () => MASK);
  }
  return t;
}

/** Base64 that holds the key, alone or among other things: a "Basic …" header, a mail sign-in's "AUTH PLAIN …". */
function encoded(text, list) {
  const bytes = list.filter((c) => c.length >= WORDY - 2).map((c) => String.fromCharCode(...new TextEncoder().encode(c)));
  if (!bytes.length) return text;
  return text.replace(/[A-Za-z0-9+/_-]{11,}={0,2}/g, (run) => {
    const b64 = run.replace(/=+$/, '').replace(/-/g, '+').replace(/_/g, '/');
    for (let at = 0; at < 4; at++) {   // something may stand glued before it
      const part = b64.slice(at); let plain;
      try { plain = atob(part.length % 4 === 1 ? part.slice(0, -1) : part); } catch { continue; }
      if (bytes.some((c) => lower(plain).includes(lower(c)) || (c.length >= PIECES_FROM && runs(plain, c) !== plain))) return MASK;
    }
    return run;
  });
}

/** "abcd…wxyz", "abcd****wxyz", "...wxyz": what stands on either side of the gap, when it's the key's own start or end. */
function gaps(text, key) {
  const GAP = /(?:\[?(?:\.{2,}|\u2026)\]?|\*+|\u2022+|[xX]{4,}|#{3,})+/g;
  const low = lower(text), k = lower(key);
  let out = '', last = 0;
  for (let m; (m = GAP.exec(text));) {
    const s = m.index, e = s + m[0].length;
    let head = 0, tail = 0;
    for (let n = Math.min(k.length, s - last, BESIDE); n >= 2; n--) if (k.startsWith(low.slice(s - n, s)) && !alnum(text[s - n - 1])) { head = n; break; }
    for (let n = Math.min(k.length, text.length - e, BESIDE); n >= 2; n--) if (k.endsWith(low.slice(e, e + n)) && !alnum(text[e + n])) { tail = n; break; }
    if (!(head && tail) && Math.max(head, tail) < 4) continue;
    out += text.slice(last, s - head) + MASK; last = e + tail; GAP.lastIndex = last;
  }
  return out + text.slice(last);
}

/** "ending in wxyz", "the key abcd": a short piece named as one, when it is the key's own start or end. */
function named(text, key) {
  const NAMED = /\b(ending|ends|end|last|starting|starts|begins|beginning|prefix|suffix|key|token|secret|password|provided|credentials?)\b([^A-Za-z0-9]{0,4}(?:(?:in|with|is|are|was|of|by|characters?|digits?|four|4)\b[^A-Za-z0-9]{1,4}){0,3})([A-Za-z0-9_-]{4,})/gi;
  const k = lower(key);
  let out = '', last = 0;
  for (let m; (m = NAMED.exec(text));) {
    const at = m.index + m[1].length + m[2].length, piece = lower(m[3]);
    if (!k.startsWith(piece) && !k.endsWith(piece)) { NAMED.lastIndex = m.index + m[1].length; continue; }
    out += text.slice(last, at) + MASK; last = at + m[3].length; NAMED.lastIndex = last;
  }
  return out + text.slice(last);
}

/** Any run of PIECE or more characters that is part of the key: a key that was cut in part. */
function runs(text, key) {
  if (key.length < PIECE) return text;
  const k = lower(key), t = lower(text);
  const places = new Map();   // each PIECE of the key → where it stands in it
  for (let i = 0; i + PIECE <= k.length; i++) { const g = k.slice(i, i + PIECE); if (places.has(g)) places.get(g).push(i); else places.set(g, [i]); }
  let out = '', last = 0;
  for (let i = 0; i + PIECE <= t.length;) {
    const at = places.get(t.slice(i, i + PIECE));
    if (!at) { i++; continue; }
    let most = PIECE;
    for (const p of at) { let n = PIECE; while (i + n < t.length && p + n < k.length && t[i + n] === k[p + n]) n++; if (n > most) most = n; }
    out += text.slice(last, i) + MASK; last = i = i + most;
  }
  return out + text.slice(last);
}

/**
 * The first LIMIT characters. The cut may fall inside a key, and what is left of it at the edge can be too short to be
 * recognised: so whatever stands at the edge and is the start of a key goes too, before anything else is looked at.
 */
function shortened(text, list) {
  if (text.length <= LIMIT) return text;
  let t = text.slice(0, LIMIT);
  const space = t.search(/\s\S*$/);
  if (space > LIMIT - 4096) t = t.slice(0, space);   // at a word's end when there is one near
  const forms = list.flatMap((c) => [...formsOf(c), (c.match(/.{1,4}/gs) || []).join(' ')]).map(lower);
  for (let again = true; again;) {
    again = false; const end = lower(t.slice(-4096));
    for (const f of forms) for (let n = Math.min(f.length - 1, end.length); n > 0; n--) if (end.endsWith(f.slice(0, n))) { t = t.slice(0, -n); again = true; break; }
    if (t.length < LIMIT - 8192) break;
  }
  return t.trimEnd() + '…';
}

/** An error text with every trace of [secrets] out of it. Mask first, shorten after: a cut key is harder to recognise. */
export function mask(text, secrets) {
  let t = String(text ?? '');
  const list = cores(secrets);
  if (!t || !list.length) return t;
  t = encoded(grouped(whole(shortened(t, list), list, LEAST), list), list);
  for (const c of list) {
    if (c.length < PIECES_FROM) continue;
    for (const f of formsOf(c)) t = runs(named(gaps(t, f), f), f);
  }
  return t;
}

/** A secret of a program on this PC is taken out of its normal answers from this length: what it was started with is known. */
export const OWN_FROM = 8;
/** An answer that worked, with whole keys out of it (a service that shows back the request it got): of [least] characters or more. */
export function maskExact(text, secrets, least = LONG) {
  const t = String(text ?? '');
  return t ? whole(t, cores(secrets), least) : t;
}

/**
 * An answer still being written, as much of it as may be shown or said: whole keys out of it, and without an end that may
 * be the first part of one ("…your key is sk-ab"): that waits until the next words show what it is. The finished answer
 * goes through maskExact as always, so nothing is lost.
 */
export function maskSoFar(text, secrets, least = LONG) {
  const t = String(text ?? ''), list = cores(secrets).filter((c) => c.length >= least); if (!t || !list.length) return t;
  const forms = [...new Set(list.flatMap(formsOf).map(lower))].sort((a, b) => b.length - a.length || (a < b ? -1 : 1)), low = lower(t);
  // the whole keys first, longest first, as whole() takes them; only then an end that may begin one. That order matters: the
  // last letter of a whole key may well be the first letter of a key (review R34-R1)
  const keys = [];
  for (const f of forms) for (let at = low.indexOf(f); at >= 0; at = low.indexOf(f, at + 1)) if (!keys.some(([a, b]) => at < b && at + f.length > a)) keys.push([at, at + f.length]);
  let end = t.length;
  for (const f of forms) for (let n = Math.min(f.length - 1, low.length); n > 0; n--) { const at = low.length - n; if (at < end && low.endsWith(f.slice(0, n)) && !keys.some(([a, b]) => a < at && at < b)) { end = at; break; } }
  let out = '', last = 0;
  for (const [a, b] of keys.sort((x, y) => x[0] - y[0])) { if (a >= end) break; out += t.slice(last, a) + MASK; last = b; }
  return last < end ? out + t.slice(last, end) : out;
}

// a name's parts ("X-Api-Key", "access_token", "clientSecret") that make it a secret's; whole parts only: "keywords",
// "author" and "monkey" are ordinary words, and a page's address is full of them (review R24-R1)
const SECRET_PART = new Set(['key', 'token', 'secret', 'password', 'passwd', 'passphrase', 'pass', 'pwd', 'pw', 'pat', 'auth', 'authorization', 'authentication', 'jwt', 'bearer',
  'credential', 'credentials', 'cookie', 'sig', 'signature', 'apikey', 'appkey', 'authkey', 'accesskey', 'secretkey', 'privatekey', 'sessionkey', 'accesstoken', 'authtoken',
  'apitoken', 'idtoken', 'refreshtoken', 'sessiontoken', 'clientsecret', 'apisecret', 'appsecret', 'apipassword', 'pgpassword', 'dbpassword']);
const PLAIN_NAME = /^(accept.*|content-.*|user-agent|referer|origin|host|http-referer|x-title)$/i;
export const nameParts = (name) => String(name).replace(/([a-z0-9])([A-Z])/g, '$1 $2').split(/[^A-Za-z0-9]+/).filter(Boolean).map(lower);
export const secretName = (name) => nameParts(name).some((p) => SECRET_PART.has(p.replace(/\d+$/, '')));   // OPENAI_KEY1 too

/** Words rather than a key: no digit at all ("environment-variables"), or plain words and short numbers ("top-10-keyboards"). */
const words = (v) => !/[0-9]/.test(v) || /^(?:[A-Z]?[a-z]+|[0-9]{1,4})(?:[-_.+,][A-Z]?[a-z]+|[-_.+,][0-9]{1,4})+$/.test(v);
/**
 * What is secret in a web address: its password, and a query value under a secret's name (words with a space aren't one).
 * [asked]: the AI wrote this address, to open a page or call an API. There "key=" is often what a page sorts or searches
 * by, so a value that reads as words is left alone (review R24-R10).
 */
function inAddress(url, asked = false) {
  const out = [], u = String(url ?? '');
  const who = /^[a-z][a-z0-9+.-]*:\/\/([^/?#]*)@/i.exec(u);
  if (who) { const at = who[1].indexOf(':'); if (at >= 0) out.push(unpct(who[1].slice(at + 1))); else if (who[1].length >= LONG) out.push(unpct(who[1])); }
  const q = u.indexOf('?');
  if (q >= 0) for (const part of u.slice(q + 1).split('#')[0].split('&')) {
    const at = part.indexOf('='); if (at <= 0 || !secretName(unpct(part.slice(0, at)))) continue;
    const v = unpct(part.slice(at + 1)); if (!/\s/.test(v) && !(asked && words(v))) out.push(v);
  }
  return out;
}
/**
 * What is secret in a request: headers named like one (or holding a long mixed value, for a service's own header name),
 * and in the address a password or a key in the query ([asked]: see inAddress).
 */
export function secretsIn(url, headers, asked = false) {
  const out = [];
  for (const [k, v] of Object.entries(headers || {})) {
    const s = String(v ?? '');
    if (PLAIN_NAME.test(k)) continue;
    if (/cookie/i.test(k)) for (const part of s.split(';')) { const v2 = part.slice(part.indexOf('=') + 1).trim(); if (v2.length >= PIECE) out.push(v2); }
    else if (secretName(k) || nameParts(k).some((p) => p === 'sign' || p === 'session') || (s.length >= 20 && !/\s|\\|:\/\/|^\//.test(s) && /[0-9]/.test(s) && /[A-Za-z]/.test(s))) out.push(s);
  }
  return [...out, ...inAddress(url, asked)].filter((s) => s.trim());
}

// ---- a connection that is a program on this PC (mcp.js): what it's started with

const ORDINARY_WORD = /^(true|false|none|null|auto|automatic|default|production|development|staging|sandbox|testing|preview|local|localhost|enabled|disabled|required|optional|readonly|read-only|readwrite|read-write|password|changeme|username|verbose|warning|critical|information|standard|community|internal|external|anonymous|postgres|postgresql|mongodb|database)$/i;
const ORDINARY_NAME = new Set(['env', 'environment', 'host', 'hostname', 'port', 'region', 'zone', 'locale', 'lang', 'language', 'level', 'mode', 'dir', 'directory', 'path', 'root', 'home',
  'file', 'folder', 'user', 'username', 'email', 'version', 'timeout', 'format', 'model', 'timezone', 'tz', 'schema']);
const ADDRESS = /[a-z][a-z0-9+.-]*:\/\/[^\s"'<>]+/gi;
/** A folder or file, or a number, a date, a version: nothing secret, under a name that says nothing. */
const NUMBER = /^[\d.,:_/ -]+$/, PLACE = /^(?:[A-Za-z]:[\\/]|\\\\|\.{0,2}\/|~)/;
const placeOrNumber = (v) => PLACE.test(v) || NUMBER.test(v);
// … and under a secret's name (review R24-R8): a password may be digits only, and one key in 64 starts with "/". So a place
// is one only when the name says so (KEY_FILE) or it's a real path (a drive, ./ or ~/, or a second separator) with no part
// that is letters, capitals and digits mixed, as keys are; and a number is one only under a name that counts or measures
// (PASSWORD_MIN_LENGTH, TOKEN_TTL)
const PLACE_NAME = new Set(['file', 'filename', 'path', 'dir', 'directory', 'folder', 'location']);
const COUNT_NAME = new Set(['min', 'max', 'limit', 'count', 'size', 'length', 'len', 'ttl', 'timeout', 'expiry', 'expires', 'expiration', 'age', 'interval', 'port', 'version', 'rounds', 'bits', 'retries']);
const realPath = (v) => /^(?:[A-Za-z]:[\\/]|\\\\)/.test(v) || (/^(?:\.{1,2}|~|\/[^/]+)\//.test(v) && !v.split('/').some((p) => p.length >= 8 && !/[.\s]/.test(p) && /[0-9]/.test(p) && /[a-z]/.test(p) && /[A-Z]/.test(p)));
const notSecret = (name, v) => { const n = nameParts(name); return PLACE.test(v) ? realPath(v) || n.some((p) => PLACE_NAME.has(p)) : NUMBER.test(v) && n.some((p) => COUNT_NAME.has(p)); };
/**
 * [env] and [args] of such a program → { sure, maybe }. "Sure" is taken out of everything it says, from OWN_FROM characters
 * in a normal answer and from LEAST in an error: a password inside an address, a value under a secret's name, the argument
 * after --token. One that is an ordinary word ("postgres") counts as "maybe", as does any other value of 8 characters or more
 * that isn't plainly ordinary (a folder, a number, an address without a password, a word like "production", or a value
 * under a name like LOG_LEVEL or PGHOST): it's taken out of errors only, never out of a tool's normal answer.
 */
export function programSecrets(env, args) {
  const sure = [], maybe = [];
  const known = (v) => (ORDINARY_WORD.test(v) ? maybe : sure).push(v);   // "postgres" as a password: not out of every answer
  const address = (u) => inAddress(u).forEach(known);
  const pair = (name, value) => {
    const v = String(value ?? '').trim(); if (!v) return;
    if (/^[{[]/.test(v)) { try { const each = (n, x) => (x && typeof x === 'object' ? Object.entries(x).forEach(([k, y]) => each(Array.isArray(x) ? n : k, y)) : pair(n, x)); each(name, JSON.parse(v)); return; } catch {} }
    const urls = v.match(ADDRESS) || [];
    urls.forEach(address);
    if (urls.length) return;
    if (secretName(name)) { if (!notSecret(name, v)) known(v); }
    else if (v.length >= PIECE && !placeOrNumber(v) && !ORDINARY_WORD.test(v) && !nameParts(name).some((p) => ORDINARY_NAME.has(p) || /^pg(host|port|user|database)$/.test(p))) maybe.push(v);
  };
  for (const [k, v] of Object.entries(env || {})) pair(k, v);
  const list = (args || []).map(String);
  list.forEach((a, i) => {
    const flag = /^--?([A-Za-z][\w-]*)(?:=(.*))?$/s.exec(a), set = /^([A-Za-z_][\w.-]*)=(.*)$/s.exec(a), header = /^([A-Za-z][\w-]+):\s+(.*)$/s.exec(a);
    if (flag && secretName(flag[1])) { const v = flag[2] ?? (list[i + 1] !== undefined && !/^--?[A-Za-z]/.test(list[i + 1]) ? list[i + 1] : ''); if (v) pair(flag[1], v); }
    else if (set && secretName(set[1])) pair(set[1], set[2]);
    else if (header && secretName(header[1])) sure.push(header[2]);
    (a.match(ADDRESS) || []).forEach(address);
  });
  return { sure: [...new Set(sure)], maybe: [...new Set(maybe)] };
}

/** A record with whole keys out of its words; the very same object when there were none. */
export function cleanRecord(rec, keys, only = null) {
  const list = cores(keys); let touched = false;
  if (!rec || !list.length) return rec;
  const walk = (v, on) => {
    if (typeof v === 'string') { const n = on ? whole(v, list, LONG) : v; if (n !== v) touched = true; return n; }
    if (Array.isArray(v)) return v.map((x) => walk(x, on));
    if (v && typeof v === 'object') { if (v.user === true || v.from === 'user') return v; return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, walk(x, on || k === only)])); }
    return v;
  };
  const out = walk(rec, !only); return touched ? out : rec;
}
/**
 * A saved JSON file (a chat, the bots' journal) as an older Atlas may have left it: a whole key quoted in a reply, a step
 * or a report becomes [key]. The user's own messages stay as he wrote them, and a file with no key in it, or one that
 * isn't JSON, comes back untouched. [only]: just what is inside fields of this name (a standing bot's "log": the rest of
 * its file is what he set up himself).
 */
export function cleanSaved(text, keys, only = null) {
  const list = cores(keys);
  if (!text || !list.length || whole(text, list, LONG) === text) return text;
  try { const was = JSON.parse(text), now = cleanRecord(was, keys, only); return now === was ? text : JSON.stringify(now); } catch { return text; }
}
