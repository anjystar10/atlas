// Only his own hand says yes (R31).
//
// The rule: a yes on this PC (Allow, Approve, a confirmation, a wider permission or limit, a yes typed in the chat)
// counts only when Windows says the press came from real hardware: a mouse, touchpad, touch screen, pen or keyboard.
// Not from another program, not from a message made to look like a press, not from a tool that works buttons through
// their descriptions, and not when nobody can tell. A no, a stop and a cancel always count, wherever they come from.
//
// How: hand/hand.c runs inside Atlas and notes each press on Atlas's own windows as Windows hands it over, with its
// source. The page can't see that source. So when a press lands on something that needs his hand, the page (filter(),
// in preload.js, before any of the page's own code) asks the main process, which looks for that very press in the
// notes: the same place or the same key, just now, from hardware, and nothing else pressed around it (judge()). Atlas's
// own question boxes are checked the same way (guardDialogs): the press must be on the button that was answered.
//
// What needs his hand is the rule, not a list: in a box or sheet, and on the pages where he decides things (Bots, Me),
// everything does, unless it's marked data-free (any source is fine), data-safe or data-stops (it only makes Atlas do less).
// Elsewhere (Home, Chat, the Log, the HUD) what's marked data-yes does. So a new button there is guarded by itself.
//
// It fails closed: no native part, no answer, or no matching press means no yes. He is never stuck: his phone and his
// voice still answer, and the message says so. What this can't stop is written down in docs/rewrite/real-hand.md.
'use strict';

const HARDWARE = 1, MADE = 2, SYSTEM = 4;        // Windows' INPUT_MESSAGE_ORIGIN_ID; 0: none, 100: given straight to the window
const DOWN = 1, UP = 2, KEYDOWN = 3, KEYUP = 4;  // hand.c's kinds
const TAB = 9, ENTER = 13, SPACE = 32;
const FRESH = 1000;    // ms: how old the press behind a yes may be
const HOLD = 4000;     // a button or Space may be held this long before it's let go
const REACH = 1000;    // the press that brought the keyboard to a control came this shortly before (the PC can be slow for a moment; the page itself takes only what came within 200)
const QUIET = 1000;    // nothing made up may have been pressed this shortly before
const STILL = 700;     // the window has been where it is this long (steady.js does the same for a button in the page)
const NEAR = 4, NEAR_TOUCH = 48;   // px at 100 %: a finger's click lands a little beside where it touched

const ELSE = "or answer on your phone or by voice.";
const WHY = {
  hand: "Atlas couldn't tell that this was your own hand, so it didn't count. Press it with this PC's own mouse, touchpad, touch screen or keyboard, " + ELSE,
  far: "This PC is being used from another computer, so Atlas can't tell that it's you, and it didn't count. Press it at the PC itself, " + ELSE,
  moved: 'The window had only just moved or opened, so it didn\'t count. Look at it, then press again.',
  focus: 'Atlas couldn\'t tell that you chose this button yourself, so it didn\'t count. Press Tab until you reach it, then Space, or click it.',
  off: "Atlas's check that it's really you isn't running, so nothing can be allowed here. Start Atlas again; if it stays, install it again. Until then, answer on your phone or by voice.",
};
const made = (n) => n.origin !== HARDWARE && n.origin !== SYSTEM;

/**
 * Was [press] his own hand? Pure. [notes]: hand.c's, oldest first. [press]:
 *   { kind: 'click', x, y (px in the window), scale, touch } | { kind: 'key', key, held, reached } | { kind: 'any' }
 *   | { kind: 'pick' } (he chose from a list, which Windows shows in a window of its own)
 *   | { kind: 'focus' } (the keyboard has just come to a control: by his Tab, or with x, y by his press there?), and quiet (ms in which
 *   nothing made up may have been pressed). [reached]: what the answer to 'focus' was for the control this key works.
 * [at]: { root: Atlas's window, movedAgo, far }. Returns { ok, why, seq }: which press it was.
 */
