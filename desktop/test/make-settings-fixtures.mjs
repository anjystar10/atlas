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
  const base = { device, setting: s.id, value, choices: CHOICES[s.id] || [], of: 'Gemini', current: { flag: 'on', text: 'Old', list: 'Ada\nBola' }[s.kind], hand: true, sure: true };
  if (['bad', 'refuse'].includes(R.decide({ ...base, said: '' }).do)) { ask({ ...base, said: SAID(s)[0], yes: { say: 'anything' } }); continue; }   // the same whatever he said
  for (const said of SAID(s)) ask({ ...base, said });
  ask({ ...base, said: SAID(s)[0], hand: false }); ask({ ...base, said: SAID(s)[0], sure: false }); ask({ ...base, said: 'yes', yes: { say: 'something else' } }); ask({ ...base, said: 'yes', yes: R.decide({ ...base, said: 'yes' }) });
}
for (const setting of ['', 'nonsense', 'Theme', 'colour theme', 'Speak replies', 'speak-replies', 'your voice', 'theme2', 'constructor', '__proto__']) ask({ device: 'pc', setting, value: 'on', said: 'turn on ' + setting, hand: true, sure: true });
ask({}); ask({ device: 'tv', setting: 'theme', value: 'dark', said: 'dark mode', hand: true, sure: true }); ask({ device: 'pc', setting: 'theme', value: 'dark', said: 'dark mode', hand: 'true', sure: 1 });
ask({ device: 'pc', setting: 'theme', value: 'dark', said: 'dark mode', hand: true, sure: true, yes: 3, current: 'dark' });
for (const x of [{ of: '' }, {}, { of: 'Gemini' }, { of: 'OpenAI', yes: { say: 'Change Model (Gemini) from a to m2' } }, { of: 'Gemini', yes: { say: 'Change Model (Gemini) from a to m2' } }, { of: 'Gemini', current: 'b', yes: { say: 'Change Model (Gemini) from a to m2' } }]) ask({ device: 'pc', setting: 'ai_model', value: 'm2', current: 'a', said: 'yes', hand: true, sure: true, ...x });
for (const value of ['a\u202eb', 'a\u200bb', 'Ada, ada, ADA, Bola', 'x'.repeat(41), Array.from({ length: 20 }, (_, i) => 'w'.repeat(30) + i).join(',')]) for (const setting of ['known_words', 'your_name']) ask({ device: 'pc', setting, value, said: 'call me ' + value, hand: true, sure: true });
ask({ device: 'phone', setting: 'speaking_speed', value: 'fast', said: 'talk quicker', hand: true, sure: true, current: 'normal' });
ask({ device: 'pc', setting: 'voice', value: 'deep', choices: CHOICES.voice, said: 'use the deep river one', hand: true, sure: true });

