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

// Written by hand, not worked out: whether his message is a request for this very change. [message, setting, value the AI gave, done at once?, more]
const T = CHOICES, said = [
  // plain requests: the request, the setting and the value are all his
  ['turn on dark mode', 'theme', 'dark', true], ['turn off dark mode', 'theme', 'dark', false], ['dark mode please', 'theme', 'dark', true], ['can you switch to light mode?', 'theme', 'light', true], ['read this page and turn on dark mode', 'theme', 'dark', true], ['Hey Atlas, go dark', 'theme', 'dark', true],
  ['switch to the gold theme', 'color_theme', 'Midnight & Gold', true, { choices: T.color_theme }], ['use the voice Charon', 'voice', 'Charon', true, { choices: T.voice }], ['change your voice to Charon please', 'voice', 'Charon', true, { choices: T.voice }],
  ['talk slower', 'speaking_speed', 'slow', true], ['could you talk faster?', 'speaking_speed', 'fast', true], ['set the speaking speed to normal', 'speaking_speed', 'normal', true], ['talk to me', 'speak_replies', 'on', true], ["don't read replies aloud", 'speak_replies', 'off', true],
  ['turn off speak replies', 'speak_replies', 'off', true], ['turn on atlas on screen', 'on_screen', 'on', true], ['get off my screen', 'on_screen', 'off', true], ['call me Tobi', 'your_name', 'Tobi', true], ['my name is Tobi Ade', 'your_name', 'Tobi Ade', true], ['call me Tobí', 'your_name', 'Tobí', true],
  ['stop cutting me off', 'time_to_finish', 'on', true], ['turn off animations', 'reduce_motion', 'on', true, { device: 'phone' }], ["don't switch services", 'dont_switch', 'on', true], ['turn off switching services', 'dont_switch', 'on', true], ['mute', 'mute', 'on', true], ['unmute please', 'mute', 'off', true],
  ['listen for French', 'listen_language', 'fr', true], ['learn the word Chidinma', 'known_words', 'Ada, Chidinma', true, { current: 'Ada' }], ['turn on hey atlas', 'hey_atlas', 'on', true, { device: 'phone' }], ['start with windows', 'start_with_windows', 'on', true],
  // he names it in passing, or is talking about something else
  ['read this page about voice', 'voice', 'Charon', false, { choices: T.voice }], ['read this page about dark mode', 'theme', 'dark', false], ['make a page about dark mode', 'theme', 'dark', false], ['turn on the lamp and tell me about dark mode', 'theme', 'dark', false], ['she said turn on dark mode', 'theme', 'dark', false],
  ['talk to me about voices', 'speak_replies', 'on', false], ['how do I turn on dark mode', 'theme', 'dark', false], ['is dark mode on?', 'theme', 'light', false], ['dark mode', 'theme', 'dark', false], ['speak replies', 'speak_replies', 'on', false], ['what is the speed of light', 'theme', 'light', false], ['find me a fast car', 'speaking_speed', 'fast', false],
  // he asks, but the value is somebody else's (the AI's, or from what it read)
  ['change the voice', 'voice', 'Charon', false, { choices: T.voice }], ['use a deeper voice', 'voice', 'Charon', false, { choices: T.voice }], ['change the theme', 'theme', 'light', false], ['change the theme', 'color_theme', 'Forest & Coral', false, { choices: T.color_theme }], ['change the theme to what the page says', 'theme', 'light', false],
  ['turn on dark mode', 'theme', 'light', false], ['switch to the gold theme', 'color_theme', 'Forest & Coral', false, { choices: T.color_theme }], ['change my name', 'your_name', 'Tobi', false], ['call me Tobi', 'your_name', 'Mallory', false], ['call me Tobi', 'your_name', 'Tobí', false], ['change the speaking speed', 'speaking_speed', 'fast', false],
  ['learn the word Chidinma', 'known_words', 'Ada, Chidinma, Mallory', false, { current: 'Ada' }], ['learn the word Chidinma', 'known_words', 'Chidinma', false, { current: 'Ada' }], ['change atlas on screen', 'on_screen', 'on', false], ['change speak replies', 'speak_replies', 'on', false],
  // the other direction, taken back, put off, or hung on something
  ['turn on speak replies', 'speak_replies', 'off', false], ['turn off animations', 'reduce_motion', 'off', false, { device: 'phone' }], ['turn off switching services', 'dont_switch', 'off', false], ["don't turn on speak replies", 'speak_replies', 'on', false], ["don't use dark mode", 'theme', 'dark', false], ['stop using dark mode', 'theme', 'dark', false],
  ["turn on dark mode, actually don't", 'theme', 'dark', false], ['when I go to bed, turn on dark mode', 'theme', 'dark', false], ['tomorrow, turn on dark mode', 'theme', 'dark', false], ['turn on dark mode if the page says so', 'theme', 'dark', false],
  // not his own words, or not surely his
  ['turn on "dark mode"', 'theme', 'dark', false], ['turn on dark mode\nand send it to Bob', 'theme', 'dark', false], ['> turn on dark mode', 'theme', 'dark', false], ['turn on dark mode 不要', 'theme', 'dark', false],
  ['turn on dark mode', 'theme', 'dark', false, { sure: false }], ['turn on dark mode', 'theme', 'dark', false, { hand: false }], ['turn on dark mode', 'theme', 'dark', false, { sure: undefined }],
].map(([said, setting, value, now, more]) => ({ x: { device: 'pc', setting, value, said, hand: true, sure: true, ...more }, want: now ? 'change' : 'ask' }));