function judge(notes, press, at) {
  const no = (why) => ({ ok: false, why });
  if (at.far) return no('far');
  if (!press || !['click', 'key', 'any', 'pick', 'focus'].includes(press.kind)) return no('hand');
  const mine = notes.filter((n) => !n.box), last = (f) => { for (let i = mine.length - 1; i >= 0; i--) if (f(mine[i])) return mine[i]; return null; };
  const quiet = Math.max(QUIET, Number(press.quiet) || 0);
  if (at.strangeAgo <= quiet || mine.some((n) => made(n) && n.ago <= quiet)) return no('hand');
  const real = (n, age) => !!n && n.origin === HARDWARE && n.ago <= age && n.root === at.root;
  let hit;
  const near = (n) => Math.hypot(n.x - press.x, n.y - press.y) <= (press.touch ? NEAR_TOUCH : NEAR) * (press.scale || 1) + 1;
  if (press.kind === 'focus') { hit = last((n) => n.kind === DOWN || n.kind === KEYDOWN); return real(hit, REACH) && (press.x == null ? hit.kind === KEYDOWN && hit.key === TAB : hit.kind === DOWN && near(hit)) ? { ok: true } : no('focus'); }
  if (press.kind === 'click') {
    hit = last((n) => n.kind === UP); const down = hit && last((n) => n.kind === DOWN && n.seq < hit.seq);
    if (!real(hit, FRESH) || !real(down, HOLD) || !near(hit)) return no('hand');
    if (mine.some((n) => made(n) && n.seq > down.seq)) return no('hand');
  } else if (press.kind === 'key') {
    hit = last((n) => n.kind === KEYDOWN && n.key === press.key);
    if (!real(hit, press.held ? HOLD : FRESH)) return no('hand');
    if (mine.some((n) => made(n) && n.seq > hit.seq)) return no('hand');
    if (press.reached !== true) return no('focus');
  } else { hit = last(() => true); if (!(press.kind === 'pick' ? hit && real({ ...hit, root: at.root }, 2 * FRESH) : real(hit, 2 * FRESH))) return no('hand'); }
  if (at.movedAgo < STILL) return no('moved');
  return { ok: true, seq: hit.seq };
}
/** One of Atlas's own question boxes was answered with the button [label]: did his hand press that very button? Pure. */
function judgeBox(notes, label, far = false) {
  if (far) return { ok: false, why: 'far' };
  const box = notes.filter((n) => n.box), hit = box.filter((n) => (n.kind === UP && !n.key) || (n.kind === KEYDOWN && n.key === ENTER) || (n.kind === KEYUP && n.key === SPACE)).pop();
  const ok = !!hit && hit.origin === HARDWARE && hit.ago <= FRESH && !!label && hit.text === label && !box.some((n) => made(n) && n.ago <= QUIET + hit.ago);
  if (!ok) return { ok: false, why: 'hand' };
  if (hit.kind === UP) { const down = box.filter((n) => n.kind === DOWN && n.seq < hit.seq).pop(); if (!down || down.origin !== HARDWARE || down.text !== label || box.some((n) => made(n) && n.seq > down.seq)) return { ok: false, why: 'hand' }; }
  return { ok: true, seq: hit.seq };
}

function load() { try { return process.platform === 'win32' ? require('./hand/build/atlas_hand.node') : null; } catch { return null; } }

