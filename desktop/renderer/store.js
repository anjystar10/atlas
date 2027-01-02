// Atlas's data on this PC, in exactly the same shape as on the phone (so the two sync record for record):
// state.json (settings, reminders "tasks", the log, memories), chat.json (the conversation), prefs.json (this PC's
// own settings: AI keys, voice, look). The reminder rules mirror the phone's Engine.kt.
// Since 0.12.1 the secrets in prefs (the AI keys, the sync code, Share My AI Keys' bookkeeping) are kept encrypted by
// the main process (secrets.js): this page still reads and writes them as part of prefs, and is told which of them
// couldn't be unlocked (secretState), so nothing here mistakes a key it couldn't read for one the user removed.
import { rule, zone } from './rules.js';

const host = window.atlasHost;
const MIN = 60000;
export const OPEN = new Set(['planned', 'active', 'awaiting', 'blocked']);

export const db = { state: null, chat: [], prefs: {} };
const listeners = new Set();
export function onChange(fn) { listeners.add(fn); return () => listeners.delete(fn); }
export function changed(what) { for (const fn of [...listeners]) { try { fn(what); } catch (e) { console.error(e); } } }

export const uid = () => crypto.randomUUID();

function freshState() {
  return { schema: 3, deviceId: uid(), settings: { name: '', tone: 'firm', quietStart: '22:30', quietEnd: '06:30', graceMin: 15, followUps: 1,
    sound: true, avatarOn: true, speakReplies: false, theme: 'dark', wakeWord: false }, tasks: [], log: [], memories: [] };
}

/**
 * One file of the page's, saved a moment after the last change (changes close together go in one). [now] writes what is
 * waiting at once and answers when it's on the disk; it throws when it couldn't be written. That is tried again by itself.
 */
export function saver(name, text, ms) {
  let timer = 0, due = false, going = Promise.resolve(), then = [];
  const later = (wait) => { due = true; clearTimeout(timer); timer = setTimeout(() => { write().catch(() => {}); }, wait); };
  const write = () => {
    clearTimeout(timer); due = false; const run = then, now = text(); then = [];
    going = Promise.resolve().then(() => host.write(name, now)).then(() => { for (const f of run) f(); }, (e) => { then = [...run, ...then]; if (!due) later(5000); throw e; });
    going.catch(() => {}); return going;
  };
  // after(f): called once what is here now is on the disk; not before, however long that takes
  return { soon: () => later(ms), after: (f) => then.push(f), owe: () => { due = true; }, now: async () => { if (!due) { try { await going; } catch {} } while (due) await write(); } };
}

export async function load() {
  const s = await host.read('state.json');
  try { db.state = s ? JSON.parse(s) : freshState(); } catch { db.state = freshState(); }
  if (!s) stateFile.owe();
  for (const k of ['tasks', 'log', 'memories']) if (!Array.isArray(db.state[k])) db.state[k] = [];
  db.state.settings = Object.assign(freshState().settings, db.state.settings || {});
  if (!db.state.deviceId) db.state.deviceId = uid();
  try { db.chat = JSON.parse((await host.read('chat.json')) || '[]'); } catch { db.chat = []; }
  try { db.prefs = JSON.parse((await host.read('prefs.json')) || '{}'); } catch { db.prefs = {}; }
  // how the saved secrets stand (names and reasons only): asked before anything reads a key
  try { secretState = (host.secrets && (await host.secrets.status())) || null; } catch { secretState = null; }
  unreadableSecrets.clear(); for (const n of (secretState && secretState.unreadable) || []) unreadableSecrets.add(n);
}

// ------------------------------------------------------------------ secrets the main process couldn't unlock

