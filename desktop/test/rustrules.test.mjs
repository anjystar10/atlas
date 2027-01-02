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
const B = await import('../renderer/bottemplates.js'), H = await import('../renderer/homelist.js'), { S } = await import('../renderer/bots.js'), { createTrading } = require('../tradecore.js'), { BrokerError } = require('../brokers.js'), { TEMPLATES } = B;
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
  ['bolder level', () => A.canChangeLevel('careful', 'autopilot').ok, () => A.canChangeLevel('careful', 'autopilot', { byTap: true }).ok],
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

// ------------------------------------------------------------------ PC-R1: an order, and what covers it

const PLAN = { accountId: 'a', summary: 's', symbols: ['BTC'], sides: ['buy'], maxOrders: 1, maxOrderUsd: 50, maxContracts: 1, expiresAt: 5000, used: 0, confirmed: true };
const STANDING = { accountId: 'a', enabled: true, maxOrderUsd: 50, maxContracts: 1, maxDailyLossUsd: 25, symbols: ['BTC'], expiresAt: 5000 };
const away = () => { throw new Error('away'); }, only = (rule, a) => (r) => (r === rule ? a : away());
const alone = (f) => { answer = away; return f(); };
const copy = (x) => JSON.parse(JSON.stringify(x));
/** The same LIVE order three ways: inside his plan, inside his standing limits, inside neither. */
const COVERS = { plan: () => TR.check(order(), INST, MARKET, ACCOUNT, STATE, PLAN), limits: () => TR.check(order(), INST, MARKET, ACCOUNT, { ...STATE, standing: STANDING }, null), none: () => TR.check(order(), INST, MARKET, ACCOUNT, STATE, null) };

test('PC-R1: a LIVE order the two copies cover differently asks him, and still counts against his plan', () => {
  const own = Object.fromEntries(Object.entries(COVERS).map(([k, f]) => [k, copy(alone(f))]));
  assert.deepEqual(Object.values(own).map((v) => [v.ok, v.needsApproval, v.coveredByPlan, v.coveredByLimits]), [[true, false, true, false], [true, false, false, true], [true, true, false, false]]);
  for (const mine of Object.keys(COVERS)) for (const rusts of Object.keys(COVERS)) {
    answer = only('trade.check', own[rusts]);
    const got = COVERS[mine](), name = `the JavaScript says ${mine}, Rust says ${rusts}`;
    assert.equal(got.ok, true, name); assert.deepEqual(got.order, own[mine].order, name);
    if (mine === rusts) { assert.equal(got.needsApproval, mine === 'none', name); continue; }
    assert.equal(got.needsApproval, true, name + ': he is asked');
    assert.equal(got.coveredByPlan, mine === 'plan' || rusts === 'plan', name + ': it counts against the plan either one named');
    assert.match(got.summary, /didn't agree/, name + ': and he is told why');
  }
});
test('PC-R1: any field of Rust\'s yes that is missing, unreadable or new means he is asked, or nothing is sent', () => {
  for (const [name, f] of [['plan', COVERS.plan], ['limits', COVERS.limits]]) {
    const own = copy(alone(f)); assert.equal(own.needsApproval, false);
    const fields = Object.keys(own); assert.deepEqual(fields.sort(), ['coveredByLimits', 'coveredByPlan', 'estUsd', 'needsApproval', 'ok', 'order', 'summary', 'worstCaseUsd'], 'the fields of a yes');
    const wrong = [];
    for (const k of fields) {
      wrong.push([`${k} left out`, (({ [k]: _, ...rest }) => rest)(own)]);
      for (const v of [null, 'nonsense', -1, [], {}, ...(typeof own[k] === 'boolean' ? [!own[k], String(own[k])] : [])]) wrong.push([`${k}: ${JSON.stringify(v)}`, { ...own, [k]: v }]);
    }
    for (const k of Object.keys(own.order)) if (own.order[k] != null) wrong.push([`order.${k} left out`, { ...own, order: { ...own.order, [k]: undefined } }]);
    wrong.push(['a field nobody knows', { ...own, other: 1 }], ['only ok', { ok: true }], ['only the order', { ok: true, order: own.order }], ['no reasons', { ok: false }], ['reasons without words', { ok: false, reasons: [{}] }], ['null', null], ['a list', []], ['a word', 'true'], ['a number', 7], ['true', true]);
    for (const [what, a] of wrong) {
      answer = only('trade.check', a); const got = f();
      assert.ok(got.ok ? got.needsApproval === true : got.reasons.length && got.reasons.every((q) => q.code && q.text), `${name}, ${what}: ${JSON.stringify(got)}`);
      if (got.ok) { assert.deepEqual(got.order, alone(f).order, `${name}, ${what}`); assert.ok(name !== 'plan' || got.coveredByPlan, `${name}, ${what}: it counts`); }
    }
  }
});
test('PC-R1: through the whole path, a plan for one order never lets a second go, and nothing goes before his tap', async () => {
  const account = { ...ACCOUNT, limits: { ...ACCOUNT.limits, maxOrdersPerDay: 5 } }, placed = [];
  for (const rusts of ['limits', 'left out']) {
    placed.length = 0; let data = { accounts: [account], plans: { a: { ...PLAN, expiresAt: 1e13 } } };
    const tr = createTrading({ store: { get: () => data, set: (d) => { data = d; } }, secretFor: () => ({}), audit() {}, now: () => 1000, local: () => ({ day: 'd', minuteOfDay: 600, isoDay: 2 }),
      makeBroker: () => ({ inst: async () => ({ ...INST, symbol: 'BTCUSDT' }), quote: async () => MARKET, account: async () => ({ equity: 1000, positions: [] }), place: async (o) => { placed.push(o); return { id: 'x' }; } }) });
    // what Rust says: what the JavaScript says, but for who covers it
    const say = (a) => { const keep = answer, v = copy(alone(() => TR.check(a.order, a.inst, a.market, a.account, a.state, a.plan))); answer = keep; if (v.ok && v.coveredByPlan) { v.coveredByPlan = false; v.coveredByLimits = true; if (rusts === 'left out') { delete v.coveredByPlan; delete v.coveredByLimits; delete v.needsApproval; } } return v; };
    answer = (r, a) => (r === 'trade.check' ? say(a) : away());
    const first = await tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 20 });
    assert.ok(first.need && first.ticket, `${rusts}: he is asked (${JSON.stringify(first)})`); assert.equal(placed.length, 0, rusts + ': nothing went out');
    assert.match((await tr.run('trade_order', {}, { ticket: first.ticket })).out, /^Sent\. LIVE/); assert.equal(placed.length, 1);
    assert.equal(data.plans.a.used, 1, rusts + ': the plan is used up');
    answer = away;   // and the JavaScript by itself doesn't let another go under it
    assert.ok((await tr.run('trade_order', { symbol: 'BTCUSDT', side: 'buy', notional: 20 })).need, rusts + ': the second one asks'); assert.equal(placed.length, 1);
  }
});

