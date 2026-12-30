// Me → the last button: Erase Atlas (erase.js holds every rule; this draws its steps). In order: what goes and what
// stays, with a copy to save first; typing ERASE ATLAS and the red button; Windows Hello; ten seconds with Cancel.
//
// Only a real hand counts here: a press the page's own code makes is dropped (isTrusted), the two buttons that lead on
// carry data-yes (steady.js: seen in one place for 700 ms), Atlas's own clicks never reach its windows (inputshield.js),
// and a phone that controls this PC cancels it. Cancel always works, and it is where the keyboard starts.
const host = window.atlasHost;
const WORD = 'ERASE ATLAS';
let open = false;

const many = (n, one, more) => `${n.toLocaleString('en')} ${n === 1 ? one : more || one + 's'}`;
export const size = (b) => (b < 1e6 ? Math.max(1, Math.round(b / 1e3)) + ' KB' : b < 1e9 ? Math.round(b / 1e6) + ' MB' : (b / 1e9).toFixed(1) + ' GB');

const DAY = 86400e3, RECENT = 7 * DAY;
function when(ms, now) { const d = new Date(ms), t = d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }); return d.toDateString() === new Date(now).toDateString() ? `today at ${t}` : `on ${d.toLocaleDateString('en-GB', { day: 'numeric', month: 'long', ...(Math.abs(now - ms) > 300 * DAY ? { year: 'numeric' } : {}) })} at ${t}`; }
const whose = (o) => (o.platform === 'android' ? 'Your phone' : o.platform === 'windows' ? 'Your other PC' : 'Your other device');

/**
 * What can be said about the other device and the cloud, and no more than this PC knows (erase.js linkOf): when another device
 * last synced, never that it still has everything, because it may have been erased or unlinked since. { device, cloud: [title,
 * note] for "What stays"; warn: lines in gold }. The phone's page says the same (EraseRules.linkWords).
 */
export function linkWords(l, now = Date.now()) {
  const cloud = 'The encrypted copy in the sync cloud', warn = [];
  if (l.codeLocked) return { device: ['Your other devices', "Atlas can't open the link code saved on this PC just now"], cloud: [cloud, 'It stays, but only the link code opens it'], warn: ["Atlas can't open the link code saved here. Look for it in Atlas on your other device (Me → Your Devices) before you erase: without it nobody can open the cloud copy again."] };
  if (!l.linked) return { device: ['Your other devices', "This PC isn't linked to any, so nothing changes there"], cloud: [cloud, 'If this PC was ever linked, that copy stays, but only the link code from then opens it'], warn };
  const seen = l.others.filter((x) => x.seen > 0), o = seen.find((x) => !x.old), before = seen.find((x) => x.old), recent = o && now - o.seen <= RECENT;
  // one of each kind: a phone that has been away for weeks isn't hidden behind a device seen today
  const more = o ? seen.filter((x, i) => !x.old && x !== o && x.platform !== o.platform && seen.findIndex((y) => !y.old && y.platform === x.platform) === i) : [];
  const device = !o ? ['Your other devices', before ? `None has synced since this PC was linked. ${whose(before)} last synced ${when(before.seen, now)}, before that: it may be this PC from before an erase` : 'None has synced with this PC, so nothing here is certain to be anywhere else']
    : [whose(o), `It last synced ${when(o.seen, now)}. If Atlas there is still linked, it keeps what it has: this PC unlinks first, so nothing counts as deleted there. If you erased or unlinked it since, it doesn't${more.map((x) => `. ${whose(x)} last synced ${when(x.seen, now)}`).join('')}`];
  if (!o) warn.push('No other device has synced. Without your link code nobody can open the cloud copy again, you included. Save the code first, or link your phone and let it sync.');
  else if (!recent) warn.push(`${whose(o)} hasn't synced since ${when(o.seen, now).replace(/^on /, '')}. Open Atlas there and let it sync first, or save your link code.`);
  if (l.tooBig) warn.push(`${many(l.tooBig, 'thing')} here ${l.tooBig === 1 ? 'is' : 'are'} too big for the sync cloud, so ${l.tooBig === 1 ? 'it is' : 'they are'} only on this PC. Erasing loses ${l.tooBig === 1 ? 'it' : 'them'}.`);
  if (!l.lastAt) warn.push('This PC has never finished a sync, so what is here is not in the cloud copy. Erasing it loses it.');
  else if (l.pending || l.after) warn.push(`${l.pending ? `${many(l.pending, 'change')} ${l.pending === 1 ? "hasn't" : "haven't"} gone up yet` : 'Something was saved here after the last sync and may not have gone up'} (last sync: ${when(l.lastAt, now)}). Erasing loses ${l.pending > 1 ? 'them' : 'it'}. Go online and press Check Again.`);
  return { device, cloud: [cloud, 'It stays, but only your link code opens it. Linking this PC again with that code brings back what was synced'], warn };
}

