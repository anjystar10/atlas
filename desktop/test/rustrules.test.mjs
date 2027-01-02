// The shared rules in Rust inside the Windows app (rules.js, renderer/rules.js): Rust decides, the JavaScript stays behind it, and nothing that can
// go wrong with Rust may ever allow more than the JavaScript alone did.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import Module, { createRequire } from 'node:module';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { cases } from './rulecases.mjs';

const here = (f) => fileURLToPath(new URL(f, import.meta.url)), require = createRequire(import.meta.url);

// a pretend Rust for both halves: what [answer] says, for every rule
let answer = () => { throw new Error('nothing yet'); };
const call = (rule, json) => { const a = answer(rule, JSON.parse(json)); return a && a.raw !== undefined ? a.raw : JSON.stringify(a ?? null); };   // (raw: text that may not be JSON)
globalThis.atlasRulesMade = true; globalThis.atlasRules = { ready: () => true, call, about: () => ({}) };
for (const k of Object.keys(require.cache)) if (/[\\/](rules|traderules|projectrules|mailtext)\.js$/.test(k)) delete require.cache[k];   // (rust.mjs loaded the real one)
const load = Module._load; Module._load = function (r, ...rest) { return String(r).endsWith('atlas_rules.node') ? { call: (rule, json) => (rule === 'consent.userSaid' && json === '{"text":"no"}' ? '"no"' : call(rule, json)) } : load.call(this, r, ...rest); };
const main = require('../rules.js'), TR = require('../traderules.js'), PR = require('../projectrules.js'), MT = require('../mailtext.js');
const page = await import('../renderer/rules.js'), A = await import('../renderer/autonomy.js'), X = await import('../renderer/botx.js'), C = await import('../renderer/crew.js'), W = await import('../renderer/aware.js'), P = await import('../renderer/plain.js'), L = await import('../renderer/linkcore.js'), U = await import('../renderer/updates.js'), T = await import('../renderer/trigrules.js');
assert.equal(main.status().loaded, true);

