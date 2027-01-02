// A task on the PC's screen (R48): Atlas's window gets out of the way, the orb and the strip with Stop stay, and the window
// comes back as it was when he is done or has to ask something.
//
// It decides nothing. When to step aside and come back, whose hand that was, when to stop trying, which window may be worked and
// what is asked first is Rust's (rust/crates/atlas-rules/src/screen.rs); this file asks it with what Windows says (atlas-node's
// windows.rs) and does what it answers. Without Rust nothing here happens, and the screen tools work as they did before.
//
// What stays as it was: no click or key ever goes to a window of Atlas's (pcguard.js, inputshield.js). Atlas's own window is only
// ever moved away and back by the app itself, never through the mouse or the keyboard.
//
// Only the chat works this way. A bot's own screen tools go through 'pc:run' as before, and bots don't get the window tools.
'use strict';
const INPUT = new Set(['click', 'type_text', 'press_keys', 'scroll']);
const TOOLS = new Set(['look_at_screen', ...INPUT]);
const LOOK_EVERY = 150;      // ms between two looks at whether his hand moved
const QUIET = 500;           // his hand has rested this long (after sending the message, after pressing Go On) ...
const QUIET_MOST = 4000;     // ... or this is how long that's waited for
const SETTLE = [500, 900];   // after an action: looked at after the first; when nothing changed yet, once more after the second
const IDLE = 10 * 60000;     // a task nobody ended (the page was reloaded): the window comes back by itself
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const HAND = { mouse: 'you used the mouse', keys: 'you pressed a key or a button' };
const MISSING = 'The part of Atlas that works windows is missing. Tell the user to install Atlas again.';
const STUCK = "Three tries in a row changed nothing on the screen, so Atlas stopped. Don't try again: tell the user what you were trying, what you see on the screen now, and ask how to go on.";
const LOOK_FIRST = 'The user used the PC meanwhile, so the screen may be another one now. Nothing was sent. Look first (look_at_screen), then go on.';
const REFUSED = 'The user said not to go on. Nothing more is done on the screen for this request: tell them briefly what is done and what is not.';
const OWN_BITS = " The little orb and the strip with Stop are Atlas's own: leave them alone.";

/**
 * win(): Atlas's main window (Electron); orb(): the floating orb or null; pc: pc.js; env: what pc.run needs; rules: rules.js;
 * strip: { show(text), hide(), window(), dodge(low) } the strip with Stop; log(line): never with a window's name in it.
 */