// Written by hand, not worked out: whether his message is a request for this very change. [message, setting, value the AI gave, done at once?, more]
const T = CHOICES, said = [
  // plain requests: the request, the setting and the value are all his
  ['turn on dark mode', 'theme', 'dark', true], ['turn off dark mode', 'theme', 'dark', false], ['dark mode please', 'theme', 'dark', true], ['can you switch to light mode?', 'theme', 'light', true], ['read this page and turn on dark mode', 'theme', 'dark', true], ['Hey Atlas, make it dark', 'theme', 'dark', true],
  ['switch to the gold theme', 'color_theme', 'Midnight & Gold', true, { choices: T.color_theme }], ['use the voice Charon', 'voice', 'Charon', true, { choices: T.voice }], ['change your voice to Charon please', 'voice', 'Charon', true, { choices: T.voice }],
  ['talk slower', 'speaking_speed', 'slow', true], ['could you talk faster?', 'speaking_speed', 'fast', true], ['set the speaking speed to normal', 'speaking_speed', 'normal', true], ["don't read replies aloud", 'speak_replies', 'off', true],
  ['turn off speak replies', 'speak_replies', 'off', true], ['turn on atlas on screen', 'on_screen', 'on', true], ['get off my screen', 'on_screen', 'off', true], ['call me Tobi', 'your_name', 'Tobi', true], ['my name is Tobi Ade', 'your_name', 'Tobi Ade', true], ['call me Tobí', 'your_name', 'Tobí', true],
  ['stop cutting me off', 'time_to_finish', 'on', true], ['turn off animations', 'reduce_motion', 'on', true, { device: 'phone' }], ["don't switch services", 'dont_switch', 'on', true], ['turn off switching services', 'dont_switch', 'on', true], ['mute', 'mute', 'on', true], ['turn off alarm sound', 'alarm_sound', 'off', true], ['turn on reduce motion', 'reduce_motion', 'on', true, { device: 'phone' }], ['disable animations', 'reduce_motion', 'on', true, { device: 'phone' }], ['disable reduce motion', 'reduce_motion', 'off', true, { device: 'phone' }], ['turn off silent alarms', 'alarm_sound', 'on', true],
  ['listen for French', 'listen_language', 'fr', true], ['turn off hey atlas', 'hey_atlas', 'off', true, { device: 'phone' }], ['start with windows', 'start_with_windows', 'on', true],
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
  // never the opposite of what he said: a "not", or a name that means the reverse
  ["don't turn off the alarm sound", 'alarm_sound', 'off', false], ["don't turn off the alarm sound", 'alarm_sound', 'on', false], ['never turn off alarm sound', 'alarm_sound', 'off', false], ["don't disable speak replies", 'speak_replies', 'off', false], ["don't stop speak replies", 'speak_replies', 'off', false], ['do not turn off the alarm sound', 'alarm_sound', 'off', false],
  ['turn off silent alarms', 'alarm_sound', 'off', false], ['stop silent alarms', 'alarm_sound', 'off', false], ['disable animations', 'reduce_motion', 'off', false, { device: 'phone' }], ['enable animations', 'reduce_motion', 'on', false, { device: 'phone' }], ['stop motion', 'reduce_motion', 'off', false, { device: 'phone' }], ['disable unmute', 'mute', 'off', false],
  ["don't switch services", 'dont_switch', 'off', false], ['stop cutting me off', 'time_to_finish', 'off', false], ['turn off the robot voice', 'natural_voice', 'off', false], ['disable the normal window', 'full_screen_look', 'off', false], ['turn on and off alarm sound', 'alarm_sound', 'off', false],
  // what starts sending his words or his voice to a cloud service, or to another one, asks even then
  ['turn on natural voice', 'natural_voice', 'on', false], ['turn off laptop voice', 'laptop_voice', 'off', false, { device: 'phone' }], ['listen for Hausa', 'listen_language', 'ha', false], ['listen for Yoruba', 'listen_language', 'yo', false], ['listen for Igbo', 'listen_language', 'ig', false], ['set the language to auto', 'listen_language', 'auto', false],
  ["turn off don't switch services", 'dont_switch', 'off', false], ['talk to me', 'speak_replies', 'on', false], ['unmute', 'mute', 'off', false], ['turn on hey atlas', 'hey_atlas', 'on', false, { device: 'phone' }], ['turn on keep listening', 'keep_listening', 'on', false], ['turn on wake more easily', 'wake_easily', 'on', false, { device: 'phone' }], ['learn the word Chidinma', 'known_words', 'Ada, Chidinma', false],
  // everyday sentences that only look like requests
  ['call me tomorrow', 'your_name', 'tomorrow', false], ['call me back', 'your_name', 'back', false], ['call me when you are done', 'your_name', 'when you are', false], ['call me at 5', 'your_name', 'at 5', false], ['call me a taxi', 'your_name', 'a taxi', false], ['call me later please', 'your_name', 'later', false], ['call me on Monday', 'your_name', 'Monday', false], ['my name is on the list', 'your_name', 'on the list', false],
  ['stop talking', 'mute', 'on', false], ['slow down', 'speaking_speed', 'slow', false], ['hold still', 'reduce_motion', 'on', false, { device: 'phone' }], ['I speak French', 'listen_language', 'fr', false], ['go dark', 'theme', 'dark', false],
  // not his own words, or not surely his
  ['turn on "dark mode"', 'theme', 'dark', false], ['turn on dark mode\nand send it to Bob', 'theme', 'dark', false], ['> turn on dark mode', 'theme', 'dark', false], ['turn on dark mode 不要', 'theme', 'dark', false],
  ['turn on dark mode', 'theme', 'dark', false, { sure: false }], ['turn on dark mode', 'theme', 'dark', false, { hand: false }], ['turn on dark mode', 'theme', 'dark', false, { sure: undefined }],
].map(([said, setting, value, now, more]) => ({ x: { device: 'pc', setting, value, said, of: setting === 'voice' ? 'Gemini' : '', hand: true, sure: true, ...more }, want: now ? 'change' : 'ask' }));

