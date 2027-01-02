// Atlas in the corner of the screen: drag it anywhere; click to talk. It stirs while Atlas listens or works.
import { Mind, setSource } from './mind.js';
const host = window.atlasHost;
const orb = new Mind(document.getElementById('o'), { size: 108 });
// the pointer is captured while dragging, so a quick drag that leaves the little window still moves it
let down = null, moved = false;
window.addEventListener('pointerdown', (e) => { if (e.button !== 0) return; down = { x: e.screenX, y: e.screenY }; moved = false; try { document.body.setPointerCapture(e.pointerId); } catch {} });
window.addEventListener('pointermove', (e) => {
  if (!down) return;
  const dx = e.screenX - down.x, dy = e.screenY - down.y;
  if (!moved && Math.hypot(dx, dy) < 4) return;
  moved = true; host.orbMoveBy(dx, dy); down = { x: e.screenX, y: e.screenY };
});
window.addEventListener('pointerup', () => { if (down && !moved) host.orbClicked(); down = null; });
window.addEventListener('pointercancel', () => { down = null; });
host.on('orb-state', (st) => {
  if (!st) return;
  // how much is in each cluster, never what: this little window is told numbers only
  if (st.mind) {
    const m = st.mind, some = (n, k) => Array.from({ length: Math.min(200, Number(n) || 0) }, () => ({ [k]: '·', status: 'open' }));
    setSource(() => ({ memories: some(m.memories, 'text'), tasks: some(m.tasks, 'title'), openStates: new Set(['open']), bots: some(m.bots, 'name'), accounts: some(m.accounts, 'name'), devices: some(m.devices, 'name'), apps: some(m.apps, 'name'),
      waiting: new Set(['needs']), running: 'busy', jobs: [...(m.needs ? [{ state: 'needs' }] : []), ...(m.busy ? [{ state: 'busy' }] : [])] }));
    return;
  }
  orb.setState(st.listening ? 'listening' : st.energy ? 'thinking' : 'idle'); orb.setLevel((st.level || 0) * 4);
});
// a test's copy of the installed app (netguard.js): its little window says so too
host.info().then((i) => { if (!i || !i.testMode) return; const t = document.createElement('div'); t.textContent = 'TEST'; Object.assign(t.style, { position: 'fixed', left: 0, right: 0, bottom: 0, textAlign: 'center', font: '700 12px/16px Segoe UI, sans-serif', color: '#1A1405', background: '#FFB020', pointerEvents: 'none' }); document.body.appendChild(t); }).catch(() => {});
