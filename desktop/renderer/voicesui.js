// Me → Voices: extra, free voices to hear, download, use and delete. They run on this PC (voices/ in the main process).
// Atlas has its own voice, the one he settled on: nothing here is recommended over it, highlighted or put first by name.
// Everything here starts with his own press: clicks made by scripts are ignored, and Atlas's AI has no tool for any of it.
import * as voice from './voice.js';
import { pref, setPref } from './store.js';
import { DANIEL_DELETE, DANIEL_OFFER } from './speech.js';
const host = window.atlasHost;

const MB = (n) => (n >= 1e9 ? (n / 1e9).toFixed(1) + ' GB' : Math.max(1, Math.round(n / 1e6)) + ' MB');
let showAll = false, drawn = null, playing = null, hooked = false;

/** A line about how a voice stands, in plain words. */
export function standing(v, inUse) {
  if (v.busy) return v.got >= v.total ? 'Checking the files…' : `Downloading: ${MB(v.got)} of ${MB(v.total)}`;
  if (v.installed) return inUse ? "Atlas's voice now" : 'On this PC, ready to use';
  if (v.stopped) return v.waiting > 0 ? `Stopped at ${MB(v.waiting)} of ${MB(v.size)}` : 'Stopped before it began';
  return `${MB(v.size)} to download`;
}
/** Which voices to show before "Show All": the ones here or on their way, then the best few by the model's own grades. */
export function shortList(voices) {
  const top = voices.filter((v) => v.installed || v.busy || v.stopped || v.frees > 0);
  for (const v of [...voices].sort((a, b) => rank(a.grade) - rank(b.grade))) { if (top.length >= 5) break; if (!top.includes(v)) top.push(v); }
  return top.sort((a, b) => b.installed - a.installed);
}
const rank = (g) => { const i = ['A', 'A-', 'B-', 'C+', 'C'].indexOf(g); return i < 0 ? 9 : i; };

function hush() { if (playing) { playing.a.pause(); URL.revokeObjectURL(playing.url); const p = playing; playing = null; p.done(); } }
async function hear(v, button, ui) {
  if (playing && playing.id === v.id) return hush();
  hush(); voice.hush();
  try {
    const s = await voice.deviceAsk('sample', v.id); const url = URL.createObjectURL(new Blob([s.bytes], { type: s.mime })), a = new Audio(url);
    playing = { id: v.id, a, url, done: () => { const b = document.querySelector(`[data-voice="${v.id}"] .hear`); if (b) b.textContent = 'Hear It'; } }; button.textContent = 'Stop';
    a.onended = hush; await a.play();
  } catch (e) { hush(); ui.toast("The sample couldn't be played: " + e.message); }
}

