// On a Windows machine GitHub lends (fast-bench.yml, job trust): does the PC's line to the AI trust more than Node's did (FAST-R7)? The job has put an authority of its own
// into Windows' list, as some antivirus programs and companies do to read what goes over secure lines, and started a stand-in with its certificate. `proxy`: Windows' proxy
// setting points to nowhere. Two public pages without any words or key show that ordinary certificates are still taken by this line itself.
'use strict';
const { app, session } = require('electron'), fs = require('fs'), os = require('os'), path = require('path');
const mode = process.argv.at(-1), key = { headers: { authorization: 'Bearer pretend-key' } }, filter = 'https://filter.bench.test:9443/v1';
app.setPath('userData', fs.mkdtempSync(path.join(os.tmpdir(), 'trust-')));
app.whenReady().then(async () => {
  let old = 0; const line = require('../../desktop/fastnet.js').make(session, async (...a) => { old++; return fetch(...a); }, false), plain = session.fromPartition('plain', { cache: false });
  const tell = async (p) => { try { return String((await p).status); } catch (e) { return `refused (${(e.cause && e.cause.code) || e.message})`; } }, out = {}, bad = [];
  const want = (what, ok) => { if (!ok) bad.push(what); };
  const pages = ['https://github.com/robots.txt', 'https://good.sca1a.amazontrust.com/'];
  if (mode === 'proxy') {
    out.chromeAlone = await tell(plain.fetch(pages[0])); want("the proxy setting isn't in force, so this shows nothing", /PROXY/.test(out.chromeAlone));
  } else {
    out.chromeAlone = await tell(plain.fetch(filter, key)); want("Windows doesn't trust the planted authority, so this shows nothing", out.chromeAlone === '200');
    const seen = () => fs.readFileSync(process.env.TRUST_LOG, 'utf8').split('\n').filter(Boolean).length, n = seen();
    out.line = await tell(line.fetch(filter, key)); out.askedNode = old; out.keyArrived = seen() - n;
    want('the line took a certificate of the planted authority', out.line.startsWith('refused') && old === 1 && out.keyArrived === 0);
  }
  old = 0; out.pages = []; for (const p of pages) out.pages.push(await tell(line.fetch(p))); out.pagesByNode = old;
  want('an ordinary certificate was refused', out.pages.every((s) => s === '200') && old === 0);
  console.log('TRUST ' + mode + ' ' + JSON.stringify(out)); if (bad.length) console.error('TRUST failed: ' + bad.join('; ')); app.exit(bad.length ? 1 : 0);
}).catch((e) => { console.error('TRUST failed', e); app.exit(1); });
