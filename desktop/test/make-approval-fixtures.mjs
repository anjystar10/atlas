// Writes the "approvals" part of tools/link-fixtures.json, which both apps must agree on (run after a change to
// renderer/approvalid.js: node test/make-approval-fixtures.mjs).
import fs from 'node:fs';
import { sha256, detailOf, fingerprint, judge, fits, aboutLevel, aboutBudget, DETAIL_MAX } from '../renderer/approvalid.js';
// what a reply asks is Rust's to say (renderer/yes.js): run this with --import ./test/rust.mjs, where `npm ci` has built it
import { closing, answers as answered } from '../renderer/yes.js';
if (!globalThis.atlasRules) throw new Error('needs the Rust rules: see above');
const file = new URL('../../tools/link-fixtures.json', import.meta.url), fx = JSON.parse(fs.readFileSync(file, 'utf8'));
const waiting = { req: 'r-2', fp: 'f'.repeat(64) };
const shown = [['Email Bob', '', 'a1'], ['Pay 500 dollars', 'amount: 500\nto: Shop “É” 😀', 'b2'], ['Run this command on your PC: del x', '', ''], ['a', 'b|1:c', 'd'], ['a|1:b', 'c', 'd'], ['', '', '']];
const details = [['run_command', { command: 'Get-Date; Remove-Item C:\\x', timeout_s: 60 }, 'Run this command on your PC: Get-Date; Remove-Item C:\\x (60)', ''],
  ['send_sms', { to: '+2348012345678', text: 'line one\nline two é' }, 'Text +2348012345678: “line one', ''], ['open_link', { url: 'tel:123' }, 'Open tel:123 (starts a call)', ''],
  ['tap', { element: 4 }, 'Tap “Send”', ''], ['email_send', { draft_id: 'd1' }, 'Send the email “Hi” to a@b.c', 'To: a@b.c\nSubject: Hi\n\nHello'], ['trade_order', { qty: 1 }, 'BUY 1 BTC', ''],
  ['write_file', { path: 'a.txt', text: 'x'.repeat(DETAIL_MAX + 50) }, 'Write the file a.txt', ''], ['mcp__a__b', { on: true, list: ['b', 'a'], n: { z: 1, a: 'q"' }, none: null, empty: '' }, 'Use a: b', ''], [null, {}, 'Buy it', '']];
const answers = [{ allow: true, req: 'r-2', fp: waiting.fp }, { allow: true, req: 'r-1', fp: waiting.fp }, { allow: true, req: 'r-2', fp: 'e'.repeat(64) }, { allow: true }, { allow: true, req: 'r-2' }, { allow: true, fp: waiting.fp },
  { allow: true, req: '', fp: '' }, { allow: false }, { allow: false, req: 'r-1', fp: 'x' }, { allow: 'true', req: 'r-2', fp: waiting.fp }, {}];
const bob = { token: 'b', ref: 'bot:11aa', what: 'Send the email “Dinner” to Bob', detail: '' }, pay = { token: 'p', ref: 'bot:22bb', what: 'Pay 500 dollars', detail: 'to: Shop\namount: 500' }, long = { token: 'l', ref: 'chat3', what: 'Write the file a.txt', detail: 'text: ' + 'z'.repeat(700) };
const fifty = { token: 'f', ref: 'bot:33cc', what: 'Pay 50', detail: '' };
const cutShort = { token: 'c', ref: 'bot:44dd', what: 'Write the file b.txt', detail: 'text: hi\n…(50 more characters)' }, endless = { token: 'n', ref: 'chat5', what: 'Send the email “Long” to Bob', detail: 'y'.repeat(20001) };
const replies = [['A bot wants to email Bob. OK? [bot:11aa]', [bob, pay], null], ['Paris.', [bob, pay], null], ['Pay 500 dollars, OK?', [bob, pay, fifty], null], ['It asks: “Pay 500 dollars”. OK?', [pay, fifty], null], ['It wants to pay the shop. [bot:22bb]', [pay, fifty], null],
  ['Shall I pay 500 dollars to Shop?', [fifty, pay], null], ['Two things: [bot:11aa] and [chat3]', [bob, long], null], ['Shall I? [bot:11aa]', [bob, pay], 'p'], ['Send the email "Dinner" to Bob?', [bob, pay], 'b'], ['- Pay 50', [fifty, pay], null],
  ['OK?', [long], 'l'], ['OK?', [bob], 'gone'], ['', [], null], ['[chat9] x', [bob], null], ['x', [{ token: 'e', ref: 'chat1', what: '', detail: '' }], null],
  // not all of it can be shown: a yes to it, or to what stands beside it, doesn't count (V127-R4)
  ['OK? [bot:44dd]', [cutShort], null], ['OK? [chat5]', [endless], null], ['Both? [bot:11aa] [bot:44dd]', [bob, cutShort], null]];
const words = ['yes', 'yes, go Autopilot', 'ok ask me less', "don't ask again", 'yes give it more', 'increase its budget', 'yes, more details please', 'let the trading bot have more', 'autopilots'];
fx.approvals = {
  closing: replies.map(([reply, items, must]) => ({ reply, items, must, out: closing(reply, items, must) })),
  answered: [[['a'], ['a', 'b']], [['a', 'b'], ['b']], [['a', 'b'], ['a', 'b']], [['a'], ['a']], [['a'], []], [[], ['a']]].map(([told, waiting]) => ({ told, waiting, out: answered(told, waiting) })),
  words: words.map((text) => ({ text, level: aboutLevel(text), budget: aboutBudget(text) })),
  sha256: ['', 'abc', 'é😀'.repeat(30)].map((text) => ({ text, hex: sha256(text) })),
  fingerprints: shown.map(([what, detail, action]) => ({ what, detail, action, fp: fingerprint(what, detail, action) })),
  details: details.map(([tool, args, what, extra]) => ({ tool, args, what, extra, detail: detailOf(tool, args, what, extra) })),
  fits: [[600, 0], [601, 0], [300, 300], [300, 301]].map(([w, d]) => ({ what: w, detail: d, fits: fits('x'.repeat(w), 'y'.repeat(d)) })),
  answers: [...answers.map((m) => ({ waiting, m })), { waiting: null, m: answers[0] }, { waiting: null, m: { allow: false } }].map((c) => ({ ...c, out: judge(c.waiting, c.m) })),
};
fs.writeFileSync(file, JSON.stringify(fx, null, 1) + '\n');