/** The main process's side. [native]: hand.c. [packaged]: the installed app, where no stand-in is ever used. */
function createHand({ native = load(), packaged = true, now = Date.now, log = () => {} } = {}) {
  // tests only: CI has no hand, so a test may say which of its own presses stand for hardware. Never in the installed app
  // { all: true } every press; { map } changes what a note says; { off: true } the native part is missing
  const pretend = () => (packaged ? null : module.exports.standIn);
  const n = native; let on = false; try { on = !!n && n.start() === true; } catch { on = false; }
  const running = () => on && !(pretend() && pretend().off), all = () => !!pretend() && pretend().all === true;
  if (!on) log('the check for his own hand is not running: no yes counts on this PC');
  const notes = () => { const l = n.notes(); return pretend() && pretend().map ? l.map(pretend().map) : l; };
  const strange = () => (pretend() ? Infinity : n.strange());
  const far = () => !pretend() && n.far() !== false;
  let root = 0, movedAt = -Infinity, used = { seq: 0, at: 0, held: false }, wasBox = 0;
  const say = (r) => (r.ok ? { ok: true } : { ok: false, why: WHY[r.why] || WHY.hand });
  return {
    running,
    /** Atlas's main window: presses in any other don't count for its page. */
    window(w) {
      const h = w.getNativeWindowHandle(); root = h.length >= 8 ? Number(h.readBigUInt64LE(0)) : h.readUInt32LE(0);
      for (const ev of ['move', 'resize', 'show', 'restore']) w.on(ev, () => { movedAt = now(); });
    },
    /** The page asks about a press it was given just now. One press is one yes: it can't be used again later. */
    press(p) {
      if (all()) return { ok: true };
      if (!running()) return { ok: false, why: WHY.off };
      try {
        const r = judge(notes(), p, { root, movedAgo: now() - movedAt, far: far(), strangeAgo: strange() });
        if (p && p.kind === 'focus') return say(r);   // it answers nothing by itself
        // a key is asked about as it goes down and, for Space, again as it's let go, which can be a while later: once
        const letGo = r.ok && p.kind === 'key' && p.held === true && r.seq === used.seq && !used.held;
        if (r.ok && r.seq === used.seq && !letGo && now() - used.at > 250) return { ok: false, why: WHY.hand };
        if (r.ok && (letGo || r.seq !== used.seq)) used = { seq: r.seq, at: now(), held: letGo };
        return say(r);
      } catch (e) { log('the check failed: ' + e.message); return { ok: false, why: WHY.off }; }
    },
    /** While one of Atlas's question boxes is open: watch it (it runs beside the window, so it's looked for). Returns: stop. */
    watchBox() {
      if (!running()) return () => {};
      const look = () => { try { n.watchBoxes(); } catch {} };
      const t = setInterval(look, 40); look(); return () => clearInterval(t);
    },
    box(label) {
      if (all()) return { ok: true };
      if (!running()) return { ok: false, why: WHY.off };
      try { const r = judgeBox(notes(), label, far()); if (r.ok && r.seq <= wasBox) return { ok: false, why: WHY.hand }; if (r.ok) wasBox = r.seq; return say(r); } catch { return { ok: false, why: WHY.off }; }
    },
  };
}

/** Atlas's own questions: an answer other than Cancel counts only from his hand; else it's asked again, saying why. A box with one button asks nothing. */
function guardDialogs(dialog, hand) {
  const show = dialog.showMessageBox.bind(dialog);
  dialog.showMessageBox = async (...args) => {
    const o = args[args.length - 1] || {}, buttons = Array.isArray(o.buttons) ? o.buttons : [];
    if (buttons.length < 2) return show(...args);
    const no = o.cancelId != null ? o.cancelId : -1; let q = o;
    for (;;) {
      const stop = hand.watchBox(); let r;
      try { r = await show(...args.slice(0, -1), q); } finally { stop(); }
      if (r.response === no) return r;
      const h = hand.box(buttons[r.response]); if (h.ok) return r;
      q = { ...o, detail: `${o.detail ? o.detail + '\n\n' : ''}${h.why}` };
    }
  };
}

// ------------------------------------------------------------------ in the page

