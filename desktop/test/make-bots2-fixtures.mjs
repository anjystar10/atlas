// Writes tools/bots2-fixtures.json from desktop/renderer/crew.js: the answers the phone's Crew.kt must give too.
// Run: node desktop/test/make-bots2-fixtures.mjs   (then both test suites check them)
import fs from 'node:fs';
import * as C from '../renderer/crew.js';
const tools = ['web_search', 'read_page', 'browser_read', 'browser_click', 'browser_fill_login', 'vault_list', 'make_document', 'run_command', 'look_at_screen',
  'read_log', 'set_reminder', 'email_read', 'email_send', 'trade_quote', 'trade_order', 'trade_stop_all', 'project_read', 'project_run', 'calendar_events', 'phone_alarm',
  'on_laptop', 'mcp__github__create_issue', 'call_api', 'update_plan', 'finish', 'spawn_agent', 'verdict', 'some_new_tool', ''];
const now = 1762900000000;
const bots = [
  { id: 'sp-research', name: 'Research Bot', role: 'Finds things out', instructions: 'Search widely.', groups: ['web'], notes: ['likes sources'], updatedAt: 5 },
  { name: '  Trader  ', v: 2, role: 'Trades', access: { trading: 'write', web: 'read', email: 'bogus' }, home: 'pc', budget: { minutesPerDay: 30, callsPerDay: '50', moneyPerDay: 20 }, triggers: [{ type: 'price', config: { symbol: 'BTCUSDT', above: 100000 } }, { config: {} }], icon: '📈' },
  { id: 'b-inbox', name: 'Inbox', v: 2, state: 'paused', createdBy: 'atlas', budget: { minutesPerDay: 99999, callsPerDay: -4 }, log: [{ at: 1, mission: 'm1', text: 'Triaged 12 emails' }, { text: '' }], extra: { keep: true } },
  {},
  { id: 'sp-x', v: 2, access: null, groups: ['web'], name: 'Normalised v1' },
  { id: 'b-y', v: 2, access: 'nonsense', name: 'Bad access' },
];
const fx = {
  capabilityOf: tools.map((t) => ({ tool: t, out: C.capabilityOf(t) })),
  defaultAccess: C.defaultAccess(),
  normalizeBot: bots.map((b, i) => ({ in: b, now, id: 'gen-' + i, out: C.normalizeBot(b, now, 'gen-' + i) })),
  allows: [],
  narrowAccess: [
    { parent: null, child: { web: 'write', email: 'write' }, out: null },
    { parent: { web: 'read', browser: 'write', trading: 'off' }, child: { web: 'write', browser: 'read', trading: 'write' }, out: null },
    { parent: { web: 'write' }, child: null, out: null },
  ],
  budgetCheck: [
    { budget: null, u: { day: 'd', calls: 0, ms: 0, money: 0 } },
    { budget: { callsPerDay: 10, minutesPerDay: 5 }, u: { day: 'd', calls: 10, ms: 0, money: 0 } },
    { budget: { callsPerDay: 10, minutesPerDay: 5 }, u: { day: 'd', calls: 3, ms: 300000, money: 0 } },
    { budget: { callsPerDay: 10, minutesPerDay: 5 }, u: { day: 'd', calls: 10, ms: 0, money: 0, extraCalls: 5 } },
    { budget: { callsPerDay: 10, minutesPerDay: 5 }, u: { day: 'd', calls: 1, ms: 400000, money: 0, extraMs: 600000 } },
  ],
  moneyAllowed: [
    { budget: null, u: { money: 0 }, amount: 1 }, { budget: { moneyPerDay: 50 }, u: { money: 20 }, amount: 30 }, { budget: { moneyPerDay: 50 }, u: { money: 20 }, amount: 31 },
  ],
  agentSlice: [[300, 7200000], [3, 10000], [0, 0]].map(([c, m]) => ({ callsLeft: c, msLeft: m, out: C.agentSlice(c, m) })),
  usageToday: [{ u: { day: '2026-11-12', calls: 4, ms: 9, money: 1, extraCalls: 2 }, day: '2026-11-12' }, { u: { day: '2026-11-11', calls: 4 }, day: '2026-11-12' }, { u: null, day: '2026-11-12' }],
  dayOf: [[1762900000000, 60], [1762900000000, -480], [1762905600000, 60]].map(([ms, off]) => ({ ms, offsetMin: off, out: C.dayOf(ms, off) })),
  parsePlanTree: [
    '1. [x] Search for reviews\n2. [ ] Compare prices',
    'Find the products\n  [x] Search Jumia\n  [ ] Search Konga\n    - read the specs\nWrite the report',
    '\tTab step\n- bullet [x] not done mark\n* [X] Starred done\n1.2) [x] Numbered sub\n\n   \n' + 'x'.repeat(250),
    '',
  ].map((t) => ({ text: t, out: C.parsePlanTree(t) })),
  userSaid: ['yes', 'Yes please go ahead', 'ok', 'okay sure', 'go ahead', 'do it', '👍', 'no', "don't", 'Nope', 'stop that', 'wait a sec', 'maybe later?', 'what is it?', '', '  …yes', 'not now', 'approve', 'never mind'].map((t) => ({ text: t, out: C.userSaid(t) })),
  consent: ['yes', 'please approve it', 'ok, always allow that', 'yes from now on', 'no, wait', "don't send it", 'what did the bot find?', '', '👍 go', 'sure thing', 'Deny it', 'fine by me', 'can you check it first', 'Yes’ please', "please don't do it", "i don't think you should do it", 'never allow that', 'not ok', 'ok do it', 'i said do it', 'it is not fine, stop', 'sure, send it',
    // pasted or quoted content, questions, and a later no never count as a yes (0.11.3)
    'what does this mean: "ok go ahead and send the money"', 'he wrote “yes please” — who is he?', '> sure, send it\nwhat is this?', 'summarize this email:\nHi, please confirm. Thanks',
    'translate "yes" to french', '`yes`', '```\nok\n```\nwhat is this', 'is it ok?', 'ok so what did it find?', "ok but don't send it", 'okay, wait, no', "yes... actually no, don't",
    'sure — but not now', "fine, don't do it", 'nein, nicht ok', 'pas ok', "yes, and don't forget to cc john", 'yes. what did it find?', '> quoted\nyes go ahead', 'ok, always allow that. thanks!', 'he said "ok" but go ahead',
    // the HUD's /approve and /deny for something Atlas asked in the chat (hud.js decide)
    'Yes, go ahead: “Cancel the BTC order and reply no to Bob”', 'No, don\'t: “Send it, yes”',
    // a yes to something that is itself a cancel or stop; "no problem" isn't a no
    'yes, cancel it', 'ok, stop the bot', 'yes, no problem', 'no problem, go ahead', 'No wahala, do it', 'no problem', 'ok, never mind', 'sure, not yet',
    // the user's own Nigerian English: yeses without a comma, and refusals straight after a yes word (0.11.4)
    'no wahala do it', 'no problem send it', 'ok no wahala', 'sharp', 'Sharp sharp!', 'oya', 'oya do it', 'ok send am', 'send am', 'do am', 'carry go', 'yes o', 'yes o, go ahead',
    'k', 'kk.', 'yea', 'yh', 'ofc', 'of course', 'absolutely', 'please do',
    'ok no', "ok don't", 'ok wait', 'yes wait', 'sure not now', 'of course not', 'absolutely not', 'oya no', 'no o', 'no abeg', "don't send am", 'make you no do am',
    'no send am', 'sharp drop in btc, what now', 'k8s is down', 'please do not', 'no no wahala',
    'yes but not that one', 'ok abeg no', 'okay leave it', 'oya leave am', 'alright forget it', 'yes, maybe', 'yes, not him', 'yes o', 'yes abeg', 'oya', 'yes, not a problem', 'abeg no wahala, do it',
    // a yes that refuses a part (R22-R9), and what only looks like one
    'yes but not Bob', 'yes but skip that one', 'yes, leave the rest', 'okay later', 'yes, forget Bob', 'Yes, but please don’t include Bob', 'yes to Anna, not Bob', 'ok, send it and not to Bob',
    "yes and don't send Bob's", 'yes, except Bob', 'yes please skip Bob', 'yes, everyone apart from Bob', 'sure, do it later', 'yes but without the attachment', 'oya, forget Tunde', 'yes and no', 'ok though leave Bob', 'send it and🙏forget Bob',
    'yes, leave a message', 'sure, not a problem', "ok and don't worry", 'yes but hurry', 'yes but use the blue one', 'ok, translate it', 'yes, send Bob the notes', 'go ahead and send it', 'yes, I forgot, go ahead',
    // a no on a later line (R22-R11), but not in what he quoted there; a yes there still doesn't count
    'Yes!\n\nActually no', 'yes\nnot Bob', 'Yes\nStop', 'ok, send it\nthanks.\nWait', 'yes\n> no, never', 'yes\n"don\'t send it" is what he wrote', 'yes\n```\nno\n```', 'yes, send it\nThanks a lot', 'yes\nno wahala', 'what is this\nyes',
    // more partial refusals (R22-R10), and what isn't one
    'send it to everyone but Bob', 'yes to all but Bob', 'yes, anything but the invoice', 'send it to all of them but Bob', 'send it to Anna not Bob', 'yes, without Bob', 'yes, excluding Bob', 'yes, instead of Bob use Anna', 'yes, you can skip Bob',
    "ok, I won't include Bob", 'yes, make you no send Bob', 'yes but comot Bob', 'okay, in a bit', 'yes, tomorrow', 'yes, leave Bob out', 'yes, unless it is Bob', "yes, Bob shouldn't get it", "ok, you can't send it to Bob",
    'sure, why not', "yes, I don't see why not", 'yes and do not forget to cc John', "yes, I can't wait", "it's not urgent, but yes", 'yes, book it for tomorrow', "yes, it hasn't gone yet", 'yes, and don\'t forget to cc John', 'oya send am', 'yes but quickly', "yes, that's not a problem", "ok, it doesn't matter", 'yes, that is not a problem👍not a problem'].map((t) => ({ text: t, out: C.consent(t) })),
  dryRunSkips: [['web_search', false], ['browser_click', true], ['email_send', false], ['email_read', false], ['trade_order', false], ['trade_quote', false], ['make_document', false], ['mcp__x__y', false], ['browser_fill_login', false]]
    .map(([t, n]) => ({ tool: t, needsApproval: n, out: C.dryRunSkips(t, n) })),
  missionDefaults: [
    { in: { id: 'j1', createdAt: 7, specialist: 'sp-research', workMs: 1000, plan: [{ text: 'a', done: false }] } },
    { in: { id: 'j2', createdAt: 8, routine: 'r1' } },
    { in: { id: 'j3', createdAt: 9, parent: 'j1' } },
    { in: { id: 'j4', v: 2, bot: 'b-inbox', source: { type: 'trigger', ref: 'tr-0', at: 3 }, cost: { calls: 2, tokensIn: 10, tokensOut: 5, ms: 3 }, verify: { status: 'passed', rounds: 1, notes: [] }, dryRun: true, plan: [] } },
  ],
};
const norm = fx.normalizeBot.map((x) => x.out);
for (const b of norm) for (const t of tools) fx.allows.push({ botIndex: norm.indexOf(b), tool: t, access: null, out: C.allows(b, t, () => true) });
// what a record's access means when it can't be read, or isn't there (R13-R14)
const map = { trading: 'write', web: 'read' }, old = { id: 'o', name: 'Old', groups: ['web'] };
const records = { 'a map': { v: 2, access: map }, 'an empty map': { v: 2, access: {} }, 'unknown words': { v: 2, access: { trading: 'yes', web: 1 } }, text: { v: 2, access: 'write' }, 'empty text': { ...old, access: '' }, 'a number': { v: 2, access: 7 }, zero: { ...old, access: 0 },
  true: { v: 2, access: true }, false: { ...old, access: false }, 'an empty list': { v: 2, access: [] }, 'a list': { ...old, access: ['trading'] }, 'only an id': { id: 'x' }, nothing: {}, 'v2 without one': { id: 'x', v: 2, name: 'X' }, 'v2 without one, with groups': { ...old, v: 2 }, 'an unreadable version': { ...old, v: 'x' }, 'groups that are no list': { ...old, groups: 'web' },
  'an old one': old, 'an old one that says so': { ...old, v: 1 }, 'an old one with no group ticked': { ...old, groups: [] }, 'null, a built-in bot': { ...old, v: 2, access: null } };
