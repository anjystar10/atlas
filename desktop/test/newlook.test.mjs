// The new look (0.12.5): Home puts what needs you first, the Mind shows only real things, and Allow on Home follows the
// same rule as everywhere else (the yes names exactly the request that was shown).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { homeItems, countLine } from '../renderer/homelist.js';
import { partsFrom, shapeOf, PARTS, MAX_NODES } from '../renderer/minddata.js';
import { tokenOf } from '../renderer/bots.js';
import { SHOWN } from '../renderer/allowsize.js';
import { tracker, WAIT } from '../renderer/steady.js';

const R = join(dirname(fileURLToPath(import.meta.url)), '..', 'renderer');
const read = (f) => readFileSync(join(R, f), 'utf8');
const NOW = 1_800_000_000_000, H = 3600e3;
const src = (o) => ({ jobs: [], tasks: [], openStates: new Set(['planned']), when: () => 'then', nameOf: () => 'Inbox bot', ...o });
const ask = (id, what, at = NOW) => ({ id, state: 'awaiting_approval', goal: 'mail', updatedAt: at, approval: { req: 'r' + id, what, action: { name: 'email_send', args: { to: id } } } });

test('Home: what waits for you comes first and is never left out, however much there is', () => {
  const jobs = [1, 2, 3, 4, 5, 6].map((i) => ask('j' + i, 'Send email ' + i, NOW - i));
  const tasks = [{ id: 't', title: 'Call mum', status: 'planned', startAt: NOW + H }];
  const out = homeItems(src({ jobs, tasks }), NOW);
  assert.equal(out.length, 6); assert.ok(out.every((x) => x.kind === 'approval'));
  const few = homeItems(src({ jobs: [ask('a', 'Send it'), { id: 'd', state: 'completed', goal: 'Compare laptops', updatedAt: NOW - H }], tasks }), NOW);
  assert.deepEqual(few.map((x) => x.kind), ['approval', 'due', 'done']);
});

test('Home: Allow carries the request that was drawn, and a long one is cut with a mark', () => {
  const j = ask('a', 'x'.repeat(300)), [it] = homeItems(src({ jobs: [j] }), NOW);
  assert.equal(it.token, tokenOf(j.approval)); assert.ok(it.token);
  assert.equal(it.title.length, SHOWN); assert.ok(it.title.endsWith('…'));
  const other = homeItems(src({ jobs: [ask('a', 'Pay 500')] }), NOW)[0];
  assert.notEqual(other.token, it.token);
});

test('Home: late, tomorrow, later; helpers and old finished jobs stay out', () => {
  const t = (id, at, status = 'planned') => ({ id, title: id, status, startAt: at });
  const out = homeItems(src({ tasks: [t('later', NOW + 30 * H), t('soon', NOW + 2 * H), t('late', NOW - H), t('done', NOW, 'done'), { id: 'n', title: 'no time', status: 'planned' }],
    jobs: [{ id: 'h', parent: 'x', state: 'awaiting_approval', approval: { what: 'no' } }, { id: 'old', state: 'completed', goal: 'old', updatedAt: NOW - 20 * H }] }), NOW);
  assert.deepEqual(out.map((x) => [x.id, x.kind]), [['late', 'late'], ['soon', 'due']]);
  assert.equal(countLine(0), 'Nothing needs you.'); assert.equal(countLine(3), 'Three things.'); assert.equal(countLine(12), '12 things.');
});

test('every place that allows goes through allowShown, which names the request', () => {
  const app = read('app.js'), hud = read('hud.js'), allow = read('allow.js');
  assert.match(app, /yes\.onclick = \(\) => allowShown\(it\.id, it\.token, toast\)/);
  assert.match(hud, /const allow = \(id, token\) => allowShown\(id, token, deps\.toast\);/);
  assert.doesNotMatch(app + hud, /bots\.approve\([^)]*, true/, 'no page allows on its own');
  assert.match(allow, /tokenOf\(a\) !== token/); assert.match(allow, /a\.detail \|\| a\.what\.length > SHOWN/); assert.match(allow, /bots\.approve\(id, true, false, null, token\)/);
});

test('the Mind shows only what is really there', () => {
  const none = partsFrom({});
  assert.deepEqual(none.map((p) => p.id), PARTS.map((p) => p.id)); assert.ok(none.every((p) => p.count === 0 && p.items.length === 0));
  const some = partsFrom({ memories: [{ text: 'a' }, { text: '  ' }, null], tasks: [{ title: 'x', status: 'planned' }, { title: 'y', status: 'done' }], openStates: new Set(['planned']),
    bots: [{ id: 'b', name: 'Inbox bot' }], jobs: [{ specialist: 'b', state: 'awaiting_approval' }, { parent: 'p', state: 'running' }], waiting: new Set(['awaiting_approval']), running: 'running' });
  assert.deepEqual(some.map((p) => p.count), [1, 1, 1, 0, 0, 0]); assert.ok(some[2].needs); assert.ok(!some[2].busy, 'a helper is not a job of its own'); assert.equal(some[2].items[0].note, 'Needs you');
  const many = partsFrom({ memories: Array.from({ length: 5000 }, (_, i) => ({ text: 'm' + i })) });
  assert.equal(many[0].count, 5000, 'the true number'); assert.ok(shapeOf(many).startsWith('memories:' + MAX_NODES));
});

