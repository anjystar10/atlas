// While Atlas is sending clicks or keys to Windows, Atlas's own windows take none.
//
// pcguard.js already refuses to send input to Atlas's windows, checking right before each click or key. This is the
// other side of the door, for the moment in between: a window of Atlas's that appears (an alarm, a notification
// clicked) just after the check. From just before the first click until the last one has drained:
//   - Atlas's pages drop every pointer and key event, except on Stop, Deny, Undo and Cancel (marked data-safe) and Esc,
//     which only ever make Atlas do less (preload.js runs filter() before any of the page's own code);
//     events carry the time Windows made them, so one handled late, after the shield is down, is still dropped;
//   - the Ctrl+Shift+Space shortcut, the orb and the tray's Talk do nothing (main.js asks active());
//   - a yes in one of Atlas's own dialogs doesn't count: the question is asked again afterwards (guardDialogs).
// If a page doesn't confirm that it's shielded, nothing is sent. The shield is up only while input is on its way
// (under a second at a time, opening between pieces of a long text; not while PowerShell starts). It comes down on every
// path (pc.js send()), and by itself after MAX_MS, here and in each page.
'use strict';

const DRAIN_MS = 250, ACK_MS = 1500, MAX_MS = 6000;   // MAX: no piece of input takes this long; the shield never outlives it

/** pages(): Atlas's open pages (webContents). send(page, on, id): tells one; it answers through ack(page, id). */
function createShield({ pages, send, drainMs = DRAIN_MS, ackMs = ACK_MS, maxMs = MAX_MS }) {
  let holds = 0, seq = 0, quiet = [];
  const waiting = new Map();   // "page:id" → resolve
  const tell = (page, on) => new Promise((resolve, reject) => {
    const id = ++seq, key = page.id + ':' + id;
    const t = setTimeout(() => { waiting.delete(key); reject(new Error('a page of Atlas did not answer')); }, ackMs);
    waiting.set(key, () => { clearTimeout(t); waiting.delete(key); resolve(); });
    try { send(page, on, id); } catch (e) { clearTimeout(t); waiting.delete(key); reject(e); }
  });
  const down = () => {
    if (--holds > 0) return;
    for (const p of pages()) tell(p, false).catch(() => {});
    for (const f of quiet.splice(0)) f();
  };
  return {
    active: () => holds > 0,
    ack(pageId, id) { const f = waiting.get(pageId + ':' + id); if (f) f(); },
    /** Raises it; resolves (once every page has confirmed) with the function that lowers it. Rejects, lowered, if one doesn't. */
    async up() {
      holds++;
      try { await Promise.all(pages().map((p) => tell(p, true))); } catch (e) { down(); throw e; }
      let released = false;
      const release = () => { if (released) return; released = true; clearTimeout(limit); setTimeout(down, drainMs); };
      const limit = setTimeout(release, maxMs);   // whatever happens to the input
      return release;
    },
    /** When it's down. */
    whenDown: () => (holds > 0 ? new Promise((r) => quiet.push(r)) : Promise.resolve()),
  };
}

/** Atlas's own questions (a message box): an answer other than Cancel given while the shield is up is asked again. */
function guardDialogs(dialog, shield) {
  const show = dialog.showMessageBox.bind(dialog);
  dialog.showMessageBox = async (...args) => {
    const o = args[args.length - 1] || {};
    for (;;) {
      const r = await show(...args);
      if (!shield.active() || (o.cancelId != null && r.response === o.cancelId)) return r;
      await shield.whenDown();
    }
  };
}

/** Everything that can press, type or submit. (Not the wheel: it approves nothing, and listening for it slows scrolling.) */
const EVENTS = ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'click', 'dblclick', 'auxclick', 'contextmenu', 'touchstart', 'touchend', 'keydown', 'keypress', 'keyup', 'beforeinput', 'paste', 'drop'];
const PRESS = new Set(['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'click', 'touchstart', 'touchend']);
/** A control that only makes Atlas do less (Stop, Deny, Undo, Cancel: data-safe), or Esc: works at all times. */
function safe(e) {
  if (e.key === 'Escape') return true;
  const t = e.target && e.target.closest ? e.target.closest('[data-safe]') : null;
  return !!t && (PRESS.has(e.type) || ((e.type === 'keydown' || e.type === 'keypress' || e.type === 'keyup') && (e.key === 'Enter' || e.key === ' ')));
}
/** In a page, before its own scripts: returns set(on). Real input is dropped while on, and when it was made while on. [onDrop]: told of each. */
function filter(target, now, { maxMs = MAX_MS, onDrop = () => {} } = {}) {
  let since = null; const spans = [];
  const close = () => { if (since == null) return; spans.push([since, Math.min(now(), since + maxMs)]); since = null; if (spans.length > 50) spans.shift(); };
  const drop = (e) => {
    if (!e.isTrusted) return;   // the page's own code, not a hand
    if (since != null && now() - since > maxMs) close();   // "off" never came: it lets go by itself
    if (since == null && !spans.some(([a, b]) => e.timeStamp >= a && e.timeStamp <= b)) return;
    if (safe(e)) return;
    e.preventDefault(); e.stopImmediatePropagation(); onDrop(e);
  };
  for (const n of EVENTS) target.addEventListener(n, drop, { capture: true, passive: false });
  return (on) => { close(); if (on) since = now(); };
}

module.exports = { createShield, guardDialogs, filter, EVENTS };
