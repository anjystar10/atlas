// Whose yes it is, and to what (renderer/yes.js): the cases the phone and Rust are held to as well, and that without Rust nothing is a yes.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import * as Y from '../renderer/yes.js';
import * as real_aware from '../renderer/aware.js';
import { his } from './hisyes.mjs';
import { only } from '../renderer/rules.js';
const aware = his(real_aware);

const F = JSON.parse(fs.readFileSync(new URL('../../tools/yes-fixtures.json', import.meta.url), 'utf8')), real = globalThis.atlasRules, here = !!real;
const ways = { 'yes.judge': (a) => { const { yes, always, no, why } = Y.judge(a); return { yes, always, no, why }; }, 'yes.put': Y.put, 'yes.heard': Y.heard, 'yes.answers': (a) => Y.answers(a.can, a.waiting), 'yes.mayPassOn': Y.mayPassOn, 'yes.saysAll': (a) => Y.saysAll(a.text), 'yes.sure': (a) => Y.sure(a.trust), 'yes.reached': Y.reached };

test('the shared cases, asked as the app asks them', { skip: here ? false : 'needs Rust (Windows, after npm ci)' }, () => {
  let n = 0;
  for (const c of F.cases) { if (!ways[c.rule] || c.name.startsWith('nobody')) continue; n++; assert.deepEqual(ways[c.rule](c.args), c.out, c.name); }
  assert.ok(n > 30);
  for (const v of F.views) { if (v.steps.some((s) => s.id)) continue; const s = new Y.Seen(); for (const x of v.steps) assert.equal(s.add(x.w, x.h, v.from * x.h, (a, b) => !!x.span && a >= x.span[0] && b <= x.span[1]), x.all, `${v.name} ${JSON.stringify(x)}`); }
});
test('what the whole app makes of it: a yes needs his hand, all of the request, and nothing newer', { skip: here ? false : 'needs Rust' }, () => {
  aware.use({ bots: { jobs: () => [], approve: () => true } });
  const ref = aware.addAsk('Email Bob the invoice', async () => ({ out: 'sent' })), token = aware.listAsks()[0].token;
  const asked = async ({ hand = true, last = true, all = true, text = 'yes' } = {}) => { await aware.brief(); aware.finishReply(`Shall I? [${ref}]`, undefined, () => last, () => all); aware.heard(text, { hand }); return aware.consent().yes; };
  return asked().then(async (ok) => { assert.equal(ok, true); assert.equal(await asked({ hand: false }), false); assert.match(aware.consent().why, /their own hand/); assert.ok(token); });
});
test('when Rust is gone, breaks, or answers nonsense, nothing is a yes', async () => {
  const says = [() => { throw new Error('broken'); }, () => 'nonsense', () => 'null', () => '{}', () => '[]', () => '7', () => '"yes"'];
  const { execFileSync } = await import('node:child_process'), url = (f) => new URL(f, import.meta.url).href;
  const script = (made) => `globalThis.atlasRules = ${made}; const Y = await import(${JSON.stringify(url('../renderer/yes.js'))}), A = await import(${JSON.stringify(url('../renderer/aware.js'))});
    A.heard('yes'); const s = new Y.Seen();
    process.stdout.write(JSON.stringify([A.consent().yes, A.consent().always, Y.judge({ text: 'yes', hand: true, trust: 'typed' }).yes, Y.put({ told: ['a'], newest: true, reached: true }).can.length, Y.heard({ only: ['a'], now: { can: ['a'] } }).can.length,
      Y.answers(['a'], ['a']), Y.mayPassOn({ answer: 'fifty', text: 'fifty', trust: 'typed', hand: true }), Y.saysAll('hi'), Y.reached({ seen: true, saidAll: true, text: 'hi' }), s.add(10, 10, 0, () => true), Y.closing('Shall I?', [{ token: 't', ref: 'chat1', what: 'Email Bob' }], 't').told.length, Y.sure('typed')]));`;
  for (const made of ['{ ready: () => false }', 'undefined', ...says.map((f) => `{ ready: () => true, call: ${f} }`)]) {
    const out = JSON.parse(execFileSync(process.execPath, ['--no-warnings', '--input-type=module', '-e', script(made)], { encoding: 'utf8', windowsHide: true }));
    assert.deepEqual(out.map((x) => x || false).map((x) => (x === 0 ? false : x)), Array(12).fill(false), made);
  }
});
test('a request is shown whole, from its first word, exactly as it will be sent (ONE-S1, S2, S5)', { skip: here ? false : 'needs Rust' }, () => {
  for (const c of F.closing) { const a = c.args; assert.deepEqual(Y.closing(a.reply, a.items, a.must, a.raw ?? a.reply), c.out, c.name); }
  for (const c of F.detail) if (c.args.most === undefined) assert.equal(Y.detailOf(c.args.tool, c.args.args, c.args.what, c.args.extra), c.out, c.name);
});
test('it is drawn as written: a star is a star, a link its whole address', async () => {
  const { renderReply } = await import('../renderer/md.js'), W = '**Waiting for your OK:**', detail = `Dear Bob,\n\n*stars*  and [my bank](https://evil.example/x?a=1&b=2)\n${W} <b>no</b>`, text = `**Shall** I?\n\n${W} Send “[a](http://b.c)”\n${detail}`;
  const html = renderReply(text, { text, asks: 13, written: 13, shown: [{ what: 'Send “[a](http://b.c)”', detail, note: '' }] });
  assert.match(html, /^<p><strong>Shall<\/strong> I\?<\/p><div class="asked">/); assert.ok(html.includes('*stars*  and [my bank](https://evil.example/x?a=1&amp;b=2)')); assert.ok(html.includes(`\n${W} &lt;b&gt;no&lt;/b&gt;`)); assert.ok(html.includes('Send “[a](http://b.c)”')); assert.doesNotMatch(html, /<a |<em>/);
  assert.equal(renderReply('*hi*', null), '<p><em>hi</em></p>');
});
test('no request can be made without all that it is about', () => {
  for (const d of [undefined, null, 7, {}]) assert.throws(() => real_aware.addAsk('Email Bob', async () => ({ out: 'sent' }), d), /without all/);
  assert.throws(() => real_aware.addAsk({ what: 'x' }, async () => {}, ''), /without all/);
});
/** The record of c, built as botbrowser.js builds it. */
const typed = (c) => (c.typed || []).reduce((record, field) => only('page.typed', () => ({ record, field }), () => null), c.typed ? { fields: [], cut: false } : null);
test('a step on a page shows what Atlas typed itself, never what stands there (ONE-S6 to S10)', { skip: here ? false : 'needs Rust' }, () => {
  for (const c of F.page) assert.equal(only('page.sends', () => ({ record: typed(c), earlier: !!c.earlier, press: c.press, link: c.link, pay: c.pay, page: c.page }), () => 'no Rust'), c.out, c.name);
  const src = fs.readFileSync(new URL('../botbrowser.js', import.meta.url), 'utf8'), sends = src.slice(src.indexOf('const typedBy'), src.indexOf('/** Whether [name] with [args]')); assert.ok(sends.length > 500); assert.doesNotMatch(sends, /VALUE_JS|innerText|\.value\b/, 'no value is read off the page');
});
test("a bot's card shows all of it above its buttons, that Atlas can't show what will be sent first of all", () => {
  const src = (f) => fs.readFileSync(new URL(f, import.meta.url), 'utf8'), ui = src('../renderer/botsui.js'), at = ui.indexOf('j.approval.detail)}</pre>'); assert.ok(at > 0 && at < ui.indexOf('Allow', at), 'botsui.js');
  for (const c of F.page) if (c.earlier || !c.typed) assert.match(c.out, /^Atlas can't show all that will be sent: it doesn't know for sure what it typed here\.\n/, c.name);
});
test('in the chat: the page step is shown with it, and what changed since is not what he allowed', { skip: here ? false : 'needs Rust' }, async () => {
  let says = 'What Atlas typed for this:\nMessage: I agree\nIt presses: Send'; const ran = [];
  const was = real_aware.src.browser, wasAutonomy = real_aware.src.autonomy; aware.use({ autonomy: null, mode: () => 'ask', browser: { check: async () => ({ what: 'Click “Send” on a.example', riskText: 'send' }), sends: async () => says, run: async (_i, _g, n) => { ran.push(n); return { out: 'done', step: 'Clicked' }; } } });
  const go = async () => { const ref = /\[(chat\d+)\]/.exec((await aware.run({ name: 'web', args: { action: 'click', target: '4' } })).out)[1]; await aware.brief(); const text = aware.finishReply(`Shall I? [${ref}]`); aware.heard('yes'); return { ref, text }; }, yes = async (ref) => (await aware.run({ name: 'answer_approval', args: { ref, yes: true } })).out;
  try {
    for (const a of aware.listAsks()) await aware.run({ name: 'answer_approval', args: { ref: a.ref, yes: false } });
    const a = await go(); assert.ok(a.text.endsWith('Click “Send” on a.example\n' + says), a.text); assert.equal(await yes(a.ref), 'done'); assert.deepEqual(ran, ['browser_click']);
    const b = await go(); says += '\nAmount: 500'; assert.match(await yes(b.ref), /page changed/); assert.equal(ran.length, 1); await aware.run({ name: 'answer_approval', args: { ref: b.ref, yes: false } });
    for (const gone of [null, "Atlas can't show all that will be sent: it doesn't know for sure what it typed here.\nIt presses: Send"]) { says = gone; const c = await go(); assert.match(c.text, /a yes here doesn't count/); assert.match(await yes(c.ref), /not allowed/); assert.equal(ran.length, 1); await aware.run({ name: 'answer_approval', args: { ref: c.ref, yes: false } }); }
  } finally { aware.use({ browser: was, autonomy: wasAutonomy }); }
});
test('without Rust he is told so, in the app\'s own words, and sees what waits (ONE-S3)', async () => {
  const { execFileSync } = await import('node:child_process'), url = (f) => JSON.stringify(new URL(f, import.meta.url).href);
  const out = execFileSync(process.execPath, ['--no-warnings', '--input-type=module', '-e', `const Y = await import(${url('../renderer/yes.js')}), A = await import(${url('../renderer/aware.js')}), R = await import(${url('../renderer/rules.js')});
    const S = { AWAITING_ANSWER: 'q', AWAITING_APPROVAL: 'a' }, job = { id: 'bot12345', goal: 'g', state: 'q', question: 'How many?' }; let given = 0;
    A.use({ S, bots: { visible: () => [job], helpers: () => [], job: () => job, answer: () => { given++; } } }); await A.brief(); A.heard('fifty', { hand: true });
    const r = (await A.run({ name: 'bots', args: { action: 'answer', id: 'bot12345', text: 'fifty' } })).out, one = A.finishReply('Hm.', 'Hm.', () => true, () => true);
    job.state = 'done'; const ref = A.addAsk('Email Bob', async () => { given++; return { out: 'sent' }; }, 'Dear Bob'); await A.brief(); const two = A.finishReply('Shall I? [' + ref + ']', undefined, () => true, () => true); A.heard('yes', { hand: true });
    await A.brief(); const no = (await A.run({ name: 'answer_approval', args: { ref, yes: true } })).out, three = A.finishReply('Hm.', 'Hm.', () => true, () => true);
    process.stdout.write(JSON.stringify({ OFF: Y.OFF, missing: Y.missing(), r, one, two, no, three, given, line: R.line(R.status()) }));`], { encoding: 'utf8', windowsHide: true, env: { ...process.env, NODE_OPTIONS: '' } });
  const o = JSON.parse(out); assert.equal(o.missing, true); assert.equal(o.given, 0, 'nothing went through'); assert.ok(o.r.includes(o.OFF), o.r); assert.doesNotMatch(o.r, /speech engine/);
  assert.equal(o.one, `${o.OFF}\n\nHm.`); assert.equal(o.two, `Shall I?\n\nEmail Bob\nDear Bob\n\n${o.OFF}`); assert.ok(o.no.includes(o.OFF.slice(0, -1)), o.no); assert.ok(o.three.includes(o.OFF)); assert.match(o.line, /don't count until Atlas is installed again/);
  assert.match(o.OFF, /Install Atlas again\. Until then, press Allow/);
  const hud = fs.readFileSync(new URL('../renderer/hud.js', import.meta.url), 'utf8'), at = hud.indexOf("if (yes && missing()) return termPrint('err', OFF);"); assert.ok(at > 0 && at < hud.indexOf('const saw = yes && SEEN.sawPrinted'), '/approve says it before anything about scrolling');
  assert.match(fs.readFileSync(new URL('../renderer/app.js', import.meta.url), 'utf8'), /if \(yesMissing\(\)\) toast\(NO_YES/, 'and so does Atlas when it starts');
});