export function row(v, ui, inUse, downloading) {
  const { h, esc, toast, sheet } = ui;
  const r = h(`<div class="item voice" data-voice="${esc(v.id)}"><div class="grow"><div class="t">${esc(v.name)}</div><div class="m">${esc(v.accent)} ${esc(v.gender)} · ${esc(v.about)}</div>
    <div class="m stand ${v.problem ? 'bad' : inUse ? 'accent' : ''}">${esc(v.problem ? "Didn't work: " + v.problem : standing(v, inUse))}</div></div><div class="row acts"></div></div>`);
  const acts = r.querySelector('.acts');
  const btn = (label, cls, fn) => { const b = h(`<button class="btn sm ${cls}">${esc(label)}</button>`); b.setAttribute('aria-label', `${label}: ${v.name}`); b.onclick = (e) => { if (e.isTrusted) fn(b); }; acts.appendChild(b); return b; };
  const ask = async (op) => { try { await voice.deviceAsk(op, v.id); } catch (e) { toast(e.message, 6000); } };
  if (v.sample) btn(playing && playing.id === v.id ? 'Stop' : 'Hear It', 'ghost hear', (b) => hear(v, b, ui));
  if (v.busy) {
    r.querySelector('.grow').appendChild(h(`<div class="vbar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.round((v.got / v.total) * 100)}"><i style="width:${((v.got / v.total) * 100).toFixed(1)}%"></i></div>`));
    btn('Stop', '', () => ask('cancel'));
  } else if (v.installed) {
    if (inUse) btn('Stop Using', '', () => { voice.stopDevice(); ui.render(true); }); else btn('Use', '', () => use(v, ui));
  } else {
    btn(v.stopped ? 'Carry On' : 'Download', '', () => ask('download'));
    if (v.stopped && !downloading) btn('Discard', '', () => ask('discard'));   // (its files may be the ones arriving now)
  }
  // also for what's left of a voice that couldn't be deleted whole
  if (!v.busy && v.frees > 0 && !downloading) btn('Delete', 'danger', async () => {
    if (!(await sheet({ title: `Delete ${v.name}?`, body: `${v.id === voice.DANIEL && v.installed ? DANIEL_DELETE + ' ' : ''}This frees ${MB(v.frees)}. ${inUse ? 'Atlas goes back to the voice it had before. ' : ''}You can download it again any time.`, primary: 'Delete', danger: true }))) return;
    if (pref('voiceDevice', '') === v.id) voice.stopDevice(); await ask('remove');
  });
  return r;
}
/** Me → Voice: Daniel, who speaks when Atlas's own voice can't. The same row as in Voices: his own press downloads or deletes him. */
let daniel = null;
export function renderDaniel(col, ui) { daniel = { box: ui.h('<div class="list" style="margin-top:14px"></div>'), ui }; col.appendChild(daniel.box); drawDaniel(); }
/** Once, when he is first needed and isn't here: the same row, with his own Download button, in a box of its own. */
export function offerDaniel(ui) { return ui.sheet({ ...DANIEL_OFFER, primary: '', secondary: 'Not Now', onOpen: (o) => { const at = ui.h('<div></div>'); o.querySelector('.actions').before(at); renderDaniel(at, ui); } }); }
function drawDaniel() {
  const { box, ui } = daniel, st = voice.device.status, v = st && st.voices.find((x) => x.id === voice.DANIEL); if (!v) return box.replaceChildren();
  box.replaceChildren(ui.h(`<div>Backup Voice<div class="small muted">${v.installed ? "Daniel speaks when Atlas's own voice can't, and for everything while Natural Voice is off. English only." : `Atlas has no backup voice yet. Download Daniel, and he speaks when Atlas's own voice can't, even offline. Until then those answers stay on the screen.`}</div></div>`), row(v, ui, (voice.deviceInUse() || {}).id === v.id, st.downloading));
}
export function use(v, ui) { voice.useDevice(v.id); voice.preview('device', v.id); ui.render(true); }

