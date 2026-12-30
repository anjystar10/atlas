// How often a halting sentence sets off the early hearing (R34): node test/halting.report.mjs. Plain rules, no sound.
import { Endpointer, Pace } from '../renderer/speech.js';
import { Early, earlyAfter } from '../renderer/hearearly.js';
const say = (pauses, words) => [[0.001, 300], ...pauses.flatMap((p) => [[0.1, words], [0.001, p]]), [0.1, words], [0.001, 9000]];
const kinds = { 'fluent, short breaths (300 ms)': [say([300, 300, 300], 1500), new Pace(320, 20)], 'thinking pauses of 0.7 to 1 s, pace not learned yet': [say([700, 900, 1000, 800, 700], 1500), new Pace()], 'the same, pace learned': [say([700, 900, 1000, 800, 700], 1500), new Pace(950, 40)],
  'a stammer: a word, then 0.9 s, twelve times, not learned': [say(Array(12).fill(900), 500), new Pace()], 'the same, learned': [say(Array(12).fill(900), 500), new Pace(900, 40)], 'uneven: every third pause 1.4 s, learned': [say([600, 700, 1400, 600, 700, 1400, 600, 700, 1400], 1200), new Pace(1000, 40)] };
for (const [name, [steps, pace]] of Object.entries(kinds)) for (const patient of [false, true]) {
  const end = pace.endSilenceMs(patient), ep = new Endpointer({ endSilenceMs: end }), e = new Early(earlyAfter(pace.p90, pace.n, end), end - 400), from = e.after; let runs = 0, last = 0, v = 'going', ms = 0;
  for (const [level, len] of steps) for (let i = 0; i < len / 20 && v === 'going'; i++) { v = ep.feed(level); ms += 20; if (v === 'going' && e.start(ep)) { runs++; last = ms; } }
  console.log(`${name}${patient ? ', Give Me Time to Finish' : ''}: waits ${end} ms; early hearing after ${from} ms of quiet, ${runs} in all, ${e.fits(ep) ? `the last one ${ms - last} ms ahead of the end` : 'none that could be used'}${v === 'done' && ms < steps.reduce((s, x) => s + x[1], 0) - 9000 ? ' (Atlas took a pause for the end)' : ''}`);
}