test('the old orb and its fonts are gone, and every font the pages name is there', () => {
  for (const f of ['orb.js', 'orb.frag', 'hudring.js', 'orb_still.png']) assert.ok(!existsSync(join(R, f)), f);
  const css = read('style.css') + read('hud.css');
  assert.doesNotMatch(css, /Newsreader|'Geist'/);
  const files = readdirSync(join(R, 'fonts'));
  for (const [, f] of css.matchAll(/url\(fonts\/([^)]+)\)/g)) assert.ok(files.includes(f), f);
  assert.ok(files.includes('onest-OFL.txt'), "Onest's licence travels with it");
  for (const f of readdirSync(R).filter((x) => x.endsWith('.js'))) assert.doesNotMatch(read(f), /from '\.\/(orb|hudring)\.js'/, f);
});

test('every font file the app and its printed documents name is there, and the old fonts are gone', () => {
  const D = join(R, '..'), css = read('style.css') + read('hud.css'), doc = readFileSync(join(D, 'botfiles.js'), 'utf8');
  const named = [...css.matchAll(/url\(["']?(?:\.\/)?fonts\/([^)"']+)/g), ...doc.matchAll(/fontUrl\('([^']+)'\)/g)].map((m) => m[1]);
  assert.ok(named.includes('onest.ttf') && named.includes('geist_mono.ttf'));
  for (const f of named) assert.ok(existsSync(join(R, 'fonts', f)), f);
  for (const [f, text] of [['style.css', css], ['botfiles.js', doc], ['page.html', read('templates/page.html')]]) assert.doesNotMatch(text, /Newsreader|Geist(?! ?Mono)/, f);
});

test('a printed document can be searched and copied: Onest\'s joined letters are off for every element', () => {
  // with them on, Chromium's PDF loses the letters it can't name ("lapops", "shor answer")
  const doc = readFileSync(join(R, '..', 'botfiles.js'), 'utf8');
  assert.match(doc, /\*\{[^}]*font-feature-settings:[^}]*'calt' 0[^}]*!important\}/);   // "font:" on an element resets anything inherited
});

test('a yes counts only on a button that has been in its place for a moment (R20-R1)', () => {
  const t = tracker(), A = 'home:a:1', B = 'home:b:1', top = [300, 400], next = [300, 520];
  t.look([[A, top], [B, next]], 0); assert.equal(t.ok(A, 100), false, 'only just drawn');
  t.look([[A, top], [B, next]], 2000); assert.equal(t.ok(A, 2000), true); assert.equal(t.ok(A, 2000, 2), false, 'the second click of a double click');
  t.look([[B, top]], 2010); assert.equal(t.ok(B, 2130), false, 'slid into the place that was just pressed'); assert.equal(t.ok(A, 2130), false, 'gone');
  t.look([[B, top]], 2010 + WAIT); assert.equal(t.ok(B, 2010 + WAIT), true, 'seen for long enough');
  t.look([['home:b:2', top]], 4000); assert.equal(t.ok('home:b:2', 4100), false, 'another request of the same bot, in the same place');
  t.look([['home:b:2', [302, 401]]], 4800); assert.equal(t.ok('home:b:2', 4800), true, 'a pixel or two is not a move');
  t.clear(); t.look([['home:b:2', top]], 5000); assert.equal(t.ok('home:b:2', 5100), false, 'the window was put away: it counts from when it is back');
});

test('every button that says yes to a request is under that rule', () => {
  const app = read('app.js'), hud = read('hud.js'), bots = read('botsui.js'), team = read('crewui.js');
  assert.match(app, /dataset\.yes = `home:\$\{it\.id\}:\$\{it\.token\}`/); assert.match(app, /watch\(\(\) => toast/); assert.match(app, /data-k="yes"\$\{yes\}/);
  const auto = read('autonomyui.js'); assert.match(auto, /data-k="all" data-yes=/); assert.match(auto, /data-k="yes" data-yes="offer:/);   // the bars that appear by themselves
  assert.match(app, /data-yes="home:local:/); assert.match(app, /data-yes="home:ollama"/);
  assert.match(read('linkwire.js'), /Control This PC[^\n]*safe: true \}\)/);
  for (const m of hud.matchAll(/<button[^>]*data-k="allow"[^>]*>/g)) assert.match(m[0], /data-yes=/);
  for (const id of ['balways', 'bok']) assert.match(bots, new RegExp(`id="${id}" data-yes=`));
  for (const b of ['data-s="${s}" data-yes="team-', 'data-y data-yes="team:']) assert.ok(team.includes(b), b);
});

test('nothing is drawn while the window is put away, and the page is told by the app', () => {
  assert.match(readFileSync(join(R, '..', 'main.js'), 'utf8'), /'show', 'hide', 'minimize', 'restore', 'enter-full-screen', 'leave-full-screen'[^\n]*shown/);
  assert.match(readFileSync(join(R, '..', 'preload.js'), 'utf8'), /'window-shown'/); assert.match(read('app.js'), /shown = \(on\) => \{ setAwake[^\n]*afresh\(\)[\s\S]*'window-shown', shown\); host\.windowShown\(\)/);
});