const H = [{ id: 'theme', from: 'dark', to: 'light' }, { id: 'speak_replies', from: 'off', to: 'on' }, { id: 'your_name', from: '', to: 'Tobi' }, { id: 'known_words', from: 'a\nb', to: 'a' }, { id: 'ai_model', from: 'm1', to: 'm2', of: 'Gemini' }, { id: 'hearing', from: 'auto', to: 'phone' }];
const OF = { ai_model: 'Gemini', voice: 'Gemini' };
for (const said of ['put it back', 'undo that', "don't undo it", 'put the book back', 'put it back, actually wait', 'please put the theme back how it was', 'put speak replies back', 'change my name back', 'put the hearing back', 'put the model back', 'put the voice back', 'go back', 'ok', '“undo”', 'go back to how it was']) for (const setting of ['', 'theme', 'known_words', 'mute', 'zzz']) for (const now of [{ theme: 'light', speak_replies: 'on', your_name: 'Tobi', known_words: 'a' }, { theme: 'dark', speak_replies: 'off' }, {}]) {
  const x = { device: 'phone', setting, history: H, now, of: OF, said, hand: true, sure: true };   // (what the AI names makes no difference)
  undo.push({ x, out: R.undo(x) });
}
for (const x of [{}, { device: 'pc', history: H, said: 'undo', hand: false, sure: true, now: {} }, { device: 'pc', history: H, said: 'undo', hand: true, sure: false, now: {} }, { device: 'pc', history: H, said: 'yes', yes: R.undo({ device: 'pc', history: H, now: {} }), now: {} },
  { device: 'pc', history: [{ id: 'trading_limits', from: 'a', to: 'b' }], said: 'undo', hand: true, sure: true, yes: { say: 'x' }, now: {} }, { device: 'pc', history: [{ id: 'hey_atlas', from: 'on', to: 'off' }], said: 'undo', hand: true, sure: true }, { device: 'pc', history: [{ id: 'gone' }, null, 3], said: 'undo', hand: true, sure: true }]) undo.push({ x, out: R.undo(x) });

// Written by hand: which change "put it back" takes, and whether it waits for his yes. [message, newest first, want do, want id, more]
const L = (id, from, to, of) => ({ id, from, to, of }), TH = L('theme', 'dark', 'light'), NAME = L('your_name', 'Anjy', 'Tobi');
const back = [
  ['put it back', [TH, NAME], 'change', 'theme'], ['put it back', [TH, NAME], 'change', 'theme', { setting: 'your_name' }], ['put it back', [TH, L('ai_model', 'm1', 'm2', 'Gemini')], 'change', 'theme', { setting: 'ai_model' }],
  ['change my name back', [TH, NAME], 'change', 'your_name'], ['change my name back', [TH, NAME], 'change', 'your_name', { setting: 'theme' }], ['put the voice back', [TH, NAME], 'refuse', 'voice'],
  ['put it back', [L('ai_service', 'Gemini', 'OpenAI')], 'ask', 'ai_service'], ['put it back', [L('ai_model', 'm1', 'm2', 'Gemini')], 'ask', 'ai_model'], ['put it back', [L('voice_service', 'Gemini', 'OpenAI')], 'ask', 'voice_service'], ['put it back', [L('hearing', 'auto', 'phone')], 'ask', 'hearing', { device: 'phone' }], ['put it back', [L('hearing', 'phone', 'auto')], 'change', 'hearing', { device: 'phone' }],
  ['put it back', [L('natural_voice', 'on', 'off')], 'ask', 'natural_voice'], ['put it back', [L('natural_voice', 'off', 'on')], 'change', 'natural_voice'], ['put it back', [L('dont_switch', 'off', 'on')], 'ask', 'dont_switch'], ['put it back', [L('listen_language', 'yo', 'en')], 'ask', 'listen_language'], ['put it back', [L('listen_language', 'fr', 'en')], 'change', 'listen_language'], ['put it back', [L('laptop_hearing', 'off', 'on')], 'ask', 'laptop_hearing'],
  ['put it back', [L('ai_model', 'm1', 'm2', 'OpenAI')], 'refuse', 'ai_model'], ['put it back', [L('voice', 'Kore', 'Charon', 'Gemini')], 'change', 'voice'], ['put it back', [L('voice', 'Kore', 'Charon', 'OpenAI')], 'refuse', 'voice'],
  ['go back', [TH], 'ask', 'theme'], ['turn back', [TH], 'ask', 'theme'], ['that was how it was before', [TH], 'ask', 'theme'], ["don't put it back", [TH], 'ask', 'theme'], ['put the book back', [TH], 'ask', 'theme'], ['go back to how it was', [TH], 'change', 'theme'], ['undo', [TH], 'change', 'theme'], ['yes', [TH], 'ask', 'theme'],
  ['put it back', [TH], 'ask', 'theme', { now: { theme: 'sepia' } }], ['put it back', [L('theme', 'sepia', 'light')], 'refuse', ''], ['put it back', [], 'refuse', ''],
].map(([said, history, want, id, more]) => ({ x: { device: 'pc', said, history, now: Object.fromEntries(history.map((h) => [h.id, h.to])), of: OF, hand: true, sure: true, ...more }, want, id }));