/** { unreadable: [names], plain: [names], notEncrypted: reason|null, unlockMs } from secrets.js, or null. */
export let secretState = null;
const unreadableSecrets = new Set();
const replacedHooks = new Set();
/** A saved secret ("keys.gemini", "syncCode", …) that couldn't be unlocked this run: it reads as missing, and is kept. */
export const secretUnreadable = (name) => unreadableSecrets.has(name);
/** Called with a secret's name when this page is about to put a value in place of one it couldn't unlock. */
export function onSecretReplaced(fn) { replacedHooks.add(fn); return () => replacedHooks.delete(fn); }
/** This page is about to write [name] over a value it couldn't unlock (the user added a key, or one was shared). */
export function secretReplaced(name) {
  if (!unreadableSecrets.delete(name)) return;
  for (const fn of [...replacedHooks]) { try { fn(name); } catch (e) { console.error(e && e.constructor && e.constructor.name); } }
}
/** Me → Brain / Your Devices: one plain line each when something is wrong with the saved keys or link code. */
export function secretNotices() {
  const s = secretState || {}, plain = s.plain || [];
  const lost = [...unreadableSecrets];
  return {
    keys: lost.some((n) => n.startsWith('keys.') || n === 'secrets.json') ? "Atlas couldn't unlock a saved key; add it again or share it from your other device."
      : s.notEncrypted && plain.some((n) => n.startsWith('keys.')) ? `Keys aren't encrypted on this device: ${s.notEncrypted}. Atlas tries again the next time it starts.` : null,
    code: lost.includes('syncCode') ? "Atlas couldn't unlock the saved link code. Enter it again with I Have a Code (Atlas on your phone shows it under Me → Your Devices)."
      : s.notEncrypted && plain.includes('syncCode') ? `Your link code isn't encrypted on this device: ${s.notEncrypted}. Atlas tries again the next time it starts.` : null,
  };
}

const stateFile = saver('state.json', () => JSON.stringify(db.state), 250);
export function saveState(quiet) {
  stateFile.soon();
  if (!quiet) changed('state');
}
/** How much of the conversation is kept on disk (and drawn on screen). */
export const CHAT_SAVED = 240;
const chatFile = saver('chat.json', () => JSON.stringify(db.chat.slice(-CHAT_SAVED)), 400);
export function saveChat(quiet) {
  chatFile.soon();
  if (!quiet) changed('chat');
}
const prefsFile = saver('prefs.json', () => JSON.stringify(db.prefs), 150);
export function savePrefs() { prefsFile.soon(); changed('prefs'); }
/** Everything here is on the disk when this answers; it throws when it isn't. Sync asks before it notes what it has (R27-SY-R1). */
export async function saveNow() { await stateFile.now(); await chatFile.now(); try { await prefsFile.now(); } catch {} }   // (this PC's own settings: nothing there reads as deleted)

const deletedHooks = new Set();
/** Called as (kind, ids) once something he deleted here is off the disk too. A deletion that couldn't be saved must not be sent: it would be back here after a restart, and gone from the phone. */
export function onDeleted(fn) { deletedHooks.add(fn); return () => deletedHooks.delete(fn); }
const deleted = (kind, ids) => { for (const fn of [...deletedHooks]) { try { fn(kind, ids); } catch (e) { console.error(e && e.constructor && e.constructor.name); } } };
export const pref = (k, d) => (db.prefs[k] === undefined ? d : db.prefs[k]);
export function setPref(k, v) { db.prefs[k] = v; savePrefs(); }

// ------------------------------------------------------------------ the reminder rules (as on the phone)

// What a reminder does is decided by Rust (rust/crates/atlas-rules/src/remind.rs), for this PC and the phone alike. [COPY] below is the same in
// JavaScript and stays behind it, because a reminder has to ring whatever happens (test/remind.test.mjs holds the two to the same answers). Each
// gives back what came of it, { task, next, log } or { error }; only [keep] writes that into what's saved.

const MAX_LOG = 2000;
function addLog(e, now) {
  db.state.log.push({ id: uid(), at: now, type: e.type, taskId: e.taskId, title: e.title, detail: e.detail || '' });
  if (db.state.log.length > MAX_LOG) db.state.log.splice(0, db.state.log.length - MAX_LOG);
}
export const findTask = (id) => db.state.tasks.find((t) => t.id === id);
export function nextOcc(ms, rec) {
  const d = new Date(ms);
  if (rec === 'daily') d.setDate(d.getDate() + 1);
  else if (rec === 'weekly') d.setDate(d.getDate() + 7);
  else if (rec === 'weekdays') { d.setDate(d.getDate() + 1); while (d.getDay() === 0 || d.getDay() === 6) d.setDate(d.getDate() + 1); }
  else return null;
  return d.getTime();
}

