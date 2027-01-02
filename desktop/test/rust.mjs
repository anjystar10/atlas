// Loaded before every test file (npm test: --import): the app's rules answer from Rust in the tests too, as in the app, wherever the native
// part is built (Windows, after `npm ci`). Elsewhere the JavaScript answers, as it would in the app.
// At the end each file says if the JavaScript had to step in, and fails if the two copies ever gave different answers.
import { createRequire } from 'node:module';
import { isMainThread } from 'node:worker_threads';
createRequire(import.meta.url)('../netguard.js').install();   // (no test reaches the internet, whatever it forgets to replace)
const R = createRequire(import.meta.url)('../rules.js');
if (R.page.ready()) globalThis.atlasRules = R.page;
else if (process.platform === 'win32' && process.env.CI && process.env.ATLAS_RULES !== 'js') throw new Error('the Rust rules are not here: ' + R.status().why);
const P = await import('../renderer/rules.js');
if (isMainThread) process.on('exit', () => {
  if (globalThis.atlasRulesMade) return;   // (rustrules.test.mjs puts a pretend Rust there)
  for (const [where, s] of [['page', P.status()], ['main', R.status()]]) {
    if (s.fallbacks || s.differed) console.error(`[rules] ${process.argv[1]} ${where}: ${s.rust} from Rust, ${s.fallbacks} fallbacks, ${s.differed} differed; last: ${s.last}`);
    if (s.differed) process.exitCode = 1;
  }
});