fx.accessOf = Object.entries(records).flatMap(([what, bot]) => ['trade_order', 'trade_quote', 'web_search', 'some_new_tool', 'finish'].flatMap((tool) => [null, { trading: 'write', web: 'write' }].map((access) => ({ what, bot, tool, access, out: C.allows(bot, tool, () => true, access) }))));
fx.startAccess = [records['an old one'], records['an old one with no group ticked'], records['null, a built-in bot'], records['a map'], records.text].map((bot) => ({ bot, out: C.startAccess(bot) }));
fx.allows.push({ botIndex: 1, tool: 'trade_order', access: { trading: 'read' }, out: C.allows(norm[1], 'trade_order', null, { trading: 'read' }) });
// no record (null) is never "every tool" (R26); and what a job may use, worked out from the jobs that started it
for (const t of tools) { fx.allows.push({ botIndex: null, tool: t, access: null, out: C.allows(null, t, () => true) }); }
fx.allows.push({ botIndex: null, tool: 'trade_order', access: { trading: 'write' }, out: C.allows(null, 'trade_order', () => true, { trading: 'write' }) });
const team = [{ id: 'off', access: { trading: 'off', web: 'write' } }, { id: 'on', access: { trading: 'write' } }, { id: 'v1', groups: ['web'] }, { id: 'builtin', v: 2, access: null }, { id: 'unread', v: 2, access: 'write' }, { id: 'lost', access: { trading: 'write' }, remade: true }];
const chains = { 'an Atlas job under a bot': [{ bot: 'atlas', specialist: 'atlas', parent: 'p' }, { bot: 'off', specialist: 'off' }], 'an Atlas job under Atlas under a bot': [{ specialist: 'atlas', parent: 'p' }, { bot: 'atlas', specialist: 'off' }], plain: [{}], 'plain, named atlas': [{ bot: 'atlas' }], 'an agent of a plain job': [{ parent: 'p' }, {}], 'a bot': [{ bot: 'off', specialist: 'off' }], 'an old job': [{ specialist: 'on' }], 'a bot from before access maps': [{ bot: 'v1' }],
  'an agent of a bot': [{ parent: 'p' }, { bot: 'off' }], 'an agent with less': [{ parent: 'p', access: { web: 'read' } }, { bot: 'on' }], 'no record': [{ bot: 'gone' }], 'no record, with an access of its own': [{ bot: 'gone', access: { trading: 'write' } }],
  'an agent whose bot has no record': [{ parent: 'p', access: { trading: 'write' } }, { bot: 'gone' }], 'a helper bot under one with no record': [{ parent: 'p', specialist: 'on' }, { bot: 'gone' }], 'a built-in bot': [{ bot: 'builtin' }], 'a bot whose access can\'t be read': [{ bot: 'unread' }], 'an agent of one whose access can\'t be read': [{ parent: 'p', specialist: 'unread', access: { trading: 'write' } }, { bot: 'unread' }], 'an agent with more than its bot': [{ parent: 'p', specialist: 'off', access: { trading: 'write' } }, { bot: 'off' }], 'a bot remade after its settings were lost': [{ bot: 'lost' }], 'an agent of a remade bot': [{ parent: 'p', specialist: 'on' }, { bot: 'lost' }], 'the job that started it is gone': [{ parent: 'p' }],
  'a bot whose starter is gone': [{ parent: 'p', bot: 'on' }], nothing: [] };
fx.team = team; fx.mayUse = [];
for (const [name, chain] of Object.entries(chains)) for (const v1 of [true, false]) for (const tool of ['trade_order', 'trade_quote', 'web_search', 'note', 'finish', 'some_new_tool'])
  fx.mayUse.push({ name, chain, tool, v1, missing: C.recordMissing(chain, team), out: C.mayUse(chain, team, tool, () => v1) });
for (const n of fx.narrowAccess) n.out = C.narrowAccess(n.parent, n.child);
for (const b of fx.budgetCheck) b.out = C.budgetCheck(b.budget, b.u);
for (const m of fx.moneyAllowed) m.out = C.moneyAllowed(m.budget, m.u, m.amount);
for (const u of fx.usageToday) u.out = C.usageToday(u.u, u.day);
for (const m of fx.missionDefaults) m.out = C.missionDefaults(JSON.parse(JSON.stringify(m.in)));
fs.writeFileSync(new URL('../../tools/bots2-fixtures.json', import.meta.url), JSON.stringify(fx, null, 1) + '\n');
console.log('wrote', Object.keys(fx).map((k) => `${k}:${Array.isArray(fx[k]) ? fx[k].length : 1}`).join(' '));
