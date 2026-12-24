// Everything Atlas keeps on this PC, in one list: what Erase Atlas (erase.js) erases, in which step, and under which
// line of its page. test/erase.test.mjs reads the app's source for every file it writes and fails when one isn't here,
// so a new store can't be forgotten: add its line here, and say in PLACES if it is somewhere else than the data folder.
//
// Every line says which it is: his: true (it is personal, and goes) or keep: why (Atlas needs it to work, so the folder stays, and
// erasekeep.js takes out of it whatever isn't known to be needed). Something that isn't on the list counts as his and goes.
//
// step: the order things go in. 'unlink' is first: once the sync code is gone, nothing that happens to the rest can
// ever reach the other device or the cloud. 'keys' is second, so an interrupted erase never leaves a key behind for long.
'use strict';

const STORES = [
  { name: 'secrets.json', step: 'unlink', what: 'keys', his: true },          // the AI keys and the sync code, sealed (secrets.js)
  { name: /^secrets\.unreadable-\d+\.json$/, step: 'unlink', what: 'keys', his: true },
  { name: 'prefs.json', step: 'unlink', what: 'settings', his: true },        // before 0.12.1 the sync code was in here
  { name: 'sync-state.json', step: 'unlink', what: 'link', his: true }, { name: 'sync-gone.json', step: 'unlink', what: 'link', his: true }, { name: 'sync-state.json.reset', step: 'unlink', what: 'link', his: true, soon: 'settingsfile.js writes it under a name it makes' }, { name: 'bot-mirror.json', step: 'unlink', what: 'link', his: true },
  { name: 'vault.bin', step: 'keys', what: 'signins', his: true }, { name: 'trading-keys.bin', step: 'keys', what: 'trading', his: true },
  { name: 'email.json', step: 'keys', what: 'email', his: true }, { name: 'connections.json', step: 'keys', what: 'connections', his: true },
  { name: 'unopened', step: 'keys', what: 'signins', dir: true, his: true },  // copies of sealed files that wouldn't open (sealedfile.js)
  { name: 'state.json', step: 'data', what: 'reminders', his: true },         // settings, reminders, memories, the Log
  { name: 'chat.json', step: 'data', what: 'chat', his: true }, { name: 'threads.json', step: 'data', what: 'bots', his: true },
  { name: 'bots.json', step: 'data', what: 'bots', his: true }, { name: 'botx.json', step: 'data', what: 'bots', his: true }, { name: 'triggers-state.json', step: 'data', what: 'bots', his: true },
  { name: 'crew-usage.json', step: 'data', what: 'bots', his: true }, { name: 'crew-actions.json', step: 'data', what: 'bots', his: true }, { name: 'library.json', step: 'data', what: 'bots', his: true },
  { name: 'trading.json', step: 'data', what: 'trading', his: true }, { name: 'trading-stop.json', step: 'data', what: 'trading', his: true },   // (the second: that trading was stopped, kept apart by trading.js)
  { name: 'hudwalls.json', step: 'data', what: 'settings', his: true }, { name: 'orb-pos.json', step: 'data', what: 'settings', his: true },
  { name: 'attach-text', step: 'data', what: 'chat', dir: true, his: true },  // the text of attached documents (attach.js)
  { name: 'atlas-voice', step: 'data', what: 'voices', dir: true, keep: 'the voice engine' },// the voice program and its Python (atlasvoice.js)
  { name: 'atlas-hearing', step: 'data', what: 'voices', dir: true, keep: 'the hearing engine and its plain model' }, // the laptop's hearing: its Python, the model and config.json (atlashear.js)
  { name: 'voices', step: 'data', what: 'voices', dir: true, keep: 'the voices he downloaded' },     // the voices he downloaded (the Voices section, branch voices-pc)
  { name: 'updates', step: 'data', what: 'settings', dir: true, his: true },  // a downloaded installer (selfhost.js)
];

