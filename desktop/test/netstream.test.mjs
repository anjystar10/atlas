// Reading an answer while it is still coming (R34): netstream.js between the two processes, and streamread.js putting each
// service's stream back together. Keys here are made up.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { EventEmitter } from 'node:events';
import { reader, errorCode } from '../renderer/streamread.js';
const { netStream, serve, client } = createRequire(import.meta.url)('../netstream.js');
const KEY = 'zq9-Wk3Lm8Pt5Rv2Xy7Ab', H = { Authorization: 'Bearer ' + KEY };
const answer = (parts, type = 'text/event-stream', status = 200) => async (_u, o) => new Response(new ReadableStream({
  async start(c) { for (const p of parts) { if (o.signal.aborted) return c.error(Object.assign(new Error('x'), { name: 'AbortError' })); if (p === 'die') return c.error(Object.assign(new Error('gone'), { cause: { code: 'ECONNRESET' } })); if (p === 'hang') { await new Promise((r) => o.signal.addEventListener('abort', r)); return c.error(Object.assign(new Error('x'), { name: 'AbortError' })); } c.enqueue(typeof p === 'string' ? new TextEncoder().encode(p) : p); await new Promise((r) => setTimeout(r, 1)); } c.close(); },
}), { status, headers: { 'content-type': type } });

test('words come in whole lines, with a key in them taken out even when it was cut in two', async () => {
  const got = []; const r = await netStream('https://a.test', { headers: H }, (p) => got.push(p), null, answer(['data: one ' + KEY.slice(0, 9), KEY.slice(9) + '\n', 'data: é'.slice(0, 7), '\n\ndata: end']));
  assert.ok(r.ok && r.streamed); assert.equal(got.join(''), 'data: one [key]\ndata: é\n\ndata: end\n'); for (const g of got) assert.ok(g.endsWith('\n'));
});
test('sound comes as it is; an error or an answer that is no stream comes whole', async () => {
  const got = []; const r = await netStream('https://a.test', { headers: H, binary: true }, (p) => got.push(...p), null, answer([new Uint8Array([1, 2, 3]), new Uint8Array([4])], 'audio/pcm'));
  assert.ok(r.streamed); assert.deepEqual(got, [1, 2, 3, 4]);
  const e = await netStream('https://a.test', { headers: H, binary: true }, () => assert.fail(), null, answer([`{"error":"bad key ${KEY}"}`], 'application/json', 401)); assert.equal(e.status, 401); assert.ok(!e.text.includes(KEY.slice(0, 8)));
  const j = await netStream('https://a.test', { headers: H }, () => assert.fail(), null, answer(['{"a":1}'], 'application/json')); assert.deepEqual([j.ok, !!j.streamed, j.text], [true, false, '{"a":1}']);
});
test('a connection that drops, hangs or is stopped says so', async () => {
  assert.deepEqual(await netStream('https://a.test', {}, () => {}, null, answer(['data: a\n', 'die'])), { status: 0, ok: false, error: 'ECONNRESET' });
  assert.equal((await netStream('https://a.test', { idle: 30 }, () => {}, null, answer(['data: a\n', 'hang']))).error, 'timed out');
  const c = new AbortController(); setTimeout(() => c.abort(), 20); assert.equal((await netStream('https://a.test', {}, () => {}, c.signal, answer(['data: a\n', 'hang']))).error, 'stopped');
});
test('a finished answer counts even when the connection is left open; a service that only says it is still working times out (R34-R7)', async () => {
  let got = ''; const t0 = Date.now(), r = await netStream('https://a.test', { idle: 5000 }, (p) => { got += p; }, null, answer(['data: {"a":1}\n\n', 'data: [DONE]\n\n', 'hang'])); assert.ok(r.ok && r.streamed); assert.match(got, /DONE/); assert.ok(Date.now() - t0 < 2000);
  assert.ok((await netStream('https://a.test', { idle: 5000 }, () => {}, null, answer(['event: message_stop\ndata: {"type":"message_stop"}\n\n', 'hang']))).ok);
  const alive = (line) => Array.from({ length: 200 }, () => line);
  for (const line of [': OPENROUTER PROCESSING\n\n', 'event: ping\ndata: {"type": "ping"}\n\n']) assert.equal((await netStream('https://a.test', { timeout: 60, idle: 60 }, () => {}, null, answer(alive(line)))).error, 'timed out');
});
test('after the page starts again, parts of an old request never land in a new one (R34-R8)', async () => {
  const main = new EventEmitter(), handlers = {}, pages = []; const sender = { id: 1, isDestroyed: () => false, send: (ch, ...a) => pages.at(-1).emit(ch, {}, ...a) };
  serve({ handle: (n, f) => { handlers[n] = f; }, on: (n, f) => main.on(n, f) }, () => true, async (u, o) => answer(Array.from({ length: 20 }, () => `data: ${u}\n`))(u, o));
  const open = () => { const page = new EventEmitter(); pages.push(page); return client({ on: (n, f) => page.on(n, f), send() {}, invoke: async (n, ...a) => handlers[n]({ sender }, ...a) }); };
  open().stream('https://old.test', {}, () => {}); let got = ''; await open().stream('https://new.test', {}, (d) => { got += d; }); assert.ok(!got.includes('old'), got); assert.equal(got.split('\n').length - 1, 20);
});
/** Two processes with a slow post between them: messages in order, the answer to a request by another way. */
function processes(doFetch, allowed = () => true) {
  const main = new EventEmitter(), page = new EventEmitter(), handlers = {};
  const sender = { id: 1, isDestroyed: () => false, send: (ch, ...a) => setTimeout(() => page.emit(ch, {}, ...a), 15) };
  serve({ handle: (n, f) => { handlers[n] = f; }, on: (n, f) => main.on(n, f) }, allowed, doFetch);
  return client({ on: (n, f) => page.on(n, f), send: (n, ...a) => main.emit(n, { sender }, ...a), invoke: async (n, ...a) => handlers[n]({ sender }, ...a) });
}
test('the answer counts as ended only when every part has arrived; stop ends it; a page that may not ask gets nothing', async () => {
  let got = ''; const p = processes(answer(['data: a\n', 'data: b\n', 'data: c\n'])); const r = await p.stream('https://a.test', {}, (d) => { got += d; }); assert.ok(r.ok); assert.equal(got, 'data: a\ndata: b\ndata: c\n');
  const q = processes(answer(['data: a\n', 'hang'])); assert.equal((await q.stream('https://a.test', {}, () => {}, (id) => setTimeout(() => q.stop(id), 30))).error, 'stopped');
  assert.equal((await processes(() => assert.fail(), () => false).stream('https://a.test', {}, () => assert.fail())).error, 'not allowed');
});