const num = (v) => (typeof v === 'number' && Number.isFinite(v) ? Math.trunc(v) : null);
const entry = (type, t, detail = '') => ({ type, taskId: t.id, title: t.title, detail });
const mins = (v) => { const m = num(v); return m == null || m <= 0 ? 30 : Math.min(720, Math.max(5, m)); };
const repeats = (start, r) => (start != null && ['daily', 'weekdays', 'weekly'].includes(r) ? r : 'none');
const titled = (v) => String(v ?? '').trim();
const touched = (t, x) => Object.assign(t, { updatedAt: x.now, version: (t.version || 1) + 1, deviceId: x.device });
const UNRUNG = { remindedAt: null, nextCheckAt: null, promptedAt: null, followUpsSent: 0 };
/** The JavaScript copies of remind.rs, by its names. */
export const COPY = {
  make(x) {
    const title = titled(x.title); if (!title) return { error: 'Give the reminder a title.' };
    const start = num(x.startAt), recurrence = repeats(start, x.recurrence);
    const task = { id: x.id, title, notes: x.notes || '', priority: x.priority || 'normal', startAt: start, durationMin: mins(x.durationMin), recurrence, status: 'planned',
      createdAt: x.now, updatedAt: x.now, version: 1, deviceId: x.device, completedAt: null, blockedReason: '', skipReason: '',
      seriesId: x.seriesId ?? null, seriesAt: recurrence !== 'none' ? start : null, ...UNRUNG };
    return { task, next: null, log: [entry('created', task)] };
  },
  change(x) {
    if (!x.task) return { error: 'Reminder not found.' };
    const t = { ...x.task }, to = x.to, was = [num(t.startAt), num(t.durationMin)];
    if ('title' in to) { const c = titled(to.title); if (!c) return { error: 'Give the reminder a title.' }; t.title = c; }
    for (const k of ['notes', 'priority']) if (typeof to[k] === 'string') t[k] = to[k];
    if ('durationMin' in to) t.durationMin = mins(to.durationMin);
    if ('startAt' in to) t.startAt = num(to.startAt);
    if ('startAt' in to || 'recurrence' in to) { const start = num(t.startAt); t.recurrence = repeats(start, typeof to.recurrence === 'string' ? to.recurrence : t.recurrence); t.seriesAt = t.recurrence !== 'none' ? start : null; }
    if ((was[0] !== num(t.startAt) || was[1] !== num(t.durationMin)) && ['planned', 'active', 'awaiting'].includes(t.status)) Object.assign(t, { status: 'planned' }, UNRUNG);
    touched(t, x); return { task: t, next: null, log: [entry('edited', t)] };
  },
  cancel(x) { if (!x.task) return { error: 'Reminder not found.' }; const t = touched({ ...x.task, status: 'cancelled' }, x); return { task: t, next: null, log: [entry('cancelled', t)] }; },
  answer(x) {
    if (!x.task) return { error: 'Reminder not found.' };
    const t = { ...x.task }, why = String(x.reason || '').trim(), start = num(x.startAt); let said;
    if (x.kind === 'done') { Object.assign(t, { status: 'done', completedAt: x.now }); said = ['done', '']; }
    else if (x.kind === 'progress') { const m = Math.min(240, Math.max(5, num(x.minutes) ?? 15)); Object.assign(t, { status: 'active', nextCheckAt: x.now + m * MIN, promptedAt: null, followUpsSent: 0, remindedAt: num(t.remindedAt) ?? x.now }); said = ['progress', `check again in ${m} min`]; }
    else if (x.kind === 'delay' || x.kind === 'unblock') {
      if (x.kind === 'delay' && start == null) return { error: 'Pick a new time.' };
      if (start != null && start < x.now - MIN) return { error: 'The new time is in the past.' };
      Object.assign(t, { startAt: start, status: 'planned', blockedReason: '' }, start == null ? { recurrence: 'none' } : {}, UNRUNG); said = [x.kind === 'delay' ? 'delayed' : 'unblocked', start == null ? 'unscheduled' : String(start)];
    }
    else if (x.kind === 'blocked') { Object.assign(t, { status: 'blocked', blockedReason: why }); said = ['blocked', why]; }
    else if (x.kind === 'skipped') { Object.assign(t, { status: 'skipped', skipReason: why }); said = ['skipped', why]; }
    else return { error: 'Unknown response.' };
    touched(t, x);
    const n = x.kind === 'done' || x.kind === 'skipped' ? nextOne(t, x.others || [], x.now, x) : null;
    return { task: t, next: n ? n.task : null, log: [entry(said[0], t, said[1]), ...(n ? n.log : [])] };
  },
  due(x) {
    const all = (x.tasks || []).map((t) => ({ ...t })), seen = new Set(), out = { rung: [], ring: [], made: [], log: [], next: null }, before = x.before || {};
    const waits = (t) => t.status === 'planned' && num(t.remindedAt) == null;
    for (;;) {
      const t = all.find((o) => waits(o) && num(o.startAt) != null && num(o.startAt) <= x.now + 30000 && !seen.has(o.id)); if (!t) break;
      const start = num(t.startAt), rang = num(before[`${start}:${t.id}`]); seen.add(t.id); t.remindedAt = x.now; out.rung.push(t.id);
      if (rang == null) { if (x.now - start <= 6 * 3600000) out.ring.push(t.id); else out.log.push(entry('note', t, `missed: the ${x.off} was off at its time`)); }
      // a repeating one comes round again even if this one is never answered
      const n = nextOne(t, all, rang ?? x.now, x); if (n) { all.push(n.task); out.made.push(n.task); out.log.push(...n.log); }
    }
    for (const t of all) if (waits(t) && num(t.startAt) != null && num(t.startAt) > x.now && (out.next == null || num(t.startAt) < out.next)) out.next = num(t.startAt);
    return out;
  },
};
/** The next one of its series after [after], unless it's there already. Its id is the same on both devices: the sync takes the two as one. */
function nextOne(t, others, after, x) {
  const start = num(t.seriesAt) ?? num(t.startAt); if (start == null || repeats(start, t.recurrence) === 'none') return null;
  const series = t.seriesId || t.id;
  if (others.some((o) => o.id !== t.id && (o.seriesId || o.id) === series && OPEN.has(o.status) && (num(o.startAt) ?? 0) > start)) return null;
  let at = nextOcc(start, t.recurrence), missed = 0;
  while (at <= after && missed < 1000) { at = nextOcc(at, t.recurrence); missed++; }
  const id = `${series}@${at}`; if (others.some((o) => o.id === id)) return null;
  const made = COPY.make({ id, title: t.title, startAt: at, durationMin: t.durationMin, notes: t.notes, priority: t.priority, recurrence: t.recurrence, seriesId: series, now: x.now, device: x.device }); if (made.error) return null;
  return { task: made.task, log: [...made.log, ...(missed ? [entry('note', made.task, `${missed} past occurrence${missed === 1 ? '' : 's'} passed while Atlas was off`)] : [])] };
}

