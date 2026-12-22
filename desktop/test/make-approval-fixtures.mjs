// Writes the "approvals" part of tools/link-fixtures.json, which both apps must agree on (run after a change to
// renderer/approvalid.js: node test/make-approval-fixtures.mjs).
import fs from 'node:fs';
import { sha256, detailOf, fingerprint, judge, fits, closing, answered, aboutLevel, aboutBudget, DETAIL_MAX } from '../renderer/approvalid.js';
const file = new URL('../../tools/link-fixtures.json', import.meta.url), fx = JSON.parse(fs.readFileSync(file, 'utf8'));
const waiting = { req: 'r-2', fp: 'f'.repeat(64) };
const shown = [['Email Bob', '', 'a1'], ['Pay 500 dollars', 'amount: 500\nto: Shop “É” 😀', 'b2'], ['Run this command on your PC: del x', '', ''], ['a', 'b|1:c', 'd'], ['a|1:b', 'c', 'd'], ['', '', '']];
const details = [['run_command', { command: 'Get-Date; Remove-Item C:\\x', timeout_s: 60 }, 'Run this command on your PC: Get-Date; Remove-Item C:\\x (60)', ''],
  ['send_sms', { to: '+2348012345678', text: 'line one\nline two é' }, 'Text +2348012345678: “line one', ''], ['open_link', { url: 'tel:123' }, 'Open tel:123 (starts a call)', ''],
  ['tap', { element: 4 }, 'Tap “Send”', ''], ['email_send', { draft_id: 'd1' }, 'Send the email “Hi” to a@b.c', 'To: a@b.c\nSubject: Hi\n\nHello'], ['trade_order', { qty: 1 }, 'BUY 1 BTC', ''],
  ['write_file', { path: 'a.txt', text: 'x'.repeat(DETAIL_MAX + 50) }, 'Write the file a.txt', ''], ['mcp__a__b', { on: true, list: ['b', 'a'], n: { z: 1, a: 'q"' }, none: null, empty: '' }, 'Use a: b', ''], [null, {}, 'Buy it', '']];
const answers = [{ allow: true, req: 'r-2', fp: waiting.fp }, { allow: true, req: 'r-1', fp: waiting.fp }, { allow: true, req: 'r-2', fp: 'e'.repeat(64) }, { allow: true }, { allow: true, req: 'r-2' }, { allow: true, fp: waiting.fp },
  { allow: true, req: '', fp: '' }, { allow: false }, { allow: false, req: 'r-1', fp: 'x' }, { allow: 'true', req: 'r-2', fp: waiting.fp }, {}];
const bob = { token: 'b', what: 'Send the email “Dinner” to Bob', detail: '' }, pay = { token: 'p', what: 'Pay 500 dollars', detail: 'to: Shop\namount: 500' }, long = { token: 'l', what: 'Write the file a.txt', detail: 'text: ' + 'z'.repeat(700) };
const replies = [['It wants to send the email "Dinner" to  **Bob**. OK?', [bob, pay], null], ['Paris.', [bob, pay], null], ['pay 500 dollars?', [bob, pay], null], ['Pay 500 dollars (to: Shop amount: 500)?', [pay], null],
  ['Shall I?', [bob, pay], 'p'], ['Shall I pay 500 dollars or send the email “Dinner” to Bob?', [bob, pay], 'b'], ['OK?', [long], 'l'], ['OK?', [bob], 'gone'], ['', [], null], ['x', [{ token: 'e', what: '', detail: '' }], null]];
const words = ['yes', 'yes, go Autopilot', 'ok ask me less', "don't ask again", 'yes give it more', 'increase its budget', 'yes, more details please', 'let the trading bot have more', 'autopilots'];
fx.approvals = {
  closing: replies.map(([reply, items, must]) => ({ reply, items, must, out: closing(reply, items, must) })),
  answered: [[['a'], ['a', 'b']], [['a', 'b'], ['b']], [['a', 'b'], ['a', 'b']], [['a'], []], [[], ['a']]].map(([told, waiting]) => ({ told, waiting, out: answered(told, waiting) })),
  words: words.map((text) => ({ text, level: aboutLevel(text), budget: aboutBudget(text) })),
  sha256: ['', 'abc', 'é😀'.repeat(30)].map((text) => ({ text, hex: sha256(text) })),
  fingerprints: shown.map(([what, detail, action]) => ({ what, detail, action, fp: fingerprint(what, detail, action) })),
  details: details.map(([tool, args, what, extra]) => ({ tool, args, what, extra, detail: detailOf(tool, args, what, extra) })),
  fits: [[600, 0], [601, 0], [300, 300], [300, 301]].map(([w, d]) => ({ what: w, detail: d, fits: fits('x'.repeat(w), 'y'.repeat(d)) })),
  answers: [...answers.map((m) => ({ waiting, m })), { waiting: null, m: answers[0] }, { waiting: null, m: { allow: false } }].map((c) => ({ ...c, out: judge(c.waiting, c.m) })),
};
fs.writeFileSync(file, JSON.stringify(fx, null, 1) + '\n');