const feed = (style, events, text = [], secrets = [KEY]) => { const r = reader(style, secrets, (t) => text.push(t), () => {}, 0); const s = events.map((e) => (typeof e === 'string' ? e : `event: ${e.type || 'x'}\r\ndata: ${JSON.stringify(e)}\r\n\r\n`)).join(''); for (let i = 0; i < s.length; i += 7) r.part(s.slice(i, i + 7)); return r.done(); };
const part = (...parts) => ({ candidates: [{ content: { role: 'model', parts } }] });
test('Gemini: parts joined, thoughts left out, every signature kept where it stood', () => {
  const text = []; const { answer: a } = feed('gemini', [part({ text: 'Hm', thought: true }), part({ text: 'It is ' }), part({ text: 'five.' }), part({ functionCall: { name: 'read_log', args: { limit: 2 } }, thoughtSignature: 'S1' }), part({ functionCall: { name: 'forget', args: {} } }), { candidates: [{ content: { parts: [{ text: '', thoughtSignature: 'S2' }] }, finishReason: 'STOP' }] }], text);
  assert.deepEqual(a.candidates[0].content.parts, [{ text: 'Hm', thought: true }, { text: 'It is five.' }, { functionCall: { name: 'read_log', args: { limit: 2 } }, thoughtSignature: 'S1' }, { functionCall: { name: 'forget', args: {} } }, { text: '', thoughtSignature: 'S2' }]);
  assert.deepEqual(text, ['It is ', 'It is five.']); assert.equal(a.candidates[0].finishReason, 'STOP');
  assert.equal(feed('gemini', [{ promptFeedback: { blockReason: 'SAFETY' } }]).answer.promptFeedback.blockReason, 'SAFETY');
  assert.equal(feed('gemini', [part({ text: 'It is' })]).cut, true, 'it stopped before the end');
});
test('Claude: blocks by index, tool input in pieces, thinking and its signature; a tool call cut short never runs', () => {
  const start = { type: 'message_start', message: { role: 'assistant', content: [] } }, stop = (i) => ({ type: 'content_block_stop', index: i }), delta = (index, d) => ({ type: 'content_block_delta', index, delta: d });
  const tool = [{ type: 'content_block_start', index: 2, content_block: { type: 'tool_use', id: 't1', name: 'read_log', input: {} } }, delta(2, { type: 'input_json_delta', partial_json: '{"que' }), delta(2, { type: 'input_json_delta', partial_json: 'ry":"x"}' })];
  const text = []; const { answer: a } = feed('anthropic', [start, { type: 'content_block_start', index: 0, content_block: { type: 'thinking', thinking: '', signature: '' } }, delta(0, { type: 'thinking_delta', thinking: 'Hm' }), delta(0, { type: 'signature_delta', signature: 'SIG' }), stop(0), { type: 'ping' }, { type: 'content_block_start', index: 1, content_block: { type: 'text', text: '' } }, delta(1, { type: 'text_delta', text: 'Let me ' }), delta(1, { type: 'text_delta', text: 'look.' }), stop(1), ...tool, stop(2), { type: 'message_delta', delta: { stop_reason: 'tool_use' } }, { type: 'message_stop' }], text);
  assert.deepEqual(a.content, [{ type: 'thinking', thinking: 'Hm', signature: 'SIG' }, { type: 'text', text: 'Let me look.' }, { type: 'tool_use', id: 't1', name: 'read_log', input: { query: 'x' } }]); assert.equal(a.stop_reason, 'tool_use'); assert.deepEqual(text, ['Let me ', 'Let me look.']);
  assert.equal(feed('anthropic', [start, ...tool.slice(0, 2), { type: 'message_delta', delta: { stop_reason: 'max_tokens' } }, { type: 'message_stop' }]).broken, true);
  assert.deepEqual(feed('anthropic', [start, { type: 'error', error: { type: 'overloaded_error', message: 'Overloaded' } }]).code, 529);
});
test('OpenAI and the others like it: text and tool calls by index, or without one; comments and [DONE]', () => {
  const d = (delta, finish_reason = null) => ({ choices: [{ index: 0, delta, finish_reason }] });
  const text = []; const { answer: a } = feed('openai', [': waiting\n\n', d({ role: 'assistant', content: '' }), d({ content: 'It is ' }), d({ content: 'five.' }), d({ tool_calls: [{ index: 0, id: 'a', type: 'function', function: { name: 'read_log', arguments: '' } }] }), d({ tool_calls: [{ index: 0, function: { arguments: '{"limit"' } }] }), d({ tool_calls: [{ index: 0, function: { arguments: ':2}' } }, { index: 1, id: 'b', type: 'function', function: { name: 'forget', arguments: '{}' } }] }), d({}, 'tool_calls'), 'data: [DONE]\n\n'], text);
  assert.deepEqual(a.choices[0].message, { role: 'assistant', content: 'It is five.', tool_calls: [{ type: 'function', function: { name: 'read_log', arguments: '{"limit":2}' }, id: 'a' }, { type: 'function', function: { name: 'forget', arguments: '{}' }, id: 'b' }] }); assert.deepEqual(text, ['It is ', 'It is five.']);
  const two = feed('openai', [d({ tool_calls: [{ id: 'a', function: { name: 'x', arguments: '{}' } }] }), d({ tool_calls: [{ id: 'b', function: { name: 'y', arguments: '{}' } }] }), 'data: [DONE]\n\n']).answer.choices[0].message.tool_calls; assert.deepEqual(two.map((t) => t.function.name), ['x', 'y']);
  assert.equal(feed('openai', [d({ content: 'It' })]).cut, true); assert.equal(feed('openai', [{ error: { code: 502, message: 'x' } }]).code, 502); assert.equal(errorCode({ code: 'insufficient_quota' }), 429);
});
test('a key split over messages is never handed on, not even its beginning, and is out of the finished answer', () => {
  const text = []; const { answer: a } = feed('openai', [...`Your key is ${KEY}, keep it.`.match(/.{1,3}/g).map((content) => ({ choices: [{ delta: { content } }] })), { choices: [{ delta: {}, finish_reason: 'stop' }] }], text);
  for (const t of text) assert.ok(!t.includes(KEY.slice(0, 4)), t); assert.equal(a.choices[0].message.content, 'Your key is [key], keep it.');
});
test('a very long answer is not worked through again at every word (R34-R10)', () => {
  const text = 'This is one more sentence of a very long answer. '.repeat(1200); let seen = 0; const r = reader('openai', [KEY], (t) => { seen = t.length; }); const t0 = performance.now();
  for (const w of text.match(/[\s\S]{1,4}/g)) r.part(`data: ${JSON.stringify({ choices: [{ delta: { content: w } }] })}\n\n`); const ms = performance.now() - t0;
  assert.ok(ms < 1500, `${Math.round(ms)} ms of work for ${text.length} characters`); r.part('data: {"choices":[{"delta":{},"finish_reason":"stop"}]}\n\n'); assert.equal(r.done().answer.choices[0].message.content, text); void seen;
});

// ---- R42: the next question finds the line still there (the end of the transmission comes a moment after the last word)
import http from 'node:http';
test('the line is still there for the next question after a streamed answer', async () => {
  let lines = 0; const s = http.createServer((q, r) => { q.resume(); r.writeHead(200, { 'content-type': 'text/event-stream' }); r.write('data: {"a":1}\n\n'); r.write('data: [DONE]\n\n'); setTimeout(() => r.end(), 20); });
  s.on('connection', () => lines++); await new Promise((r) => s.listen(0, '127.0.0.1', r));
  const at = `http://127.0.0.1:${s.address().port}/`, pause = () => new Promise((r) => setTimeout(r, 60));
  try { for (let i = 0; i < 3; i++) { const r = await netStream(at, { body: '{}' }); assert.ok(r.streamed && r.at.head >= 0, JSON.stringify(r)); await pause(); } } finally { s.closeAllConnections(); s.close(); }
  assert.equal(lines, 1);
});
