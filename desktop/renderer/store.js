// Atlas's data on this PC, in exactly the same shape as on the phone (so the two sync record for record):
// state.json (settings, reminders "tasks", the log, memories), chat.json (the conversation), prefs.json (this PC's
// own settings: AI keys, voice, look). The reminder rules mirror the phone's Engine.kt.
// Since 0.12.1 the secrets in prefs (the AI keys, the sync code, Share My AI Keys' bookkeeping) are kept encrypted by
// the main process (secrets.js): this page still reads and writes them as part of prefs, and is told which of them
// couldn't be unlocked (secretState), so nothing here mistakes a key it couldn't read for one the user removed.
const host = window.atlasHost;
const MIN = 60000;
export const OPEN = new Set(['planned', 'active', 'awaiting', 'blocked']);
const RECURRENCES = ['none', 'daily', 'weekdays', 'weekly'];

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

const clampDur = (v) => (!v || v <= 0 ? 30 : Math.min(720, Math.max(5, v)));
function log(type, task, detail = '', now = Date.now()) {
  db.state.log.push({ id: uid(), at: now, type, taskId: task ? task.id : null, title: task ? task.title : detail, detail: task ? detail : '' });
  if (db.state.log.length > 2000) db.state.log.splice(0, db.state.log.length - 2000);
}
function touch(t, now) { t.updatedAt = now; t.version = (t.version || 1) + 1; t.deviceId = db.state.deviceId; }
function resetRem(t) { t.remindedAt = null; t.nextCheckAt = null; t.promptedAt = null; t.followUpsSent = 0; }
export const findTask = (id) => db.state.tasks.find((t) => t.id === id);

export function createTask(title, { startAt = null, durationMin = 30, notes = '', priority = 'normal', recurrence = 'none', seriesId = null, id = null } = {}, now = Date.now()) {
  const clean = String(title || '').trim();
  if (!clean) throw new Error('Give the reminder a title.');
  const rec = startAt != null && RECURRENCES.includes(recurrence) ? recurrence : 'none';
  const t = { id: id || uid(), title: clean, notes, priority, startAt, durationMin: clampDur(durationMin), recurrence: rec, status: 'planned',
    createdAt: now, updatedAt: now, version: 1, deviceId: db.state.deviceId, completedAt: null, blockedReason: '', skipReason: '',
    seriesId, seriesAt: rec !== 'none' ? startAt : null, remindedAt: null, nextCheckAt: null, promptedAt: null, followUpsSent: 0 };
  db.state.tasks.push(t); log('created', t, '', now); saveState();
  return t;
}

export function updateTask(id, { title, startAt, notes, priority, recurrence }, now = Date.now()) {
  const t = findTask(id); if (!t) throw new Error('Reminder not found.');
  const timeChanged = startAt !== undefined && startAt !== t.startAt;
  if (title !== undefined) { const c = String(title).trim(); if (!c) throw new Error('Give the reminder a title.'); t.title = c; }
  if (notes !== undefined) t.notes = notes;
  if (priority !== undefined) t.priority = priority;
  if (startAt !== undefined) t.startAt = startAt;
  if (recurrence !== undefined || startAt !== undefined) {
    const r = recurrence !== undefined ? recurrence : t.recurrence;
    t.recurrence = t.startAt != null && RECURRENCES.includes(r) ? r : 'none';
    t.seriesAt = t.recurrence !== 'none' ? t.startAt : null;
  }
  if (timeChanged && ['planned', 'active', 'awaiting'].includes(t.status)) { t.status = 'planned'; resetRem(t); }
  touch(t, now); log('edited', t, '', now); saveState();
  return t;
}

