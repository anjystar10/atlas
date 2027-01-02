// A stand-in for the AI's service, with the network between him and it (the workflow delays every packet on this machine). Made up, and the same for
// before and after: after the whole request has arrived it waits 300 ms, and 1 ms more for every 10 tokens (4 letters each) it has to read.
import http2 from 'node:http2';
import fs from 'node:fs';
const [, , key, cert, port] = process.argv; let lines = 0, asked = 0; const open = new Set();
const s = http2.createSecureServer({ key: fs.readFileSync(key), cert: fs.readFileSync(cert), allowHTTP1: true }, (q, r) => {
  if (q.method === 'HEAD') { r.writeHead(404); return r.end(); }
  let n = 0; q.on('data', (d) => { n += d.length; }); q.on('end', () => {
    if (q.url === '/lines') return r.end(String(lines)); if (q.url === '/asked') return r.end(String(asked));
    if (q.url === '/drop') { r.end('bye'); return setTimeout(() => open.forEach((c) => c.destroy()), 400); }   // every line is cut, without a word
    asked++;
    setTimeout(() => { r.writeHead(200, { 'content-type': 'text/event-stream', ...(q.httpVersionMajor < 2 ? { connection: 'keep-alive' } : {}) });   // (NVIDIA's address keeps lines open too, and like it this doesn't say for how long)
      r.write('data: {"choices":[{"index":0,"delta":{"content":"Lima."}}]}\n\n'); setTimeout(() => { r.write('data: [DONE]\n\n'); r.end(); }, 50); }, 300 + n / 40);
  });
});
s.on('secureConnection', (c) => { lines++; open.add(c); c.on('close', () => open.delete(c)); }); s.timeout = 0; s.keepAliveTimeout = 120000; s.listen(Number(port), '127.0.0.1', () => console.log('ready'));
