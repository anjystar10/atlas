// What Atlas's pages may ask of the app (and nothing more).
'use strict';
const { contextBridge, ipcRenderer, webUtils } = require('electron');

// first of all: drop clicks and keys made while Atlas's AI is sending some to this PC (inputshield.js), and say so
let note = null, noteTimer = 0;
function typingNote() { tell('Atlas is typing or clicking on this PC. Stop still works.'); }
function tell(text, ms = 2000) {
  if (!document.body || innerWidth < 300) return;   // (not on the little orb)
  if (!note) {
    note = document.createElement('div'); note.setAttribute('role', 'status');
    Object.assign(note.style, { position: 'fixed', left: '50%', top: '46px', transform: 'translateX(-50%)', zIndex: 99999, padding: '10px 20px', borderRadius: '22px', maxWidth: 'min(620px, 86vw)', textAlign: 'center', lineHeight: '1.45', pointerEvents: 'none',
      background: 'rgba(23,26,58,.92)', border: '1px solid rgba(160,170,255,.45)', color: '#fff', font: '600 13px Segoe UI, system-ui, sans-serif', boxShadow: '0 6px 28px rgba(90,100,255,.35)' });
  }
  note.textContent = text; document.body.appendChild(note); clearTimeout(noteTimer); noteTimer = setTimeout(() => note.remove(), ms);
}
const shield = require('./inputshield').filter(window, () => performance.now(), { onDrop: typingNote });
ipcRenderer.on('input-shield', (_e, on, id) => { shield(on === true); ipcRenderer.send('input-shield:ack', id); });
if (ipcRenderer.sendSync('input-shield:state') === true) shield(true);
// then: what needs his own hand takes nothing else (realhand.js). The main process judges each press; no answer is a no
const hand = require('./realhand').filter(window, () => performance.now(),
  (press) => { try { const r = ipcRenderer.sendSync('hand:press', press); return r && typeof r === 'object' ? r : { ok: false }; } catch { return { ok: false }; } }, (why) => tell(why, 9000));

