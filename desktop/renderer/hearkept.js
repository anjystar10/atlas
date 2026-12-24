// A recording no speech service could write down, kept so he needn't say it again (board item R22). The phone's copy is
// HearKept.kt, which keeps it encrypted on the phone; here it stays in this window's memory and never touches the disk,
// the log or sync. It goes when it has been written down, when he deletes it, after 30 minutes, or when Atlas closes.
// What it says counts as unsure (hearsure.js): a "yes" said earlier never approves anything later.

export const KEEP_MS = 30 * 60_000, KEEP_MOST = 3;
let items = [], n = 0, timer = null;
const subs = new Set();
const changed = () => { for (const f of subs) { try { f(); } catch {} } };
export const onChange = (f) => { subs.add(f); return () => subs.delete(f); };
function sweep(now = Date.now()) {
  const left = items.filter((k) => now - k.at < KEEP_MS);
  if (left.length !== items.length) { items = left; changed(); }
  clearTimeout(timer); timer = null;
  if (items.length) { timer = setTimeout(sweep, Math.max(1000, items[0].at + KEEP_MS - now)); timer.unref?.(); }
}
/** Keeps [data] (whatever writing it down needs). The oldest goes when there are more than three. */
export function keep(data, seconds, now = Date.now()) { const k = { id: ++n, at: now, seconds, data }; items = [...items, k].slice(-KEEP_MOST); sweep(now); changed(); return k.id; }
/** What's kept, oldest first. */
export function list(now = Date.now()) { sweep(now); return items.map(({ id, at, seconds }) => ({ id, at, seconds })); }
export const get = (id) => { sweep(); return (items.find((k) => k.id === id) || {}).data || null; };
export function drop(id) { const left = items.filter((k) => k.id !== id); if (left.length !== items.length) { items = left; changed(); sweep(); } }

const long = (s) => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, '0')}`;
/** The bar shown while something is kept: Try Again writes it down and sends it, Delete removes it. */
export function bar({ retry, send, toast }) {
  let el = null, busy = false;
  const draw = () => {
    const k = list().at(-1);
    if (!k) { if (el) el.remove(); el = null; return; }
    if (!el) {
      el = document.createElement('div'); el.className = 'card'; el.id = 'hearkept'; el.setAttribute('role', 'status');
      el.style.cssText = 'position:fixed;left:50%;bottom:104px;transform:translateX(-50%);z-index:60;display:flex;gap:12px;align-items:center;max-width:560px;padding:12px 16px';
      el.innerHTML = '<span class="grow"></span><button class="btn danger" data-k="del">Delete</button><button class="btn primary" data-k="again">Try Again</button>';
      el.onclick = async (e) => {
        const what = e.target.closest && e.target.closest('[data-k]')?.dataset.k, now = list().at(-1); if (!what || !now || busy) return;
        if (what === 'del') return drop(now.id);
        busy = true; draw();
        try { const words = await retry(now.id); if (words) await send(words); else toast('There were no words in that recording.'); }
        catch (err) { toast(err.message || String(err), 4000); } finally { busy = false; draw(); }
      };
      document.body.appendChild(el);
    }
    // it opens by itself, so a click meant for something else mustn't delete the only copy (steady.js: seen for 0.7 s first)
    el.querySelector('[data-k=del]').dataset.yes = 'kept:' + k.id;
    el.querySelector('span').textContent = busy ? 'Writing it down…' : `I kept what you said (${long(k.seconds)}). It's only in this PC's memory, for 30 minutes.`;
    for (const b of el.querySelectorAll('button')) b.disabled = busy;
  };
  onChange(draw); draw();
}