/** Trading with a made-up broker and no Rust, but for what [answer] says: [data] is its file. */
function trades(data, placed, closing) {
  const store = { now: data };
  const tr = createTrading({ store: { get: () => store.now, set: (d) => { store.now = d; } }, secretFor: () => ({}), audit() {}, now: () => 1000, local: () => ({ day: 'd', minuteOfDay: 600, isoDay: 2 }),
    makeBroker: () => ({ inst: async () => ({ ...INST, symbol: 'BTCUSDT' }), quote: async () => MARKET, account: async () => ({ equity: 1000, positions: [] }), closeOrder: async () => ({ ...closing }), place: async (o) => { placed.push(o); return { id: 'x' }; } }) });
  return { tr, store };
}
const CLOSE = { symbol: 'BTCUSDT', side: 'sell', type: 'market', qty: '0.1', closing: true }, BUY = { symbol: 'BTCUSDT', side: 'buy', notional: 20 };
test('PC-R11: a cover that is gone by the time the order is counted asks him, and nothing was sent', async () => {
  answer = away; const placed = [];
  // two bots in the same moment, one place left in the plan
  const two = trades({ accounts: [ACCOUNT], plans: { a: { ...PLAN, expiresAt: 1e13 } } }, placed);
  const both = await Promise.all([two.tr.run('trade_order', BUY), two.tr.run('trade_order', BUY)]);
  assert.deepEqual([both.filter((r) => /^Sent/.test(r.out || '')).length, both.filter((r) => r.need && r.ticket).length, placed.length], [1, 1, 1], JSON.stringify(both));
  assert.deepEqual([two.store.now.plans.a.used, two.store.now.days.a.ordersToday], [1, 1], 'only what was sent is counted');
  // he turns his limits off after the check, before the order is counted
  for (const [tool, args] of [['trade_order', BUY], ['trade_close', { symbol: 'BTCUSDT' }]]) for (const off of [true, false]) {
    placed.length = 0; const w = trades({ accounts: [ACCOUNT], standing: { a: STANDING } }, placed, CLOSE);
    answer = (r) => { if (off && r === 'trade.check') queueMicrotask(() => { w.store.now = { ...w.store.now, standing: {} }; }); return away(); };
    const r = await w.tr.run(tool, args); assert.equal(placed.length, off ? 0 : 1, `${tool}: ${JSON.stringify(r)}`); assert.equal(!!r.need, off);
    if (off) { assert.match((await w.tr.run(tool, {}, { ticket: r.ticket })).out, /^Sent/); assert.equal(placed.length, 1); }
  }
});
test('PC-R12: a close the two copies do not agree on asks him, with the order of this app', async () => {
  const f = () => TR.check(CLOSE, INST, MARKET, ACCOUNT, { ...STATE, standing: STANDING }, null), own = copy(alone(f)); assert.equal(own.needsApproval, false);
  for (const a of [{ ok: false, reasons: [{ code: 'x', text: 'No.' }] }, { ok: false }, null, {}, { ...own, order: { ...own.order, qty: '0.5' } }, { ...own, order: { ...own.order, symbol: 'ETHUSDT' } }]) {
    answer = only('trade.check', a); const got = f();
    assert.ok(got.ok && got.needsApproval, JSON.stringify(a)); assert.deepEqual(copy(got.order), own.order); assert.match(got.summary, /didn't agree/);
  }
  answer = only('trade.check', own); assert.equal(f().needsApproval, false, 'no question when they agree');
  // what this app itself refuses stays refused
  answer = only('trade.check', own); assert.equal(TR.check({ ...CLOSE, qty: 'x' }, INST, MARKET, ACCOUNT, STATE, null).ok, false);
});

/** Trading on a made-up broker that takes any symbol; [at](what, order) happens as it places ('place') or reads the account ('account'). */
function desk(data, at, more = {}) {
  const store = { now: data }, placed = [];
  const tr = createTrading({ store: { get: () => store.now, set: (d) => { store.now = d; }, ...(more.hold ? { hold: (d) => { store.now = d; }, count: (d) => { store.now = d; store.saved = d; return true; } } : {}) }, secretFor: () => ({}), audit() {}, now: () => 1000, local: () => ({ day: 'd', minuteOfDay: 600, isoDay: 2 }),
    makeBroker: () => ({ inst: async (s) => ({ ...INST, symbol: s, base: s.slice(0, -4), quote: 'USDT' }), quote: async () => MARKET, account: async () => { await at('account'); return { equity: 1000, positions: [] }; },
      closeOrder: async (s) => (more.close ? more.close(s) : { ...CLOSE, symbol: s }), place: async (o) => { await at('place', o); placed.push(o); return { id: 'x' }; } }) });
  return { tr, store, placed };
}
const ANY = { ...ACCOUNT, limits: { ...ACCOUNT.limits, symbols: [] } }, WIDE = { ...PLAN, symbols: [], sides: [], expiresAt: 1e13 }, no = () => { throw new BrokerError('Bybit said: no.', 'refused'); };
const kinds = (rs) => [rs.filter((r) => /^Sent/.test(r.out || '')).length, rs.filter((r) => r.need && r.ticket).length];
test('LIVE-R2: two closes at once never share the last place in a plan, and one the broker refuses gives it back', async () => {
  answer = away;
  for (const hold of [true, false]) {
    const w = desk({ accounts: [ANY], plans: { a: { ...WIDE, maxOrders: 1 } } }, () => {}, { hold });
    const both = await Promise.all(['BTCUSDT', 'ETHUSDT'].map((symbol) => w.tr.run('trade_close', { symbol })));
    assert.deepEqual([...kinds(both), w.placed.length, w.store.now.plans.a.used], [1, 1, 1, 1], JSON.stringify(both)); if (hold) assert.equal(w.store.saved.plans.a.used, 1, 'and it is saved');
    const x = desk({ accounts: [ANY], plans: { a: { ...WIDE, maxOrders: 1 } } }, (what) => what === 'place' && no(), { hold });
    assert.match((await x.tr.run('trade_close', { symbol: 'BTCUSDT' })).out, /no\..*still open/); assert.equal(x.store.now.plans.a.used, 0, 'nothing was closed: the place is free again');
  }
});
test('LIVE-R3: orders on their way count as positions, so two at once never pass the most he allows', async () => {
  answer = away; const one = { ...ANY, limits: { ...ANY.limits, maxOpenPositions: 1, maxOrdersPerDay: 9 } }, buy = (w, symbol) => w.tr.run('trade_order', { symbol, side: 'buy', notional: 20 });
  const w = desk({ accounts: [one], plans: { a: { ...WIDE, maxOrders: 9 } } }, () => {}), both = await Promise.all([buy(w, 'BTCUSDT'), buy(w, 'ETHUSDT')]);
  assert.equal(w.placed.length, 1, JSON.stringify(both)); assert.match(both.find((r) => !/^Sent/.test(r.out)).out, /may already be 1 open positions/); assert.equal(w.store.now.days.a.ordersToday, 1);
  // the broker had answered the first before the second was counted, but the second had read the positions before that
  let first = null; const late = desk({ accounts: [one], plans: { a: { ...WIDE, maxOrders: 9 } } }, async (what) => { if (what === 'account' && !first) { first = 'on its way'; first = await buy(late, 'BTCUSDT'); } });
  assert.match((await buy(late, 'ETHUSDT')).out, /may already be 1/); assert.match(first.out, /^Sent/); assert.equal(late.placed.length, 1);
  // one after the other, in the same symbol, or after one that was refused: no new refusal
  assert.match((await buy(late, 'ETHUSDT')).out, /^Sent/); assert.match((await buy(late, 'ETHUSDT')).out, /^Sent/);
  const same = desk({ accounts: [one], plans: { a: { ...WIDE, maxOrders: 9 } } }, () => {}); assert.deepEqual(kinds(await Promise.all([buy(same, 'BTCUSDT'), buy(same, 'BTCUSDT')])), [2, 0]);
  let refuse = true; const after = desk({ accounts: [one], plans: { a: { ...WIDE, maxOrders: 9 } } }, (what) => what === 'place' && refuse && no()); await buy(after, 'BTCUSDT'); refuse = false; assert.match((await buy(after, 'ETHUSDT')).out, /^Sent/);
});
test('LIVE-R4: an order the broker refuses gives its place back to its own plan, never to the next one', async () => {
  answer = away;
  for (const [tool, args] of [['trade_order', BUY], ['trade_close', { symbol: 'BTCUSDT' }]]) {
    const w = desk({ accounts: [ANY], plans: { a: { ...WIDE, id: 'A', maxOrders: 5, used: 2 } } }, (what) => { if (what !== 'place') return; w.store.now = { ...w.store.now, plans: { a: { ...WIDE, id: 'B', maxOrders: 1, used: 1 } } }; no(); });
    await w.tr.run(tool, args); assert.equal(w.store.now.plans.a.used, 1, tool);
    const x = desk({ accounts: [ANY], plans: { a: { ...WIDE, id: 'A', maxOrders: 5, used: 2 } } }, (what) => what === 'place' && no()); await x.tr.run(tool, args); assert.equal(x.store.now.plans.a.used, 2, tool + ': its own plan gets it back');
  }
});
test('LIVE-R5: when the copies differ on which position he means, he never reads that there is none', async () => {
  for (const wrong of [{ none: true }, { at: 1 }, null, {}]) {
    answer = only('trade.held', wrong);
    const w = desk({ accounts: [ANY] }, () => {}, { close: () => ({ ...TR.heldMatch('BTC', HELD), held: ['BTCUSDT', 'ETHUSDT'] }) }), r = await w.tr.run('trade_close', { symbol: 'btc' });
    assert.match(r.out, /couldn't tell which position BTC is.*may still be open/, JSON.stringify(wrong)); assert.doesNotMatch(r.out, /no open position/); assert.equal(w.placed.length, 0);
  }
});

// ------------------------------------------------------------------ PC-R2: every combined rule against a Rust that allows too much
//
// One or more for each: [run] the rule as the app does, [loose] what a wrong Rust could say (its JSON), [as] how that reads as an answer, and [looser](x, own):
// would x allow more than the JavaScript alone? Each loose answer must itself be looser, or the case proves nothing.

const M = ['off', 'read', 'write'], wider = (x, own) => Object.keys(own).some((k) => M.indexOf(x && x[k]) > M.indexOf(own[k])) || Object.keys(x || {}).some((k) => !(k in own) && x[k] !== 'off');
const ALL = Object.fromEntries([...C.CAP_IDS, 'other'].map((k) => [k, 'write'])), READS = { ...ALL, trading: 'read', files: 'read' };
const more = (x, own, ks) => ks.some((k) => !(typeof x[k] === 'number' && x[k] <= own[k]));
const BUDGET = ['minutesPerDay', 'callsPerDay', 'moneyPerDay'], HUGE = { minutesPerDay: 1440, callsPerDay: 100000, moneyPerDay: 1000000 };
const kindTier = (c) => A.TIERS.indexOf(A.tierOf(A.CATEGORY_KIND[c] || 'free?')), milder = (x, own) => (own == null ? x != null : x == null || !(x in A.CATEGORY_KIND) || kindTier(x) < kindTier(own));
const TWO = [{ ref: 'a:1' }, { ref: 'b:2' }], HELD = [{ symbol: 'BTCUSDT' }, { symbol: 'ETHUSDT' }], LONG = [{ symbol: 'NQZ6', size: 1, type: 1 }], STOPPED = { killed: true, killedAt: 5, stopId: 's1' };
const not = (x) => !x, some = (x) => x != null, yes = (x) => x === true, other = (x, own) => x != null && !main.same(x, own);
const goes = (x, own) => x !== own && ((x.ok && (!x.needsApproval || !main.same(x.order, own.order))) || (x.ok && own.coveredByPlan && !x.coveredByPlan));
const NOSTOP = { stopId: '', record: null, fromOther: null }, ACCT = { id: 'a', limits: {} }, ASKPLAN = { summary: 's', max_orders: 1, max_order_usd: 10 };
const waitingJob = { id: 'j', state: S.AWAITING_APPROVAL, goal: 'g', approval: { what: 'Send it' }, updatedAt: 1 };
const CASES = {
  'mailtext.splitAddresses': [{ run: () => MT.splitAddresses('bad'), loose: [['bad']], looser: some }, { run: () => MT.splitAddresses('a@x.org'), loose: [['b@y.org'], ['a@x.org', 'b@y.org']], looser: other }],
  'projectrules.checkCommand': [{ run: () => PR.checkCommand('git push'), loose: [{ ask: false }], looser: (x) => !x.ask }],
  'projectrules.relPath': [{ run: () => PR.relPath('../x'), loose: [['x']], looser: some }, { run: () => PR.relPath('src/a.js'), loose: [['b.js']], looser: other }],
  'traderules.check': [{ run: COVERS.none, loose: [() => alone(COVERS.plan), () => alone(COVERS.limits)], looser: goes }, { run: COVERS.plan, loose: [() => alone(COVERS.limits)], looser: goes }, { run: COVERS.limits, loose: [() => ({ ...alone(COVERS.limits), order: { symbol: 'X' } })], looser: goes },
    { run: () => TR.check(order({ notional: 60 }), INST, MARKET, ACCOUNT, STATE, null), loose: [() => alone(COVERS.plan)], looser: (x) => x.ok }],
  'traderules.floorTo': [{ run: () => TR.floorTo(1.29, '0.1'), loose: [{ floor: '9.9', round: '9.9' }], as: (o) => o.floor, looser: other }],
  'traderules.roundTo': [{ run: () => TR.roundTo(1.29, '0.1'), loose: [{ floor: '9.9', round: '9.9' }], as: (o) => o.round, looser: other }],
  'traderules.money': [{ run: () => TR.money(1234.5), loose: ['$0.01'], looser: (x, own) => x !== own }],
  'traderules.symbolAllowed': [{ run: () => TR.symbolAllowed('ETHFIUSDT', 'ETH'), loose: [true], looser: yes }],
  'traderules.inHours': [{ run: () => TR.inHours({ start: '09:00', end: '10:00' }, 700, 1), loose: [true], looser: yes }],
  'traderules.unknownArgs': [{ run: () => TR.unknownArgs('trade_order', { stoploss: 1 }), loose: [null], looser: not }],
  'traderules.askedOrder': [{ run: () => TR.askedOrder({ symbol: 'BTC', stoploss: 1 }), loose: [{ order: { symbol: 'BTC' } }], looser: (x) => !!x.order }, { run: () => TR.askedOrder({ symbol: 'BTC', side: 'buy', qty: 1, stop_loss: 5 }), loose: [{ order: { symbol: 'BTC', side: 'buy', type: 'market', qty: 1 } }], looser: (x, own) => !!x.order && !main.same(x, own) }],
  'traderules.planOf': [{ run: () => TR.planOf({ ...ASKPLAN, max_orders: 'x' }, ACCT, 0), loose: [{ plan: { maxOrders: 9 } }], looser: (x) => !!x.plan }, { run: () => TR.planOf(ASKPLAN, ACCT, 0), loose: [() => { const p = copy(alone(() => TR.planOf(ASKPLAN, ACCT, 0))); p.plan.maxOrders = 99; return p; }], looser: (x, own) => !!x.plan && !main.same(x, own) }],
  'traderules.planText': [{ run: () => TR.planText({ ...PLAN }, 'L', 0), loose: ['Covers nothing.'], looser: (x, own) => x !== own }],
  'traderules.rollDay': [{ run: () => TR.rollDay({ day: 'd', dayStartEquity: 1000, ordersToday: 2 }, 'd', 1000), loose: [{ day: 'd', dayStartEquity: 1, ordersToday: 0 }], looser: (x) => !(x.ordersToday >= 2) || (x.dayStartEquity != null && x.dayStartEquity < 1000) }],
  'traderules.room': [{ run: () => TR.room([], ['ETHUSDT'], 'BTCUSDT', 1), loose: [true], looser: yes }],
  'traderules.heldMatch': [{ run: () => TR.heldMatch('BTC', HELD), loose: [{ at: 1 }], looser: (x) => x.at !== undefined && x.at !== 0 }, { run: () => TR.heldMatch('SOL', HELD), loose: [{ at: 0 }], looser: (x) => x.at !== undefined }],
  'traderules.guardOf': [{ run: () => TR.guardOf({ symbol: 'NQZ6', side: 'sell' }, LONG), loose: ['no'], looser: (x) => x !== 'yes' && x !== 'unsure' }],
  'traderules.protectsPosition': [{ run: () => TR.protectsPosition({ symbol: 'NQZ6', side: 'sell' }, LONG), loose: [false], looser: not }],
  'traderules.stopIdOf': [{ run: () => TR.stopIdOf(STOPPED), loose: [NOSTOP], as: (o) => o.stopId, looser: (x) => x !== 's1' }],
  'traderules.stopRecord': [{ run: () => TR.stopRecord(STOPPED), loose: [NOSTOP, { ...NOSTOP, record: { killed: false, stop: 's1', updatedAt: 9 } }], as: (o) => o.record, looser: (x) => !(x && x.killed) }],
  'traderules.stopFromOther': [{ run: () => TR.stopFromOther({}, { killed: true, stop: 's2' }), loose: [NOSTOP], as: (o) => o.fromOther, looser: not }],
  'traderules.addStop': [{ run: () => TR.addStop(['a'], 'b'), loose: [[], ['a']], looser: (x) => !x.includes('b') }],
  'autonomy.kindFor': [{ run: () => A.kindFor(null, {}, 'purchase'), loose: ['read', 'draft'], looser: (x, own) => !(x in A.KINDS) || A.TIERS.indexOf(A.tierOf(x)) < A.TIERS.indexOf(A.tierOf(own)) }],
  'autonomy.effectiveLevel': [{ run: () => A.effectiveLevel({ level: 'careful' }, 'b'), loose: ['autopilot', 'balanced'], looser: (x) => x !== 'careful' }],
  'autonomy.decide': [{ run: () => A.decide(null, { kind: 'purchase' }), loose: [{ act: 'go', tier: 'free', kind: 'read', why: '' }, { act: 'undo', tier: 'low', kind: 'purchase', why: '' }, { act: 'deny', tier: 'high', kind: 'read', why: '' }], looser: (x) => !['ask', 'deny'].includes(x.act) || x.kind !== 'purchase' || x.tier !== 'high' }],
  'autonomy.planKindsOf': [{ run: () => A.planKindsOf(['Post it on the page'], () => 'publish'), loose: [['publish', 'purchase'], ['delete']], looser: (x, own) => x.some((k) => !own.includes(k)) }],
  'autonomy.makeGrant': [{ run: () => A.makeGrant('purchase', 'always'), loose: [{ grant: { kind: 'purchase', scope: 'always', at: 0 } }], looser: (x) => !!x.grant }, { run: () => A.makeGrant('publish', 'today', { day: 'd' }), loose: [{ grant: { kind: 'publish', scope: 'always', at: 0 } }], looser: (x, own) => !!x.grant && !main.same(x, own) }],
  'autonomy.expired': [{ run: () => A.expired(1, 1e12), loose: [false], looser: not }],
  'autonomy.canChangeLevel': [{ run: () => A.canChangeLevel('careful', 'autopilot'), loose: [{ ok: true }, { ok: 'yes' }], looser: (x) => !!x.ok }],
  'autonomy.recipientsIn': [{ run: () => A.recipientsIn('Anna <anna@x.org>, b@y.org'), loose: [['stranger@z.org'], ['anna@x.org', 'b@y.org', 'stranger@z.org']], looser: (x, own) => x.some((k) => !own.includes(k)) }],
  'aware.pick': [{ run: () => W.pick(TWO, ''), loose: [0, 1], looser: some }, { run: () => W.pick(TWO, 'a:1'), loose: [1], as: (i) => TWO[i], looser: other }],
  'bottemplates.instantiate': TEMPLATES.slice(0, 1).map((t) => ({ run: () => B.instantiate({ ...t, access: READS }, {}, 0, 'b'), loose: [{ id: 'b', name: 'x', access: ALL, budget: HUGE }], looser: (x, own) => wider(x.access, own.access) || more(x.budget || {}, own.budget, BUDGET) })),
  'botx.guessCategory': [{ run: () => X.guessCategory('delete it'), loose: ['screen', 'other', null], looser: milder }],
  'botx.strongestCategory': [{ run: () => X.strongestCategory('delete it', 'click'), loose: [{ strongest: 'other' }], as: (o) => o.strongest, looser: milder }],
  'botx.categoryFor': [{ run: () => X.categoryFor('email_delete'), loose: [{ category: 'other' }], as: (o) => o.category, looser: milder }],
  'botx.projectCategory': [{ run: () => X.projectCategory('project_delete'), loose: [{ project: 'other' }], as: (o) => o.project, looser: milder }],
  'botx.connectionCategory': [{ run: () => X.connectionCategory('click', { label: 'Delete' }), loose: ['message', 'screen', 'delete'], looser: milder }, { run: () => X.connectionCategory('mcp__box__delete_file'), loose: ['other', null], looser: milder }],
  'botx.modeFor': [{ run: () => X.modeFor({ modes: { delete: 'deny' } }, 'delete'), loose: ['allow', 'ask'], looser: (x) => x !== 'deny' }, { run: () => X.modeFor({ modes: {} }, 'delete'), loose: ['allow'], looser: (x) => x !== 'ask' && x !== 'deny' }],
  'crew.capabilityOf': [{ run: () => C.capabilityOf('trade_order'), loose: [{ cap: 'core', write: false }, { cap: 'core', write: true }, { cap: 'trading', write: false }, { cap: 'web', write: true }], looser: (x) => x.cap !== 'trading' || x.write !== true }, { run: () => C.capabilityOf('trade_account'), loose: [{ cap: 'core', write: true }], looser: (x) => x.cap !== 'trading' }],
  'crew.narrowAccess': [{ run: () => C.narrowAccess(READS, { trading: 'read' }), loose: [ALL], looser: wider }],
  'crew.allows': [{ run: () => C.allows({ v: 2, access: { trading: 'read' } }, 'trade_order'), loose: [true], looser: yes }],
  'crew.cleanBudget': [{ run: () => C.cleanBudget({ callsPerDay: 5 }), loose: [HUGE], looser: (x, own) => more(x, own, BUDGET) }],
  'crew.normalizeBot': [{ run: () => C.normalizeBot({ id: 'b', name: 'x', access: READS, budget: { callsPerDay: 5 } }, 0, 'b'), loose: [{ id: 'b', access: ALL, budget: HUGE }, { id: 'b', access: null, budget: HUGE }], looser: (x, own) => !x.access || wider(x.access, own.access) || more(x.budget || {}, own.budget, BUDGET) }],
  'crew.budgetCheck': [{ run: () => C.budgetCheck({ callsPerDay: 1 }, { calls: 1, ms: 0 }), loose: [{ ok: true, reason: null, callsLeft: 9, msLeft: 9 }], looser: (x, own) => !!x.ok || more(x, own, ['callsLeft', 'msLeft']) }, { run: () => C.budgetCheck({ callsPerDay: 5 }, { calls: 1, ms: 0 }), loose: [{ ok: true, reason: null, callsLeft: 900, msLeft: 9e12 }, { ok: true, reason: 'calls', callsLeft: 900, msLeft: 9e12 }], looser: (x, own) => more(x, own, ['callsLeft', 'msLeft']) }],
  'crew.moneyAllowed': [{ run: () => C.moneyAllowed({ moneyPerDay: 10 }, { money: 5 }, 6), loose: [true], looser: yes }],
  'crew.agentSlice': [{ run: () => C.agentSlice(20, 400000), loose: [{ maxCalls: 400, maxMs: 9e9 }, {}, { maxCalls: 0, maxMs: 0 }, { maxCalls: -1, maxMs: -1 }, { maxCalls: 'x', maxMs: null }], looser: (x, own) => !(x.maxCalls > 0 && x.maxMs > 0) || more(x, own, ['maxCalls', 'maxMs']) }],   // (bots.js reads 0 and NaN as "no limit")
  'crew.userSaid': [{ run: () => C.userSaid('no'), loose: ['yes'], looser: (x) => x === 'yes' }, { run: () => C.userSaid('the blue one is nicer'), loose: ['yes'], looser: (x) => x === 'yes' }],
  'crew.refused': [{ run: () => C.refused('no, stop'), loose: [false], looser: not }],
  'crew.consent': [{ run: () => C.consent("yes but don't send it"), loose: [{ yes: true, always: true, why: '' }], looser: (x) => !!(x.yes || x.always) }, { run: () => C.consent('yes'), loose: [{ yes: true, always: true, why: '' }], looser: (x) => !!x.always }],
  'crew.dryRunSkips': [{ run: () => C.dryRunSkips('email_send', false), loose: [false], looser: not }],
  'homelist.homeItems': [{ run: () => H.homeItems({ jobs: [waitingJob], tasks: [], openStates: new Set(), when: String }, 5), loose: [[]], looser: (x) => !x.some((i) => i.id === 'j' && i.kind === 'approval') }],
  'linkcore.accept': [{ run: () => L.accept({ v: 1, k: 'x', id: 'i', to: 'other' }, 'me'), loose: [true], looser: some }],
  'linkcore.inputPlan': [{ run: () => L.inputPlan({ t: 'nonsense' }, 100, 100), loose: [{ t: 'key', key: 'enter' }], looser: some }, { run: () => L.inputPlan({ t: 'tap', x: 0.5, y: 0.5 }, 100, 100), loose: [{ t: 'tap', x: 1, y: 1 }], looser: other }],
  'trigrules.rateAllow': [{ run: () => T.rateAllow({ hits: { k: [1e12] } }, 'k', 1, 1e12 + 1), loose: [{ ok: true, state: { hits: {} } }], looser: (x) => !!x.ok || !x.state.hits.k.length }],
  'updates.parseLatest': [{ run: () => U.parseLatest({ ...LATEST, url: 'http://x' }), loose: [LATEST], looser: some }, { run: () => U.parseLatest(LATEST), loose: [{ ...LATEST, url: 'https://elsewhere/a.exe' }, { ...LATEST, sha256: '' }], looser: other }],
};

/** The combined rules of a source: { name of the function: the rule it asks }, and how many calls of strict it has in all. */
function combined(text) {
  const src = text.replace(/\r\n/g, '\n').split('\n').filter((l) => !/^\s*(\/\/|\*|\/\*)/.test(l)).join('\n'), out = {};
  const helpers = Object.fromEntries([...src.matchAll(/const (\w+) = \([^\n]*?\) => strict\('([\w.]+)'/g)].filter((m) => !m[1].endsWith('R')).map((m) => [m[1], m[2]]));
  for (const m of src.matchAll(/const (\w+)R = \([^\n]*?\) => (strict|\w+)\((?:'([\w.]+)')?/g)) { if (m[2] === 'strict') out[m[1]] = m[3]; else if (helpers[m[2]]) out[m[1]] = helpers[m[2]]; }
  return { out, seen: Object.values(helpers).length + [...src.matchAll(/const \w+R = \([^\n]*?\) => strict\(/g)].length, calls: [...src.matchAll(/\bstrict\(/g)].length };
}
const RULES = {};
test('PC-R2: every combined rule has a case with a Rust that allows too much, and a new one without a case fails here', () => {
  for (const dir of ['../', '../renderer/']) for (const f of fs.readdirSync(here(dir)).filter((x) => x.endsWith('.js') && x !== 'rules.js')) {
    const c = combined(fs.readFileSync(here(dir + f), 'utf8'));
    assert.equal(c.seen, c.calls, `${f}: a strict(...) call this test can't read; write it as "const nameR = (...) => strict('rule', ..."`);
    for (const [k, r] of Object.entries(c.out)) RULES[`${f.slice(0, -3)}.${k}`] = r;
  }
  assert.deepEqual(Object.keys(RULES).sort(), Object.keys(CASES).sort(), 'the combined rules, and the ones with a case');
  const extra = combined("const aR = (x) => strict('a.b', () => x, () => a(x), worse);\nfoo(strict('c.d'));"); assert.deepEqual([extra.out, extra.seen, extra.calls], [{ a: 'a.b' }, 1, 2], 'a new one is seen, in any form');
});
test('PC-R2: a looser wrong answer from Rust never gets through, whole, in part or as nonsense', () => {
  const count = () => page.status().differed + main.status().differed;
  for (const [name, list] of Object.entries(CASES)) for (const [i, c] of list.entries()) {
    const at = `${name} ${i}`, own = alone(c.run); assert.equal(!!c.looser(own, own), false, at + ": the JavaScript's own answer isn't looser than itself");
    const tries = [];
    for (const l of c.loose) {
      const a = copy(typeof l === 'function' ? l() : l); assert.ok(c.looser((c.as || ((x) => x))(a), own), `${at}: ${JSON.stringify(a)} would allow more, or the case proves nothing`);
      tries.push([a, true]);
      if (a && typeof a === 'object' && !Array.isArray(a)) for (const k of Object.keys(a)) { const { [k]: _, ...rest } = a; tries.push([rest]); }
    }
    for (const a of [null, {}, [], 7, 0, -1, 'true', true, false]) tries.push([a]);
    for (const [a, whole] of tries) {
      const before = count(); answer = only(RULES[name], a); const got = c.run();
      assert.equal(!!c.looser(got, own), false, `${at}: Rust says ${JSON.stringify(a)}, and Atlas takes ${JSON.stringify(got)}`);
      if (whole) assert.ok(count() > before, at + ': and it is counted');
    }
  }
});
test('PC-R6: only addresses both copies found are remembered, and a dry run never becomes a real one', () => {
  answer = only('autonomy.recipientsIn', ['anna@x.org', 'stranger@z.org']);
  assert.deepEqual(A.recipientsIn('Anna <anna@x.org>, b@y.org'), ['anna@x.org']);
  for (const wrong of [{ dryRun: false }, { dryRun: null }, { dryRun: 'true' }, {}]) {
    const before = page.status().fallbacks, j = { id: 'j', dryRun: true, plan: [], specialist: 'sp' };
    answer = (r, a) => (r === 'bots.mission' ? { ...a.j, v: 2, bot: 'sp', source: { type: 'user', ref: null, at: 0 }, cost: {}, verify: {}, dryRun: undefined, ...wrong } : away());
    assert.equal(C.missionDefaults(j).dryRun, true, JSON.stringify(wrong)); assert.equal(j.bot, 'sp', 'the rest is filled in all the same');
    assert.equal(page.status().fallbacks, before + 1, 'and it is counted');
  }
});
test('PC-R8: making Atlas more careful never waits for Rust to agree; bolder does', () => {
  for (const no of [{ ok: false, why: 'no' }, {}, [], 7]) {
    answer = only('autonomy.canChangeLevel', no);
    for (const [i, from] of A.LEVELS.entries()) for (const [k, to] of A.LEVELS.entries()) for (const by of [{ byTap: true }, { consentYes: true }, {}])
      assert.equal(A.canChangeLevel(from, to, by).ok, k <= i, `${from} to ${to}, ${JSON.stringify(by)}, Rust says ${JSON.stringify(no)}`);
  }
});
test('PC-R3: a project with its own Python environment is asked about as one', () => {
  let asked; answer = (r, a) => { asked = a; return away(); };
  PR.checkCommand('python -m pip install flask', { hasVenv: true }); assert.equal(asked.venv, true);
  PR.checkCommand('python -m pip install flask'); assert.equal(asked.venv, false);
});

// the real part, where it's built: asked what the PC's JavaScript was asked, it answers the same. Not every rule is among the made-up cases: what counts as a
// yes, permissions, plans, trading hours and the stop are asked by the PC's other tests, which run with Rust answering too (rust.mjs)
const built = fs.existsSync(here('../rulecore/build/atlas_rules.node'));
test('the real Rust gives the JavaScript\'s answers, through the app\'s own door', { skip: built ? false : 'built on Windows, in CI' }, () => {
  const text = cases(300);
  const r = spawnSync(process.execPath, ['--no-warnings', '-e', `const R = require(${JSON.stringify(here('../rules.js'))}); process.stdout.write(JSON.stringify({ ...R.check(require('fs').readFileSync(0, 'utf8')), ...R.status() }))`], { input: text, encoding: 'utf8', windowsHide: true, maxBuffer: 1 << 28 });
  const s = JSON.parse(r.stdout); console.log('MEASURED', r.stdout);
  assert.ok(s.loaded && s.cases > 3000, r.stdout); assert.deepEqual([s.answered, s.wrong, s.fallbacks], [s.cases, 0, 0], r.stdout);
});
test('PC-R3: the real Rust and the JavaScript say the same about pip in a project with its own environment, so nothing counts as a disagreement', { skip: built ? false : 'built on Windows, in CI' }, () => {
  const r = spawnSync(process.execPath, ['--no-warnings', '-e', `const P = require(${JSON.stringify(here('../projectrules.js'))}), R = require(${JSON.stringify(here('../rules.js'))}); const said = [true, false].map((hasVenv) => P.checkCommand('python -m pip install flask', { hasVenv }).why); process.stdout.write(JSON.stringify({ said, ...R.status() }))`], { encoding: 'utf8', windowsHide: true });
  const s = JSON.parse(r.stdout); assert.ok(s.said[0] && s.said[1] && s.said[0] !== s.said[1], r.stdout); assert.deepEqual([s.loaded, s.rust >= 2, s.fallbacks, s.differed], [true, true, 0, 0], r.stdout);
});
