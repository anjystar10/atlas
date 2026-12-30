// The table of R34, simulated: node test/voicesim.report.mjs, and with VOICE_SIM_ROOT=<another version's renderer folder>.
import { evening } from './voicesim.mjs';
const SHORT = 'Your first meeting is at nine with the design team. After that you are free until two, when Tunde wants to go over the budget. It looks like rain in the evening, so take the umbrella.';
const LONG = Array.from({ length: 16 }, (_, i) => `This is sentence number ${i + 1} of a fairly long spoken answer that keeps going on for a while.`).join(' ');
for (const engine of ['elevenlabs', 'gemini', 'openai']) for (const [name, text] of [['short', SHORT], ['long', LONG]]) for (const [pace, ai] of [['quick AI', { first: 700, every: 12 }], ['slow AI', { first: 1500, every: 60 }]]) {
  const r = await evening({ ai: { ...ai, turns: [{ text }] } }, { engine });
  console.log(`${engine}, ${name}, ${pace}: first AI text ${r.parts.ai}, first sentence ${r.parts.sentence}, speech ready ${r.parts.ready}, first sound ${r.first}, longest gap ${r.gap}, requests ${r.requests}`);
}
