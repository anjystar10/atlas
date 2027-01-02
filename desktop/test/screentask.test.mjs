// A task on the screen (screentask.js and its page half, R48): Atlas's window goes before the first look or click and is back for every question and at
// the end, his hand stops everything, three tries that change nothing are enough, and bots get none of it. Windows is made up here; the rules are the
// real Rust. The same on a real desktop with real windows: step.e2e.js, CI only.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url), R = require('../rules.js'), { createScreenTask, guardDialogs } = require('../screentask.js');
const here = R.page.ready(), skip = here ? false : 'needs Rust (Windows, after npm ci)';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A made-up PC: Atlas in front of one other app. */
function pc(over = {}) {
  const W = { log: [], landed: [], strip: [], stops: 0, input: { tick: 1, x: 500, y: 500 }, picture: [200, 200, 200, 200], reacts: true, front: 'atlas', app: { h: '77', pid: 9, exe: 'notepad.exe', class: 'Notepad', title: 'notes', own: false, higher: false, min: false, max: false, x: 0, y: 0, w: 800, height: 600 }, during: null, ...over };
  const own = { h: '5', pid: 1, own: true, higher: false, exe: 'electron.exe', class: 'Chrome_WidgetWin_1', title: 'Atlas', min: false, max: false, x: 0, y: 0, w: 1000, height: 800 };
  const win = { full: false, min: false, vis: true, top: false, isDestroyed: () => false, isVisible: () => win.vis, isMinimized: () => win.min, isFullScreen: () => win.full, isMaximized: () => false, isFocused: () => W.front === 'atlas', isAlwaysOnTop: () => win.top, setAlwaysOnTop: () => {},
    minimize: () => { win.min = true; W.front = 'app'; W.log.push('minimised'); }, hide: () => { win.vis = false; W.front = 'app'; W.log.push('hidden'); }, restore: () => { win.min = false; W.log.push('back'); }, showInactive: () => { win.vis = true; win.min = false; W.log.push('back, quietly'); },
    show: () => { win.vis = true; }, focus: () => { W.front = 'atlas'; W.log.push('keyboard'); }, setFullScreen: (v) => { win.full = v; }, getNativeWindowHandle: () => { const b = Buffer.alloc(8); b.writeBigUInt64LE(5n); return b; } };
  const native = (op, a) => { if (op === 'input') return { ...W.input }; if (op === 'front') return W.front === 'atlas' ? own : W.app; if (op === 'at') return W.app; if (op === 'facts') return W.gone ? null : W.app; if (op === 'list') return W.gone ? [own] : [own, W.app];
    W.log.push(`${op} ${a.h}`); if (op === 'minimise') W.app.min = true; if (op === 'restore') W.app.min = W.app.max = false; if (op === 'front!') W.front = 'app'; if (op === 'place') Object.assign(W.app, { x: a.x, y: a.y }); if (op === 'close') W.gone = !W.asksToSave; return true; };
  const hands = { stopInput: () => { W.stops++; }, placeOf: (x, y) => ({ x, y }), run: async (name, a, e) => {
    if (name === 'look_at_screen') { W.looks = (W.looks || 0) + 1; W.seen = win.vis && !win.min; return { out: 'Here is the screen (100×100).', image: { base64: 'eA==' }, step: 'Looked at the screen', shot: { w: 100, h: 100, id: 1, display: { x: 0, y: 0, w: 100, h: 100 } }, tiles: { columns: 2, of: [...W.picture] } }; }
    if (W.during) await W.during(); const no = e.before(); if (no) return { error: no };
    W.input = { ...W.input, tick: W.input.tick + 1, ...(name === 'click' ? { x: a.x, y: a.y } : {}) }; W.landed.push([name, win.vis && !win.min]); if (W.reacts) W.picture = W.picture.map((v) => (v + 50) % 250); e.after(); return { out: 'Clicked. Look at the screen again to see what happened.', step: 'Clicked' }; } };
  const rect = (r) => r, env = { screen: { dipToScreenRect: (_w, r) => rect(r), screenToDipPoint: (p) => p, getDisplayNearestPoint: () => ({ workArea: { x: 0, y: 0, width: 1000, height: 700 } }) } };
  const strip = { show: (t) => W.strip.push(t), hide: () => W.strip.push(null), window: () => null, dodge: () => {} };
  const T = createScreenTask({ win: () => win, orb: () => null, pc: hands, env, strip, rules: { only: R.only, status: R.status, windows: () => native }, wait: (ms) => sleep(Math.min(ms, 15)) });
  const calm = { draft: false, typedAgo: null, waited: 0 }, run = (name, args = {}, more = {}) => T.run(name, args, { task: '1', ...calm, ...more });
  const his = () => { W.input = { tick: W.input.tick + 1, x: W.input.x + 200, y: 20 }; };
  return { W, T, win, run, calm, his };
}