/** What a key does to the text in a field: writes a letter, starts a new line, pastes, takes something away; '' for nothing. */
function writes(e) {
  const k = e.key, ctrl = e.ctrlKey && !e.altKey;
  if (k === 'Process' || k === 'Dead' || e.isComposing) return 'compose';
  if ((ctrl && /^v$/i.test(k)) || (e.shiftKey && k === 'Insert')) return 'paste';
  if (k === 'Backspace' || k === 'Delete' || (ctrl && /^[xyz]$/i.test(k)) ) return 'edit';
  return k === 'Enter' ? 'line' : [...String(k)].length === 1 && !ctrl ? 'write' : '';
}
const TEXT = (el) => !!el && (el.tagName === 'TEXTAREA' || (el.tagName === 'INPUT' && !/^(button|submit|checkbox|radio|range|color|file|image|reset)$/.test(el.type || '')));
/** Does a press on [el] need his hand? */
function needsHand(el) {
  if (!el || !el.closest) return false;
  if (el.closest('[data-safe], [data-stops]')) return false;
  if (el.closest('[data-yes]')) return true;
  if (el.closest('[data-free]')) return false;
  return !!el.closest('.overlay, #page');
}
/**
 * In a page, before its own scripts. [ask](press) → { ok, why } from the main process; [say](why): told when a press was
 * dropped. Returns what the page may ask itself: now() (was the press being handled his hand?) and typed(inField) (that,
 * and was what's in the text field he last wrote in typed by hand, all of it?).
 */
