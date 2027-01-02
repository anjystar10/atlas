// Did he really have all of what Atlas asks in front of him? A yes counts only then, or when the voice said it to its end
// (0.12.7; the phone: OnScreen.kt). "In the chat" isn't enough: with the HUD's terminal closed one short line of it shows.
// A long request counts once every strip of it was in view in Atlas's own focused window, in any order, as he scrolled.

const STRIPS = 200;
/** What was seen of one drawn message. Drawn anew in another size, the strips aren't the same words any more: it starts over. */
export class Seen {
  constructor() { this.w = this.h = -1; this.strips = new Set(); }
  /** [w], [h]: how it's drawn; [from]: where what it asks begins; [sees](top, bottom): is that strip in view now? True once all of it from [from] on was. */
  add(w, h, from, sees) {
    if (!(h > 0)) return false;
    if (Math.abs(w - this.w) > 1 || Math.abs(h - this.h) > 1) { this.w = w; this.h = h; this.strips.clear(); }
    const first = Math.min(STRIPS - 1, Math.max(0, Math.floor(from / h * STRIPS))); let all = true;
    for (let i = first; i < STRIPS; i++) if (!this.strips.has(i)) { if (sees(i * h / STRIPS, (i + 1) * h / STRIPS)) this.strips.add(i); else all = false; }
    return all;
  }
}
/** Is every word of [text] in what the voice says? Code and addresses aren't: it says "some code" and "a link" (plain.js). */
export const saysAll = (text) => !/```|https?:\/\/|www\.|\]\(/i.test(String(text || ''));

const voices = new WeakMap(), done = new WeakSet();
let asking = null, timer = 0; const lines = new Map();   // lines: what the terminal showed for /approve
/** [live] (voice.js speakLive) says message [m]. */
export const spokenBy = (m, live) => { voices.set(m, live); };
/** Did all of what [m] asks reach him? As it was at the last look: sending a message may itself bring the chat to the front. */
export const reached = (m) => done.has(m) || heard(m);
const heard = (m) => !!(voices.get(m) && voices.get(m).saidAll && saysAll(m.text));

/** Where the question begins in the drawn message (its first "Waiting for your OK:"), else its top. */
function askedFrom(el) {
  const s = [...el.querySelectorAll('strong')].find((x) => x.textContent.startsWith('Waiting for your OK:')), r = s && s.getClientRects()[0];
  return r ? Math.max(0, r.top - el.getBoundingClientRect().top - 2) : 0;
}
/** Something in it runs out of its box sideways. */
const cutOff = (el) => [el, ...el.querySelectorAll('pre, .tablewrap')].some((x) => x.clientWidth > 0 && x.scrollWidth > x.clientWidth + 1);
function view(el) {
  const r = el.getBoundingClientRect(), xs = [r.left + 3, (r.left + r.right) / 2, r.right - 3];
  // the topmost thing at that place is the message itself: not scrolled off, and nothing of Atlas's over it
  const at = (y) => xs.every((x) => { const t = document.elementFromPoint(x, y); return !!t && el.contains(t); });
  return { r, sees: (top, bottom) => at(r.top + top + 0.2) && at(r.top + bottom - 0.2) };
}
function scroller(el) { for (let p = el.parentElement; p; p = p.parentElement) if (/auto|scroll/.test(getComputedStyle(p).overflowY)) return p; return document.scrollingElement; }
/** Brings the question into view: its beginning at the top when it isn't all there, below whatever lies over the page's top (the chat's head). True: it stood there already. */
function place(el) {
  const r0 = el.getBoundingClientRect(), x = (r0.left + r0.right) / 2, begins = () => el.getBoundingClientRect().top + Math.max(2, askedFrom(el) - 10);   // with a little room above: all of its first line has to show
  const there = (y) => { const t = document.elementFromPoint(x, y); return !!t && el.contains(t); };
  if (there(begins()) && there(r0.bottom - 3)) return true;
  const top = scroller(el).getBoundingClientRect().top, y0 = begins(); if (there(y0) && !there(y0 - 40) && y0 - top < 260) return true;   // its beginning, right below what covers the top
  const box = scroller(el), how = box.style.scrollBehavior; box.style.scrollBehavior = 'auto';   // at once: the chat's page glides, and where it will stand couldn't be read yet
  box.scrollTop += begins() - box.getBoundingClientRect().top - 4; const was = box.scrollTop;
  for (let i = 0; i < 40 && !there(begins()) && box.scrollTop > 0; i++) box.scrollTop -= 12;
  if (!there(begins())) box.scrollTop = was;   // a sheet lies over all of it
  box.style.scrollBehavior = how; return false;
}
/** What is in view now is taken in. Only while his window has the keyboard: hidden, minimised or behind another app it hasn't. */
export function look() {
  const a = asking;
  if (a && !done.has(a.m)) {
    if (!a.still()) { asking = null; return look(); }
    if (!document.hidden && !document.hasFocus()) a.behind = true;
    if (heard(a.m)) done.add(a.m);
    for (const el of document.querySelectorAll(`[data-mid="${CSS.escape(a.m.id)}"]`)) {
      if (!el.getBoundingClientRect().height) continue;
      el.classList.add('asks'); const where = el.closest('#hud') ? 'hud' : 'chat';
      if (!a.seen.has(where)) { a.seen.set(where, new Seen()); a.stands.set(where, { times: 0, tries: 0 }); }
      // brought into view until it stays there: the chat may still be on its way to its end. From his first scroll, key or press on, it's left to him
      const s = a.stands.get(where); if (!a.his && s.times < 3 && s.tries++ < 15) { a.placed(); if (place(el)) s.times++; else s.times = 0; }
      if (inFront() && !cutOff(el)) { const v = view(el); if (a.seen.get(where).add(v.r.width, v.r.height, askedFrom(el), v.sees)) done.add(a.m); }
    }
  }
  for (const [k, x] of lines) { if (!x.el.isConnected) lines.delete(k); else if (!x.all && inFront()) { const v = view(x.el); x.all = x.seen.add(v.r.width, v.r.height, 0, v.sees); } }
  // nothing to look for; or he is elsewhere, and nothing counts until he's back: no work till then (V127-R7). Not before it has been brought into view
  if (!waits() || (!inFront() && Date.now() > settled)) { clearInterval(timer); timer = 0; }
}
const inFront = () => !document.hidden && document.hasFocus();
const waits = () => !!(asking && !done.has(asking.m)) || [...lines.values()].some((x) => !x.all);
let settled = 0;   // until then it looks also while another app has the keyboard, to bring the question into view
const back = () => { if (waits() && !timer) { timer = setInterval(look, 120); look(); } };
/** Is it looking now? (For the tests.) */
export const looking = () => !!timer;
/** Atlas was in view while another app had the keyboard: what he read then didn't count. */
export const behind = () => !!(asking && asking.behind && !done.has(asking.m));
function start() {
  settled = Date.now() + 3000;
  if (!timer) timer = setInterval(look, 120);
  if (!start.on) { start.on = true; window.addEventListener('focus', back); document.addEventListener('visibilitychange', back); document.addEventListener('scroll', look, { capture: true, passive: true });
    for (const ev of ['wheel', 'touchstart', 'mousedown', 'keydown']) document.addEventListener(ev, () => { if (asking) asking.his = true; }, { capture: true, passive: true }); }
}
/** The finished reply [m] asks him something: from now on it's watched. [still]: is it still the newest? [placed]: called as it's first brought into view somewhere. */
export function asksNow(m, { still = () => true, placed = () => {} } = {}) { asking = { m, still, placed, seen: new Map(), stands: new Map(), his: false }; start(); }
/** The same for a request the terminal printed as [el], under [key]. */
export function printed(key, el) { lines.set(key, { el, seen: new Seen(), all: false }); place(el); start(); }
/** null: not printed, or no longer there; else whether all of it was in view. */
export function sawPrinted(key) { const x = lines.get(key); return x && x.el.isConnected ? x.all : null; }
/** Which parts of what is asked weren't in view yet, in hundredths of the message, for each place it's drawn in. */
export const unseen = () => (asking ? [...asking.seen].map(([where, s]) => [where, s.h, [...Array(STRIPS).keys()].filter((i) => !s.strips.has(i)).map((i) => i / 2)]) : []);
export const again = (key) => { const x = lines.get(key); if (x) place(x.el); };