// Written by hand: two services with one name are told apart by id, in the choice, the yes and the history. [x, want do, want why]
const TWO = { choices: ['Gemini', 'Work at a.example', 'Work at b.example'], choice_ids: ['gemini', 'c_1', 'c_2'] }, SVC = { device: 'pc', setting: 'ai_service', ...TWO, hand: true, sure: true }, toB = { ...SVC, value: 'Work at b.example', current: 'Work at a.example', current_id: 'c_1' };
const MOD = { device: 'pc', setting: 'ai_model', value: 'm2', current: 'm1', of: 'Work', of_id: 'c_1', hand: true, sure: true }, PUT = { device: 'pc', said: 'put it back', hand: true, sure: true, choices: { ai_service: TWO.choices }, choice_ids: { ai_service: TWO.choice_ids } };
const svc = (from, from_id, to, to_id) => ({ id: 'ai_service', from, from_id, to, to_id }), B = { now: { ai_service: 'Work at b.example' }, now_id: { ai_service: 'c_2' } };
const ids = [
  ['decide', toB, 'ask', 'choice'], ['decide', { ...toB, value: 'Work' }, 'bad', 'value'], ['decide', { ...toB, value: 'Work at a.example' }, 'same', ''], ['decide', { ...toB, yes: R.decide(toB) }, 'change', ''],
  ['decide', { ...toB, choice_ids: ['gemini', 'c_1', 'c_3'], yes: R.decide(toB) }, 'refuse', 'moved'], ['decide', { ...toB, yes: { say: R.decide(toB).say } }, 'refuse', 'moved'],
  ['decide', MOD, 'ask', 'choice'], ['decide', { ...MOD, yes: R.decide(MOD) }, 'change', ''], ['decide', { ...MOD, of_id: 'c_2', yes: R.decide(MOD) }, 'refuse', 'moved'],
  ['undo', { ...PUT, ...B, history: [svc('Work', 'c_1', 'Work', 'c_2')] }, 'ask', 'choice'], ['undo', { ...PUT, ...B, history: [svc('Work', 'c_2', 'Gemini', 'gemini')] }, 'same', ''], ['undo', { ...PUT, ...B, history: [svc('Old', 'c_9', 'Work', 'c_2')] }, 'refuse', 'gone'],
  ['undo', { ...PUT, history: [{ id: 'ai_model', from: 'm1', to: 'm2', of: 'Work', of_id: 'c_1' }], now: { ai_model: 'm2' }, of: { ai_model: 'Work' }, of_id: { ai_model: 'c_2' } }, 'refuse', 'service'],
  ['undo', { ...PUT, history: [{ id: 'ai_model', from: 'm1', to: 'm2', of: 'Work', of_id: 'c_1' }], now: { ai_model: 'm2' }, of: { ai_model: 'Work at a.example' }, of_id: { ai_model: 'c_1' } }, 'ask', 'choice'],
  ['undo', { ...PUT, said: 'put the voice back', history: [{ id: 'voice_service', from: 'Gemini', to: 'OpenAI' }], now: { voice_service: 'OpenAI' } }, 'refuse', 'nothing'],
].map(([rule, x, want, why]) => ({ rule, x, want, why, out: R[rule](x) }));
// Written by hand: what is shown of a service's address. Never a key, a password or any part of one (made-up ones here). [address, shown]
const address = [['https://a.example/v1', 'a.example'], ['http://b.example:8000/v1/', 'b.example:8000'], ['HTTPS://A.Example', 'a.example'], ['  https://a.example/v1 ', 'a.example'], ['http://localhost:11434/v1', 'localhost:11434'], ['http://nas:8000', 'nas:8000'], ['http://192.168.1.5:1234/v1', '192.168.1.5:1234'], ['http://[fe80::1]:8080/v1', '[fe80::1]:8080'], ['http://[::1]/v1', '[::1]'],
  ['https://a.example/KEY-IN-PATH/v1', 'a.example'], ['https://a.example?key=KEY', 'a.example'], ['https://a.example#KEY', 'a.example'], ['https://a.example\\KEY', 'a.example'], ['https://me:pass@a.example/v1', 'a.example'], ['https://me:pa@ss@a.example/v1', 'a.example'], ['https://me:p@a@ss@a.example:8443/KEY', 'a.example:8443'], ['https://KEY@a.example', 'a.example'],
  ['https://me:12/ss@a.example/v1', ''], ['https://me:pa?ss@a.example/v1', ''], ['https://me:pa#ss@a.example', ''], ['https://a.example/v1/@KEY', ''], ['a.example/v1', ''], ['KEY', ''], ['', ''], ['https://', ''], ['https:///v1', ''], ['ftp://a.example', ''], ['https://a.example:KEY/v1', ''], ['https://a.example:/v1', ''], ['https://a..example', ''], ['https://a b.example', ''], ['https://ü.example', ''], ['https://' + 'k'.repeat(41) + '.example', ''], ['https://[KEY]/v1', ''], ['https://a.example:123456', '']].map(([base, want]) => ({ base, want }));