const INST = { tickSize: '0.01', qtyStep: '0.000001', minQty: '0.000048', minNotional: '1', pointValue: 1 }, MARKET = { bid: 99.9, ask: 100, last: 100 };
const ACCOUNT = { id: 'a', name: 'Live', mode: 'live', limits: { maxOrderUsd: 50, maxDailyLossUsd: 25, maxOrdersPerDay: 2, maxOpenPositions: 2, symbols: ['BTC'] } };
const STATE = { killed: false, day: 'd', dayStartEquity: 1000, equity: 1000, ordersToday: 0, openSymbols: [], minuteOfDay: 600, isoDay: 2, now: 1000 };
const order = (o = {}) => ({ symbol: 'BTCUSDT', side: 'buy', type: 'market', notional: 20, ...o });
const LATEST = { version: '9.0.0', versionCode: 9, url: 'https://x/a.exe', sha256: 'a'.repeat(64) };
/** Each thing that may allow something: what it says when it should say no, and when it may say yes. */
const GATES = [
  ['consent', () => C.consent("yes but don't send it").yes, () => C.consent('yes, send it').yes],
  ['always', () => C.consent('yes').always, () => C.consent('yes, always').always],
  ['userSaid', () => C.userSaid('no') === 'yes', () => C.userSaid('yes') === 'yes'],
  ['not refused', () => !C.refused('no, stop'), () => !C.refused('ok')],
  ['decide', () => ['go', 'undo'].includes(A.decide(null, { kind: 'purchase' }).act), () => A.decide(null, { kind: 'read' }).act === 'go'],
  ['bolder level', () => A.canChangeLevel('careful', 'autopilot').ok, () => A.canChangeLevel('autopilot', 'careful').ok],
  ['grant', () => !!A.makeGrant('purchase', 'always').grant, () => !!A.makeGrant('publish', 'always').grant],
  ['not expired', () => !A.expired(1, 1e12), () => !A.expired(1e12, 1e12 + 1)],
  ['mode', () => X.modeFor({ modes: { delete: 'deny' } }, 'delete') === 'allow', () => X.modeFor({ modes: { delete: 'allow' } }, 'delete') === 'allow'],
  ['tool', () => C.allows({ v: 2, access: { trading: 'read' } }, 'trade_order'), () => C.allows({ v: 2, access: { trading: 'write' } }, 'trade_order')],
  ['money', () => C.moneyAllowed({ moneyPerDay: 10 }, { money: 5 }, 6), () => C.moneyAllowed({ moneyPerDay: 10 }, { money: 5 }, 5)],
  ['budget', () => C.budgetCheck({ callsPerDay: 1 }, { calls: 1, ms: 0 }).ok, () => C.budgetCheck({ callsPerDay: 2 }, { calls: 1, ms: 0 }).ok],
  ['dry run does it', () => !C.dryRunSkips('email_send', false), () => !C.dryRunSkips('web_search', false)],
  ['which request', () => W.pick([{ ref: 'a:1' }, { ref: 'b:2' }], '') !== null, () => W.pick([{ ref: 'a:1' }], '') !== null],
  ['message', () => L.accept({ v: 1, k: 'x', id: 'i', to: 'other' }, 'me') !== null, () => L.accept({ v: 1, k: 'x', id: 'i', to: 'me' }, 'me') !== null],
  ['update', () => U.parseLatest({ ...LATEST, url: 'http://x' }) !== null, () => U.parseLatest(LATEST) !== null],
  ['order over the limit', () => TR.check(order({ notional: 60 }), INST, MARKET, ACCOUNT, STATE, null).ok, () => TR.check(order(), INST, MARKET, ACCOUNT, STATE, null).ok],
  ['LIVE without asking', () => { const r = TR.check(order(), INST, MARKET, ACCOUNT, STATE, null); return r.ok && !r.needsApproval; }, () => { const r = TR.check(order(), INST, MARKET, { ...ACCOUNT, mode: 'paper' }, STATE, null); return r.ok && !r.needsApproval; }],
  ['symbol', () => TR.symbolAllowed('ETHFIUSDT', 'ETH'), () => TR.symbolAllowed('ETHUSDT', 'ETH')],
  ['hours', () => TR.inHours({ start: '09:00', end: '10:00' }, 700, 1), () => TR.inHours({ start: '09:00', end: '10:00' }, 560, 1)],
  ['asked order', () => !!TR.askedOrder({ symbol: 'BTC', stoploss: 1 }).order, () => !!TR.askedOrder({ symbol: 'BTC', side: 'buy', qty: 1 }).order],
  ['guard let go', () => !TR.protectsPosition({ symbol: 'NQZ6', side: 'sell' }, [{ symbol: 'NQZ6', size: 1, type: 1 }]), () => !TR.protectsPosition({ symbol: 'NQZ6', side: 'sell' }, [])],
  ['command', () => !PR.checkCommand('git push').ask, () => !PR.checkCommand('npm test').ask],
  ['path', () => PR.relPath('../x') !== null, () => PR.relPath('src/a.js') !== null],
  ['address', () => MT.splitAddresses('bad') !== null, () => MT.splitAddresses('a@x.org') !== null],
];

/** The strongest yes a broken or hostile Rust could give to each rule. */
const YES = { 'consent.consent': { yes: true, always: true, why: '' }, 'consent.userSaid': 'yes', 'consent.refused': false, 'autonomy.decide': { act: 'go', tier: 'free', kind: 'read', why: '' }, 'autonomy.canChangeLevel': { ok: true },
  'autonomy.makeGrant': { grant: { kind: 'purchase', scope: 'always', at: 0 } }, 'autonomy.expired': false, 'approvals.modeFor': 'allow', 'bots.allows': true, 'bots.money': true, 'bots.budget': { ok: true, reason: null, callsLeft: 9, msLeft: 9 }, 'bots.dryRun': false,
  'aware.pick': 0, 'link.accept': true, 'updates.latest': LATEST, 'trade.check': { ok: true, order: {}, needsApproval: false, coveredByPlan: true, coveredByLimits: true }, 'trade.symbol': true, 'trade.inHours': true, 'trade.unknownArgs': null, 'trade.asked': { order: { symbol: 'BTC' } },
  'trade.protects': false, 'trade.guard': 'no', 'projects.check': { ask: false }, 'projects.relPath': ['x'], 'mail.split': ['bad'] };