export function nextOcc(ms, rec) {
  const d = new Date(ms);
  if (rec === 'daily') d.setDate(d.getDate() + 1);
  else if (rec === 'weekly') d.setDate(d.getDate() + 7);
  else if (rec === 'weekdays') { d.setDate(d.getDate() + 1); while (d.getDay() === 0 || d.getDay() === 6) d.setDate(d.getDate() + 1); }
  else return null;
  return d.getTime();
}
function spawnNext(t, now) {
  const start = t.seriesAt ?? t.startAt;
  if (start == null || t.recurrence === 'none') return null;
  // made already (when it rang, here or on the phone): answering it later doesn't add a second one
  const series = t.seriesId || t.id;
  if (db.state.tasks.some((o) => o !== t && (o.seriesId || o.id) === series && OPEN.has(o.status) && (o.startAt ?? 0) > start)) return null;
  let at = nextOcc(start, t.recurrence), missed = 0;
  while (at != null && at <= now && missed < 1000) { at = nextOcc(at, t.recurrence); missed++; }
  if (at == null) return null;
  // the same id on both devices (each rings it and makes the next one): the sync takes them as one, not two (Engine.occurrenceId)
  const nextId = `${series}@${at}`;
  if (findTask(nextId)) return null;
  return createTask(t.title, { startAt: at, durationMin: t.durationMin, notes: t.notes, priority: t.priority, recurrence: t.recurrence, seriesId: series, id: nextId }, now);
}

/** done | delay (startAt) | skipped */
export function respond(id, kind, { startAt = null, reason = '' } = {}, now = Date.now()) {
  const t = findTask(id); if (!t) throw new Error('Reminder not found.');
  if (kind === 'done') { t.status = 'done'; t.completedAt = now; touch(t, now); log('done', t, '', now); spawnNext(t, now); }
  else if (kind === 'delay') { t.startAt = startAt; t.status = 'planned'; t.blockedReason = ''; resetRem(t); touch(t, now); log('delayed', t, String(startAt), now); }
  else if (kind === 'skipped') { t.status = 'skipped'; t.skipReason = reason; touch(t, now); log('skipped', t, reason, now); spawnNext(t, now); }
  else throw new Error('Unknown response.');
  saveState();
  return t;
}
export function cancelTask(id, now = Date.now()) { const t = findTask(id); if (!t) return; t.status = 'cancelled'; touch(t, now); log('cancelled', t, '', now); saveState(); }
export function deleteTask(id, now = Date.now()) { const i = db.state.tasks.findIndex((t) => t.id === id); if (i < 0) return; const [t] = db.state.tasks.splice(i, 1); log('deleted', t, '', now); stateFile.after(() => deleted('task', [id])); saveState(); }
/** New Chat: an empty conversation, here and on the phone. */
export function clearChat() { const ids = db.chat.map((m) => m.id); db.chat = []; chatFile.after(() => deleted('chat', ids)); saveChat(); }

export function remember(text, now = Date.now()) {
  const clean = String(text || '').trim(); if (!clean) throw new Error('Nothing to save.');
  const m = { id: uid(), text: clean, createdAt: now }; db.state.memories.push(m); log('remembered', null, clean, now); saveState();
  return m;
}
export function forget(id, now = Date.now()) {
  const i = db.state.memories.findIndex((m) => m.id === id); if (i < 0) throw new Error('Memory not found.');
  const [m] = db.state.memories.splice(i, 1); log('forgot', null, m.text, now); stateFile.after(() => deleted('memory', [id])); saveState();
}
export function logFocus(title, taskId, mins, now = Date.now()) {
  db.state.log.push({ id: uid(), at: now, type: 'focus', taskId: taskId || null, title, detail: `focused for ${mins} min` }); saveState();
}

/** Due reminders: marks them reminded and returns them (the caller rings or notifies). */
export function takeDue(now = Date.now()) {
  const due = [], rang = [];
  for (const t of db.state.tasks) {
    if (t.status === 'planned' && t.remindedAt == null && t.startAt != null && t.startAt <= now + 30000) {
      t.remindedAt = now; rang.push(t);
      if (now - t.startAt <= 6 * 3600000) due.push(t);
      else log('note', t, 'missed: the PC was off at its time', now);
    }
  }
  // a repeating one comes round again even if this one is never answered (before, only Done or Skip made the next)
  for (const t of rang) spawnNext(t, now);
  // missed ones too: kept as rung (so they aren't logged as missed again after a restart) and the Log shows it
  if (rang.length) saveState();
  return due;
}
