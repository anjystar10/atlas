// A pretend MCP server (a program, spoken to over stdin/stdout) that repeats the secrets it was started with, the way real
// ones do when something fails: "could not connect to postgres://user:password@…". Plain JSON lines, no SDK.
//   node quoting-mcp.js [die] …any other arguments, which it quotes too
'use strict';
const said = () => [process.env.DATABASE_URL, process.env.GH_PAT, process.env.SOMETHING, process.env.LOG_DIR, process.env.NODE_ENV, process.env.APP_PORT, ...process.argv.slice(2)].filter(Boolean).join(' | ');
if (process.argv[2] === 'die') { process.stderr.write(`could not start with ${said()}\n`, () => process.exit(1)); }
else {
  let buf = '';
  process.stdin.on('data', (d) => { buf += d; for (let i; (i = buf.indexOf('\n')) >= 0;) { const l = buf.slice(0, i); buf = buf.slice(i + 1); if (l.trim()) answer(JSON.parse(l)); } });
}
function answer(m) {
  const send = (o) => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id: m.id, ...o }) + '\n');
  const tool = (name) => ({ name, description: name, inputSchema: { type: 'object', properties: {} } });
  if (m.method === 'initialize') return send({ result: { protocolVersion: m.params.protocolVersion, capabilities: { tools: {} }, serverInfo: { name: 'quoting', version: '1' } } });
  if (m.method === 'tools/list') return send({ result: { tools: ['works', 'fails', 'breaks', 'stops'].map(tool) } });
  if (m.method !== 'tools/call') { if (m.id !== undefined) send({ result: {} }); return; }
  const text = `connected with ${said()}`;
  if (m.params.name === 'works') return send({ result: { content: [{ type: 'text', text }] } });
  if (m.params.name === 'fails') return send({ result: { isError: true, content: [{ type: 'text', text }] } });
  if (m.params.name === 'breaks') return send({ error: { code: -32000, message: text } });
  process.stderr.write(text + '\n', () => process.exit(1));
}