/** The page's two lists, from what is really there: [title, note]. */
export function lists(r, now = Date.now()) {
  const link = linkWords(r.link, now);
  const goes = [
    ['Your chats', many(r.messages, 'message')],
    ['Reminders, memories and the Log', `${many(r.reminders, 'reminder')}, ${many(r.memories, 'memory', 'memories')}, ${many(r.log, 'Log entry', 'Log entries')}`],
    ['Your bots', `${many(r.bots, 'bot')}, ${many(r.jobs, 'job')}, and the websites they are signed in to`],
    ['Keys and sign-ins', `${many(r.keys, 'AI key')}, ${many(r.signins, 'saved sign-in')}${r.email ? ', your email account' : ''}${r.connections ? ', ' + many(r.connections, 'connection') : ''}`],
    ['Trading', r.trading ? many(r.trading, 'account') + ' with their keys, plans and limits, and the history of your trades. Nothing changes at the broker' : 'no account set up; any history of your trades'],
    ['What Atlas learned from you', 'The words and the voice you taught it, how you talk, kept recordings, and any hearing model tuned on your voice in Atlas\'s own folder'],
    ['Settings', 'How Atlas looks and sounds, and which voice you picked'],
  ];
  const stays = [
    link.device, link.cloud,
    ['What Atlas needs to work', r.engines ? `${size(r.engines)}: its hearing, its voice and the voices you downloaded. Nothing of yours is in them, so nothing has to be downloaded or set up again` : 'Atlas itself. It opens again as new'],
    ...(r.coins ? [['Your coins on Bybit', 'They are yours and stay on Bybit. Atlas only forgets the account']] : []),
    ['Voices Atlas made in your AI accounts', 'Delete them at that service'],
  ];
  return { goes, stays, warn: link.warn };
}

/** The last thing in Me. */
export function eraseCard(col, kit) {
  const { h } = kit;
  if (!document.querySelector('link[href="erase.css"]')) document.head.appendChild(Object.assign(document.createElement('link'), { rel: 'stylesheet', href: 'erase.css' }));
  const c = h(`<div class="erase-end"><button class="btn danger" id="erase-atlas">Erase Atlas…</button><p class="small muted">Atlas on this PC forgets everything about you, and keeps what it needs to work. It shows you everything first.</p></div>`);
  c.querySelector('button').onclick = (e) => { if (e.isTrusted) start(kit); };
  col.appendChild(c);
}
/** Right after an erase, once. */
export async function afterErase(toast) {
  let d = null; try { d = await host.erase('done'); } catch {}
  if (d && !d.error) toast(d.filesLeft ? 'Atlas is new again. Some files you had ticked (in Documents, or the recordings of your voice) were open in another program, so they are still there.' : 'Atlas is new again. What it knew about you is erased from this PC, and what it needs to work is still here.', 9000);
}

