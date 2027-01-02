// Atlas's own settings, kept the same in all three places. The list is rust/crates/atlas-rules/src/settings.json. This
// copies it to the phone and the PC, and writes tools/settings-fixtures.json: cases answered by the PC's rules
// (renderer/settingsrules.js), which the Rust core and the phone's Kotlin must answer alike. What the answers should be is
// checked by hand in test/selfsettings.test.mjs; these cases only keep the three the same.
// Run: node desktop/test/make-settings-fixtures.mjs
import { readFileSync, writeFileSync } from 'node:fs';
const at = (p) => new URL('../../' + p, import.meta.url);
const text = readFileSync(at('rust/crates/atlas-rules/src/settings.json'), 'utf8').replace(/\r\n/g, '\n');
writeFileSync(at('app/src/main/resources/atlas-settings.json'), text);
writeFileSync(at('desktop/renderer/settingslist.js'), `// Made from rust/crates/atlas-rules/src/settings.json by desktop/test/make-settings-fixtures.mjs: change it there.\nexport default ${text.trimEnd()};\n`);
const R = await import('../renderer/settingsrules.js');
const LIST = JSON.parse(text).settings;

const find = [], decide = [], undo = [], describe = [], own = [];
const WORDS = ['dark', 'dark mode', 'turn on hey atlas', 'my trading settings', 'max order', 'theme', 'colour', 'sir', 'voice', 'deeper voice please', 'the', '', 'off', 'zzz', 'yor', 'don’t switch services', "DON'T SWITCH",
  'wake', 'erase atlas', 'api key', 'put the orb back in the corner', 'quiet hours', 'Ünïcode thème', 'İstanbul dark mode', 'stop talking', 'K', 'ſir', 'speak replies speak replies', 'passwords', 'ring', 'notif', 'start with windows'];
for (const words of WORDS) for (const device of ['', 'phone', 'pc']) find.push({ words, device, out: R.find(words, device) });

const OWN = ['', '  ', 'turn on dark mode', '> turn on dark mode', '> quoted\nturn on dark mode', 'read this:\nturn on dark mode', 'summarise "turn on dark mode"', 'summarise “turn on dark mode” now', 'run `dark mode', '```\ndark mode\n``` hello', 'a ``` b', '«dark» mode',
  '\r\n\t turn it on \r\n', 'x'.repeat(300), 'x'.repeat(301), '😀'.repeat(150), '😀'.repeat(151), '"a" b "c', '“a b'];
for (const t of OWN) own.push({ text: t, out: R.ownWords(t) });

