// Only his own hand says yes (R31): the rules, on made-up notes. What Windows really says about a press is tried in
// test/realhand.e2e.js, on CI. Pure: runs anywhere.
import { his } from './hisyes.mjs';
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs'; import path from 'node:path';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url), H = require('../realhand.js'), here = import.meta.dirname, desk = path.join(here, '..');
const REAL = 1, MADE = 2, SYSTEM = 4, NONE = 0, GIVEN = 100, DOWN = 1, UP = 2, KD = 3, KU = 4;
let seq = 0; const n = (kind, ago, o = {}) => ({ seq: ++seq, kind, ago, key: 0, x: 200, y: 300, origin: REAL, device: 2, box: 0, root: 7, text: '', ...o });
const at = { root: 7, movedAgo: 1e9, far: false, strangeAgo: Infinity };
const click = { kind: 'click', x: 200, y: 300, scale: 1 }, real = () => [n(DOWN, 120), n(UP, 30)];
const ok = (notes, p, a = {}) => H.judge(notes, p, { ...at, ...a }).ok;

test('a click counts only when that very press came from hardware', () => {
  assert.equal(ok(real(), click), true);
  assert.equal(ok([], click), false, 'no press at all: a tool worked the button');
  for (const origin of [MADE, NONE, GIVEN]) {
    assert.equal(ok([n(DOWN, 120, { origin }), n(UP, 30, { origin })], click), false);
    assert.equal(ok([n(DOWN, 120), n(UP, 30, { origin })], click), false, 'half of it');
    assert.equal(ok([...real(), n(DOWN, 20, { origin, x: 5 }), n(UP, 10, { origin, x: 5 })], click), false, 'something made up beside it');
    assert.equal(ok([n(DOWN, 900, { x: 5 }), n(UP, 800, { x: 5 }), n(DOWN, 120, { origin }), n(UP, 30, { origin })], click), false, 'just after a real one elsewhere');
  }
  assert.equal(ok([n(DOWN, 120, { origin: SYSTEM }), n(UP, 30, { origin: SYSTEM })], click), false, 'made by Windows itself: not a hand');
  assert.equal(ok([n(DOWN, 120), n(UP, 30, { x: 260 })], click), false, 'a real one, somewhere else');
  assert.equal(ok([n(DOWN, 1500), n(UP, 1300)], click), false, 'an old one');
  assert.equal(ok([n(DOWN, 120, { root: 8 }), n(UP, 30, { root: 8 })], click), false, 'in another window');
  assert.equal(ok(real(), click, { strangeAgo: 500 }), false); assert.equal(ok(real(), click, { strangeAgo: 5000 }), true);
  assert.equal(ok(real(), click, { movedAgo: 200 }), false, 'the window had only just come there'); assert.equal(ok(real(), click, { far: true }), false);
  assert.equal(ok([n(DOWN, 3000), n(UP, 30)], click), true, 'pressed slowly');
  assert.equal(ok([n(DOWN, 120, { device: 4, x: 225 }), n(UP, 30, { device: 4, x: 225 })], { ...click, touch: true }), true, 'a finger lands a little beside');
  assert.equal(ok(real().map((x) => ({ ...x, x: 300, y: 450 })), { ...click, x: 300, y: 450, scale: 1.5 }), true);
});
test('a key counts only from hardware, and on a button he went to himself', () => {
  const enter = { kind: 'key', key: 13, reached: true };
  assert.equal(ok([n(KD, 20, { key: 13 })], enter), true); assert.equal(ok([n(KD, 20, { key: 1 })], enter), false, 'another key'); assert.equal(ok([], enter), false);
  for (const origin of [MADE, NONE, GIVEN]) assert.equal(ok([n(KD, 20, { key: 13, origin })], enter), false);
  assert.equal(ok([n(KD, 2000, { key: 32 }), n(KU, 10, { key: 32 })], { kind: 'key', key: 32, held: true, reached: true }), true);
  // how the keyboard came to a control is asked as it gets there: his own Tab or press, just now
  const went = { kind: 'focus' }, there = { kind: 'focus', x: 200, y: 300, scale: 1 }; assert.equal(ok([n(KD, 20, { key: 9 })], went), true); assert.equal(ok([n(DOWN, 20)], there), true);
  assert.equal(ok([n(DOWN, 20, { x: 500 })], there), false, 'he pressed somewhere else'); assert.equal(ok([n(DOWN, 20)], went), false, 'a press has a place'); assert.equal(ok([n(KD, 20, { key: 9 })], there), false);
  assert.equal(ok([n(KD, 700, { key: 9 })], went), true, 'the PC was slow for a moment'); assert.equal(ok([n(KD, 1200, { key: 9 })], went), false); assert.equal(ok([n(KD, 20, { key: 13 })], went), false); assert.equal(ok([], went), false);
  for (const origin of [MADE, NONE, GIVEN]) assert.equal(ok([n(KD, 20, { key: 9, origin })], went), false);
  assert.equal(ok([n(KD, 20, { key: 13 })], enter), true); assert.equal(H.judge([n(KD, 20, { key: 13 })], { ...enter, reached: false }, at).why, 'focus', 'something else put the keyboard there');
});
test("a question box: his hand on the button that was answered", () => {
  const b = (kind, ago, o = {}) => n(kind, ago, { box: 1, root: 9, text: 'Make It LIVE', ...o }), yes = (notes, l = 'Make It LIVE') => H.judgeBox(notes, l).ok;
  assert.equal(yes([b(DOWN, 90), b(UP, 20)]), true); assert.equal(yes([b(KD, 20, { key: 13 })]), true); assert.equal(yes([]), false);
  assert.equal(yes([b(DOWN, 90, { text: '' }), b(UP, 20, { text: '' })]), false, 'beside the buttons'); assert.equal(yes([b(DOWN, 90, { text: 'Cancel' }), b(UP, 20, { text: 'Cancel' })]), false);
  for (const origin of [MADE, NONE, GIVEN]) { assert.equal(yes([b(DOWN, 90, { origin }), b(UP, 20, { origin })]), false); assert.equal(yes([b(KD, 20, { key: 13, origin })]), false); }
  assert.equal(yes([b(DOWN, 90), b(UP, 20), b(5, 10, { origin: GIVEN, text: '' })]), false); assert.equal(H.judgeBox([b(DOWN, 90), b(UP, 20)], 'Make It LIVE', true).ok, false);
  assert.equal(yes([n(DOWN, 90, { text: 'Make It LIVE' }), n(UP, 20, { text: 'Make It LIVE' })]), false, 'a press on the window is not one on the box');
});
const native = (notes, o = {}) => ({ start: () => true, notes: () => notes, strange: () => Infinity, far: () => false, watchBoxes: () => 0, ...o });
test('it fails closed, and one press is one yes', () => {
  for (const nat of [null, native(real(), { start: () => false }), native(real(), { start: () => { throw new Error('x'); } }), native(real(), { notes: () => { throw new Error('x'); } })]) {
    const h = H.createHand({ native: nat }); const r = h.press(click); assert.equal(r.ok, false); assert.match(r.why, /phone or by voice/); assert.equal(h.box('Allow').ok, false);
  }
  let t = 1000; const h = H.createHand({ native: native([]), now: () => t }), notes = real(); const h2 = H.createHand({ native: native(notes), now: () => t });
  h2.window({ getNativeWindowHandle: () => { const b = Buffer.alloc(8); b.writeBigUInt64LE(7n); return b; }, on() {} }); assert.equal(h.press(click).ok, false);
  assert.equal(h2.press(click).ok, true); t += 50; assert.equal(h2.press(click).ok, true, 'the same press, asked about twice while it is handled'); t += 400; assert.equal(h2.press(click).ok, false, 'later it is used up');
});
test('Space or a button held a while is still one press, and one yes', () => {
  for (const [held, good] of [[100, true], [400, true], [3000, true], [4500, false]]) {
    let t = 1000; const notes = [n(KD, 5, { key: 32 })]; const h = H.createHand({ native: native(notes), now: () => t }); h.window({ getNativeWindowHandle: () => { const b = Buffer.alloc(8); b.writeBigUInt64LE(7n); return b; }, on() {} });
    const down = { kind: 'key', key: 32, reached: true }, up = { ...down, held: true };
    assert.equal(h.press(down).ok, true); t += held; notes[0].ago += held; notes.push(n(KU, 2, { key: 32 }));
    assert.equal(h.press(up).ok, good, `let go after ${held} ms`); assert.equal(h.press(up).ok, good, 'the page asks once more as it handles it');
    t += 300; notes[0].ago += 300; assert.equal(h.press(up).ok, false, 'and then it is used up');
  }
});
test('a choice from a list: the list is a window of its own, and it needs his hand too', () => {
  const pick = { kind: 'pick' }; assert.equal(ok([n(DOWN, 90, { root: 55 }), n(UP, 20, { root: 55 })], pick), true); assert.equal(ok([n(KD, 20, { key: 13, root: 55 })], pick), true); assert.equal(ok([], pick), false);
  for (const origin of [MADE, NONE, GIVEN]) assert.equal(ok([n(DOWN, 90, { root: 55, origin }), n(UP, 20, { root: 55, origin })], pick), false);
  assert.equal(ok([n(UP, 5000, { root: 55 })], pick), false); assert.equal(ok([n(DOWN, 90, { root: 55 }), n(UP, 20, { root: 55 })], { kind: 'any' }), false, 'anything else counts in his window only');
  const list = new El('select', {}, me), p = page((x) => ({ ok: x.kind === 'pick' })); assert.equal(p.fire('change', list), true); assert.equal(page(NO).fire('change', list), false);
});
test('the installed app has no stand-in', () => {
  H.standIn = { all: true };
  try { assert.equal(H.createHand({ native: null, packaged: true }).press(click).ok, false); assert.equal(H.createHand({ native: null }).press(click).ok, false, 'installed unless told otherwise'); assert.equal(H.createHand({ native: null, packaged: false }).press(click).ok, true); } finally { H.standIn = null; }
  assert.match(fs.readFileSync(path.join(desk, 'main.js'), 'utf8'), /createHand\(\{ packaged: app\.isPackaged,/);
  for (const f of fs.readdirSync(desk).filter((x) => x.endsWith('.js') && x !== 'realhand.js')) assert.doesNotMatch(fs.readFileSync(path.join(desk, f), 'utf8'), /standIn/, f);
});
test('a box is asked again until his hand answers; Cancel always counts', async () => {
  const asked = []; const answers = [0, 0, 0]; const dialog = { showMessageBox: async (...a) => { asked.push(a[a.length - 1].detail); return { response: answers.shift() ?? 1 }; } };
  let left = 2; H.guardDialogs(dialog, { watchBox: () => () => {}, box: (l) => (l === 'Add It' && left-- <= 0 ? { ok: true } : { ok: false, why: 'WHY' }) });
  assert.equal((await dialog.showMessageBox({}, { buttons: ['Add It', 'Cancel'], cancelId: 1, detail: 'D' })).response, 0); assert.deepEqual(asked, ['D', 'D\n\nWHY', 'D\n\nWHY']);
  left = 99; assert.equal((await dialog.showMessageBox({ buttons: ['Add It', 'Cancel'], cancelId: 1 })).response, 1);
  assert.equal((await dialog.showMessageBox({ buttons: ['OK'] })).response, 1, 'one button asks nothing');
});

// ---- the page's side, on a small stand-in for a page

class El {
  constructor(tag, attrs = {}, parent = null) { this.tagName = tag.toUpperCase(); this.attrs = attrs; this.parent = parent; this.type = attrs.type || ''; this.value = attrs.value || ''; this.labels = []; }
  is(sel) { return sel.split(',').some((s) => { s = s.trim(); return s[0] === '[' ? s.slice(1, -1) in this.attrs : s[0] === '.' ? (this.attrs.class || '').split(' ').includes(s.slice(1)) : s[0] === '#' && this.attrs.id === s.slice(1); }); }
  closest(sel) { for (let e = this; e; e = e.parent) if (e.is(sel)) return e; return null; }
  contains(x) { for (let e = x; e; e = e.parent) if (e === this) return true; return false; }
}
function page(answer) {
  let t = 0; const f = {}, asked = [], said = []; const target = { devicePixelRatio: 1, addEventListener: (k, fn) => { (f[k] = f[k] || []).push(fn); } };
  const hand = H.filter(target, () => t, (p) => { asked.push(p); return typeof answer === 'function' ? answer(p) : answer; }, (w) => said.push(w));
  const fire = (type, el, o = {}) => { let stopped = false; const e = { type, target: el, isTrusted: true, clientX: 1, clientY: 2, preventDefault() {}, stopImmediatePropagation() { stopped = true; }, ...o }; for (const fn of f[type] || []) fn(e); return !stopped; };
  return { hand, fire, asked, said, tick: (ms) => { t += ms; } };
}
const NO = { ok: false, why: 'no' }, YES = { ok: true }, box = new El('div', { class: 'overlay' }), me = new El('div', { id: 'page' }), chat = new El('div', { id: 'page', 'data-free': '' });
test('what needs his hand: every box and the pages where he decides, and data-yes anywhere', () => {
  for (const [el, need] of [[new El('button', {}, box), true], [new El('button', { 'data-safe': '' }, box), false], [new El('button', {}, me), true], [new El('button', { 'data-free': '' }, me), false],
    [new El('button', {}, chat), false], [new El('button', { 'data-yes': 'x', 'data-stops': '' }, box), false], [new El('button', { 'data-yes': 'x' }, chat), true], [new El('button', {}), false], [new El('button', { 'data-yes': 'x' }), true]]) assert.equal(H.needsHand(el), need, JSON.stringify(el.attrs));
});
test('in the page: a press that is not his is dropped, with a reason; a no is never dropped', () => {
  const p = page(NO), allow = new El('button', { 'data-yes': 'a' }, chat), deny = new El('button', { 'data-safe': '' }, box), plain = new El('button', {}, chat);
  assert.equal(p.fire('click', allow, { pointerType: 'mouse' }), false); assert.deepEqual(p.said, ['no']);
  assert.equal(p.fire('click', deny, { pointerType: 'mouse' }), true); assert.equal(p.fire('click', plain, { pointerType: 'mouse' }), true); assert.equal(p.fire('keydown', allow, { key: 'Enter' }), false); assert.equal(p.fire('keydown', deny, { key: 'Enter' }), true);
  const y = page(YES); assert.equal(y.fire('click', allow, { pointerType: 'mouse' }), true); assert.equal(y.fire('click', allow, { isTrusted: false }), false, 'made by a script');
  y.fire('keydown', allow, { key: ' ' }); y.tick(80); assert.equal(y.fire('click', allow), true); assert.equal(y.asked.at(-1).kind, 'key');
  y.tick(9000); y.fire('click', allow); assert.equal(y.asked.at(-1).kind, 'none', 'no key and no pointer: nobody pressed it');
});
test('a key let go with no click leaves no yes behind, and a choice that is not his is put back', () => {
  const b = new El('button', { 'data-yes': 'a' }, box), h1 = new El('h2', {}, box), last = (q) => q.asked.at(-1).kind;
  const held = (gone) => { const q = page(YES); q.fire('keydown', b, { key: ' ' }); q.tick(700); q.fire('keyup', gone ? h1 : b, { key: ' ' }); q.tick(gone ? 900 : 2); q.fire('click', b); return last(q); };
  assert.equal(held(false), 'key', 'his click comes as he lets go'); assert.equal(held(true), 'none', 'later it is not his');
  const list = Object.assign(new El('select', {}, me), { selectedIndex: 1 }), choose = (says, how) => { list.selectedIndex = 1; const q = page(says); q.fire(how, list, { key: 'ArrowDown' }); list.selectedIndex = 3; q.fire('change', list); return list.selectedIndex; };
  for (const how of ['focusin', 'pointerdown', 'keydown']) { assert.equal(choose(NO, how), 1); assert.equal(choose((x) => ({ ok: x.kind !== 'focus' }), how), 3); }
});
test('a key works a control only when he went there himself: a yes button, and anything in a box, on Bots or on Me', () => {
  const other = new El('button', {}, chat), sheet = new El('button', {}, box), field = new El('input', {}, me);
  for (const el of [new El('button', { 'data-yes': 'a' }, chat), sheet, new El('button', {}, me), new El('div', { role: 'button' }, me), field]) for (const key of ['Enter', ' ']) {
    if (el === field && key === ' ') continue;   // a space typed in a field
    const how = (f, says = YES) => { const q = page((p) => (p.kind === 'focus' ? says : YES)); f(q); q.tick(900); q.fire('keydown', el, { key }); return q.asked.filter((p) => p.kind === 'key').at(-1)?.reached; };
    assert.equal(how((q) => { q.fire('keydown', other, { key: 'Tab' }); q.fire('focusin', el); }), true); assert.equal(how((q) => { q.fire('pointerdown', el); q.fire('focusin', el); }), true);
    assert.equal(how((q) => { q.fire('keydown', other, { key: 'Tab' }); q.fire('focusin', el); }, NO), false, 'that Tab was not his');
    assert.equal(how((q) => q.hand.own(() => q.fire('focusin', el))), true, "the page's own choice"); assert.equal(how((q) => q.fire('focusin', el)), false); assert.equal(how(() => {}), false);
    assert.equal(how((q) => { q.fire('pointerdown', other); q.fire('focusin', el); }), false, 'after his press elsewhere');
    { const q = page(YES); q.fire('pointerdown', el, { clientX: 7, clientY: 8 }); q.fire('focusin', el); assert.deepEqual(q.asked.at(-1), { kind: 'focus', x: 7, y: 8, scale: 1, touch: false }, 'it says where'); }
    assert.equal(how((q) => { q.fire('focusin', el); q.fire('pointerdown', el); }), true, 'it was there already, and then he pressed it himself');
    // a redraw puts the keyboard back where it was: that is as good as it was before, no better
    assert.equal(how((q) => { q.fire('focusin', other); q.hand.own(() => q.fire('focusin', el), true); }), false); assert.equal(how((q) => { q.fire('pointerdown', el); q.fire('focusin', el); q.hand.own(() => q.fire('focusin', el), true); }), true);
  }
});
test('both halves together: a tool that works a button just after his press elsewhere does not make that button his', () => {
  // the page's side asks the real rules, over notes kept as Windows would: only his presses are in them
  const joined = () => { let t = 0; const notes = []; const q = page((p) => H.judge(notes.map((x) => ({ ...x, ago: t - x.t })), p, at)); return { q, his: (kind, o) => notes.push({ ...n(kind, 0, o), t }), tick: (ms) => { t += ms; q.tick(ms); } }; };
  const allow = new El('button', { 'data-yes': 'a' }, box), title = new El('h2', {}, box), ta = new El('textarea', {}, null), here = { clientX: 200, clientY: 300 }, there = { clientX: 500, clientY: 80 };
  const enter = (j) => { j.tick(900); j.his(KD, { key: 13 }); return j.q.fire('keydown', allow, { key: 'Enter' }); };
  let j = joined(); j.q.fire('focusin', allow); j.his(DOWN, { x: 500, y: 80 }); j.q.fire('pointerdown', title, there); j.tick(60); j.q.fire('pointerdown', allow, here); j.q.fire('focusin', allow); assert.equal(enter(j), false, 'he pressed the title, not Allow');
  j = joined(); j.q.fire('focusin', allow); j.his(DOWN); j.q.fire('pointerdown', allow, here); assert.equal(enter(j), true, 'he pressed Allow itself, then Enter');
  // and the chat: the keyboard was already in the box, he clicks it, types yes and sends it
  const typed = (click) => { const k = joined(); ta.value = ''; k.q.fire('focusin', ta); if (click) { k.his(DOWN); k.q.fire('pointerdown', ta, here); } k.tick(300);
    for (const c of 'yes') { k.his(KD, { key: 1 }); k.q.fire('keydown', ta, { key: c }); k.q.fire('beforeinput', ta); ta.value += c; k.q.fire('input', ta, { inputType: 'insertText', data: c }); k.tick(80); }
    k.his(KD, { key: 13 }); k.q.fire('keydown', ta, { key: 'Enter' }); return k.q.hand.typed(true); };
  assert.equal(typed(true), true, 'his typed yes is not refused'); assert.equal(typed(false), false, 'he never went there himself');
});
test('a typed message counts only when every part of it was typed or pasted by hand, and he sent it', () => {
  const ta = new El('textarea', {}, null), other = new El('button', {}, chat);
  const press = (p, key, o = {}) => p.fire('keydown', o.on || ta, { key, ...o }), put = (p, text, inputType, data = text) => { p.fire('beforeinput', ta, { inputType }); ta.value += text; p.fire('input', ta, { inputType, data }); p.tick(60); };
  const type = (p, c) => { press(p, c); put(p, c, 'insertText'); };
  const said = (f, { answer = YES, go = true } = {}) => { const p = page(answer); ta.value = ''; if (go) { p.fire('pointerdown', ta); p.fire('focusin', ta); } f(p); press(p, 'Enter'); return [p.hand.typed(true), p]; };
  const [good, p] = said((q) => { for (const c of 'yes') type(q, c); }); assert.equal(good, true); assert.ok(p.asked.at(-1).quiet >= 180, 'nothing made up since it was begun');
  assert.equal(said((q) => { press(q, 'v', { ctrlKey: true }); put(q, 'yes', 'insertFromPaste'); })[0], true, 'pasted by hand');
  assert.equal(said((q) => { type(q, 'y'); press(q, 'Backspace'); q.fire('beforeinput', ta, {}); ta.value = 'x'; q.fire('input', ta, { inputType: 'deleteContentBackward' }); type(q, 'e'); })[0], true);
  assert.equal(said((q) => { press(q, 'Process'); put(q, 'y', 'insertCompositionText'); put(q, 'e', 'insertCompositionText'); })[0], true, 'composed');
  const bad = (f, why, o) => assert.equal(said(f, o)[0], false, why);
  bad((q) => { type(q, 'y'); put(q, 'e', 'insertText'); }, 'a letter came by itself'); bad((q) => { press(q, 'y'); put(q, 'yes', 'insertText'); }, 'one key, three letters'); bad((q) => { press(q, 'Shift'); put(q, 'y', 'insertText'); }, 'a key that writes nothing');
  bad((q) => { press(q, 'y', { on: other }); put(q, 'y', 'insertText'); }, 'a key pressed elsewhere'); bad((q) => { q.fire('pointerdown', ta); put(q, 'y', 'insertText'); }, 'a click writes nothing'); bad((q) => { press(q, 'y'); q.tick(2000); put(q, 'y', 'insertText'); }, 'long after the key');
  bad((q) => { press(q, 'y'); put(q, 'yes', 'insertFromPaste'); }, 'pasted by nobody'); bad((q) => { ta.value = 'yes'; q.fire('input', ta, {}); }, 'filled in'); bad((q) => { press(q, 'y'); ta.value = 'yes'; q.fire('input', ta, {}); }, 'filled in as he pressed a key');
  bad((q) => { for (const c of 'yes') type(q, c); }, 'the keyboard was put there by something else', { go: false }); bad((q) => type(q, 'y'), 'not his', { answer: NO });
  assert.equal(page(YES).hand.typed(true), false, 'nobody pressed anything');
});

// ---- every place a yes is taken

const src = (f) => fs.readFileSync(path.join(desk, f), 'utf8');
test('a typed yes that is not from his hand approves nothing, and a no still counts', async () => {
  const aware = his(await import('../renderer/aware.js'));
  aware.heard('yes', { hand: false }); assert.equal(aware.consent().yes, false); assert.match(aware.consent().why, /own hand/);
  aware.heard('yes, always allow it', { hand: false }); assert.equal(aware.consent().always, false); aware.heard('yes', { hand: true }); assert.equal(aware.consent().yes, true); aware.heard('yes'); 
  assert.match(src('renderer/brain.js'), /can = null, hand = false \} = \{\}/, 'without a word about the hand, it was not his');
});
test('a new place that takes a yes has to pass here first', () => {
  // each of these lets something happen that needs his OK. The files (and how many times) are known, and each way in is
  // guarded: a press in a box, on Bots or Me, or on data-yes (needsHand); a typed or spoken yes (aware.consent); his phone
  // (approvalid.js). A new one fails here until it's guarded and counted.
  const files = fs.readdirSync(path.join(desk, 'renderer')).filter((f) => f.endsWith('.js'));
  const count = (re) => Object.fromEntries(files.map((f) => [f, (src('renderer/' + f).match(re) || []).length]).filter(([, c]) => c));
  assert.deepEqual(count(/\.approve\((?!it\.id, false|id, false|j\.id, false)/g), KNOWN.approve); assert.deepEqual(count(/\.approveAll\(/g), KNOWN.approveAll);
  assert.deepEqual(count(/\.set(?:Bot)?Level\((?!l \* 4|listenCtl|micLevel)/g), KNOWN.level); assert.deepEqual(count(/giveMore\(/g), KNOWN.more); assert.deepEqual(count(/\baware\.heard\(/g), { 'brain.js': 1 }); assert.deepEqual(count(/await brain\.send\(/g), { 'app.js': 1 });
  assert.deepEqual(count(/allowControl\(/g), KNOWN.control); assert.deepEqual(count(/trading\.(?:save|resume|standing|limits)\(/g), KNOWN.trading); assert.deepEqual(count(/data-free/g), KNOWN.free);
  assert.deepEqual(count(/data-stops|stops: true/g), { 'app.js': 1, 'trade.js': 1 }, 'only Stop All Trading'); assert.match(src('renderer/trade.js'), /'Stop All Trading\?', stops: true/);
  assert.deepEqual(count(/'input', \{ sid/g), { 'linkwire.js': 1 }); assert.equal(src('renderer/linkwire.js').match(/\bhis\(\{/g).length, 5, 'what the phone takes as his own taps');
  // a yes outside the guarded pages and boxes carries data-yes: whatever says Allow, Approve or Confirm on a button
  for (const f of files) for (const m of src('renderer/' + f).matchAll(/<button([^>]*)>(?:\$\{[^}]*\})?\s*(Allow|Always Allow|Approve|Confirm|Use It|Turn On)\b[^<]*</g)) assert.ok(/data-yes/.test(m[1]) || KNOWN.later.includes(f + ':' + m[2]), `${f}: "${m[2]}" without data-yes`);
  // and in the main process, a question is asked only through the guarded dialog
  for (const f of fs.readdirSync(desk).filter((x) => x.endsWith('.js'))) assert.doesNotMatch(src(f), /showMessageBoxSync\(/, f);
  const main = src('main.js'); assert.ok(main.indexOf('realhand.guardDialogs(dialog, hand)') > 0 && main.indexOf('realhand.guardDialogs(dialog, hand)') < main.indexOf('dialog.showMessageBox('));
  // the page moves the keyboard through hand.own, so that nobody else's move is taken for its own
  for (const f of files) for (const line of src('renderer/' + f).split('\n')) if (/\.focus\(/.test(line)) assert.ok(/hand\.own|const start = /.test(line) || KNOWN.focus.some((x) => line.includes(x)), `${f}: ${line.trim().slice(0, 120)}`);
  const pre = src('preload.js'); assert.ok(pre.indexOf("require('./realhand').filter(window") > 0 && pre.indexOf("require('./realhand').filter(window") < pre.indexOf('exposeInMainWorld'));
});
const KNOWN = {
  approve: { 'allow.js': 1, 'aware.js': 1, 'botsui.js': 1, 'crewface.js': 1, 'crewui.js': 2, 'hud.js': 1, 'linkwire.js': 1 }, approveAll: { 'aware.js': 1, 'botwire.js': 1 },
  level: { 'aware.js': 2, 'autonomyui.js': 1, 'orb-float.js': 1 }, more: { 'aware.js': 1, 'bots.js': 2, 'botwire.js': 1, 'crewface.js': 1, 'crewui.js': 1 }, control: { 'linkui.js': 1, 'linkwire.js': 2 },
  trading: { 'trade.js': 5 }, free: { 'app.js': 6, 'autonomyui.js': 1 }, later: ['app.js:Allow'],
  focus: ['o.tabIndex = -1', '[data-k=no]', '#hudcore', "b.querySelector('button')", 'img.focus()'],   // a photo, a No, the HUD: nothing there needs it
     // later: gets its data-yes on the next line
};
