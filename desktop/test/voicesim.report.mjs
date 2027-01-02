// The table of R34, simulated: node test/voicesim.report.mjs, and with VOICE_SIM_ROOT=<another version's renderer folder>.
import * as sim from './voicesim.mjs';
const { evening } = sim;
const SHORT = 'Your first meeting is at nine with the design team. After that you are free until two, when Tunde wants to go over the budget. It looks like rain in the evening, so take the umbrella.';
const LONG = Array.from({ length: 16 }, (_, i) => `This is sentence number ${i + 1} of a fairly long spoken answer that keeps going on for a while.`).join(' ');
for (const engine of ['elevenlabs', 'gemini', 'openai']) for (const [name, text] of [['short', SHORT], ['long', LONG]]) for (const [pace, ai] of [['quick AI', { first: 700, every: 12 }], ['slow AI', { first: 1500, every: 60 }]]) {
  const r = await evening({ ai: { ...ai, turns: [{ text }] } }, { engine });
  console.log(`${engine}, ${name}, ${pace}: first AI text ${r.parts.ai}, first sentence ${r.parts.sentence}, speech ready ${r.parts.ready}, first sound ${r.first}, longest gap ${r.gap}, requests ${r.requests}`);
}
// his own: Fable, a downloaded voice (four times faster than speech, 1.5 s to load), and a brain that thinks for 6 s if it may
for (const [name, text] of [['short', SHORT], ['long', LONG]]) for (const think of [0, 6000]) for (const warm of [true, false]) {
  const F = 'kokoro-bm_fable'; sim.fresh({ keys: ['gemini', 'openrouter'], here: [F] }); Object.assign(sim.store.db.prefs, { provider: 'openrouter', model_openrouter: 'nvidia/nemotron-3-ultra-550b-a55b', voiceDevice: F }); Object.assign(sim.router, { bodies: [], think });
  sim.set({ ai: { turns: [{ text }] } }); if (warm) sim.world.warm = 1; else sim.voice.warmUp();
  const t0 = sim.clock.now; let end; const done = new Promise((r) => { end = r; }); await sim.runTo(sim.ask('What is up?', end).then(() => done));
  const h = sim.world.heard, t = sim.voice.lastTimes && sim.voice.lastTimes(), a = sim.world.asked[0]; let gap = 0; for (let i = 1; i < h.length; i++) gap = Math.max(gap, h[i].from - h[i - 1].to);
  console.log(`Fable ${warm ? 'warm' : 'cold'}, ${name}, brain ${think ? 'thinks 6 s' : 'does not think'}: first AI text ${Math.round((t ? t.ai : a.at) - t0)}, first sentence ${Math.round((t ? t.sentence : a.at) - t0)}, speech ready ${Math.round(a.got - t0)}, first sound ${Math.round(h[0].from - t0)}, longest gap ${Math.round(gap)}`);
}
// what the length of the first sentence costs with Fable, loaded, and a brain that doesn't think (review R34-R3): as he may well say it, with a place to stop, without one, and a question
const REST = ' Then you are free until two. After that Tunde wants to go over the budget.';
const FIRST = {
  'with a strong pause': ['It is a quarter past nine now, my friend.', 'Your first meeting is at nine with Tunde, and it should be over by half past ten.', 'Your first meeting tomorrow is at nine with the whole design team, and it should be over by half past ten if they start on time.', 'Your first meeting tomorrow is at nine with the whole design team on the third floor, and it should be over by half past ten, because Tunde needs the same room for his own call.',
    'Your first meeting tomorrow is at nine with the whole design team on the third floor of the old building, and it should be over by half past ten, because Tunde needs the same room for his own call with the people from Abuja about the money.'],
  'with nowhere to stop': ['It is a quarter past nine in the morning.', 'Your first meeting is at nine with Tunde and the two new people from the design team.', 'Your first meeting tomorrow is at nine with Tunde and the two new people from the design team on the third floor of the old building.', 'Your first meeting tomorrow is at nine with Tunde and the two new people from the design team on the third floor of the old building right next to the big kitchen with the broken window.',
    'Your first meeting tomorrow is at nine with Tunde and the two new people from the design team on the third floor of the old building right next to the big kitchen with the broken window that nobody has come to repair since the storm at the end of last month.'],
};
for (const [kind, list] of Object.entries(FIRST)) for (const s of list) {
  const F = 'kokoro-bm_fable'; sim.fresh({ here: [F] }); sim.store.db.prefs.voiceDevice = F; sim.set({ ai: { turns: [{ text: s + REST }] } }); sim.world.warm = 1; const t0 = sim.clock.now;
  let end; const done = new Promise((r) => { end = r; }); await sim.runTo(sim.ask('?', end).then(() => done)); const h = sim.world.heard; let gap = 0; for (let i = 1; i < h.length; i++) gap = Math.max(gap, h[i].from - h[i - 1].to);
  console.log(`first sentence ${kind}, ${s.length} characters: first sound ${Math.round(h[0].from - t0)}, longest gap ${Math.round(gap)}, first piece ${sim.world.asked[0].text.length} characters`);
}
// he asks for something to be done: the reply waits until it's over (review R34-R16), in Fable's voice and in a cloud voice
const DO = { 'nothing said before the tool': [{ text: '', tool: 'read_log' }, { text: 'Done. Your reminder is set for six tomorrow.' }], 'a longer confirmation': [{ text: '', tool: 'read_log' }, { text: 'Your order for one NQ contract was filled at 21,400, and the stop is in place at 21,350. You have two trades left today. Your balance is on the screen.' }],
  'a long sentence with nowhere to stop': [{ text: '', tool: 'read_log' }, { text: 'Your first meeting tomorrow is now at ten with Tunde and the two new people from the design team on the third floor of the old building.' }], 'a plan before the tool': [{ text: "I'll set that now.", tool: 'read_log' }, { text: 'Done. Your reminder is set for six tomorrow.' }] };
for (const engine of ['Fable', 'gemini']) for (const [pace, ai] of [['quick AI', { first: 700, every: 12 }], ['slow AI', { first: 1500, every: 60 }]]) for (const [name, turns] of Object.entries(DO)) {
  const F = 'kokoro-bm_fable'; sim.fresh(engine === 'Fable' ? { here: [F] } : { engine }); if (engine === 'Fable') sim.store.db.prefs.voiceDevice = F; sim.set({ ai: { ...ai, turns } }); sim.world.warm = 1; const t0 = sim.clock.now;
  let end; const done = new Promise((r) => { end = r; }); await sim.runTo(sim.ask('Set a reminder for six tomorrow.', end).then(() => done)); console.log(`action, ${engine}, ${pace}, ${name}: first sound ${Math.round(sim.world.heard[0].from - t0)}`);
}
