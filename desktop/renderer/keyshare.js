// "Share My AI Keys" (the same rules as KeyShare.kt on the phone): keys go to the other device inside the encrypted
// sync, scrambled with the private link code before they leave. Off unless turned on, on each device.
//
// One record per service: {added: {key: when}, removed: {fingerprint of key: when}}. The devices merge rather than
// overwrite each other, so neither can lose a key: a key stays while its newest "added" is later than its newest
// "removed". Adds and removes are noticed by comparing the pool with what was seen last time. Keys are never logged.
//
// The bookkeeping (keyshareMeta, keyshareInbox) holds keys too, so since 0.12.1 the main process keeps it encrypted
// with the pools (secrets.js). A pool that couldn't be unlocked this run is never observed: it only looks empty, and
// reading it as "every key removed" would remove them from the phone too. Unlockable bookkeeping starts afresh, which
// can only add keys, never remove them.
import { pref, setPref, secretUnreadable, onSecretReplaced } from './store.js';
import * as brain from './brain.js';
import * as sync from './sync.js';

export const KIND = 'keys';
export const on = () => pref('shareKeys', false) === true;

const enc = new TextEncoder();
/** A key's fingerprint, for the "removed" list (the key itself isn't kept once it's removed). */
export async function fingerprint(key) {
  const d = new Uint8Array(await crypto.subtle.digest('SHA-256', enc.encode('atlas-keyshare:' + key)));
  return [...d].map((b) => b.toString(16).padStart(2, '0')).join('').slice(0, 32);
}
/** Both sides' adds and removes together: the newest time of each. */
export function merge(a, b) {
  const newest = (x, y) => { const o = {}; for (const m of [x || {}, y || {}]) for (const [k, t] of Object.entries(m)) if (!(k in o) || t > o[k]) o[k] = t; return o; };
  return { added: newest(a.added, b.added), removed: newest(a.removed, b.removed) };
}
/** The keys that are in: added later than they were (last) removed. */
export async function present(rec) {
  const out = [];
  for (const [k, t] of Object.entries(rec.added || {})) { const r = (rec.removed || {})[await fingerprint(k)]; if (r === undefined || t > r) out.push(k); }
  return out.sort();
}
/** Notes adds and removes since last time: the pool now ([now]) against what was seen last ([seen]). */
export async function observe(rec, seen, now, at) {
  const added = { ...(rec.added || {}) }, removed = { ...(rec.removed || {}) }, before = new Set(seen);
  // new here (added, or added again after a removal): stamped now
  for (const k of now) if (!before.has(k) || !(k in added)) added[k] = at;
  // gone from here since last time: removed now (only its fingerprint is kept, not the key)
  for (const k of seen) if (!now.includes(k)) { removed[await fingerprint(k)] = at; delete added[k]; }
  return { added, removed };
}

// the AI services, and the voice-only ones whose keys live in the same pool (ElevenLabs)
const services = () => [...brain.PROVIDERS.filter((p) => !p.local).map((p) => p.id), 'elevenlabs'];
const pool = (id) => brain.keys(id).map((e) => e.key);
let queue = Promise.resolve();
const serial = (fn) => (queue = queue.then(fn, fn));

/** Our records, one per service that has (or had) keys. (Exported for the tests; sync calls it through register.) */
export async function list() {
  if (!on()) return {};
  return serial(async () => {
    const meta = { ...pref('keyshareMeta', {}) }, at = Date.now() + (sync.status.skew || 0), out = {};
    for (const id of services()) {
      if (secretUnreadable('keys.' + id)) continue;   // keys that couldn't be unlocked: left as they are, not read as removed
      const m = meta[id] || {}, seen = Array.isArray(m.seen) ? m.seen : [], now = pool(id);
      if (!now.length && !seen.length && !m.added) continue;
      const rec = await observe(m, seen, now, at);
      meta[id] = { ...rec, seen: now }; out[id] = rec;
    }
    setPref('keyshareMeta', meta);
    return out;
  });
}

/** Takes in the other device's record for a service: merged with ours, and the pool made to match. (Exported for the tests.) */
export async function take(id, rec) {
  if (id !== 'elevenlabs' && !brain.PROVIDERS.find((p) => p.id === id && !p.local)) return;
  const meta = { ...pref('keyshareMeta', {}) }, m = meta[id] || {}, seen = Array.isArray(m.seen) ? m.seen : [];
  // keys here that couldn't be unlocked aren't observed at all: the phone's keys fill the pool instead ("share it from
  // your other device", as Me → Brain says), or it's left alone if that brings none
  const lost = secretUnreadable('keys.' + id);
  const mine = await mineOf(m, seen, pool(id), Date.now() + (sync.status.skew || 0), lost);
  const merged = merge(mine, rec), want = new Set(await present(merged)), have = pool(id);
  if (lost && !want.size) return;
  for (const k of have) if (!want.has(k)) brain.removeKey(id, k);
  for (const k of want) if (!have.includes(k)) brain.addKey(id, k);
  meta[id] = { ...merged, seen: pool(id) }; setPref('keyshareMeta', meta);
}

/** This PC's side of a merge: what changed here since [seen]; nothing at all when its keys couldn't be unlocked ([lost]). */
export function mineOf(m, seen, now, at, lost) { return lost ? observe(m, [], [], at) : observe(m, seen, now, at); }

/** Forgets which keys this PC last saw for a service (keys put in place of ones that couldn't be unlocked). */
function forgetSeen(id) {
  const meta = { ...pref('keyshareMeta', {}) };
  if (!meta[id] || !Array.isArray(meta[id].seen) || !meta[id].seen.length) return;
  meta[id] = { ...meta[id], seen: [] }; setPref('keyshareMeta', meta);
}
onSecretReplaced((name) => { if (name.startsWith('keys.')) forgetSeen(name.slice(5)); });

/** Sharing is off here: the other device's keys wait, unused, until it's turned on. */
function stash(id, rec) { const inbox = { ...pref('keyshareInbox', {}) }; inbox[id] = inbox[id] ? merge(inbox[id], rec) : rec; setPref('keyshareInbox', inbox); }

/** Turns sharing on or off here. On: keys that came from the other device meanwhile are taken in, and ours go up. */
export async function set(enabled) {
  setPref('shareKeys', !!enabled);
  if (enabled) {
    const inbox = pref('keyshareInbox', {});
    for (const [id, rec] of Object.entries(inbox)) await serial(() => take(id, rec));
    setPref('keyshareInbox', {});
  }
  sync.syncSoon(500);
}

export function register() {
  sync.registerKind(KIND, {
    list,
    apply: (id, rec) => { if (!rec) return; return on() ? serial(() => take(id, rec)) : stash(id, rec); },
    absentMeansDeleted: false,
  });
}
