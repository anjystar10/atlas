// Differential cases for every shared rule that has a JavaScript original: generated inputs run through the PC's
// code, written as JSON lines {rule, args, out} for rust/crates/atlas-rules/tests/differential_rules.rs, which runs
// the same inputs through Rust and compares. Deterministic (seeded), so a failure reproduces.
// Run: TZ=America/New_York node rust/crates/atlas-rules/tests/js/rules-cases.mjs [per-rule count] [seed] > cases.jsonl
// (TZ matters for the schedule cases: nextRun uses the machine's zone, and the Rust side is told the same zone.)
import { createRequire } from 'node:module';

globalThis.window = globalThis.window || {};
globalThis.window.atlasHost = globalThis.window.atlasHost || { read: async () => null, write: async () => true };
const D = '../../../../../desktop/';
const require = createRequire(import.meta.url);
const A = await import(D + 'renderer/autonomy.js');
const X = await import(D + 'renderer/botx.js');
const C = await import(D + 'renderer/crew.js');
const T = await import(D + 'renderer/trigrules.js');
const H = await import(D + 'renderer/threadcore.js');
const W = await import(D + 'renderer/when.js');
const P = await import(D + 'renderer/plain.js');
const U = await import(D + 'renderer/uishape.js');
const AT = await import(D + 'renderer/attachrules.js');
const L = await import(D + 'renderer/linkcore.js');
const UP = await import(D + 'renderer/updates.js');
const AR = await import(D + 'renderer/around.js');
const AW = await import(D + 'renderer/aware.js');
const BT = await import(D + 'renderer/bottemplates.js');
const S = await import(D + 'renderer/sync.js');
const K = await import(D + 'renderer/keyshare.js');
const TR = require(D + 'traderules.js');
const M = require(D + 'mailtext.js');
const PR = require(D + 'projectrules.js');