/** What the browser inside Atlas (Electron 33) keeps in the same folder: cookies and sign-ins of the bots' browser are under Partitions. */
const BROWSER = ['Local State', 'Preferences', 'Partitions', 'Cache', 'Code Cache', 'GPUCache', 'DawnCache', 'DawnGraphiteCache', 'DawnWebGPUCache', 'GrShaderCache', 'ShaderCache', 'GraphiteDawnCache',
  'Local Storage', 'Session Storage', 'IndexedDB', 'databases', 'blob_storage', 'File System', 'Service Worker', 'WebStorage', 'Network', 'Cookies', 'Cookies-journal', 'Shared Dictionary',
  'SharedStorage', 'SharedStorage-wal', 'Trust Tokens', 'Trust Tokens-journal', 'TransportSecurity', 'Network Persistent State', 'Reporting and NEL', 'Reporting and NEL-journal', 'Crashpad', 'Dictionaries', 'VideoDecodeStats',
  'Media Cache', 'QuotaManager', 'QuotaManager-journal', 'DIPS', 'DIPS-wal', 'DIPS-shm', 'PrivateAggregation', 'InterestGroups', 'Conversions', 'AutofillStrikeDatabase', 'BudgetDatabase', 'Site Characteristics Database', 'shared_proto_db', 'Platform Notifications', 'WebRTC Logs', 'Origin Bound Certs', 'Network Action Predictor', 'heavy_ad_intervention_opt_out.db', 'declarative_performance_observer.db'];

/** Chromium writes some of its files under a passing name first: "c8056689-….tmp", "Local State~RF12ab.TMP". */
const PASSING = /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}\.tmp$|~RF[0-9a-f]+\.TMP$/i;
const MARKER = '.erasing';                                          // a name the page can't write (main.js okName)
const LOCKS = ['lockfile', 'SingletonLock', 'SingletonCookie', 'SingletonSocket'];   // held by the running Atlas; Windows drops it with the program

/** Which line of the list covers [name] in the data folder: a store, 'browser', 'lock', or null (nobody told the list). */
function known(name) {
  const n = String(name).replace(/\.tmp$/, '');                     // half-written files go with their own
  const s = STORES.find((x) => (typeof x.name === 'string' ? x.name === n : x.name.test(n)));
  if (s) return s.keep && n !== String(name) ? { name: n, step: 'data', what: s.what, his: true } : s;   // (a kept folder stays under its own name only)
  if (n === MARKER || LOCKS.includes(n)) return { name: n, step: 'last', what: 'lock' };
  return BROWSER.includes(n) || BROWSER.includes(String(name)) || PASSING.test(String(name)) ? { name: n, step: 'browser', what: 'browser' } : null;
}

// Kept by Atlas outside its data folder. goes: erased too; else why it stays (the page says so).
const PLACES = [
  { at: 'Windows: Start With Windows', goes: true, step: 'windows' },
  { at: 'Documents/Atlas Bot/Trading/trading-log.csv', goes: true, step: 'data', why: 'the history of his trades' },
  { at: 'Documents/Atlas Bot', goes: 'ticked', step: 'files', why: 'what bots made and what he attached' },
  { at: 'Documents/Atlas Projects', goes: 'ticked', step: 'files', why: 'his software projects' },
  { at: '%USERPROFILE%/.cache/huggingface', goes: false, why: "Atlas Voice's plain model, in a folder other programs use too" },
  { at: 'Documents/Atlas voice test, Documents/Atlas voice training, %USERPROFILE%/atlas-hear-tune/runs', goes: 'unless unticked', step: 'files', why: 'recordings of his voice, and hearing models trained on it (erasevoice.js knows which files)' },
  { at: 'Documents/Atlas voice clips', goes: false, why: "Atlas's designed voices, not his" },
  { at: 'your accounts at AI services', goes: false, why: 'a voice Atlas designed there stays there' },
  { at: 'the encrypted copy in the sync cloud', goes: false, why: 'the other device needs it' },
];

module.exports = { STORES, BROWSER, MARKER, LOCKS, PLACES, known };