/** Draws the Voices section into [col]. */
export function renderVoices(col, ui) {
  const { h, esc } = ui;
  col.appendChild(h('<div class="eyebrow" id="voices">Voices</div>'));
  const card = h('<div class="card"></div>'); col.appendChild(card); drawn = { card, ui };
  if (!hooked) { hooked = true; host.on('voices-changed', async () => { await voice.refreshDevice(); if (drawn && drawn.card.isConnected) draw(); if (daniel && daniel.box.isConnected) drawDaniel(); }); }
  draw(); voice.refreshDevice().then(() => { if (drawn && drawn.card === card) draw(); });

  function names() {
    const box = h('<div style="margin-top:18px">How Names Are Said</div>'), ta = h('<textarea class="field" rows="3" style="width:100%;margin-top:8px" placeholder="Anjy = AN-jee" aria-label="How names are said"></textarea>');
    ta.value = voice.saidNames(); ta.onchange = () => setPref('voiceNames', ta.value);
    const wrap = h('<div></div>'); wrap.append(box, ta, h('<p class="small muted" style="margin-top:6px">One per line: the name, =, then how it sounds. Write it in syllables with the loud one in capitals (Tunde = TOON-day), or as a word that sounds the same (Anjy = Angie). For the voices in this section.</p>'));
    return wrap;
  }
  function draw() {
    drawn = { card, ui };
    const typing = card.contains(document.activeElement) && document.activeElement.tagName === 'TEXTAREA' ? document.activeElement : null;
    const st = voice.device.status; const list = card.querySelector('.list'), keep = typing && card.querySelector('.names');
    if (!st) { card.replaceChildren(h('<p class="muted" style="margin:0">Looking at your voices…</p>')); return; }
    const used = (voice.deviceInUse() || {}).id || null;
    // a download moving along changes one line and one bar; the buttons (and the one he has focused) stay as they are
    const shape = JSON.stringify([showAll, used, st.speed, st.voices.map((v) => [v.installed, v.busy, v.stopped, v.frees > 0, v.problem])]);
    if (list && card.dataset.shape === shape) {
      for (const v of st.voices) { const r = v.busy && card.querySelector(`[data-voice="${v.id}"]`); if (!r) continue; const pc = (v.got / v.total) * 100, bar = r.querySelector('.vbar'); r.querySelector('.stand').textContent = standing(v, false); bar.setAttribute('aria-valuenow', Math.round(pc)); bar.firstElementChild.style.width = pc.toFixed(1) + '%'; }
      return;
    }
    card.dataset.shape = shape;
    const now = st.voices.find((v) => v.id === used);
    const head = h(`<div class="voices-head"><div style="font:400 22px var(--serif)">${now ? esc(now.name) + ' is speaking for Atlas' : 'Other voices to try'}</div>
      <p class="muted" style="margin:4px 0 8px">${now ? '' : 'Atlas keeps the voice it has now. These are extras, and one only speaks if you press Use. '}They're free, English only, and run on this PC: no key, and no internet once downloaded. What they say stays here. ${now ? "If it ever fails, or the answer is in another language, Atlas's own voice takes over. Stop Using goes back to it." : ''}</p></div>`);
    const l = h('<div class="list"></div>'); for (const v of showAll ? st.voices : shortList(st.voices)) l.appendChild(row(v, ui, v.id === used, st.downloading));
    const foot = h('<div class="voices-foot"></div>');
    const more = h(`<button class="btn sm ghost">${showAll ? 'Show Fewer' : `Show All ${st.voices.length}`}</button>`); more.onclick = () => { showAll = !showAll; draw(); }; foot.appendChild(more);
    foot.appendChild(h(`<p class="small muted" style="margin:8px 0 0">${st.speed ? `On this PC, speech is made about ${st.speed.times} times faster than it's spoken.` : 'On a laptop like this one, speaking usually starts within a second of the answer being ready, or about two if Atlas has been quiet for a while.'} It uses about half a gigabyte of memory while speaking, and gives it back two minutes later.${st.voices.some((v) => v.installed) ? '' : ' The first download brings the shared parts; after it, most voices are under 1 MB each.'}</p>`));
    const lic = h('<details style="margin-top:8px"><summary class="small muted" style="cursor:pointer">Who made these voices</summary><div class="small muted" style="margin-top:6px"></div></details>');
    for (const c of st.credits) { const d = h(`<div style="margin-top:4px">${esc(c.text)} <a href="#">${esc(c.licence)}</a></div>`); d.lastElementChild.onclick = (e) => { e.preventDefault(); host.openExternal(c.url); }; lic.lastElementChild.appendChild(d); }
    foot.appendChild(lic);
    // while he's typing a name, only what's above the box is drawn again
    if (keep) { list.replaceWith(l); card.querySelector('.voices-head').replaceWith(head); card.querySelector('.voices-foot').replaceWith(foot); return; }
    // the keyboard keeps its place, and an open list of credits stays open
    const at = card.contains(document.activeElement) ? document.activeElement : null, spot = at && at.closest('[data-voice]')?.dataset.voice, label = at && at.textContent, open = !!card.querySelector('details[open]');
    const n = names(); n.className = 'names'; card.replaceChildren(head, l, foot, n); if (open) lic.open = true;
    if (spot) { const bs = [...card.querySelectorAll(`[data-voice="${spot}"] button`)]; window.atlasHost.hand.own(() => (bs.find((b) => b.textContent === label) || bs.at(-1))?.focus({ preventScroll: true }), true); }
  }
}