const count = Number(process.argv[2] || 2000);
let seed = Number(process.argv[3] || 20261201) >>> 0;
const rnd = () => { seed = (seed + 0x6d2b79f5) >>> 0; let t = seed; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const pick = (a) => a[Math.floor(rnd() * a.length)];
const maybe = (p, f) => (rnd() < p ? f() : undefined);
const int = (lo, hi) => lo + Math.floor(rnd() * (hi - lo + 1));
const some = (a, n = 4) => Array.from({ length: int(0, n) }, () => pick(a));
const text = (vocab, n = 8, marks = [' ', ' ', ', ', '. ', '\n', ': ', ' - ']) => longer(Array.from({ length: int(0, n) }, () => pick(vocab) + pick(marks)).join(''));

// odd characters every rule must treat as JavaScript does (non-ASCII case folding, whitespace, emoji, scripts)
const ODD = ['ſ', 'K', '\u212A', 'İ', 'ß', 'ẞ', 'é', 'É', 'e\u0301', '😀', '👍🏾', '👨‍👩‍👧', '\u{1F1F3}\u{1F1EC}', '\u00a0', '\ufeff', '\u2028', '\u2029', '\u0085',
  '\t', '\r\n', '\r', '\u000b', '\u001c', '\u3000', 'Ẹ', 'Σ', 'ı', 'ﬀ', 'ǅ', '\u200b', '\u200c', '\u200d', '\u2060', '\u00ad', '\u200e', '\u200f',
  '\u202e', '\u2066', '\u061c', 'شكرا', 'כן', '١٢٣', '１２:３０', '\u{E0041}'];
// one string in twelve is long: the same few words hundreds of times (clipping at a UTF-16 limit, quadratic paths)
const longer = (t) => (rnd() < 1 / 12 ? (pick(['😀', 'é', '', 'x', '\u200d']) + t).repeat(int(30, 300)) : t);
// no NaN or Infinity: JSON can't carry them, so both sides would see different inputs
const num = () => pick([0, 1, -1, 0.5, 2.5, 3, 10, 49.99, 100, 1e3, 67000.15, '5', ' 42 ', '', 'abc', '--5', '0x10', null, undefined, 'NaN', '1e3', '-0', true, 'Infinity']);
const loose = () => pick([undefined, null, '', 'x', 0, 1, true, false, [], {}, 'ok', ' a ', '😀']);

const out = [];
const emit = (rule, args, fn) => {
  let r;
  try { r = fn(); } catch (e) { r = { threw: String(e && e.message || e) }; }
  out.push(JSON.stringify({ rule, args, out: r === undefined ? null : r }));
};
const N = (k) => Math.max(1, Math.round(count * k));

// ---------------------------------------------------------------- autonomy + approval categories
const KINDS = [...A.KIND_IDS, 'nonsense', ''];
const CATS = ['message', 'publish', 'purchase', 'delete', 'account', 'terms', 'command', 'screen', 'other', 'bogus', null];
const policy = () => pick([null, {
  level: pick(['careful', 'balanced', 'autopilot', 'weird', undefined]),
  botLevels: { b1: pick(['careful', 'autopilot', 'x']), b2: pick(['balanced', 'careful']) },
  grants: some([{ kind: pick(KINDS), scope: 'always', at: 1 }, { kind: pick(KINDS), scope: 'today', day: pick(['d1', 'd2']), at: 2 },
    { kind: pick(KINDS), scope: 'bot', botId: pick(['b1', 'b2']), at: 3 }, { kind: pick(KINDS), scope: 'mission', missionId: 'm1', at: 4 }, { kind: pick(KINDS), scope: 'forever', at: 5 }], 5),
  modes: Object.fromEntries(some(CATS.filter(Boolean), 4).map((c) => [c, pick(['ask', 'allow', 'deny', 'odd'])])),
}]);
const STEP_WORDS = ['buy', 'pay', 'delete', 'post', 'send', 'email', 'install', 'run', 'search', 'read', 'sign up', 'password', 'order', 'trash', 'reply', 'upload', ...ODD, 'inſtall', 'paſſword'];
for (let i = 0; i < N(1); i++) {
  const p = policy(); const kind = pick(KINDS);
  const w = { mustAsk: rnd() < 0.15, botId: maybe(0.5, () => pick(['b1', 'b2', 'b3'])), missionId: maybe(0.3, () => 'm1'), day: maybe(0.4, () => pick(['d1', 'd2'])), planKinds: maybe(0.2, () => some(KINDS, 3)) };
  emit('autonomy.decide', { policy: p, kind, where: w }, () => A.decide(p, { kind, ...w }));
}
const TOOLS = ['email_send', 'send_sms', 'reply_message', 'email_delete', 'email_archive', 'mark_read', 'email_draft', 'forget', 'update_reminder', 'calendar_change',
  'run_command', 'write_file', 'browser_fill_login', 'open_link', 'trade_order', 'trade_close', 'tap', 'browser_click', 'mcp__gh__delete_repo', null];
const ADDR = ['Bob <BOB@x.com>', 'bob@x.com', 'eve@y.org', '+234 801 234 5678', 'Mum', '0801', '', 'a@b.com; c@d.io', ' TEL:123', 'https://x.com', 'sms:1', 'Kelvin <k@x.com>'];
for (let i = 0; i < N(0.5); i++) {
  const tool = pick(TOOLS);
  const args = { to: maybe(0.6, () => pick(ADDR)), action: maybe(0.3, () => pick(['delete', 'cancel', 'move'])), url: maybe(0.3, () => pick(ADDR)) };
  for (const k of Object.keys(args)) if (args[k] === undefined) delete args[k];
  const ctx = { known: some(ADDR, 3), replyThread: rnd() < 0.2, to: maybe(0.2, () => pick(ADDR)), live: rnd() < 0.3, money: rnd() < 0.2, what: text(STEP_WORDS, 5) };
  const category = pick(CATS);
  emit('autonomy.kindFor', { tool, args, category, ctx }, () => A.kindFor(tool, args, category, ctx));
  const t = text(STEP_WORDS, 6, [' ', ', ', '/', '_']);
  emit('approvals.guess', { text: t }, () => X.guessCategory(t));
  const r = pick(ADDR) + pick(['', ' ', ',', ODD[int(0, ODD.length - 1)]]);
  emit('autonomy.normRecipient', { r }, () => A.normRecipient(r));
  const to = r + ', ' + pick(ADDR);
  emit('autonomy.recipientsIn', { to }, () => A.recipientsIn(to));
}
for (let i = 0; i < N(0.2); i++) {
  const steps = Array.from({ length: int(0, 6) }, () => text(STEP_WORDS, 4));
  emit('autonomy.planKindsOf', { steps }, () => A.planKindsOf(steps, X.guessCategory));
}

// ---------------------------------------------------------------- schedules (TZ from the environment) + triggers
const SCHED = ['every', 'each', 'day', 'daily', 'weekday', 'weekdays', 'weekend', 'monday', 'tue', 'thurs', 'fridays', 'at', '7', '7am', '8:30', '9.15pm', '12pm',
  'morning', 'evening', 'night', 'hour', 'hourly', 'half', 'an', '2', '3', '30', 'minutes', 'hours', 'month', 'monthly', 'on', 'the', '1st', '15th', '31st', 'week', 'weekly', '13', '25:00'];
for (let i = 0; i < N(0.5); i++) {
  const t = text(SCHED, 7, [' ', ' ', ', ']);
  const now = Date.UTC(2026, int(0, 11), int(1, 28), int(0, 23), int(0, 59));
  const s = X.parseSchedule(t, now);
  emit('schedule.parse', { text: t, now }, () => s);
  if (s && !s.error) {
    emit('schedule.describe', { s }, () => X.describeSchedule(s));
    const after = now + int(0, 400) * 86400000 + int(0, 86400000);
    emit('schedule.nextRun', { s, after }, () => X.nextRun(s, after));
  }
}
// schedules as a model or a sync might send them: fields missing, unreadable or out of range
const ODD_TIME = [undefined, null, '', '7', '7:5', '25:61', '-1:-5', ' 7:30', '7:30:15', 'x:y', 730, '+08:00', '99999999999:1'];
const ODDN = [undefined, null, 0, -3, 2.7, '15', 'abc', 31, 40, 1e9, true];  // (no Infinity: JSON can't carry it)
for (let i = 0; i < N(0.1); i++) {
  const kind = pick(['daily', 'monthly', 'interval', undefined, 'weird']);
  const s = { kind, time: pick(ODD_TIME), day: pick(ODDN), everyMin: pick(ODDN), days: pick([undefined, [], [1, 2, 3, 4, 5], [6, 7], [3]]) };
  for (const k of Object.keys(s)) if (s[k] === undefined) delete s[k];
  const after = Date.UTC(2026, int(0, 11), int(1, 28), int(0, 23), int(0, 59));
  emit('schedule.describe', { s }, () => X.describeSchedule(s));
  emit('schedule.nextRun', { s, after }, () => X.nextRun(s, after));
}
const TTYPES = ['email', 'price', 'notification', 'app', 'file', 'schedule', 'remote', 'thread', 'link', 'manual', 'teleport', ''];
for (let i = 0; i < N(0.5); i++) {
  const ty = pick(TTYPES);
  const config = pick([undefined, null, 'x', {
    from: maybe(0.5, () => pick(['bank', ' alerts@gtbank.com ', 'Mum, Dad', ''])), subject: maybe(0.5, () => pick(['debit', '', 'ſale'])), folder: maybe(0.3, () => pick(['INBOX', 'Work', ''])),
    unreadOnly: maybe(0.3, () => pick([true, false, 0])), symbol: maybe(0.4, () => pick(['btcusdt', 'NQ', ''])), above: maybe(0.4, num), below: maybe(0.4, num), movePct: maybe(0.4, num),
    windowMin: maybe(0.3, num), app: maybe(0.4, () => pick(['WhatsApp', ' com.whatsapp ', ''])), contains: maybe(0.4, () => pick(['urgent, asap', ''])), pattern: maybe(0.3, () => pick(['*.pdf', '', 'a?c'])),
    source: maybe(0.3, () => pick(['downloads', 'screenshots', 'folder', 'x'])), name: maybe(0.3, () => pick(['deploy', ''])), goal: maybe(0.4, () => pick(['Log the spend', '', '  x  '])),
    perHour: maybe(0.4, num), schedule: maybe(0.3, () => pick(['every 30 minutes', 'every day at 7am', { kind: 'interval', everyMin: 45 }, 'nonsense'])), text: maybe(0.2, () => 'every weekday at 8am'),
  }]);
  if (config && typeof config === 'object') for (const k of Object.keys(config)) if (config[k] === undefined) delete config[k];
  const t = { id: maybe(0.6, () => pick(['a', '', 'tr-9'])), type: ty, config, enabled: pick([undefined, true, false, 0]) };
  const iIdx = int(0, 30);
  const c = T.cleanTrigger(t, iIdx);
  emit('triggers.clean', { t, i: iIdx }, () => c);
  emit('triggers.summary', { t: c }, () => T.summary(c));
  const ev = { title: pick(['New email', '', 'BTC went above 1']), key: maybe(0.6, () => pick(['k1', 'above:1:2', ''])), claim: maybe(0.3, () => 'above:1'),
    data: maybe(0.7, () => ({ from: pick(['Bank', '', null]), n: pick([3, 0, null]), o: maybe(0.3, () => ({ a: 1 })) })) };
  const bot = { id: 'b1', instructions: pick(['', 'x']) };
  emit('triggers.goal', { bot, t: c, ev }, () => ({ goal: T.goalFor(bot, c, ev), key: T.eventKey('b1', c.id, ev), claim: T.claimKey('b1', c.id, ev) }));
  const nt = { pkg: pick(['com.whatsapp', 'com.gtbank']), app: pick(['WhatsApp', 'GTWorld', '']), title: pick(['Mum', 'Your OTP', '']), text: pick(['Call me ASAP', '123456', '', 'urgent ſoon']) };
  const at = int(0, 4e12);
  emit('triggers.notification', { cfg: c.config || {}, n: nt, at }, () => ({ match: T.notificationMatches(c.config || {}, nt), event: T.notificationEvent(nt, at) }));
  emit('triggers.app', { cfg: c.config || {}, o: nt, at }, () => ({ match: T.appMatches(c.config || {}, nt), event: T.appEvent(nt, at) }));
  const pat = pick(['*.pdf', 'report*', '*', 'a?c.txt', '(x).txt', '', '*.PDF', '[a].txt']); const name = pick(['Report.PDF', 'a.pdf.tmp', 'report-2026.xlsx', 'abc.txt', '(x).txt', '[a].txt']);
  emit('triggers.glob', { pattern: pat, name }, () => T.globMatch(pat, name));
}
for (let i = 0; i < N(0.1); i++) {
  // price steps: a run of prices through one config
  const cfg = T.cleanTrigger({ type: 'price', config: { symbol: 'X', above: pick([100, '100', undefined]), below: pick([90, undefined]), movePct: pick([2, undefined, 0]), windowMin: pick([5, 60]) } }).config;
  let s = {}; const steps = [];
  for (let k = 0; k < 12; k++) { const p = pick([85, 89.9, 90, 95, 99.9, 100, 100.3, 101, 'bad', 0, -1]); const at = 1e12 + k * int(1, 400000); const r = T.priceEvents(s, p, at, cfg); s = r.state; steps.push({ p, at, events: r.events, state: s }); }
  emit('triggers.price', { cfg, steps: steps.map((x) => ({ p: x.p, at: x.at })) }, () => steps.map((x) => ({ events: x.events, state: x.state })));
}

// ---------------------------------------------------------------- threads
const BOTS = [{ id: 'bot-reels', name: 'Reel Poster' }, { id: 'sp-research', name: 'Research Bot' }, { id: 'bot-inbox', name: 'Inbox' }, { id: 'b.x', name: 'Ẹ Bot' }];
const TW = ['@Reel Poster', '@Reel', '@research bot', '@sp-research', '@Inbox', '@Atlas', '@atlas,', 'a@Inbox', 'x.@Inbox', '@Ẹ Bot', '@b.x', 'post', 'it', 'please', '@', '@@Inbox', '@Inboxes', ...ODD];
for (let i = 0; i < N(0.5); i++) {
  const t = text(TW, 8, [' ', ', ', ': ', '\n']);
  emit('threads.mentions', { text: t }, () => ({ mentions: H.mentionsIn(t, BOTS), stripped: H.stripMentions(t, BOTS) }));
  const parts = some(['bot-reels', 'sp-research', 'bot-inbox', 'atlas', 'user'], 4);
  const msgs = Array.from({ length: int(1, 12) }, (_, k) => { const from = pick(['user', 'bot-reels', 'sp-research', 'atlas']); const tx = text(TW, 4); return { id: 'm' + k, at: k + 1, from, text: tx, mentions: H.mentionsIn(tx, BOTS), mission: null, kind: pick(['message', 'message', 'report', 'note', 'approval', undefined]) }; });
  const th = H.cleanThread({ id: pick(['th-1', 'dm-bot-reels']), title: 'T', participants: parts, messages: msgs }, 5);
  const last = th.messages[th.messages.length - 1];
  if (last) emit('threads.decide', { thread: th, msg: last }, () => H.decide(th, last, BOTS));
  const max = pick([60, 200, 6000]);
  emit('threads.transcript', { thread: th, max }, () => H.transcript(th, BOTS, max));
}

// ---------------------------------------------------------------- trade
const SYMS = ['BTCUSDT', 'btcusdt', 'ETHFIUSDT', 'ETHUSDT', 'NQZ6', 'NQ', 'BTCEUR', 'BTCX'];
for (let i = 0; i < N(1); i++) {
  const futures = rnd() < 0.3; const live = rnd() < 0.5;
  const order = { symbol: pick(SYMS), side: pick(['buy', 'sell', 'BUY', '', 'hold']), type: pick(['market', 'limit', 'stop', undefined, 'twap']), qty: maybe(0.5, num), notional: maybe(0.5, num),
    limit: maybe(0.3, num), stop: maybe(0.2, num), stopLoss: maybe(0.4, num), takeProfit: maybe(0.3, num), closing: rnd() < 0.2 };
  const inst = futures ? { tickSize: '0.25', qtyStep: '1', minQty: '1', pointValue: pick([20, 2, 1]), futures: true } : { tickSize: pick(['0.01', '0.5', 0.01]), qtyStep: pick(['0.000001', '0.001', 1e-7]), minQty: pick(['0.000048', '', '0.001']), minNotional: pick(['1', '5', '']), pointValue: 1 };
  // what it is priced in: mostly as the name says, now and then something else or nothing (LIVE-R1)
  const cur = /^(.*?)(USDT|EUR)$/.exec(order.symbol.toUpperCase()) || [0, 'BTC', 'USDT'];
  if (futures) inst.quote = 'USD'; else { inst.base = cur[1]; inst.quote = cur[2]; }
  if (rnd() < 0.15) inst[pick(['quote', 'base'])] = pick(['BTC', 'USDC', 'usdt', '', null, 5, ['USDT'], undefined]);
  const market = { bid: maybe(0.8, num), ask: maybe(0.8, num), last: maybe(0.8, () => pick([67000.15, 100, 0, 'x', 19.99])) };
  const account = { id: 'a1', name: 'Acct', mode: live ? 'live' : 'paper', limits: maybe(0.6, () => ({ maxOrderUsd: pick([50, 100, 1000]), maxDailyLossUsd: pick([25, 30]), symbols: some(['BTC', 'ETH', 'NQ'], 2), allowDerivatives: rnd() < 0.5,
    hours: maybe(0.3, () => ({ start: pick(['09:00', '22:00', 'x']), end: pick(['17:00', '02:00']), days: some([1, 2, 3, 4, 5, 6, 7], 3) })) })) };
  const state = { killed: rnd() < 0.15, day: '2026-11-12', dayStartEquity: maybe(0.8, num), equity: maybe(0.8, num), ordersToday: maybe(0.7, () => int(0, 3)), openSymbols: some(SYMS, 2), minuteOfDay: int(0, 1439), isoDay: int(1, 7), now: maybe(0.8, () => 1000),
    standing: maybe(0.3, () => ({ accountId: pick(['a1', 'a2']), enabled: rnd() < 0.8, maxOrderUsd: 40, maxContracts: 1, maxDailyLossUsd: 20, symbols: some(['BTC', 'NQ', ''], 2), expiresAt: pick([5000, 500, 0]) })) };
  const plan = maybe(0.3, () => ({ accountId: pick(['a1', 'a2']), confirmed: rnd() < 0.8, expiresAt: pick([5000, 500, undefined]), maxOrders: 3, used: int(0, 3), symbols: some(['BTC', 'ETH'], 2), sides: some(['buy', 'sell'], 1), maxOrderUsd: 60, maxContracts: 1 })) || null;
  // Bybit spot: a stop loss / take profit only with a limit order (0.11.5)
  if (!futures && rnd() < 0.3) inst.tpslLimitOnly = pick([true, true, false, 'yes', 0]);
  // sometimes a point value or a limit the engine can't read (it must refuse, or never cover a closing order)
  const WILD = [0, -1, 'x', '50', null, true, 1e300, 1e-300, [], 2.5];
  if (rnd() < 0.15) inst.pointValue = pick(WILD);
  if (rnd() < 0.15) { account.limits = account.limits || {}; account.limits[pick(['maxOrderUsd', 'maxContracts', 'maxDailyLossUsd', 'maxOpenPositions', 'maxOrdersPerDay'])] = pick(WILD); }
  if (rnd() < 0.05) Object.assign(market, { bid: 1e300, ask: 1e300, last: 1e300 });
  // and absurd numbers anywhere else (R26)
  const ODD = [1e306, -1e306, 5e-324, 0, -1, '1e309', 'NaN', '0x10', '1,000', ' 5 ', '1e-7', true, [5], 1e16, 9e14];
  if (rnd() < 0.25) { const [o, k] = pick([[order, 'qty'], [order, 'notional'], [order, 'limit'], [order, 'stopLoss'], [order, 'takeProfit'], [inst, 'tickSize'], [inst, 'qtyStep'], [inst, 'minQty'], [inst, 'minNotional'], [market, 'ask'], [market, 'bid'], [state, 'equity'], [state, 'dayStartEquity'], [state, 'ordersToday']]); o[k] = pick(ODD); }
  const r = TR.check(order, inst, market, account, state, plan);
  emit('trade.check', { order, inst, market, account, state, plan }, () => (r.ok ? { ok: true, order: r.order, needsApproval: r.needsApproval, coveredByPlan: r.coveredByPlan, coveredByLimits: r.coveredByLimits, estUsd: r.estUsd, worstCaseUsd: r.worstCaseUsd, summary: r.summary } : { ok: false, reasons: r.reasons }));
  const v = pick([0.00123456789, '10', 67000.155, -2.5, 'x', 1e-7, 99.995, '0.125']); const step = pick(['0.000001', '0.25', 0.01, '1', 0, 'x', 1e-7]);
  emit('trade.round', { value: v, step }, () => ({ floor: TR.floorTo(v, step), round: TR.roundTo(v, step) }));
  const sym = pick(SYMS) + pick(['', ' ', 'ſ']); const entry = pick(['BTC', 'ETH', 'NQ', 'btcusdt', '', ' eth ']);
  emit('trade.symbol', { sym, entry }, () => TR.symbolAllowed(sym, entry));
  const cid = pick(['CON.F.US.', 'CON.F.US.', 'CON.F.US.', 'CON.F.EU.', 'x CON.F.US.', '']) + pick(['ENQ', 'ENQ', 'EP', 'RP', 'CLE', 'TYA', 'XYZ', 'enq', '']) + pick(['.Z26', '.Z26', '.Z26', '.H7', '.A26', '.Z2026', '']), cname = pick(['NQ', 'NQ', 'es', 'ES', 'RP', 'CL', 'ZN', 'NIY', 'XYZ', '']) + pick(['Z6', 'Z6', 'Z26', 'H27', 'z6', '', 'Z126']);
  const [ct, cv] = pick([[0.25, 5], [0.25, 12.5], [0.01, 10], [0.015625, 15.625], [0, 0], ['NaN', 5], [0.25, -5]]);
  emit('trade.contract', { id: cid, name: cname, tickSize: ct, tickValue: cv }, () => TR.contractOf(cid, cname, Number(ct), Number(cv)));
  const clist = some(['SILZ6', 'SIZ6', 'siz6', 'SIH7', 'MGCZ6', 'GCZ6', 'NQZ6', 'MNQZ6', '', 'X'].map((name) => ({ id: `CON.F.US.${pick(['A', 'A', 'B'])}.Z26`, name, description: pick(['', 'Silver']), activeContract: pick([true, true, false]) })), 4), casked = pick(['SI', 'si', ' SIZ6 ', 'GC', 'NQ', 'GOLD', 'M', '']);
  emit('trade.pickContract', { asked: casked, list: clist }, () => TR.pickContract(casked, clist));
  // an open order that guards an open futures position (0.11.5)
  const pos = some([{ symbol: 'NQZ6', size: 1, type: 1 }, { symbol: 'nqz6 ', size: -2, type: 2 }, { symbol: 'ESZ6', size: 0, type: 1 },
    { symbol: 'BTCUSDT', size: 0.5 }, { symbol: 'NQZ6', size: 'x', type: '2' }, null, { symbol: 'ESZ6', size: 3, type: ' 1 ' }], 3);
  const po = maybe(0.9, () => ({ symbol: pick(['NQZ6', 'ESZ6', 'BTCUSDT', '', ' nqz6']), side: pick(['buy', 'sell', 'SELL', '']) }));
  const positions = rnd() < 0.1 ? pick([null, 'x', {}]) : pos;
  emit('trade.protects', { order: po ?? null, positions }, () => TR.protectsPosition(po, positions));
  const m = pick([NaN, 0, 1234567.891, -0.005, 0.005, 1e21, 999.995]);
  emit('trade.money', { x: Number.isNaN(m) ? 'NaN' : m }, () => TR.money(m));
}

// ---------------------------------------------------------------- when, plain
const ZONES = ['Africa/Lagos', 'America/New_York', 'Europe/London', 'Asia/Kolkata', 'Australia/Lord_Howe'];
const WW = ['in', 'at', 'on', 'today', 'tonight', 'tomorrow', 'morning', 'evening', 'next', 'this', 'monday', 'fri', 'thurs', 'sat', '6pm', '6', 'pm', '12am', '12:30', '9.15', '0930',
  'noon', 'midnight', '90', 'minutes', '2', 'hours', '1h30m', 'half', 'an', 'hour', 'and', '3', 'days', '2026-03-08', '02:30', '2027-02-29', '2026-11-01 01:30', '25:00', '13pm', 'someday'];
for (let i = 0; i < N(1); i++) {
  const tz = pick(ZONES); const now = Date.UTC(2026, int(0, 11), int(1, 28), int(0, 23), int(0, 59)); const t = text(WW, 4, [' ', ' ', ', ']);
  emit('when.resolve', { text: t, now, tz }, () => W.resolveWhen(t, now, tz));
  emit('when.clock', { text: t }, () => W.parseClock(t));
  emit('when.repeat', { text: t }, () => W.normRepeat(t));
  const mv = pick(['30', 45, '1.5 hours', '2h', '0', '5000', 'soon', null, '', ' 90 m ']);
  emit('when.minutes', { v: mv }, () => { const r = W.normMinutes(mv, 1, 1440); return Number.isNaN(r) ? 'NaN' : r; });
}
const PW = ['Logged', 'reminder', '[3f2a9c1e-1111-2222-3333-444455556666]', '(id 3f2a9c1e-1111-2222-3333-444455556666)', '#3f2a9c1e-1111-2222-3333-444455556666', 'set_reminder(title="x")',
  'remember(text="milk")', '(What I did: called x)', '```python\nprint(1)\n```', '```tool_code\nx()\n```', '<|im_end|>', '<think>hmm</think>', '**bold**', '| a | b |', '|---|---|', '- item', '1. step',
  'https://x.com/a', '[link](https://y.com)', '50%', 'Tom & Jerry', '—', '{"name":"x","args":{}}', 'iPhone', 'eBay', 'wait (just a sec)', ...ODD];
for (let i = 0; i < N(0.5); i++) {
  const t = text(PW, 8, [' ', ' ', '\n', '. ', ': ']);
  emit('plain', { text: t }, () => ({ reply: P.plainReply(t), memory: P.plainMemory(t), spoken: P.plainSpoken(t) }));
}

// ---------------------------------------------------------------- bots v2
const CAPTOOLS = ['web_search', 'browser_click', 'vault_list', 'make_document', 'run_command', 'read_log', 'email_send', 'trade_order', 'trade_stop_all', 'project_run', 'calendar_add',
  'on_laptop', 'call_api', 'mcp__a__b', 'update_plan', 'something', ''];
for (let i = 0; i < N(0.4); i++) {
  const b = { id: maybe(0.6, () => pick(['sp-x', '', '  b1  '])), v: maybe(0.5, () => pick([1, 2, '2'])), name: maybe(0.7, () => pick(['  Trader  ', '', 'x'.repeat(50), 'Ẹ'])), role: maybe(0.5, loose),
    access: maybe(0.6, () => pick([null, 'nonsense', { trading: 'write', web: 'read', email: 'bogus' }, {}])), home: maybe(0.5, () => pick(['pc', 'phone', 'mars'])), groups: maybe(0.4, () => pick([['web', 1], 'x'])),
    budget: maybe(0.5, () => ({ minutesPerDay: num(), callsPerDay: num(), moneyPerDay: num() })), triggers: maybe(0.4, () => [{ type: 'price', config: { a: 1 } }, { config: {} }, null, { id: 'x', type: 'email', enabled: false }]),
    notes: maybe(0.3, () => ['a', '', '  b  ', 3]), log: maybe(0.3, () => [{ at: '5', mission: 'm', text: 'did' }, { text: '' }, null]), state: maybe(0.3, () => pick(['paused', 'x'])), createdBy: maybe(0.3, () => pick(['atlas', 'x'])),
    updatedAt: maybe(0.5, num), extra: maybe(0.3, () => ({ keep: true })) };
  for (const k of Object.keys(b)) if (b[k] === undefined) delete b[k];
  emit('bots.normalize', { b, now: 1762900000000, id: 'gen-1' }, () => C.normalizeBot(b, 1762900000000, 'gen-1'));
  const tool = pick(CAPTOOLS);
  emit('bots.capability', { tool }, () => C.capabilityOf(tool));
  const nb = C.normalizeBot(b, 1, 'g');
  const access = maybe(0.3, () => ({ [pick(['web', 'trading', 'email'])]: pick(['read', 'write', 'off']) }));
  emit('bots.allows', { bot: nb, tool, access: access || null }, () => C.allows(nb, tool, () => true, access || null));
  emit('bots.allows', { bot: b, tool, access: access || null }, () => C.allows(b, tool, () => true, access || null));   // as it came, unreadable or not
  const bud = maybe(0.6, () => ({ callsPerDay: num(), minutesPerDay: num(), moneyPerDay: num() })) || null; const u = { day: 'd', calls: int(0, 400), ms: int(0, 8e6), money: int(0, 60), extraCalls: maybe(0.3, () => int(0, 10)), extraMs: maybe(0.3, () => int(0, 1e6)) };
  emit('bots.budget', { budget: bud, u }, () => C.budgetCheck(bud, u));
  const amount = num();
  emit('bots.money', { budget: bud, u, amount: Number.isNaN(amount) ? 'NaN' : amount }, () => C.moneyAllowed(bud, u, amount));
  const plan = text(['1.', '[x]', '[ ]', '- ', '* ', '\t', '  ', 'Search', 'Compare', '2.1)', '✓', '[X]', 'x'.repeat(30)], 10, [' ', '\n', '\n  ']);
  emit('bots.planTree', { text: plan }, () => C.parsePlanTree(plan));
  const j = { id: 'j', createdAt: maybe(0.5, () => 7), specialist: maybe(0.5, () => 'sp'), routine: maybe(0.3, () => 'r1'), parent: maybe(0.3, () => 'p1'), workMs: maybe(0.5, () => 100), v: maybe(0.3, () => pick([1, 2, 3])), dryRun: maybe(0.3, () => pick([true, null])), plan: maybe(0.5, () => [{ text: 'a' }, { text: 'b', depth: 1 }]), source: maybe(0.2, () => pick([{ type: 'trigger' }, {}])) };
  for (const k of Object.keys(j)) if (j[k] === undefined) delete j[k];
  emit('bots.mission', { j }, () => C.missionDefaults(JSON.parse(JSON.stringify(j))));
  const needs = rnd() < 0.3;
  emit('bots.dryRun', { tool, needs }, () => C.dryRunSkips(tool, needs));
}

// ---------------------------------------------------------------- sync, keyshare
for (let i = 0; i < N(0.3); i++) {
  const s = { name: maybe(0.6, () => pick(['King Anjy', '   ', '', 'Ẹ'])), tone: maybe(0.6, () => pick(['firm', 'gentle', null, 3])), quietStart: maybe(0.6, () => pick(['22:30', '23:00', '7'])),
    quietEnd: maybe(0.5, () => pick(['06:30', '6:05'])), graceMin: maybe(0.6, num), followUps: maybe(0.6, num) };
  for (const k of Object.keys(s)) if (s[k] === undefined) delete s[k];
  emit('sync.profile', { s }, () => ({ of: S.profileOf(s), untouched: S.untouchedProfile(S.profileOf(s)), fields: S.profileFields(s) }));
  const status = pick([0, 540, 401, 403, 404, 500, 503, 599, 600, 418]); const body = pick(['', '{"message":"Project is paused"}', 'could not find the function', 'restore your project', 'x']);
  emit('sync.problem', { status, body }, () => S.problem(status, body));
  const v = JSON.parse(JSON.stringify({ b: pick([1, 0.5, -12, 1e21, 'x', null, [1, { d: 2, c: null }]]), a: pick(['é', 'ſ', '😀', '\u2028', 'quote " \\ \n']), z: maybe(0.5, () => ({ y: 1, x: [true, false] })) }));
  emit('sync.canonical', { v }, () => S.canonical(v));
}

// ---------------------------------------------------------------- the small ones
const UW = ['Now:', 'Blocked:', 'Done today:', '**Needs:**', '23:30', '8.05', '7:15 pm', '–', 'Gym', 'stretch', 'Code Atlas', 'https://x.com', 'This sentence has many words', '- ', '• ', '1. ', '```',
  // (0.11.5: prices, rates, versions and seconds aren't times)
  '12.50', '1.0845', '0.11.4:', '12:30:45', '8.05 am', '8.05 -', '24:00', '9:60', '07:05,', '**leg day**', '—', ...ODD];
for (let i = 0; i < N(0.3); i++) {
  const t = Array.from({ length: int(1, 8) }, () => text(UW, 4, [' ', ' '])).join('\n');
  emit('uishape.split', { text: t }, () => U.split(t));
}
for (let i = 0; i < N(0.3); i++) {
  const name = pick(['photo.JPG', 'x.heic', 'logo.svg', 'clip.mp4', 'a.b/c', 'Dockerfile', 'README', 'x', '', 'q.SQL', 'deck.pptx', 'C:\\x\\y.pdf', 'archive.tar.gz']);
  const mime = pick(['', 'image/png', 'video/quicktime', 'application/pdf', 'text/plain', 'application/json', 'application/zip', 'IMAGE/SVG+XML', 'audio/x']);
  emit('attach.kind', { name, mime }, () => AT.kind(name, mime));
  const k = pick(['image', 'video', 'audio', 'pdf', 'text', 'docx', 'zip', 'binary']); const size = pick([0, 1000, 14680064, 14680065, 2147483648, 2147483649]); const style = pick(['gemini', 'openai', 'anthropic']); const chars = pick([0, 120000, 120001]);
  emit('attach.route', { k, size, style, chars }, () => { const r = AT.route(k, size, style, chars); return { route: r, note: AT.note(k, r, style === 'gemini' ? 'Gemini' : 'Claude') }; });
  const b = pick([0, 1023, 1024, 1536, 1048576, 3.5 * 1048576, 1073741824, 5e9]);
  emit('attach.size', { b }, () => AT.sizeText(b));
}
for (let i = 0; i < N(0.3); i++) {
  const inp = { t: pick(['tap', 'long', 'double', 'right', 'drag', 'scroll', 'text', 'key', 'act', 'nope', 3]), x: maybe(0.8, num), y: maybe(0.8, num), x2: maybe(0.5, num), y2: maybe(0.5, num), dy: maybe(0.5, num),
    text: maybe(0.4, () => pick(['hi', '', null, 5])), key: maybe(0.4, () => pick(['Ctrl+C', 'a;b', '', 'ENTER'])), act: maybe(0.4, () => pick(['home', 'nope', 'lock'])) };
  for (const k of Object.keys(inp)) if (inp[k] === undefined || Number.isNaN(inp[k])) delete inp[k];
  const w = pick([1, 100, 1080, 1920]); const h = pick([1, 100, 1080, 2400]);
  emit('link.input', { inp, w, h }, () => L.inputPlan(inp, w, h));
}
const VERS = ['0.10.2', '0.10.10', 'v1', '1.2.3-beta', 'x', '', null, '0.11', '0.11.0', ' 2 '];
for (let i = 0; i < N(0.3); i++) {
  const a = pick(VERS), b = pick(VERS);
  emit('updates.compare', { a, b }, () => UP.compareVersions(a, b));
  const latest = pick([null, '{"version":"0.11.0","versionCode":21,"url":"https://x/a.apk","sha256":"AB","notes":["one",2]}', { version: '0.12', url: 'http://x' }, { version: 'x', url: 'https://x' },
    { version: '0.11.5', versionCode: '26', url: 'https://x', sha256: 'a'.repeat(64), size: '7', builtFrom: 'abc' }]);
  emit('updates.latest', { latest }, () => UP.parseLatest(latest));
}
const FACTS = () => { const f = { time: maybe(0.7, () => 'Wed 18 Nov 02:30'), zone: maybe(0.5, () => 'Africa/Lagos'), battery: maybe(0.8, () => pick([4, 9.6, 15, 64, '50', ''])), charging: maybe(0.7, () => pick([true, false])),
  network: maybe(0.7, () => pick(['wifi', 'mobile', 'none', 'satellite'])), dnd: maybe(0.4, () => pick([true, false])), ringer: maybe(0.5, () => pick(['silent', 'vibrate', 'normal'])), audio: maybe(0.5, () => pick(['bluetooth', 'headphones', 'speaker'])),
  foreground: maybe(0.5, () => pick(['WhatsApp', 'x'.repeat(50)])), notifications: maybe(0.6, () => pick([0, 1, 3, '2'])), notifApps: maybe(0.3, () => ['A', 'B']), cpu: maybe(0.4, () => pick([10, 70, 95])), ram: maybe(0.4, () => pick([69.5, 91])),
  gpu: maybe(0.3, () => 75), thermal: maybe(0.4, () => pick(['cool', 'hot', 'very hot', 'warm'])), storageFreeGb: maybe(0.3, () => pick([0.2, 5])), metered: maybe(0.3, () => true), screenOn: maybe(0.3, () => pick([true, false])),
  ramTotalGb: maybe(0.2, () => 15.6), gpuName: maybe(0.2, () => 'RTX'), nextEvents: maybe(0.2, () => pick([['a', 'b', 'c', 'd'], 'x'])) };
  for (const k of Object.keys(f)) if (f[k] === undefined) delete f[k]; return f; };
for (let i = 0; i < N(0.3); i++) {
  const f = FACTS(); const c = { botsRunning: pick([0, 1, 3]), tradingRunning: rnd() < 0.3 };
  emit('around', { f, c }, () => ({ now: AR.nowLine(f), alerts: AR.alerts(f, c), detail: AR.detail(f) }));
}
for (let i = 0; i < N(0.3); i++) {
  const q = text(['from:anna', 'subject:"lunch plans"', 'is:unread', 'is:read', 'is:starred', 'after:2026-11-01', 'before:2026/1/2', 'to:x', 'cc:y', 'pizza', '"exact words"', 'foo:bar', 'é'], 5, [' ']);
  emit('mail.query', { q }, () => M.parseQuery(q));
  const html = text(['<p>Hello&nbsp;<b>there</b></p>', '<br>', '<li>item', '<a href="https://x.com">x</a>', '<a href="mailto:a@b">mail</a>', '<script>bad()</script>', '&amp;', '&#233;', '&eacute;', '&bogus;', '<td>a</td><td>b</td>', '<!-- c -->', 'text', '\r\n'], 6, ['', ' ', '\n']);
  emit('mail.html', { html }, () => M.htmlToText(html));
  const body = text(['Sounds good.', 'On Mon, 9 Nov 2026 at 10:00, Anna <a@x.org> wrote:', '> Lunch?', '-----Original Message-----', 'From: x', 'Sent: y', '________', 'reply', 'On Monday Anna', 'wrote:'], 6, ['\n']);
  emit('mail.strip', { body }, () => M.stripQuoted(body));
  const addrs = text(['Anna <a@x.org>', 'b@y.com', '"Smith, Anna" <s@x.org>', 'bad', 'x@y'], 3, [', ', '; ', ',']);
  emit('mail.split', { addrs }, () => M.splitAddresses(addrs));
  const email = pick(['king@gmail.com', 'x@OUTLOOK.com', 'a@corp.example', 'nobody', ' me@icloud.com ']);
  emit('mail.preset', { email }, () => M.presetFor(email));
}
for (let i = 0; i < N(0.3); i++) {
  const cmd = text(['npm', 'install', '-g', 'git', 'push', 'commit', '-m', '"x y"', 'python', '-m', 'pip', 'rm', '-rf', '.', 'node', 'a.js', '../x', 'C:\\x', '&&', '|', 'cargo', 'publish', '.venv/bin/python', 'sudo', 'curl', 'mystery', '~/x', '/s', '--prefix=../x', "'q'"], 5, [' ']);
  emit('projects.check', { cmd, venv: false }, () => PR.checkCommand(cmd, { hasVenv: false }));
  emit('projects.check', { cmd, venv: true }, () => PR.checkCommand(cmd, { hasVenv: true }));
  const p = pick(['src/app.js', '../x', 'a/./b', '.git/config', 'nul.', 'x:y', 'src\\lib\\x.py', '', '~/x', 'a /b', 'é/ſ.txt']);
  emit('projects.relPath', { p }, () => PR.relPath(p));
  emit('projects.name', { p }, () => PR.projectName(p));
}
const reqs = ['check my email every morning', 'post a reel on instagram daily', 'trade for me on bybit', 'do deep research on solar panels', 'every weekday at 8am send me news', 'remind me', 'each evening summarize', ''];
for (let i = 0; i < N(0.1); i++) {
  const r = pick(reqs) + pick(['', ' and then stop', '.', ' daily at 7']); const now = Date.UTC(2026, 10, 18, 9);
  emit('templates.match', { r }, () => BT.matchTemplates(r).map((m) => [m.template.id, m.score]));
  emit('templates.scheduleIn', { r, now }, () => BT.scheduleIn(r, now));
}
for (let i = 0; i < N(0.1); i++) {
  const list = Array.from({ length: int(0, 4) }, (_, k) => 'chat' + k).concat(maybe(0.5, () => ['bot:4f2a9c11-aaaa', 'laptop:77aa0011']) || []);
  const ref = pick([null, '', 'chat1', 'bot:4f2a9c11', 'bot:4f', '4f2a', 'laptop:77aa0011', 'nope:zzzz9999']);
  emit('aware.pick', { refs: list, ref }, () => { const p = AW.pick(list.map((r) => ({ ref: r })), ref); return p ? list.indexOf(p.ref) : null; });
}
const ks = ['AIzaSyA-test-key-one', 'AIzaSyB-test-key-two', 'gsk_x', 'sk-ant-y'];
for (let i = 0; i < N(0.05); i++) {
  const rec = { added: Object.fromEntries(some(ks, 3).map((k) => [k, int(1, 20)])), removed: Object.fromEntries(some(ks, 2).map((k) => [k, int(1, 20)])) };
  const seen = some(ks, 3), now = some(ks, 3), at = int(1, 50);
  // the removed map is keyed by fingerprints: turn the sampled keys into theirs
  const fp = async (r) => ({ added: r.added, removed: Object.fromEntries(await Promise.all(Object.entries(r.removed).map(async ([k, t]) => [await K.fingerprint(k), t]))) });
  const r2 = await fp(rec);
  const obs = await K.observe(r2, [...new Set(seen)], [...new Set(now)], at);
  const pres = await K.present(r2);
  out.push(JSON.stringify({ rule: 'keyshare', args: { rec: r2, seen: [...new Set(seen)], now: [...new Set(now)], at }, out: { observe: obs, present: pres, merge: K.merge(r2, obs) } }));
}

process.stdout.write(out.join('\n') + '\n');