const svcs = (...l) => ({ list: l.map(([name, base]) => ({ name, base })) });
const labels = [[svcs(['Gemini', 'https://g.example'], ['Work', 'https://me:p@ss@a.example/KEY/v1'], [' work ', 'http://b.example:8000/KEY'], ['Solo', 'https://s.example/KEY']), ['Gemini', 'Work at a.example', ' work  at b.example:8000', 'Solo']],
  [svcs(['Work', 'https://a.example/KEY1'], ['Work', 'https://a.example/KEY2'], ['Work', 'KEY3'], ['Work', 'KEY4'], ['Work', 'https://c.example']), ['Work at a.example (number 1)', 'Work at a.example (number 2)', 'Work (number 1)', 'Work (number 2)', 'Work at c.example']], [svcs(), []]].map(([x, want]) => ({ x, want }));

const now = { theme: 'dark', speak_replies: 'on', your_name: '', known_words: 'a\nb', voice: 'Kore' };
for (const device of ['phone', 'pc', '', 'tv']) for (const words of ['', 'dark', 'trading', 'zzz', 'name', 'voice']) { const x = { device, words, now, choices: CHOICES }; describe.push({ x, out: R.describe(x) }); }

const lines = (a) => '[\n' + a.map((c) => JSON.stringify(c)).join(',\n') + '\n]';
writeFileSync(at('tools/settings-fixtures.json'), `{"about":"Made by desktop/test/make-settings-fixtures.mjs.",\n"said":${lines(said)},\n"back":${lines(back)},\n"ids":${lines(ids)},\n"address":${lines(address)},\n"labels":${lines(labels)},\n"find":${lines(find)},\n"own":${lines(own)},\n"decide":${lines(decide)},\n"undo":${lines(undo)},\n"describe":${lines(describe)}}\n`);
console.log(Object.entries({ find, own, decide, undo, describe }).map(([k, v]) => `${k} ${v.length}`).join(', '));