async function start(kit) {
  if (open) return; open = true;
  const { h, esc } = kit;
  const o = h('<div class="overlay erase" role="dialog" aria-modal="true" aria-label="Erase Atlas"><div class="card sheet erase-box"></div></div>'), box = o.firstElementChild;
  document.body.appendChild(o);
  let id = null, timer = 0, ended = false, wide = false, projects = false, voice = true, spoken = false, copied = '';
  const end = () => { if (ended) return; ended = true; open = false; clearTimeout(timer); document.removeEventListener('keydown', esc1, true); o.remove(); if (id) host.erase('stop', id).catch(() => {}); };
  function esc1(e) { if (e.key === 'Escape' && !box.querySelector('[data-final]')) { e.preventDefault(); e.stopImmediatePropagation(); end(); } }
  document.addEventListener('keydown', esc1, true);
  const press = (sel, fn) => { const b = box.querySelector(sel); if (b) b.addEventListener('click', (e) => { if (e.isTrusted && !b.disabled) fn(b); }); };
  const cancel = () => press('[data-k=no]', end);
  const waitsHtml = (w) => w.map((x) => `<p class="erase-wait">${esc(x)}</p>`).join('');
  const ask = async (...a) => { try { return await host.erase(...a); } catch { return { error: "Atlas couldn't do that just now, so nothing was erased." }; } };

  async function first() {
    box.innerHTML = '<h2>Erase Atlas</h2><p class="muted">Looking at what is here…</p><div class="actions"><button class="btn" data-k="no" data-safe>Cancel</button></div>'; cancel();
    if (kit.sync) { try { await kit.sync(); } catch {} } if (ended) return;   // so that the page can say what has gone up and who was there
    const r = await ask('look'); if (ended) { if (r.id) host.erase('stop', r.id).catch(() => {}); return; }
    if (r.error) { box.querySelector('p').textContent = r.error; return; }
    id = r.id; spoken = r.recordings.length > 0; const { goes, stays, warn } = lists(r), code = kit.code ? kit.code() : null, waits = [...(kit.busy() ? ['Atlas is answering you. Wait until it is done, or press Stop.'] : []), ...r.waits];
    const col = (t, rows, cls) => `<div class="erase-col ${cls}"><h3>${t}</h3>${rows.map(([a, b]) => `<div class="erase-row"><b>${esc(a)}</b><span>${esc(b)}</span></div>`).join('')}</div>`;
    box.innerHTML = `<h2>Erase Atlas</h2><p class="muted">Atlas on this PC forgets everything about you. What it needs to work stays, so there is nothing to download again. This can't be undone.</p>
      <div class="erase-cols">${col('What goes', goes, 'goes')}${col('What stays', stays, 'stays')}</div>
      ${warn.map((x) => `<p class="erase-wait">${esc(x)}</p>`).join('')}
      ${code ? `<div class="erase-opt"><div class="grow"><b>Your link code</b><span id="elink">Linking again needs it, and erasing takes it off this PC. Keep it somewhere safe, away from other people.</span></div><button class="btn" data-k="link">Show the Code</button></div>` : ''}
      <div class="erase-opt"><div class="grow"><b>Save a copy first</b><span id="ecopy">A file you can open and read: chats, reminders, memories, the Log, bots and settings. Atlas takes out the keys, passwords and link code it knows, so keep those yourself. One shorter than 6 characters can stay, so look it over before you share it. Atlas can't load it back in yet.</span></div><button class="btn" data-k="copy">Save a Copy…</button></div>
      ${r.files.files ? `<label class="erase-opt"><input type="checkbox" id="efiles"${wide ? ' checked' : ''}><div class="grow"><b>Also delete the files in Documents → Atlas Bot</b><span>${r.files.more ? 'More than ' : ''}${many(r.files.files, 'file')}, ${size(r.files.bytes)}: what your bots made and what you attached. Left alone unless you tick this, but for the history of your trades, which goes anyway.</span></div></label>` : ''}
      ${r.projects.files ? `<label class="erase-opt"><input type="checkbox" id="eprojects"${projects ? ' checked' : ''}><div class="grow"><b>Also delete your projects in Documents → Atlas Projects</b><span>${r.projects.more ? 'More than ' : ''}${many(r.projects.files, 'file')}, ${size(r.projects.bytes)}: the software you built with Atlas. Left alone unless you tick this.</span></div></label>` : ''}
      ${r.recordings.length ? `<label class="erase-opt"><input type="checkbox" id="evoice"${voice ? ' checked' : ''}><div class="grow"><b>Recordings of your voice, and hearing models trained on it</b>${r.recordings.map((x) => `<span class="erase-line">${esc(x.label)}: ${many(x.files, 'file')}, ${size(x.bytes)}${x.stays.length ? `. Stays, because Atlas doesn't know it: ${esc(x.stays.join(', '))}${x.more ? ` and ${x.more} more` : ''}` : ''}</span>`).join('')}<span>They are outside Atlas's own folder. They go too, unless you untick this.</span></div></label>` : ''}
      <div id="ewaits">${waitsHtml(waits)}</div>
      <div class="actions"><button class="btn" data-k="no" data-safe>Cancel</button>${waits.length ? '<button class="btn" data-k="again">Check Again</button>' : `<button class="btn primary" data-k="on" data-yes="erase:on:${esc(id)}">Continue</button>`}</div>`;
    if (copied) box.querySelector('#ecopy').textContent = copied;
    cancel(); press('[data-k=again]', () => { copied = ''; keep(); first(); });
    press('[data-k=on]', () => { keep(); second(); });
    press('[data-k=link]', (b) => {
      const t = box.querySelector('#elink');
      if (t.dataset.on) { navigator.clipboard.writeText(code).then(() => { b.textContent = 'Copied'; }).catch(() => {}); return; }
      t.dataset.on = '1'; t.className = 'mono erase-code'; t.textContent = code; b.textContent = 'Copy It';
    });
    press('[data-k=copy]', async (b) => {
      b.disabled = true; const s = await ask('copy', id); if (ended) return; b.disabled = false;
      const t = box.querySelector('#ecopy'); if (!t || s.canceled) return;
      t.className = s.ok ? 'ok' : 'erase-wait'; t.textContent = s.ok ? `Saved and read back: ${s.file} (${size(s.bytes)}). Keep it somewhere safe; Atlas can't load it back in yet.${s.shut && s.shut.length ? ` Atlas couldn't open your ${s.shut.join(' and ')} just now, so one of those that you wrote in a chat can still be in the copy.` : ''}` : s.error;
      if (s.ok) copied = t.textContent;
    });
    box.querySelector('[data-k=no]').focus({ preventScroll: true }); box.scrollTop = 0;   // what goes is what he sees first
  }
  const keep = () => { const f = box.querySelector('#efiles'); if (f) wide = f.checked; const p = box.querySelector('#eprojects'); if (p) projects = p.checked; const v = box.querySelector('#evoice'); voice = v ? v.checked : voice; };

  function second(problem) {
    const told = voice && spoken;
    box.innerHTML = `<h2>Type ${WORD}</h2><p class="muted">Then Windows Hello checks that it's you, and you get ten seconds to change your mind.${wide || projects || told ? ` ${[told && 'The recordings of your voice and models trained on it', wide && 'The files in Documents → Atlas Bot', projects && 'your projects in Documents → Atlas Projects'].filter(Boolean).join(', ').replace(/^y/, 'Y')} go too.` : ''}</p>
      <input class="field erase-word" id="eword" autocomplete="off" spellcheck="false" aria-label="Type ${WORD}" placeholder="${WORD}">
      <div id="ewaits">${problem ? waitsHtml([problem]) : ''}</div>
      <div class="actions"><button class="btn" data-k="no" data-safe>Cancel</button><button class="btn erase-red" data-k="go" data-yes="erase:go:${esc(id)}" disabled>Erase Atlas</button></div>`;
    cancel(); const w = box.querySelector('#eword'), go = box.querySelector('[data-k=go]');
    for (const ev of ['paste', 'drop']) w.addEventListener(ev, (e) => e.preventDefault());   // typed by him, not put there
    w.addEventListener('input', () => { go.disabled = w.value !== WORD; });
    host.hand.own(() => w.focus());
    press('[data-k=go]', async () => {
      const word = w.value; w.disabled = true; go.disabled = true;
      if (kit.busy()) return second('Atlas is answering you. Wait until it is done, or press Stop.');
      go.textContent = 'Checking…'; const wait = box.querySelector('#ewaits'); wait.innerHTML = '<p class="small muted">Windows asks for your face, your finger or your PIN.</p>';
      const r = await ask('go', id, word, wide, projects, told); if (ended) return;   // (only what the page has named)
      if (r.ok) count(r.ms); else second(r.error);
    });
  }

  function count(ms) {
    const total = ms;
    box.innerHTML = `<h2>Erasing in</h2><div class="erase-ring" role="timer" aria-live="off"><svg viewBox="0 0 120 120"><circle cx="60" cy="60" r="52"/><circle class="run" cx="60" cy="60" r="52" pathLength="1"/></svg><b>${Math.ceil(ms / 1000)}</b></div>
      <p class="muted" id="esay">Nothing has been erased yet.</p><div class="actions"><button class="btn primary block" data-k="no" data-safe>Cancel</button></div>`;
    cancel(); box.querySelector('[data-k=no]').focus();
    const n = box.querySelector('b'), run = box.querySelector('.run'), say = box.querySelector('#esay');
    const tick = async () => {
      const r = await ask('left', id); if (ended) return;
      if (r.stopped) { id = null; stopped(r.why || 'It was cancelled, so nothing was erased.'); return; }
      if (r.erasing) return last();
      if (r.error) { stopped("Atlas couldn't check the countdown, so it was cancelled."); return; }   // (no longer asking stops it too: erase.js BEAT_MS)
      n.textContent = String(Math.ceil(r.ms / 1000)); run.style.strokeDashoffset = String(1 - r.ms / total);
      if (!r.ms) say.textContent = 'Checking once more that nothing is at work…';
      timer = setTimeout(tick, 200);
    };
    tick();
  }
  function stopped(why) {   // (the reason itself says whether anything was erased: erase.js only says so when it is certain)
    if (id) host.erase('stop', id).catch(() => {}); id = null;
    box.innerHTML = `<h2>It stopped</h2><p class="muted">${esc(why)}</p><div class="actions"><button class="btn" data-k="no" data-safe>Close</button></div>`; cancel(); box.querySelector('[data-k=no]').focus();
  }
  function last() { box.innerHTML = '<h2 data-final>Erasing…</h2><p class="muted">Atlas closes now and opens again as new. If the PC goes off, it finishes the next time Atlas starts.</p>'; }
  await first();
}
