// Run by Electron itself, the version Atlas uses: the same question asked the old way (atlas-one's own netstream.js on Node's fetch) and the new way (fastnet.js),
// with what each version sends. Between questions he is quiet for 8 s. Prints the time to the first word in ms, and how many lines were opened.
'use strict';
const { app, session } = require('electron'), fs = require('fs'), path = require('path');
const [root, before, after, port] = process.argv.slice(-4), url = `https://service.bench.test:${port}/v1/chat/completions`, wait = (ms) => new Promise((r) => setTimeout(r, ms));
const { netStream } = require(path.join(root, 'desktop/netstream.js')), old = require(path.join(root, '../before/desktop/netstream.js')).netStream, line = require(path.join(root, 'desktop/fastnet.js')).make(session, undefined, false, (q, cb) => cb(q.hostname === 'service.bench.test' ? 0 : -3)), body = (d, n) => fs.readFileSync(path.join(d, n + '.json'), 'utf8');
app.whenReady().then(async () => {
  // (the stand-in's own certificate is accepted here only, above)
  const lines = async () => Number(await (await line.fetch(`https://service.bench.test:${port}/lines`)).text());
  const first = async (text, f, stream = f === fetch ? old : netStream) => { const t = performance.now(); let at = 0; const r = await stream(url, { headers: { 'content-type': 'application/json' }, body: text }, () => { at = at || performance.now() - t; }, null, f); if (!r.ok) throw new Error(JSON.stringify(r)); return at; };
  const med = (a) => Math.round(a.sort((x, y) => x - y)[a.length >> 1]), run = async (name, text, f, ahead) => {
    const a = []; for (let i = 0; i < 3; i++) { await wait(8000); if (ahead) { line.warm(url); await wait(1500); } a.push(await first(text, f)); } return med(a);
  };
  const out = {};
  for (const q of ['plain', 'mail', 'trade', 'doubt']) {
    const big = body(before, q), small = body(after, q); await session.fromPartition('atlas-ai', { cache: false }).closeAllConnections();
    out[q] = { before: await run(q, big, fetch), lineOnly: await run(q, big, line.fetch, true), lessOnly: await run(q, small, fetch), now: await run(q, small, line.fetch, true) };
  }
  const shut = () => session.fromPartition('atlas-ai', { cache: false }).closeAllConnections();
  await shut(); const coldBig = await first(body(before, 'plain'), line.fetch); await shut();
  const cold = await first(body(after, 'plain'), line.fetch), then = await first(body(after, 'plain'), line.fetch), n0 = await lines();
  await shut(); line.warm(url); await wait(1500); const ahead = await first(body(after, 'plain'), line.fetch), n1 = await lines();
  Object.assign(out, { line: { coldAndEverything: Math.round(coldBig), cold: Math.round(cold), stillOpen: Math.round(then), openedAhead: Math.round(ahead), linesForAheadAndQuestion: n1 - n0 } });
  // >>> a line that is gone (FAST-R7): the service dropped it while he was quiet, and the PC was asleep. The question still gets its answer, once, on one new line
  const count = async (what) => Number(await (await line.fetch(`https://service.bench.test:${port}/${what}`)).text());
  const gone = async (how) => {
    await first(body(after, 'plain'), line.fetch); const n = await count('lines'), q = await count('asked'); await how(); await wait(1500);
    const ms = Math.round(await first(body(after, 'plain'), line.fetch)); return { ms, answered: (await count('asked')) - q, newLines: (await count('lines')) - n };
  };
  out.gone = { dropped: await gone(async () => { await (await line.fetch(`https://service.bench.test:${port}/drop`)).text(); }), slept: await gone(() => line.fresh()) };
  const whole = [out.gone.dropped, out.gone.slept].every((g) => g.answered === 1 && g.newLines === 1);
  console.log('BENCH ' + JSON.stringify(out)); app.exit(whole && out.line.linesForAheadAndQuestion === 1 && out.plain.now < out.plain.before ? 0 : 1);
}).catch((e) => { console.error('BENCH failed', e); app.exit(1); });