const isTask = (t) => !!t && typeof t.id === 'string' && typeof t.title === 'string' && typeof t.status === 'string', isLog = (l) => Array.isArray(l) && l.every((e) => e && typeof e.type === 'string');
const came = (o) => { if (!o || !(typeof o.error === 'string' || (isTask(o.task) && (o.next == null || isTask(o.next)) && isLog(o.log)))) throw new Error('no answer'); return o; };
const looked = (o) => { if (!o || !['rung', 'ring', 'made'].every((k) => Array.isArray(o[k])) || !o.made.every(isTask) || !isLog(o.log)) throw new Error('no answer'); return o; };
const ask = (what, x, now, read = came) => { const all = { ...x, device: db.state.deviceId, now, tz: zone() }; return rule('remind.' + what, () => all, () => COPY[what](all), read); };
/** All of one series: what the next one is worked out from. */
const seriesOf = (t) => (t ? db.state.tasks.filter((o) => (o.seriesId || o.id) === (t.seriesId || t.id)) : []);
/** Writes what came of it into what's saved. */
function keep(d, now) {
  if (d.error) throw new Error(d.error);
  const had = findTask(d.task.id); if (had) Object.assign(had, d.task); else db.state.tasks.push(d.task);
  if (d.next) db.state.tasks.push(d.next);
  for (const e of d.log) addLog(e, now);
  saveState(); return had || findTask(d.task.id);
}