function createScreenTask({ win, orb, pc, env, rules, strip, log = () => {}, wait = sleep }) {
  const native = rules.windows && rules.windows();
  const ask = (rule, args) => rules.only(rule, () => args, () => null);
  let task = null, timer = 0, moving = false;
  const here = () => !!native && !!rules.status().loaded;
  const nat = (op, args) => { try { return native(op, args); } catch (e) { log(`${op}: ${e.message}`); return null; } };
  const mine = () => { const w = win(); return w && !w.isDestroyed() ? w : null; };
  const away = (w) => !w || !w.isVisible() || w.isMinimized();
  const handle = (w) => { const h = w.getNativeWindowHandle(); return String(h.length >= 8 ? h.readBigUInt64LE(0) : h.readUInt32LE(0)); };
  const middle = (f) => (f && !f.own && !f.min ? { x: Math.round(f.x + f.w / 2), y: Math.round(f.y + f.height / 2) } : null);

  // ---- his hand
  const rest = (t) => { t.base = t.before = nat('input', {}); t.settling = false; };
  /** Did he use the PC since Atlas last did? Kept until he says "go on". */
  function hand(t) {
    if (t.hand || !t.aside || t.settling) return t.hand;   // (settling: Atlas's own last key or click is still coming in)
    const now = nat('input', {}); if (!now || !t.base) return null;
    const who = t.clicking ? null : ask('screen.hand', { base: t.base, before: t.before, now, sending: !!t.typing });
    t.before = now;
    if (who) { t.hand = who; t.used = true; pc.stopInput(); strip.show(`Paused: ${HAND[who]}`); }
    return t.hand;
  }
  /** Waits until nobody has touched anything for a moment: he has only just sent his message or pressed Go On. */
  async function quiet(t) {
    let was = nat('input', {}), since = Date.now(); const from = since;
    while (Date.now() - since < QUIET && Date.now() - from < QUIET_MOST) {
      await wait(60); const now = nat('input', {}); if (!now || !was || now.tick !== was.tick) { since = Date.now(); was = now; }
    }
    rest(t);
  }
  const watch = () => { clearInterval(timer); timer = setInterval(() => { const t = task; if (!t) { clearInterval(timer); return; } hand(t); if (Date.now() - t.last > IDLE) end(t.id).catch(() => {}); }, LOOK_EVERY); if (timer.unref) timer.unref(); };

  // ---- Atlas's own window
  async function goAway(t, how) {
    const w = mine(), f = nat('front', {});
    t.was = { full: how === 'hide', max: w.isMaximized(), keyboard: !!(f && f.own) || w.isFocused() };
    moving = true;
    try {
      if (how === 'hide') w.hide(); else w.minimize();
      for (let i = 0; i < 20 && !away(w); i++) await wait(50);
      await wait(300);   // Windows draws it going down, and gives the keyboard to the next window
    } finally { moving = false; }
    return away(w);
  }
  /** Brings it back. [focus]: with the keyboard; else the app he is in keeps it. */
  async function comeBack(t, focus) {
    const w = mine(); if (!w || !away(w)) return;
    const front = nat('front', {}), was = (t && t.was) || {};
    moving = true;
    try {
      if (w.isMinimized()) { if (was.max || focus) w.restore(); else w.showInactive(); } else w.showInactive();
      if (w.isMinimized()) w.restore();
      if (was.full && !w.isFullScreen()) w.setFullScreen(true);
      await wait(200);
      if (focus) { w.show(); w.focus(); nat('mine!', { h: handle(w) }); }
      else {
        if (!w.isAlwaysOnTop()) { w.setAlwaysOnTop(true); w.setAlwaysOnTop(false); }   // seen, above the other windows, and without the keyboard
        const now = nat('front', {}); if (now && now.own && front && !front.own) nat('front!', front);
      }
    } finally { moving = false; }
  }
  /** Something else brought Atlas's window back (he clicked the orb or the tray, an alarm rings): it stays until the next action, which looks again. */
  function shown() { const t = task; if (!moving) sent = null; if (t && t.aside && !moving) { hand(t); t.aside = false; } }

  async function begin(id) {
    if (task && task.id === id) { task.last = Date.now(); return task; }
    if (task) await end();
    const s = sent && sent.task === id ? sent : null;   // "minimise yourself and do this": away only since he said so, in this very request
    task = { id, startedAway: s ? s.before : away(mine()), sentAway: !!s, aside: false, was: s ? s.was : null, hand: null, used: false, worked: false, tries: 0, tiles: null, lookFirst: false, over: null, last: Date.now() };
    watch(); return task;
  }
  let sent = null;   // he said "minimise yourself": in which request, and how the window was before

  /** Everything before an action: null when it may go, else the answer to give instead. */
  async function ready(t, a) {
    const w = mine(); if (!w) return { error: 'Atlas\'s window is gone.' };
    if (!t.aside) {
      const s = ask('screen.aside', { away: away(w), full: w.isFullScreen(), pinned: w.isAlwaysOnTop(), focused: w.isFocused(), draft: a.draft !== false, typedAgo: Number.isFinite(a.typedAgo) ? a.typedAgo : null, waited: Number(a.waited) || 0 });
      if (!s) return { error: MISSING };
      if (s.do === 'wait') return { wait: true, say: s.say };
      if (s.do === 'giveUp') return { error: `Nothing was done on the screen: ${s.say}. Tell them you'll do it when they say so.` };
      t.say = t.say || String(a.doing || '').slice(0, 60); strip.show(working(t));
      await quiet(t);
      if (s.do !== 'nothing' && !(await goAway(t, s.do))) return { error: "Atlas couldn't get its own window out of the way, so nothing was done." };
      if (task !== t) { await comeBack(t, false); return { error: 'Stopped.' }; }   // Stop came meanwhile
      t.aside = true; rest(t);
    }
    return null;
  }
  /** Why an action must not go to the window it would reach, or null. */
  function refusal(name, a) {
    const at = name === 'click' ? pc.placeOf(a.x, a.y) : null; if (name === 'click' && !at) return null;   // (pc.js says what is wrong with it)
    const f = at ? nat('at', at) : nat('front', {}); if (!f || f.own) return null;   // (pcguard.js has the last word on Atlas's own)
    const m = ask('screen.may', { action: 'input', window: f }); return m && m.may === 'yes' ? null : (m && m.why) || MISSING;
  }
  const inside = (w, p) => { if (!w || w.isDestroyed() || !w.isVisible()) return false; const b = env.screen.dipToScreenRect(null, w.getBounds()); return p.x >= b.x && p.y >= b.y && p.x < b.x + b.width && p.y < b.y + b.height; };
  /** A click meant for what lies under the strip or the orb: they move out of its way for a moment. Returns: put them back. */
  function makeRoom(name, a) {
    const p = name === 'click' ? pc.placeOf(a.x, a.y) : null; if (!p) return () => {};
    const o = orb(), orbIn = inside(o, p); if (orbIn) o.hide();
    if (inside(strip.window(), p)) { strip.dodge(true); if (inside(strip.window(), p)) strip.dodge(false); }
    return () => { if (orbIn && !o.isDestroyed()) o.showInactive(); };
  }
  /** Where Atlas's own orb and strip are in the picture, in tiles: they move by themselves. */
  function ownPatches(shot) {
    const d = shot.display;
    return [orb(), strip.window()].filter((w) => w && !w.isDestroyed() && w.isVisible()).map((w) => {
      const b = env.screen.dipToScreenRect(null, w.getBounds()), f = shot.w / d.w / 16; return { x: (b.x - d.x) * f, y: (b.y - d.y) * f, w: b.width * f, h: b.height * f };
    });
  }
  async function picture(t, a = {}) {
    const r = await pc.run('look_at_screen', a, { ...env, front: middle(nat('front', {})), compare: true }); if (r.error) return r;
    const { shot, tiles, ...rest } = r; return { ...rest, pic: { shot, tiles, skip: ownPatches(shot) } };
  }
  /** Is [next] another picture than [t.pic]? As screen.look answers, with the tries so far. */
  function compare(t, next, name, a) {
    const was = t.pic, same = was && next && was.shot.id === next.shot.id && was.tiles.columns === next.tiles.columns;
    return ask('screen.look', { before: same ? was.tiles.of : [], after: same ? next.tiles.of : [], columns: next ? next.tiles.columns : 0, skip: same ? [...was.skip, ...next.skip] : [], tries: t.tries, tool: name, keys: String(a.keys || '') });
  }

  const working = (t) => (t.say && t.say !== 'Working' ? `Atlas is working: ${t.say}` : 'Atlas is working');
  const paused = (t) => ({ hand: t.hand, say: HAND[t.hand] });
  /** One of the five screen tools for the chat's request [a.task]. { wait, say }: not yet, ask again; { hand }: he used the PC, ask him. */
  async function run(name, args, a) {
    if (!TOOLS.has(name)) return { error: 'Not a screen tool.' };
    if (!here() || !a.task) return pc.run(name, args, env);
    const t = await begin(String(a.task));
    if (t.over) return { error: t.over };
    if (t.hand) return paused(t);
    const no = await ready(t, a); if (no) return no;
    if (hand(t)) return paused(t);
    t.worked = true;
    if (name === 'look_at_screen') {
      const r = await picture(t, args); if (hand(t)) return paused(t); if (r.error) return r;
      const { pic, ...out } = r; t.pic = pic; t.lookFirst = false; return { ...out, out: out.out + OWN_BITS };
    }
    if (t.stuck) return { error: STUCK };
    if (t.lookFirst) return { error: LOOK_FIRST };
    const why = refusal(name, args); if (why) return { error: why };
    if (!t.pic) { const r = await picture(t); if (!r.error) t.pic = r.pic; }
    const back = makeRoom(name, args); let r;
    const over = () => (task !== t ? 'The user pressed Stop. Nothing more was sent.' : hand(t) ? 'The user used the PC.' : null);
    try {
      r = await pc.run(name, args, { ...env,
        before: () => { const w = over(); if (!w) { if (name === 'click') t.clicking = true; else t.typing = true; } return w; },
        after: () => { if (!t.clicking && !t.typing) return; t.clicking = t.typing = false; t.settling = true; setTimeout(() => rest(t), 80); } });
    } finally { t.clicking = t.typing = false; back(); }
    if (task !== t) return { error: 'Stopped.' };
    if (hand(t)) return paused(t);
    if (r.error) return r;
    // a fresh look decides what comes next
    let next = null, said = null;
    for (const ms of SETTLE) {
      await wait(ms); if (task !== t) return { error: 'Stopped.' }; if (hand(t)) return paused(t);
      next = await picture(t); if (next.error) break;
      said = compare(t, next.pic, name, args); if (!said || said.changed !== false) break;
    }
    if (!next || next.error || !said) return r;
    t.tries = said.tries; t.stuck = said.stop === true; t.pic = next.pic;
    const what = r.out.replace(/ ?Look at the screen again to see what happened\./, '');
    return { ...r, image: next.image, out: `${what} ${t.stuck ? STUCK : said.changed === false ? 'Nothing on the screen changed.' : ''} ${next.out}${OWN_BITS}`.replace(/ {2,}/g, ' ') };
  }

  /** He has to be asked something, or sees a question: his window comes back first. */
  async function question() {
    const t = task;
    if (!t || !t.aside) { const s = sent, w = mine(); if (s && w && away(w)) { sent = null; await comeBack(s, false); } return; }   // ("minimise yourself", and then something to ask)
    hand(t);
    const b = ask('screen.back', { why: 'ask', wasAway: t.startedAway, sentAway: t.sentAway, worked: t.worked, hadKeyboard: !!(t.was && t.was.keyboard), hisHand: t.used });
    if (!t.hand) strip.show('Atlas needs your answer in his window');
    t.aside = false; await comeBack(t, !!(b && b.focus));
  }
  /** His answer to "shall I go on?". */
  function goOn(id, yes) {
    const t = task; if (!t || t.id !== String(id)) return false;
    if (yes) { t.hand = null; t.used = false; t.lookFirst = true; t.tries = 0; t.stuck = false; strip.show('Atlas is working: going on'); } else t.over = REFUSED;
    return true;
  }
  /** The work is over, whatever way: the strip goes, the window comes back as it was. */
  async function end(id) {
    const t = task; if (!t || (id != null && t.id !== String(id))) return;
    hand(t); task = null; clearInterval(timer); strip.hide();
    const b = ask('screen.back', { why: 'over', wasAway: t.startedAway, sentAway: t.sentAway, worked: t.worked, hadKeyboard: !!(t.was && t.was.keyboard), hisHand: t.used });
    if (b && b.show) await comeBack(t, b.focus);
  }
  /** He pressed Stop, on the strip or in Atlas. */
  function stop() { pc.stopInput(); return end(); }
  function say(id, text) { const t = task; if (!t || t.id !== String(id) || t.hand || t.over) return; t.last = Date.now(); t.say = String(text || '').slice(0, 60); strip.show(working(t)); }

  // ---- "minimise yourself", "come back"
  async function self(action, a) {
    if (!here()) return { error: MISSING };
    const w = mine(); if (!w) return { error: 'Atlas\'s window is gone.' };
    if (action === 'back') { const t = task, was = (t && t.was) || (sent && sent.was); sent = null; if (t) { t.aside = false; t.startedAway = t.sentAway = false; } await comeBack({ was }, true); return { out: "Atlas's window is back.", step: 'Came back' }; }
    if (action !== 'away') return { error: 'Say away or back.' };
    const s = ask('screen.aside', { away: away(w), full: w.isFullScreen(), pinned: w.isAlwaysOnTop(), focused: w.isFocused(), draft: a.draft !== false, typedAgo: Number.isFinite(a.typedAgo) ? a.typedAgo : null, waited: Number(a.waited) || 0 });
    if (!s) return { error: MISSING };
    if (s.do === 'wait') return { wait: true, say: s.say };
    if (s.do === 'giveUp') return { error: `Atlas's window stayed: ${s.say}.` };
    const t = task && task.id === String(a.task) ? task : null, now = { task: String(a.task), before: t ? t.startedAway : away(w), was: t ? t.was : null };
    if (s.do !== 'nothing' && !(await goAway(now, s.do))) return { error: "Atlas's window didn't go away." };
    sent = now; if (t) { t.sentAway = true; t.was = now.was; t.worked = false; }   // (what is still to come in this request counts as work again)
    return { out: "Atlas's window is out of the way. It comes back when the user says so, clicks the orb or opens Atlas, and by itself when something has to be asked.", step: 'Got out of the way' };
  }

  // ---- other apps' windows
  const numbers = new Map(); let nextNumber = 1;   // a window's number stays the same while Atlas runs
  function open() {
    return (nat('list', {}) || []).filter((f) => !f.own).map((f) => { const key = `${f.h}:${f.pid}`; if (!numbers.has(key)) numbers.set(key, nextNumber++); return { ...f, id: numbers.get(key) }; });
  }
  /** [a]: { action, window, yes }. { ask, title, detail, id }: he has to say yes to this first; then the same with yes: id. */
  async function others(a) {
    if (!here()) return { error: MISSING };
    const action = String(a.action || ''), all = open();
    if (action === 'list') return { out: ask('screen.list', { windows: all }) || MISSING };
    const ids = a.yes != null ? [a.yes] : ask('screen.find', { what: String(a.window || ''), windows: all }) || [];
    if (!ids.length) return { error: `No open window like that. ${ask('screen.list', { windows: all }) || ''}` };
    if (ids.length > 1) return { error: `Several windows fit: say which by its number. ${ask('screen.list', { windows: all.filter((f) => ids.includes(f.id)) }) || ''}` };
    const f = all.find((x) => x.id === ids[0]); if (!f) return { error: 'That window is closed already.' };
    const m = ask('screen.may', { action, window: f }), n = ask('screen.app', { exe: f.exe, title: f.title });
    if (!m || !n) return { error: MISSING };
    if (m.may === 'no') return { error: m.why };
    if (m.may === 'ask' && a.yes !== f.id) return { ask: f.id, title: `Close ${n.app}?`, detail: `${n.app}: ${n.name}\n\nAnything in it that isn't saved could be lost.` };
    const id = { h: f.h, pid: f.pid }, again = () => nat('facts', { h: f.h });
    const until = async (good) => { for (let i = 0; i < 20; i++) { const now = again(); if (good(now)) return true; await wait(100); } return false; };
    let ok = false, done = '';
    if (action === 'minimise') { nat('minimise', id); ok = await until((x) => x && x.min); done = 'Minimised'; }
    else if (action === 'maximise') { nat('maximise', id); ok = await until((x) => x && x.max); done = 'Maximised'; }
    else if (action === 'restore') { nat('restore', id); ok = await until((x) => x && !x.min); done = 'Restored'; }
    else if (action === 'front') { nat('front!', id); ok = await until(() => { const x = nat('front', {}); return x && x.h === f.h; }); done = 'Brought to the front:'; }
    else if (action === 'close') { nat('close', id); ok = await until((x) => !x || x.pid !== f.pid); done = 'Closed'; if (!ok) return { out: `${n.app} was told to close and is still open: it is probably asking whether to save. That is the user's to answer. Tell them.`, step: `Asked ${n.app} to close` }; }
    else {
      if (f.min || f.max) { nat('restore', id); await until((x) => x && !x.min && !x.max); await wait(150); }
      const now = again() || f, d = env.screen.getDisplayNearestPoint(env.screen.screenToDipPoint({ x: Math.round(now.x + now.w / 2), y: Math.round(now.y + now.height / 2) })), free = env.screen.dipToScreenRect(null, d.workArea);
      const to = ask('screen.half', { side: action, free: { x: free.x, y: free.y, w: free.width, h: free.height } }); if (!to) return { error: MISSING };
      const near = (x) => x && Math.abs(x.x - to.x) < 4 && Math.abs(x.y - to.y) < 4;
      nat('place', { ...id, x: to.x, y: to.y, w: to.w, height: to.h }); ok = await until(near); done = `On the ${action} half:`;
    }
    return ok ? { out: `${done} ${n.app}.`, step: `${done} ${n.app}` } : { error: `${n.app} didn't do that. Look at the screen, or tell the user.` };
  }
  return { run, end, stop, say, question, goOn, self, others, shown, active: () => !!task, state: () => (task ? { aside: task.aside, hand: task.hand, tries: task.tries } : null) };
}

/** Before one of Atlas's own question boxes opens, his window comes back: a box on a window that is away would be seen by nobody. */
function guardDialogs(dialog, question) {
  const show = dialog.showMessageBox.bind(dialog);
  dialog.showMessageBox = async (...args) => { try { await question(); } catch {} return show(...args); };
}
module.exports = { createScreenTask, guardDialogs, TOOLS };