test('the window goes before the first look, every click lands without it, and it comes back with the keyboard', { skip }, async () => {
  const { W, T, win, run } = pc();
  const look = await run('look_at_screen'); assert.equal(look.error, undefined); assert.equal(W.seen, false, 'the picture is taken without Atlas in it'); assert.match(look.out, /Atlas's own: leave them alone/);
  const r = await run('click', { x: 5, y: 5 }); assert.equal(r.error, undefined); assert.ok(r.image, 'a fresh look comes with it'); assert.doesNotMatch(r.out, /Look at the screen again|Nothing on/);
  await run('type_text', { text: 'x' }); assert.deepEqual(W.landed, [['click', false], ['type_text', false]]); assert.deepEqual(W.log, ['minimised'], 'once');
  await T.end('another'); assert.ok(win.min, 'another request\'s end is not this one\'s'); await T.end('1');
  assert.deepEqual(W.log, ['minimised', 'back', 'keyboard', 'mine! 5']); assert.match(W.strip[0], /^Atlas is working/); assert.equal(W.strip.at(-1), null);
});
test('a window that filled the screen is hidden and fills it again; one that was away stays away', { skip }, async () => {
  const a = pc(); a.win.full = true; await a.run('look_at_screen'); assert.deepEqual(a.W.log, ['hidden']); await a.T.end('1'); assert.ok(a.win.vis && a.win.full);
  const b = pc(); b.win.vis = false; b.W.front = 'app'; await b.run('click', { x: 1, y: 1 }); await b.T.end('1'); assert.deepEqual(b.W.log, []); assert.equal(b.win.vis, false);
});
test('while he is typing in Atlas the window stays, and he is told', { skip }, async () => {
  const { W, run } = pc();
  const r = await run('look_at_screen', {}, { draft: true, typedAgo: 100 }); assert.equal(r.wait, true); assert.match(r.say, /You're typing/); assert.deepEqual([W.log, W.looks], [[], undefined]);
  assert.equal((await run('click', { x: 1, y: 1 }, { draft: undefined, typedAgo: undefined })).wait, true, 'not told: he may be');
  assert.match((await run('click', { x: 1, y: 1 }, { draft: true, typedAgo: 100, waited: 61000 })).error, /still typing/); assert.deepEqual(W.landed, []);
});
test('his hand stops it at once, before and while something is sent; only his yes goes on, after a fresh look', { skip }, async () => {
  const { W, T, run, his } = pc(); await run('look_at_screen');
  his(); await sleep(200); assert.ok(W.stops > 0, 'what is being typed is stopped without waiting for the next step'); assert.match(W.strip.at(-1), /Paused: you used the mouse/);
  const r = await run('click', { x: 5, y: 5 }); assert.equal(r.hand, 'mouse'); assert.deepEqual(W.landed, []);
  await T.question(); assert.deepEqual(W.log, ['minimised', 'back, quietly'], 'back, and the keyboard stays with the app he is in');
  assert.equal(T.goOn('2', true), false); T.goOn('1', true); const early = await run('click', { x: 5, y: 5 }); assert.match(early.error, /Look first/); assert.deepEqual(W.landed, []);
  assert.equal((await run('look_at_screen')).error, undefined); assert.equal((await run('click', { x: 5, y: 5 })).error, undefined); assert.equal(W.landed.length, 1);
  await sleep(120); W.during = async () => his(); const mid = await run('type_text', { text: 'hello' }); assert.equal(mid.hand, 'mouse'); assert.equal(W.landed.length, 1, 'nothing went out'); W.during = null;
  T.goOn('1', false); assert.match((await run('click', { x: 5, y: 5 })).error, /not to go on/); assert.equal(W.landed.length, 1); await T.end('1');
});
test('a key of his counts as his hand too; Atlas\'s own click and keys do not', { skip }, async () => {
  const { W, run } = pc(); await run('click', { x: 300, y: 300 }); await sleep(300); assert.equal((await run('click', { x: 20, y: 20 })).hand, undefined);
  await sleep(300); W.input = { ...W.input, tick: W.input.tick + 1 }; assert.equal((await run('click', { x: 1, y: 1 })).hand, 'keys');
});
test('three tries that change nothing and he stops, and says what he sees', { skip }, async () => {
  const { W, run } = pc({ reacts: false });
  for (let i = 0; i < 2; i++) assert.match((await run('click', { x: 5, y: 5 })).out, /Nothing on the screen changed/);
  const third = await run('click', { x: 6, y: 6 }); assert.match(third.out, /Three tries/); assert.ok(third.image);
  assert.match((await run('click', { x: 7, y: 7 })).error, /Three tries/); assert.equal(W.landed.length, 3); assert.equal((await run('look_at_screen')).error, undefined, 'looking is always allowed');
});
test('Stop: nothing more is sent and the window is back', { skip }, async () => {
  const { W, T, win, run } = pc(); await run('look_at_screen'); let stopped; W.during = async () => { stopped = T.stop(); };
  assert.ok((await run('click', { x: 5, y: 5 })).error); await stopped; assert.deepEqual(W.landed, []); assert.ok(!win.min); assert.ok(W.stops);
});
test('a program with more rights, or one of Windows\' guards: said plainly, nothing sent', { skip }, async () => {
  for (const [what, say] of [[{ higher: true }, /administrator/], [{ exe: 'consent.exe' }, /security screens/], [{ exe: '' }, /won't say/]]) { const { W, run } = pc(); Object.assign(W.app, what); for (const [n, a] of [['click', { x: 5, y: 5 }], ['type_text', { text: 'x' }]]) assert.match((await run(n, a)).error, say); assert.deepEqual(W.landed, []); }
});
test('"minimise yourself" stays away until he calls, unless there was work; a question brings it back', { skip }, async () => {
  const a = pc(), self = (x, action, task = '1') => x.T.self(action, { task, ...x.calm });
  assert.equal((await self(a, 'away')).error, undefined); await a.T.end('1'); assert.ok(a.win.min); await self(a, 'back', '2'); assert.ok(!a.win.min); assert.equal(a.W.front, 'atlas');
  const b = pc(); await self(b, 'away'); await b.run('click', { x: 1, y: 1 }); await b.T.end('1'); assert.ok(!b.win.min, 'minimise yourself and do this: back when done');
  const c = pc(); await c.run('click', { x: 1, y: 1 }); await self(c, 'away'); await c.T.end('1'); assert.ok(c.win.min, 'do this, then minimise yourself');
  const d = pc(); await self(d, 'away'); await d.T.question(); assert.ok(!d.win.min); assert.equal((await d.T.self('away', { task: '1', draft: true, typedAgo: 5 })).wait, true);
});
test('other windows: by name, never Atlas\'s own, and closing asks', { skip }, async () => {
  const { W, T } = pc(), w = (action, window, yes) => T.others({ action, window, yes });
  const list = (await w('list')).out; assert.match(list, /1\. Notepad: "notes"/); assert.doesNotMatch(list, /Atlas"/);
  assert.match((await w('minimise', 'Atlas')).error, /No open window/); assert.match((await w('minimise', 'Notepad')).out, /Minimised Notepad/); assert.match((await w('left', 'notepad')).out, /left half/); assert.deepEqual([W.app.x, W.app.y, W.app.min], [0, 0, false]);
  const q = await w('close', '1'); assert.equal(q.ask, 1); assert.match(q.detail, /notes/); assert.ok(!W.log.some((l) => l.startsWith('close'))); assert.match((await w('close', 'x', 1)).out, /Closed Notepad/);
  const e = pc({ asksToSave: true }); await e.T.others({ action: 'list' }); const r = await e.T.others({ action: 'close', yes: 1 }); assert.match(r.out, /still open/); assert.doesNotMatch(r.step, /notes/, 'its name goes into no record');
  const f = pc(); f.W.app.higher = true; assert.match((await f.T.others({ action: 'front', window: 'notepad' })).error, /administrator/); assert.ok(!f.W.log.length);
});
test('one of Atlas\'s own boxes opens with the window back', { skip }, async () => {
  const { T, win, run } = pc(); await run('look_at_screen'); let there = null; const dialog = { showMessageBox: async () => { there = !win.min; return { response: 1 }; } };
  guardDialogs(dialog, () => T.question()); await dialog.showMessageBox({}, { buttons: ['a', 'b'] }); assert.equal(there, true);
});
test('without Rust the window stays and the window tools do nothing', async () => {
  const { T, W, win } = pc(); const bare = createScreenTask({ win: () => win, orb: () => null, pc: { run: async () => ({ out: 'as before' }), stopInput() {} }, env: {}, strip: { show() {}, hide() {}, window: () => null }, rules: { only: (_r, _a, no) => no(), status: () => ({ loaded: false }), windows: () => null } });
  assert.deepEqual(await bare.run('click', { x: 1, y: 1 }, { task: '1' }), { out: 'as before' }); for (const r of [await bare.self('away', {}), await bare.others({ action: 'list' })]) assert.match(r.error, /Install|install/); assert.ok(!win.min); assert.ok(T && W);
});

// ---- the chat and the bots
test('the chat works through it, asks in the window, and a bot gets none of it', async () => {
  const asked = [], ops = []; let answer = (op) => (op === 'run' ? { out: 'ok' } : true), body = null;
  globalThis.window = { atlasHost: { read: async () => null, write: async () => true, pc: async (n) => { ops.push(['pc', n]); return { out: 'plain' }; }, screen: async (op, a) => { ops.push([op, a]); return answer(op, a); },
    fetch: async (_u, o) => { body = JSON.parse(o.body); const last = body.messages.at(-1).role === 'tool'; return { ok: true, status: 200, text: JSON.stringify({ choices: [{ message: last ? { role: 'assistant', content: 'There.' } : { role: 'assistant', content: null, tool_calls: [{ id: 'c', type: 'function', function: { name: 'click', arguments: '{"x":1,"y":2}' } }] } }] }) }; } } };
  const brain = await import('../renderer/brain.js'), { db, load } = await import('../renderer/store.js'), B = await import('../renderer/bots.js'); await load(); db.prefs.keys = { openai: [{ key: 'sk-test-0123456789', restUntil: 0, bad: false, fails: 0 }] }; db.prefs.provider = 'openai';
  brain.ui.confirm = async (...q) => { asked.push(q); return true; };
  await brain.send('press the button'); const names = body.tools.map((t) => t.function.name); for (const n of ['pc_windows', 'atlas_window', 'look_at_screen']) assert.equal(names.filter((x) => x === n).length, 1, n);
  const run = ops.find(([op]) => op === 'run')[1]; assert.equal(run.name, 'click'); assert.equal(run.draft, false); const ended = ops.findLastIndex(([op]) => op === 'end'); assert.equal(ops[ended][1].task, run.task); assert.ok(ended > ops.findIndex(([op]) => op === 'run')); assert.ok(!ops.some(([op]) => op === 'pc'));
  // his hand: asked, and his answer passed on
  answer = (op) => (op === 'run' ? { hand: 'mouse', say: 'you used the mouse' } : true); ops.length = 0; await brain.send('press it again'); assert.match(asked[0][1], /you used the mouse/); assert.ok(ops.some(([op, a]) => op === 'goOn' && a.yes === true));
  // he is typing: asked again until he has finished
  let n = 0; answer = (op) => (op === 'run' ? (n++ < 2 ? { wait: true, say: "You're typing" } : { out: 'ok' }) : true); await brain.send('and again'); assert.equal(n, 3);
  // closing a window waits for his yes, and names the very window he was shown
  answer = (op, a) => (op === 'window' ? (a.yes ? { out: 'Closed' } : { ask: 4, title: 'Close Notepad?', detail: 'x' }) : true); ops.length = 0; await brain.runTool({ name: 'pc_windows', args: { action: 'close', window: 'notepad' } }, { task: 1 }); assert.equal(ops.at(-1)[1].yes, 4);
  brain.ui.confirm = async () => false; ops.length = 0; assert.match((await brain.runTool({ name: 'pc_windows', args: { action: 'close', window: 'notepad' } }, { task: 1 })).out, /said no/); assert.equal(ops.length, 1);
  // a bot: its own tools as they were, none of the new ones, and asking by name gets nothing
  ops.length = 0; assert.ok(!brain.TOOLS.some((t) => /pc_windows|atlas_window/.test(t.name))); assert.equal(brain.TOOLS.find((t) => t.name === 'look_at_screen').parameters, undefined);
  assert.equal((await brain.runTool({ name: 'click', args: {} }, { approved: true })).out, 'plain'); assert.deepEqual(ops, [['pc', 'click']]); for (const t of ['pc_windows', 'atlas_window']) { assert.match((await brain.runTool({ name: t, args: { action: 'list' } }, { approved: true, job: {} })).out, /no tool called/); assert.ok(!B.BOT_TOOLS.some((x) => x.name === t)); }
});