export function createTask(title, { startAt = null, durationMin = 30, notes = '', priority = 'normal', recurrence = 'none', seriesId = null, id = null } = {}, now = Date.now()) {
  return keep(ask('make', { id: id || uid(), title: String(title || ''), startAt, durationMin, notes, priority, recurrence, seriesId }, now), now);
}
/** Changes only what is given. */
export function updateTask(id, { title, startAt, notes, priority, recurrence }, now = Date.now()) {
  const to = {}; for (const [k, v] of Object.entries({ title, startAt, notes, priority, recurrence })) if (v !== undefined) to[k] = v;
  return keep(ask('change', { task: findTask(id) || null, to }, now), now);
}
/** done | delay (startAt) | skipped */
export function respond(id, kind, { startAt = null, reason = '' } = {}, now = Date.now()) {
  const t = findTask(id) || null; return keep(ask('answer', { task: t, kind, startAt, reason, others: seriesOf(t) }, now), now);
}
export function cancelTask(id, now = Date.now()) { const t = findTask(id); if (t) keep(ask('cancel', { task: t }, now), now); }
export function deleteTask(id, now = Date.now()) { const i = db.state.tasks.findIndex((t) => t.id === id); if (i < 0) return; const [t] = db.state.tasks.splice(i, 1); addLog(entry('deleted', t), now); stateFile.after(() => deleted('task', [id])); saveState(); }
/** New Chat: an empty conversation, here and on the phone. */
export function clearChat() { const ids = db.chat.map((m) => m.id); db.chat = []; chatFile.after(() => deleted('chat', ids)); saveChat(); }

export function remember(text, now = Date.now()) {
  const clean = String(text || '').trim(); if (!clean) throw new Error('Nothing to save.');
  const m = { id: uid(), text: clean, createdAt: now }; db.state.memories.push(m); addLog({ type: 'remembered', taskId: null, title: clean }, now); saveState();
  return m;
}
export function forget(id, now = Date.now()) {
  const i = db.state.memories.findIndex((m) => m.id === id); if (i < 0) throw new Error('Memory not found.');
  const [m] = db.state.memories.splice(i, 1); addLog({ type: 'forgot', taskId: null, title: m.text }, now); stateFile.after(() => deleted('memory', [id])); saveState();
}
export function logFocus(title, taskId, mins, now = Date.now()) {
  db.state.log.push({ id: uid(), at: now, type: 'focus', taskId: taskId || null, title, detail: `focused for ${mins} min` }); saveState();
}

/** Due reminders: marks them reminded and returns those to ring (the caller rings or notifies). One that was due long ago is marked too, so it isn't logged as missed again after a restart. */
export function takeDue(now = Date.now()) {
  if (!db.state.tasks.some((t) => t.status === 'planned' && t.remindedAt == null && t.startAt != null && t.startAt <= now + 30000)) return [];   // (asked every few seconds)
  const d = ask('due', { tasks: db.state.tasks.filter((t) => OPEN.has(t.status) || t.seriesId), off: 'PC' }, now, looked);
  const ring = d.ring.map(findTask).filter(Boolean);
  for (const id of d.rung) { const t = findTask(id); if (t) t.remindedAt = now; }
  db.state.tasks.push(...d.made); for (const e of d.log) addLog(e, now);
  if (d.rung.length) saveState();
  return ring;
}
