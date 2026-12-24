// A recording the phone sent, written down on this laptop and answered over the encrypted link (hear_req, hear_reply).
// Apart from linkwire.js so it can be tested: what it says about how sure it was decides what a yes may do on the phone.
import { createParts } from './hearparts.js';
/** [hear]: the laptop's engine; [ready]: whether it's running and switched on; [reply](to, fields). */
/** The phone gives up long before this (30 s at most); the rest allows for clocks that differ. */
export const TOO_OLD_MS = 150_000;
export function createHearReq({ hear, ready, reply, now = Date.now }) {
  const parts = createParts();
  return async function hearReq(m) {
    if (!m.tid) return;
    if (typeof m.at === 'number' && now() - m.at > TOO_OLD_MS) return;   // waited for while this laptop slept: nobody wants it now, so it isn't listened to
    const back = (o) => Promise.resolve(reply(m.from, { tid: m.tid, ...o })).catch(() => {});
    try {
      const rec = parts.add(m); if (!rec) return;
      if (!ready()) throw new Error('Atlas Hearing is not running on the laptop');
      const r = await hear(rec.wav, rec.hint, rec.language);
      await back(r && r.ok ? { text: r.text, language: r.language, unsure: r.unsure !== false } : { error: (r && r.error) || 'no answer', unsupported: !!(r && r.unsupported), busy: !!(r && r.loading) });
    } catch (e) { await back({ error: e.message || String(e), unsupported: false }); }
  };
}