const live = require('./netstream').client(ipcRenderer);   // (R34)
contextBridge.exposeInMainWorld('atlasHost', {
  // >>> his own hand (realhand.js): now(): was the press being handled his? typed(inField): that, and was the message typed by hand? own(f, kept): the page itself moves the keyboard
  hand: { now: () => hand.now(), typed: (inField) => hand.typed(inField), own: (f, kept) => hand.own(f, kept) },
  // <<< his own hand
  // the shared rules in Rust (rules.js): one pure function, a rule's name and JSON in, JSON out
  rules: require('./rules').page,
  rulesMain: () => ipcRenderer.invoke('rules:status'),
  read: (name) => ipcRenderer.invoke('store:read', name),
  write: (name, text) => ipcRenderer.invoke('store:write', name, text),
  // >>> secrets: how the saved AI keys and sync code stand (names and reasons only, never a value)
  secrets: { status: () => ipcRenderer.invoke('secrets:status') },
  fetch: (url, opts) => ipcRenderer.invoke('net:fetch', url, opts),
  stream: live.stream, streamStop: live.stop,
  show: () => ipcRenderer.invoke('win:show'),
  windowShown: () => ipcRenderer.invoke('win:shown'),
  attention: (on) => ipcRenderer.invoke('win:attention', on),
  fullscreen: (on) => ipcRenderer.invoke('win:fullscreen', on),
  notify: (title, body, tag) => ipcRenderer.invoke('notify', title, body, tag),
  showOrb: (on) => ipcRenderer.invoke('orb:show', on),
  orbClicked: () => ipcRenderer.send('orb:clicked'),
  orbMoveBy: (dx, dy) => ipcRenderer.send('orb:moveBy', dx, dy),
  orbState: (st) => ipcRenderer.send('orb:state', st),
  autostart: (on) => ipcRenderer.invoke('app:autostart', on),
  info: () => ipcRenderer.invoke('app:info'),
  // >>> self-awareness
  self: {
    changelog: () => ipcRenderer.invoke('self:changelog'),
    facts: () => ipcRenderer.invoke('self:facts'),
    download: (url, sha256, version) => ipcRenderer.invoke('self:download', url, sha256, version),
    install: (version) => ipcRenderer.invoke('self:install', version),
  },
  device: () => ipcRenderer.invoke('device:profile'),
  startOllama: () => ipcRenderer.invoke('device:start-ollama'),
  openExternal: (url) => ipcRenderer.invoke('open:external', url),
  pickFiles: () => ipcRenderer.invoke('file:pick'),
  loadFile: (p) => ipcRenderer.invoke('file:load', p),
  // >>> attachments
  attach: {
    take: (p, id) => ipcRenderer.invoke('attach:take', p, id),
    cancel: (id) => ipcRenderer.invoke('attach:cancel', id),
    bytes: (p) => ipcRenderer.invoke('attach:bytes', p),
    upload: (key, p, mime, name, id) => ipcRenderer.invoke('attach:upload', key, p, mime, name, id),
    read: (p, offset, length, member) => ipcRenderer.invoke('attach:read', p, offset, length, member),
    search: (p, query, max) => ipcRenderer.invoke('attach:search', p, query, max),
    onProgress: (fn) => ipcRenderer.on('attach:progress', (_e, id, done, total) => fn(id, done, total)),
  },
  // <<< attachments
  pathOf: (file) => { try { return webUtils.getPathForFile(file); } catch { return null; } },
  pc: (name, args) => ipcRenderer.invoke('pc:run', name, args),
  pcStop: () => ipcRenderer.send('pc:stop'),
  screen: (op, a) => ipcRenderer.invoke('screen', op, a),   // a task on the screen (screentask.js)
  // >>> bot browser
  botBrowser: {
    run: (jobId, title, name, args) => ipcRenderer.invoke('bot:browser', jobId, title, name, args),
    check: (jobId, title, name, args) => ipcRenderer.invoke('bot:browser-check', jobId, title, name, args),
    sends: (jobId, name, args, earlier) => ipcRenderer.invoke('bot:browser-sends', jobId, name, args, earlier),
    show: (jobId, title) => ipcRenderer.invoke('bot:browser-show', jobId, title),
    close: (jobId) => ipcRenderer.invoke('bot:browser-close', jobId),
    info: (jobId) => ipcRenderer.invoke('bot:browser-info', jobId),
  },
  // <<< bot browser
  // >>> bot files
  botFiles: {
    run: (jobId, goal, name, args) => ipcRenderer.invoke('bot:files', jobId, goal, name, args),
    library: () => ipcRenderer.invoke('library:list'),
    open: (file) => ipcRenderer.invoke('library:open', file),
    show: (file) => ipcRenderer.invoke('library:show', file),
    remove: (file) => ipcRenderer.invoke('library:delete', file),
  },
  // <<< bot files
  // >>> projects
  projects: {
    run: (name, args, approved) => ipcRenderer.invoke('projects:run', name, args, approved === true),
    check: (name, args) => ipcRenderer.invoke('projects:check', name, args),
    list: () => ipcRenderer.invoke('projects:list'),
  },
  // <<< projects
  // >>> vault
  vault: {
    list: () => ipcRenderer.invoke('vault:list'),
    notice: () => ipcRenderer.invoke('vault:notice'),
    model: () => ipcRenderer.invoke('vault:model'),
    save: (entry) => ipcRenderer.invoke('vault:save', entry),
    remove: (id) => ipcRenderer.invoke('vault:remove', id),
    reveal: (id) => ipcRenderer.invoke('vault:reveal', id),
  },
  // <<< vault
  // >>> device link (control this PC from the phone)
  remote: {
    frame: (maxW, q) => ipcRenderer.invoke('remote:frame', maxW, q),
    input: (plan) => ipcRenderer.invoke('remote:input', plan),
    banner: (text) => ipcRenderer.invoke('remote:banner', text),
    done: () => ipcRenderer.invoke('remote:done'),
  },
  // <<< device link
  // >>> email (mail.js): the account and the password stay in the main process
  mail: (op, args) => ipcRenderer.invoke('mail', op, args),
  // <<< email
  // >>> bot triggers: a folder's file list (names, sizes, times) for "when a file appears"
  trigList: (source, folder) => ipcRenderer.invoke('trig:list', source, folder),
  // >>> trading
  trading: {
    run: (name, args, opts) => ipcRenderer.invoke('trade:run', name, args, opts),
    list: () => ipcRenderer.invoke('trade:list'),
    save: (acc, secret) => ipcRenderer.invoke('trade:save', acc, secret),
    remove: (id) => ipcRenderer.invoke('trade:remove', id),
    limits: (id, limits) => ipcRenderer.invoke('trade:limits', id, limits),
    standing: (id, lim) => ipcRenderer.invoke('trade:standing', id, lim),
    standingGet: (id) => ipcRenderer.invoke('trade:standingGet', id),
    test: (acc, secret) => ipcRenderer.invoke('trade:test', acc, secret),
    resume: () => ipcRenderer.invoke('trade:resume'),
    stopRecord: () => ipcRenderer.invoke('trade:stopRecord'),
    stopFromOther: (rec) => ipcRenderer.invoke('trade:stopFromOther', rec),
  },
  // <<< trading
  // >>> erase atlas (erase.js): the page's steps; every rule is kept in the main process
  erase: (op, ...args) => ipcRenderer.invoke('erase', op, ...args),
  // <<< erase atlas
  // >>> atlas voice
  atlasVoice: {
    status: () => ipcRenderer.invoke('voice:status'),
    detect: () => ipcRenderer.invoke('voice:detect'),
    install: () => ipcRenderer.invoke('voice:install'),
    start: () => ipcRenderer.invoke('voice:start'),
    stop: () => ipcRenderer.invoke('voice:stop'),
    speak: (text, language) => ipcRenderer.invoke('voice:speak', text, language),
  },
  // <<< atlas voice
  // >>> voices: downloaded voices on this PC (voices/). An answer is { ok } or { error }.
  voices: (op, ...args) => ipcRenderer.invoke('voices', op, ...args),
  // <<< voices
  // >>> atlas hearing
  atlasHear: {
    status: () => ipcRenderer.invoke('hear:status'),
    detect: () => ipcRenderer.invoke('hear:detect'),
    install: () => ipcRenderer.invoke('hear:install'),
    start: () => ipcRenderer.invoke('hear:start'),
    stop: () => ipcRenderer.invoke('hear:stop'),
    hear: (wav, hint, language) => ipcRenderer.invoke('hear:hear', wav, hint, language),
  },
  // <<< atlas hearing
  // >>> connections
  conn: (op, ...args) => ipcRenderer.invoke('conn', op, ...args),
  // <<< connections
  on: (channel, fn) => {
    const ok = ['notification-click', 'orb-clicked', 'orb-state', 'connections-changed', 'remote-stop', 'trading-changed', 'voice-local', 'voices-changed', 'hear-local', 'window-shown', 'screen-stop'];
    if (!ok.includes(channel)) return;
    ipcRenderer.on(channel, (_e, ...args) => fn(...args));
  }
});