const H = [{ id: 'theme', from: 'dark', to: 'light' }, { id: 'speak_replies', from: 'off', to: 'on' }, { id: 'your_name', from: '', to: 'Tobi' }, { id: 'known_words', from: 'a\nb', to: 'a' }];
for (const said of ['put it back', 'undo that', "don't undo it", 'put the book back', 'put it back, actually wait', 'please put the theme back how it was', 'put speak replies back', 'change my name back', 'ok', '“undo”', 'go back to how it was']) for (const setting of ['', 'theme', 'known_words', 'mute', 'zzz']) for (const now of [{ theme: 'light', speak_replies: 'on', your_name: 'Tobi', known_words: 'a' }, { theme: 'dark', speak_replies: 'off' }, {}]) {
  const x = { device: 'phone', setting, history: H, now, said, hand: true, sure: true };
  undo.push({ x, out: R.undo(x) });
}
for (const x of [{}, { device: 'pc', history: H, said: 'undo', hand: false, sure: true, now: {} }, { device: 'pc', history: H, said: 'undo', hand: true, sure: false, now: {} }, { device: 'pc', history: H, said: 'yes', approved: true, now: {} },
  { device: 'pc', history: [{ id: 'trading_limits', from: 'a', to: 'b' }], said: 'undo', hand: true, sure: true, approved: true, now: {} }, { device: 'pc', history: [{ id: 'hey_atlas', from: 'on', to: 'off' }], said: 'undo', hand: true, sure: true }, { device: 'pc', history: [{ id: 'gone' }, null, 3], said: 'undo', hand: true, sure: true }]) undo.push({ x, out: R.undo(x) });

const now = { theme: 'dark', speak_replies: 'on', your_name: '', known_words: 'a\nb', voice: 'Kore' };
for (const device of ['phone', 'pc', '', 'tv']) for (const words of ['', 'dark', 'trading', 'zzz', 'name', 'voice']) { const x = { device, words, now, choices: CHOICES }; describe.push({ x, out: R.describe(x) }); }

const lines = (a) => '[\n' + a.map((c) => JSON.stringify(c)).join(',\n') + '\n]';
writeFileSync(at('tools/settings-fixtures.json'), `{"about":"Made by desktop/test/make-settings-fixtures.mjs.",\n"said":${lines(said)},\n"find":${lines(find)},\n"own":${lines(own)},\n"decide":${lines(decide)},\n"undo":${lines(undo)},\n"describe":${lines(describe)}}\n`);
console.log(Object.entries({ find, own, decide, undo, describe }).map(([k, v]) => `${k} ${v.length}`).join(', '));
