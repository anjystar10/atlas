// Everything Atlas keeps on this PC, in one list: what Erase Atlas (erase.js) erases, in which step, and under which
// line of its page. test/erase.test.mjs reads the app's source for every file it writes and fails when one isn't here,
// so a new store can't be forgotten: add its line here, and say in PLACES if it is somewhere else than the data folder.
//
// step: the order things go in. 'unlink' is first: once the sync code is gone, nothing that happens to the rest can
// ever reach the other device or the cloud. 'keys' is second, so an interrupted erase never leaves a key behind for long.
'use strict';

const STORES = [
  { name: 'secrets.json', step: 'unlink', what: 'keys' },          // the AI keys and the sync code, sealed (secrets.js)
  { name: /^secrets\.unreadable-\d+\.json$/, step: 'unlink', what: 'keys' },
  { name: 'prefs.json', step: 'unlink', what: 'settings' },        // before 0.12.1 the sync code was in here
  { name: 'sync-state.json', step: 'unlink', what: 'link' }, { name: 'sync-gone.json', step: 'unlink', what: 'link' }, { name: 'bot-mirror.json', step: 'unlink', what: 'link' },
  { name: 'vault.bin', step: 'keys', what: 'signins' }, { name: 'trading-keys.bin', step: 'keys', what: 'trading' },
  { name: 'email.json', step: 'keys', what: 'email' }, { name: 'connections.json', step: 'keys', what: 'connections' },
  { name: 'unopened', step: 'keys', what: 'signins', dir: true },  // copies of sealed files that wouldn't open (sealedfile.js)
  { name: 'state.json', step: 'data', what: 'reminders' },         // settings, reminders, memories, the Log
  { name: 'chat.json', step: 'data', what: 'chat' }, { name: 'threads.json', step: 'data', what: 'bots' },
  { name: 'bots.json', step: 'data', what: 'bots' }, { name: 'botx.json', step: 'data', what: 'bots' }, { name: 'triggers-state.json', step: 'data', what: 'bots' },
  { name: 'crew-usage.json', step: 'data', what: 'bots' }, { name: 'crew-actions.json', step: 'data', what: 'bots' }, { name: 'library.json', step: 'data', what: 'bots' },
  { name: 'trading.json', step: 'data', what: 'trading' }, { name: 'trading-stop.json', step: 'data', what: 'trading' },   // (the second: that trading was stopped, kept apart by trading.js)
  { name: 'hudwalls.json', step: 'data', what: 'settings' }, { name: 'orb-pos.json', step: 'data', what: 'settings' },
  { name: 'attach-text', step: 'data', what: 'chat', dir: true },  // the text of attached documents (attach.js)
  { name: 'atlas-voice', step: 'data', what: 'voices', dir: true },// the voice program and its Python (atlasvoice.js)
  { name: 'atlas-hearing', step: 'data', what: 'voices', dir: true }, // the laptop's hearing: its Python, the model and config.json (atlashear.js)
  { name: 'voices', step: 'data', what: 'voices', dir: true },     // the voices he downloaded (the Voices section, branch voices-pc)
  { name: 'updates', step: 'data', what: 'settings', dir: true },  // a downloaded installer (selfhost.js)
];

/** What the browser inside Atlas (Electron 33) keeps in the same folder: cookies and sign-ins of the bots' browser are under Partitions. */
const BROWSER = ['Local State', 'Preferences', 'Partitions', 'Cache', 'Code Cache', 'GPUCache', 'DawnCache', 'DawnGraphiteCache', 'DawnWebGPUCache', 'GrShaderCache', 'ShaderCache', 'GraphiteDawnCache',
  'Local Storage', 'Session Storage', 'IndexedDB', 'databases', 'blob_storage', 'File System', 'Service Worker', 'WebStorage', 'Network', 'Cookies', 'Cookies-journal', 'Shared Dictionary',
  'SharedStorage', 'SharedStorage-wal', 'Trust Tokens', 'Trust Tokens-journal', 'TransportSecurity', 'Network Persistent State', 'Reporting and NEL', 'Reporting and NEL-journal', 'Crashpad', 'Dictionaries', 'VideoDecodeStats',
  'Media Cache', 'QuotaManager', 'QuotaManager-journal', 'DIPS', 'DIPS-wal', 'DIPS-shm', 'PrivateAggregation', 'InterestGroups', 'Conversions', 'AutofillStrikeDatabase', 'BudgetDatabase', 'Site Characteristics Database', 'shared_proto_db', 'Platform Notifications', 'WebRTC Logs', 'Origin Bound Certs', 'Network Action Predictor', 'heavy_ad_intervention_opt_out.db', 'declarative_performance_observer.db'];

const MARKER = '.erasing';                                          // a name the page can't write (main.js okName)
const LOCKS = ['lockfile', 'SingletonLock', 'SingletonCookie', 'SingletonSocket'];   // held by the running Atlas; Windows drops it with the program

/** Which line of the list covers [name] in the data folder: a store, 'browser', 'lock', or null (nobody told the list). */
function known(name) {
  const n = String(name).replace(/\.tmp$/, '');                     // half-written files go with their own
  const s = STORES.find((x) => (typeof x.name === 'string' ? x.name === n : x.name.test(n)));
  if (s) return s;
  if (n === MARKER || LOCKS.includes(n)) return { name: n, step: 'last', what: 'lock' };
  return BROWSER.includes(n) || BROWSER.includes(String(name)) ? { name: n, step: 'browser', what: 'browser' } : null;
}

// Kept by Atlas outside its data folder. goes: erased too; else why it stays (the page says so).
const PLACES = [
  { at: 'Windows: Start With Windows', goes: true, step: 'windows' },
  { at: 'Documents/Atlas Bot', goes: 'ticked', step: 'files', why: 'what bots made, what you attached, and the trading log' },
  { at: 'Documents/Atlas Projects', goes: false, why: 'your software projects' },
  { at: '%USERPROFILE%/.cache/huggingface', goes: false, why: "a shared folder other programs use too: Atlas Voice's model is downloaded there, by Hugging Face's own tool" },
  { at: 'your accounts at AI services', goes: false, why: 'a voice Atlas designed there stays there' },
  { at: 'the encrypted copy in the sync cloud', goes: false, why: 'the other device needs it' },
];

module.exports = { STORES, BROWSER, MARKER, LOCKS, PLACES, known };
