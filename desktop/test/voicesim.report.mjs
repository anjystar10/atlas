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