function filter(target, now, ask, say = () => {}) {
  let last = null, key = null, focus = null, field = null, cause = null, own = null, went = null;
  const drafts = new WeakMap();
  const check = (extra) => (last && now() - last.at <= 1500 ? ask({ ...last.press, ...extra }) : { ok: false, why: WHY.hand });
  const drop = (e, r) => { e.preventDefault(); e.stopImmediatePropagation(); say((r && r.why) || WHY.hand); };
  const on = (n, f) => target.addEventListener(n, f, { capture: true, passive: false });
  const place = (e) => { const s = target.devicePixelRatio || 1; return { kind: 'click', x: e.clientX * s, y: e.clientY * s, scale: s, touch: e.pointerType === 'touch' || e.pointerType === 'pen' }; };
  const within = (a, b) => !!a && (a === b || (!!a.contains && a.contains(b)));
  // How the keyboard came to a control, asked as it gets there: his Tab, his press on it, or the page's own choice (own()).
  // Anything else isn't him, and a key on that control then says no yes. A redraw, and coming back to the text he was
  // writing, leave it as good as it was, never better.
  on('focusin', (e) => {
    const t = e.target, was = focus; if (!needsHand(t) && !TEXT(t)) { focus = { el: t, ok: false }; return; }
    let ok = false;
    if (own) ok = own.kept ? !!was && was.ok : true;
    else if (TEXT(t) && was && was.el === t && was.ok) ok = true;
    else if (went && now() - went.at < 200 && (went.tab || within(t, went.el))) ok = ask({ ...went.press, kind: 'focus' }).ok === true;
    focus = { el: t, ok };
  });
  const reached = (t) => !!focus && within(focus.el, t) && focus.ok;
  on('pointerup', (e) => { if (e.isTrusted) last = { press: place(e), el: e.target, at: now() }; });
  on('pointerdown', (e) => {
    if (!e.isTrusted) return; const t = e.target; went = { el: t, at: now(), press: place(e) };
    // the keyboard was there already, nobody knows why; now he has pressed it himself
    if (focus && !focus.ok && within(focus.el, t) && (needsHand(focus.el) || TEXT(focus.el))) focus.ok = ask({ ...went.press, kind: 'focus' }).ok === true;
  });
  on('click', (e) => {
    const t = e.target, need = needsHand(t);
    if (!e.isTrusted) { if (t.closest && t.closest('[data-yes]')) drop(e); return; }   // made by a script
    if (e.pointerType) last = { press: place(e), el: t, at: now() };
    else if (key && within(key.el, t) && now() - key.at <= HOLD && !(key.up && now() - key.up > 100)) last = { press: { kind: 'key', key: key.key, held: true, reached: reached(t) }, el: t, at: now() };
    else if (!(last && last.press.kind !== 'none' && now() - last.at < 100 && [...(t.labels || [])].some((l) => within(l, last.el)))) last = { press: { kind: 'none' }, el: t, at: now() };   // (a press on a label works its switch)
    if (need) { const r = check(); if (!r.ok) drop(e, r); }
  });
  on('keydown', (e) => {
    if (!e.isTrusted) return;
    const k = e.key === 'Enter' ? ENTER : e.key === ' ' ? SPACE : 0, t = e.target;
    if (e.key === 'Tab') went = { tab: true, at: now() };
    cause = TEXT(t) ? { el: t, at: now(), does: writes(e) } : null;
    if (!e.repeat) key = k ? { el: t, key: k, at: now() } : null;
    last = { press: k ? { kind: 'key', key: k, reached: reached(t) } : { kind: 'any' }, el: t, at: now() };
    if (k && needsHand(t) && !(k === SPACE && TEXT(t)) && !e.isComposing) { const r = check(); if (!r.ok) drop(e, r); }
  });
  on('keyup', (e) => { if (e.isTrusted && key && !key.up) key.up = now(); });   // let go: its click comes at once, or not at all
  // A choice from a list. One that isn't his is put back, so the page never shows, and saves, what he didn't choose.
  const chosen = new WeakMap(), had = (e) => { const t = e.target; if (t && t.tagName === 'SELECT') chosen.set(t, t.selectedIndex); };
  for (const n of ['focusin', 'pointerdown', 'keydown']) on(n, had);
  on('change', (e) => {
    const t = e.target; if (!e.isTrusted || t.tagName !== 'SELECT' || !needsHand(t)) return;
    const r = ask({ kind: 'pick' }); if (r.ok) { had(e); return; }
    if (chosen.has(t)) t.selectedIndex = chosen.get(t);
    drop(e, r);
  });
  // What's being written: each change is tied to the key that makes such a change, pressed in that very field just before
  // it. One key, one change. A change with no key of its own came from somewhere else, and the text stays marked until
  // the field is empty again.
  const begun = (el) => { const d = { at: now(), stray: false }; drafts.set(el, d); return d; };
  on('beforeinput', (e) => { if (TEXT(e.target) && (!e.target.value || !drafts.has(e.target))) begun(e.target).stray = !!e.target.value; });
  on('input', (e) => {
    if (!e.isTrusted || !TEXT(e.target)) return;
    field = e.target; const d = drafts.get(field) || Object.assign(begun(field), { stray: true });
    const c = cause && cause.el === field && now() - cause.at <= FRESH ? cause.does : '', type = e.inputType || '', composed = type === 'insertCompositionText' && c === 'compose';
    const fits = composed || (type === 'insertText' && (c === 'write' || c === 'compose') && [...(e.data || '')].length <= 1) || (type === 'insertFromPaste' && c === 'paste') || (/^insert(LineBreak|Paragraph)$/.test(type) && c === 'line') || (/^(delete|history)/.test(type) && c === 'edit');
    if (!fits || !reached(field)) d.stray = true;
    if (!composed) cause = null;
  });
  return {
    now: () => { const r = check(); if (!r.ok) say(r.why); return r.ok === true; },
    /** The page itself moves the keyboard ([f] does it). [kept]: only back to where it was, after a redraw. */
    own: (f, kept) => { own = { kept: kept === true }; try { f(); } finally { own = null; } },
    typed: (inField) => {
      const d = inField === false ? null : drafts.get(last && TEXT(last.el) ? last.el : field);
      return !(d && d.stray) && check(d ? { quiet: now() - d.at } : {}).ok === true;
    },
  };
}

module.exports = { judge, judgeBox, createHand, guardDialogs, filter, needsHand, WHY, standIn: null, MADE };
