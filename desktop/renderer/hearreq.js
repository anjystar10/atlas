// A recording the phone sent, written down on this laptop and answered over the encrypted link (hear_req, hear_reply).
// Apart from linkwire.js so it can be tested: what it says about how sure it was decides what a yes may do on the phone.
import { createParts } from './hearparts.js';
/** [hear]: the laptop's engine; [ready]: whether it's running and switched on; [reply](to, fields). */
export function createHearReq({ hear, ready, reply }) {
  const parts = createParts();
  return async function hearReq(m) {
    if (!m.tid) return;
    const back = (o) => Promise.resolve(reply(m.from, { tid: m.tid, ...o })).catch(() => {});
    try {
      const rec = parts.add(m); if (!rec) return;
      if (!ready()) throw new Error('Atlas Hearing is not running on the laptop');
      const r = await hear(rec.wav, rec.hint, rec.language);
      await back(r && r.ok ? { text: r.text, language: r.language, unsure: r.unsure !== false } : { error: (r && r.error) || 'no answer', unsupported: !!(r && r.unsupported), busy: !!(r && r.loading) });
    } catch (e) { await back({ error: e.message || String(e), unsupported: false }); }
  };
}