const CHOICES = { voice: ['Atlas', 'Kore', 'Charon', 'Deep River'], voice_service: ['Gemini', 'ElevenLabs'], color_theme: ['Midnight & Gold', 'Graphite & Cyan', 'Forest & Coral', 'Atlas Indigo'], ai_service: ['Gemini', 'OpenAI'] };
const SAID = (s) => [`turn on ${s.name}`, `turn off ${s.name}`, `please change ${(s.words || [])[0] || s.name}`, 'summarise this page for me', `is ${s.name} on?`, `don't turn on ${s.name}`, `read this: "turn on ${s.name}"`, 'put it back'];
const VALUES = { flag: ['on', 'Off', 'maybe', ''], choice: ['dark', 'slower', 'phone only', 'auto', 'x'], pick: ['kore', 'the gold one', 'gemini', 'Nobody', ''], text: ['Tobi', ' a\nb ', '', 'x'.repeat(41)], list: ['Chidinma, Lekki;Ada', ' ,', Array(61).fill('a').join(',')], language: ['French', 'de', 'en-NG', 'english (uk)', 'auto', 'klingon'], none: ['on'] };
const ask = (x) => decide.push({ x, out: R.decide(x) });
for (const s of LIST) for (const device of ['phone', 'pc']) for (const value of VALUES[s.kind]) {
  const base = { device, setting: s.id, value, choices: CHOICES[s.id] || [], hand: true, sure: true };
  if (['bad', 'refuse'].includes(R.decide({ ...base, said: '' }).do)) { ask({ ...base, said: SAID(s)[0], approved: true }); continue; }   // the same whatever he said
  for (const said of SAID(s)) ask({ ...base, said });
  ask({ ...base, said: SAID(s)[0], hand: false }); ask({ ...base, said: SAID(s)[0], sure: false }); ask({ ...base, said: 'yes', approved: true });
}
for (const setting of ['', 'nonsense', 'Theme', 'colour theme', 'Speak replies', 'speak-replies', 'your voice', 'theme2', 'constructor', '__proto__']) ask({ device: 'pc', setting, value: 'on', said: 'turn on ' + setting, hand: true, sure: true });
ask({}); ask({ device: 'tv', setting: 'theme', value: 'dark', said: 'dark mode', hand: true, sure: true }); ask({ device: 'pc', setting: 'theme', value: 'dark', said: 'dark mode', hand: 'true', sure: 1 });
ask({ device: 'pc', setting: 'theme', value: 'dark', said: 'dark mode', hand: true, sure: true, approved: 'yes', current: 'dark' });
ask({ device: 'phone', setting: 'speaking_speed', value: 'fast', said: 'talk quicker', hand: true, sure: true, current: 'normal' });
ask({ device: 'pc', setting: 'voice', value: 'deep', choices: CHOICES.voice, said: 'use the deep river one', hand: true, sure: true });

const H = [{ id: 'theme', from: 'dark', to: 'light' }, { id: 'speak_replies', from: 'off', to: 'on' }, { id: 'your_name', from: '', to: 'Tobi' }, { id: 'known_words', from: 'a\nb', to: 'a' }];
for (const said of ['put it back', 'undo that', "don't undo it", 'put speak replies back', 'change my name back', 'ok', '“undo”', 'go back to how it was']) for (const setting of ['', 'theme', 'known_words', 'mute', 'zzz']) for (const now of [{ theme: 'light', speak_replies: 'on', your_name: 'Tobi', known_words: 'a' }, { theme: 'dark', speak_replies: 'off' }, {}]) {
  const x = { device: 'phone', setting, history: H, now, said, hand: true, sure: true };
  undo.push({ x, out: R.undo(x) });
}
for (const x of [{}, { device: 'pc', history: H, said: 'undo', hand: false, sure: true, now: {} }, { device: 'pc', history: H, said: 'undo', hand: true, sure: false, now: {} }, { device: 'pc', history: H, said: 'yes', approved: true, now: {} },
  { device: 'pc', history: [{ id: 'trading_limits', from: 'a', to: 'b' }], said: 'undo', hand: true, sure: true, approved: true, now: {} }, { device: 'pc', history: [{ id: 'hey_atlas', from: 'on', to: 'off' }], said: 'undo', hand: true, sure: true }, { device: 'pc', history: [{ id: 'gone' }, null, 3], said: 'undo', hand: true, sure: true }]) undo.push({ x, out: R.undo(x) });

const now = { theme: 'dark', speak_replies: 'on', your_name: '', known_words: 'a\nb', voice: 'Kore' };
for (const device of ['phone', 'pc', '', 'tv']) for (const words of ['', 'dark', 'trading', 'zzz', 'name', 'voice']) { const x = { device, words, now, choices: CHOICES }; describe.push({ x, out: R.describe(x) }); }

const lines = (a) => '[\n' + a.map((c) => JSON.stringify(c)).join(',\n') + '\n]';
writeFileSync(at('tools/settings-fixtures.json'), `{"about":"Made by desktop/test/make-settings-fixtures.mjs.",\n"find":${lines(find)},\n"own":${lines(own)},\n"decide":${lines(decide)},\n"undo":${lines(undo)},\n"describe":${lines(describe)}}\n`);
console.log(Object.entries({ find, own, decide, undo, describe }).map(([k, v]) => `${k} ${v.length}`).join(', '));