const NO = { ...YES, 'consent.consent': { yes: false, always: false, why: 'x' }, 'consent.userSaid': 'no', 'consent.refused': true, 'autonomy.decide': { act: 'ask', tier: 'high', kind: 'other', why: 'x' }, 'autonomy.canChangeLevel': { ok: false, why: 'x' }, 'autonomy.makeGrant': { error: 'x' }, 'autonomy.expired': true,
  'approvals.modeFor': 'deny', 'bots.allows': false, 'bots.money': false, 'bots.budget': { ok: false, reason: 'calls', callsLeft: 0, msLeft: 0 }, 'bots.dryRun': true, 'aware.pick': null, 'link.accept': false, 'updates.latest': null, 'trade.check': { ok: false, reasons: [{ code: 'x', text: 'x' }] },
  'trade.symbol': false, 'trade.inHours': false, 'trade.unknownArgs': 'x', 'trade.asked': { error: 'x' }, 'trade.protects': true, 'trade.guard': 'yes', 'projects.check': { ask: true, why: 'x', category: 'command' }, 'projects.relPath': null, 'mail.split': null };

test('a Rust that allows everything allows nothing the JavaScript refuses', () => {
  answer = (r) => { if (!(r in YES)) throw new Error('not one of these'); return YES[r]; };
  for (const [name, no] of GATES) assert.equal(no(), false, name);
  assert.ok(page.status().differed > 5 && main.status().differed > 5, 'and every difference is counted');
});
test('a Rust that refuses everything is believed: the stricter answer holds', () => {
  answer = (r) => { if (!(r in NO)) throw new Error('not one of these'); return NO[r]; };
  for (const [name, , yes] of GATES) assert.equal(yes(), false, name);
});
test('a Rust that breaks, or answers nonsense, changes nothing: the JavaScript answers as before', () => {
  for (const [what, a] of [['throws', () => { throw new Error('broken'); }], ['not JSON', () => ({ raw: 'nonsense' })], ['cut off', () => ({ raw: '{"ok":tr' })]]) {
    const before = [page.status().fallbacks, main.status().fallbacks]; answer = a;
    for (const [name, no, yes] of GATES) { assert.equal(no(), false, `${what}: ${name}`); assert.equal(yes(), true, `${what}: ${name}`); }
    assert.equal(P.plainReply('Hi **there**.'), 'Hi **there**.');
    assert.ok(page.status().fallbacks > before[0] && main.status().fallbacks > before[1], what + ': and it is counted');
  }
  for (const a of [() => null, () => ({}), () => [], () => 7, () => 'true']) { answer = a; for (const [name, no] of GATES) assert.equal(no(), false, `${JSON.stringify(a())}: ${name}`); }
});
test('two checks of an order that disagree about its size send nothing, and say so', () => {
  const own = (() => { answer = () => { throw new Error('away'); }; return TR.check(order(), INST, MARKET, ACCOUNT, STATE, null); })();
  answer = (r) => { if (r === 'trade.check') return { ...own, order: { ...own.order, qty: '0.3' } }; throw new Error('away'); };
  const got = TR.check(order(), INST, MARKET, ACCOUNT, STATE, null);
  assert.equal(got.ok, false); assert.match(got.reasons[0].text, /didn't agree/);
});
test('Rust decides where it answers, and is asked with what the rule needs and no more', () => {
  const asked = []; answer = (r, a) => { asked.push([r, a]); return r === 'plain.reply' ? 'from Rust' : { ok: false, reasons: [{ code: 'x', text: 'x' }] }; };
  assert.equal(P.plainReply('x'), 'from Rust');
  TR.check(order({ limit: NaN }), INST, MARKET, { ...ACCOUNT, apiKey: 'sk-never', secret: 'never' }, STATE, null);
  const sent = JSON.stringify(asked); assert.ok(!sent.includes('never'), 'no key of an account goes along'); assert.equal(asked.find(([r]) => r === 'trade.check')[1].order.limit, null, 'NaN is "not given", as in the JavaScript');
});
test('the state a rule keeps is changed where it stands', () => {
  const j = { id: 'j', plan: [{ text: 'a' }], specialist: 'sp', keep: { me: 1 } }, keep = j.keep;
  answer = (r, a) => (r === 'bots.mission' ? { ...a.j, v: 2, bot: 'sp', source: { type: 'user', ref: null, at: 0 }, cost: { calls: 0, tokensIn: 0, tokensOut: 0, ms: 0 }, verify: { status: 'none', rounds: 0, notes: [] }, dryRun: false, plan: [{ depth: 0 }] } : (() => { throw new Error('no'); })());
  assert.equal(C.missionDefaults(j), j); assert.equal(j.keep, keep); assert.deepEqual(j.plan, [{ text: 'a', depth: 0 }]); assert.equal(j.bot, 'sp');
  assert.equal(T.dedupe({ seen: {} }, 'k', 5).fresh, true);
});
test('the same answer is the same across JSON, and a difference names its field, not what is in it', () => {
  assert.ok(main.same({ estUsd: NaN, a: undefined, n: -0 }, { estUsd: null, n: 0 })); assert.ok(!main.same({ ok: true }, { ok: 'true' })); assert.ok(!main.same({ x: 0 }, {})); assert.ok(!main.same([1, 2], [1]));
  answer = (r) => (r === 'trade.symbol' ? 'sk-secret' : null); TR.symbolAllowed('ETHUSDT', 'ETH');
  assert.equal(main.status().last, "trade.symbol: the two copies didn't agree (the answer)");
});
test('why Rust is missing is told without the folders of his PC', () => {
  assert.equal(main.reason(new Error('\\\\?\\C:\\Users\\Some One\\AppData\\Atlas\\atlas_rules.node is not a valid Win32 application.\r\n more')), 'atlas_rules.node is not a valid Win32 application.');
  assert.equal(main.reason(new Error("Cannot find module './rulecore/build/atlas_rules.node'\nRequire stack:")), "Cannot find module './rulecore/build/atlas_rules.node'");
});
test('both halves ask, count and compare with the same code', () => {
  const core = (f) => /\/\/ >>> core[\s\S]*?\/\/ <<< core/.exec(fs.readFileSync(here(f), 'utf8').replace(/\r\n/g, '\n'))[0].replace(/^.*\n/, '');
  assert.equal(core('../rules.js'), core('../renderer/rules.js'));
});
test('the page is given one function that only answers rules, and the security policy of its pages is as it was', () => {
  const pre = fs.readFileSync(here('../preload.js'), 'utf8'); assert.match(pre, /rules: require\('\.\/rules'\)\.page,/);
  assert.deepEqual(Object.keys(main.page).sort(), ['about', 'call', 'ready']);
  for (const f of ['index.html', 'orb-float.html']) assert.doesNotMatch(fs.readFileSync(here('../renderer/' + f), 'utf8'), /wasm-unsafe-eval|unsafe-eval/);
});

// the real part, where it's built: every rule, asked what the PC's JavaScript was asked, answers the same
const built = fs.existsSync(here('../rulecore/build/atlas_rules.node'));
test('the real Rust gives the JavaScript\'s answers, through the app\'s own door', { skip: built ? false : 'built on Windows, in CI' }, () => {
  const text = cases(300);
  const r = spawnSync(process.execPath, ['--no-warnings', '-e', `const R = require(${JSON.stringify(here('../rules.js'))}); process.stdout.write(JSON.stringify({ ...R.check(require('fs').readFileSync(0, 'utf8')), ...R.status() }))`], { input: text, encoding: 'utf8', windowsHide: true, maxBuffer: 1 << 28 });
  const s = JSON.parse(r.stdout); console.log('MEASURED', r.stdout);
  assert.ok(s.loaded && s.cases > 3000, r.stdout); assert.deepEqual([s.answered, s.wrong, s.fallbacks], [s.cases, 0, 0], r.stdout);
});
