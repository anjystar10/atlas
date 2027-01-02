// Every guard of Erase Atlas (PC) taken away, one at a time, in a copy: erase.test.mjs must fail each time (review R23-R3).
// Slow (minutes), so it is run by hand when a guard changes: npm run test:erase-guards. Nothing outside temporary folders is touched.
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path'; import { spawn } from 'node:child_process';
const from = path.join(import.meta.dirname, '..'), G = [
  ['main.js', 'erase.guard(ipcMain);', ''], ['main.js', 'erase.atStart({ app, dialog });', ''],
  ['erase.js', "(!app.isPackaged && process.env.ATLAS_DATA && process.env.ATLAS_HELLO)", '(process.env.ATLAS_HELLO)', 'the stand-in for Windows Hello in the installed app'],
  ['erase.js', 'process.env.ATLAS_DATA && !app.isPackaged && process.env.ATLAS_COPY ?', 'process.env.ATLAS_COPY ?'],
  ['erase.js', "case 'look': return shield.active() ?", "case 'look': return false ?"], ['erase.js', "case 'go': return shield.active() ?", "case 'go': return false ?"],
  ['erase.js', 't - me.beat > BEAT_MS || !d.visible()', 't - me.beat > BEAT_MS'], ['erase.js', 't - me.beat > BEAT_MS || !d.visible()', '!d.visible()'],
  ['erase.js', "        if (!d.visible()) return drop(\"Atlas's window was put away, so nothing was erased.\");\n        me.step = 'erasing'", "        me.step = 'erasing'", 'put away during the last check'],
  ['erase.js', 'if (w.length || c) return drop(w[0] || c);', 'if (w.length) return drop(w[0]);', 'the copy again at the end'], ['erase.js', 'if (w.length || c) return drop(w[0] || c);', 'if (c) return drop(c);', 'bots and trades again at the end'],
  ['erase.js', 'if (within(up, root) || mine.some((d) => within(up, d)))', 'if (mine.some((d) => within(up, d)))'], ['erase.js', 'if (within(up, root) || mine.some((d) => within(up, d)))', 'if (within(up, root))'],
  ['erase.js', "if (channel === 'erase') return { erasing: true }; throw new Error(BUSY);", '', 'every channel refused once it is certain'], ['erase.js', 'if (flow && flow.active() && HANDS.has(channel)', 'if (false && HANDS.has(channel)'],
  ['erase.js', "if (flow) flow.cancel('Your phone", "if (false) flow.cancel('Your phone"], ['erase.js', "'voice:install', 'hear:install', 'hear:start'", "'voice:install'"],
  ['hello.js', 'm && m[1] === id ? m[2]', 'm ? m[2]'], ['erase.js', "if (said !== 'Verified')", 'if (!said)'], ["erase.js", "if (can !== 'Available')", 'if (false)'],
  ['erase.js', 'if (within(fs.realpathSync.native(p), fs.realpathSync.native(root))) {', 'if (true) {', 'a mounted drive'],
  ['erase.js', "windows: () => windowsOff(app)", 'windows: () => {}', 'Start With Windows'], ['erase.js', 'function windowsOff(app) { if (app.isPackaged && !process.env.ATLAS_DATA)', 'function windowsOff(app) { if (true)'],
  ['erase.js', "    if (!underWay(nodeFs, dir)) return;\n    const root", '    const root', 'R23-R4: looked at again once it has the lock'], ['erase.js', "  if (!underWay(fs, root)) throw new Stop('No erase was confirmed here, so nothing was erased.');\n", ''],
  ['erase.js', "const STEPS = ['unlink', 'keys', 'data'", "const STEPS = ['keys', 'data', 'unlink'"], ['erase.js', "if (step === 'unlink' && held.length) return", 'if (false) return'],
  ['erase.js', 'if (clock() - me.at < SEEN_MS)', 'if (false)'], ['erase.js', 'if (word !== WORD)', 'if (false)'], ['erase.js', 'if (waits.length) return back(waits[0]);', ''],
  ['erase.js', 'if (!chosen && (!packaged || testing))', 'if (false)'], ['erase.js', 'let st; try { st = fs.lstatSync(dir); }', 'let st; try { st = fs.statSync(dir); }', 'the folder itself is a link'], ['erase.js', "if (chosen) { const odd", 'if (false) { const odd'], ['erase.js', 'for (const h of holders.filter(Boolean))', 'for (const h of [])'],
  ['erase.js', 'if (unmark()) throw', 'throw', 'R23-R2: said only when the marker is gone'], ['erase.js', ' : UNSURE;', ` : "Atlas couldn't start erasing, so nothing was erased.";`, 'R23-R2: an unforeseen error'],
  ['erase.js', "app.listeners('will-quit') : []", '[] : []', 'the engines closed first'], ['erase.js', 'if (r.left.length) { holders(root);', 'if (r.left.length) {', 'an engine that outlived Atlas'], ['erase.js', "if (hearInstalling()) out.push", 'if (false) out.push'],
  ['erase.js', "$_.ProcessName -like 'python*' -and", '$false -and', 'the real Python'],
  ['erase.js', 'if (now() - remoteAt() < REMOTE_MS)', 'if (false)'], ['erase.js', '  if (shielded()) out.push', '  if (false) out.push'], ['erase.js', 'if (!w || w.isDestroyed() || e.sender !== w.webContents)', 'if (!w)'],
  ['erase.js', "if (v.problem) locked.add(what);", '', 'R23-R6: a vault that does not open'], ['erase.js', "join('[\\\\s-]*')", "join('')", 'R23-R6: other spaces'],
  // what stays, and what doesn't (2026-12-24)
  ['erasekeep.js', 'if (all.some(([r]) => LEARNED.test(r))) return { gone: null };', '', 'a model that learned from him'], ['erasekeep.js', 'mtimeMs / 1000 - 1 <= at', 'mtimeMs > 0', 'a model written over'], ['erasekeep.js', 'else if (ok) ok = MODEL_FILE.test(r);', '', 'an unknown file in a model'], ['erasekeep.js', "if (n !== 'config.json' || k !== 'file') gone.push(n);", '', 'an unknown file in an engine'],
  ['erasekeep.js', "if (!VENV.has(m.toLowerCase()) ||", 'if (false ||'], ['erasekeep.js', "=== has.get(m) ? good : bad", '>= 0 ? good : bad', 'an unknown file among the voices'], ['erasekeep.js', "if (!has || kind(fs, path.join(dir, n)) !== 'dir') { gone.push(n); continue; }", 'if (!has) continue;', 'half downloads and other folders'], ['erasekeep.js', 'can.includes(was.model) ? was.model : can[0]', 'was.model'],
  ['erase.js', 'if (p.config) { try {', 'if (false) { try {', 'the config written again'], ['erase.js', 'left.push(...p.gone,', 'left.push(', 'looked at again at the end'], ['erase.js', 'if (!removeTradingLog({', 'if (false && !removeTradingLog({'], ['erase.js', "['Atlas Projects', ticked.projects === true]", "['Atlas Projects', true]"],
  ['erase.js', "const coins = a.broker === 'bybit' &&", 'const coins = true ||'], ['erase.js', ' && !/(^|; )\\S+ -/.test(pos[1])', ''], ['erase.js', "|| ord[1] !== 'none') out.push", ') out.push', 'open orders'],
  ['eraselist.js', "s.keep && n !== String(name) ?", 'false ?'], ['erase.js', "nodeFs.existsSync(path.join(root, n)))) holders(root);", 'false)) holders(root);', 'the engine stopped first'],
  ['erasevoice.js', "kind(fs, d) === 'dir' && path.relative(fs.realpathSync.native(up), fs.realpathSync.native(d)) === name ? d : null", 'd', 'his voice through a link (two checks that cover each other, so both at once)'], ['erasevoice.js', '(TAKE.test(f) && take(fs, path.join(d, f)))', 'TAKE.test(f)', 'any sound file'], ['erasevoice.js', 'others = publicOnly(fs, d)', 'others = false', 'a model of public speakers'], ['erasevoice.js', '{ test: (x) => RUN.some((r) => r.test(x)) }', '{ test: () => true }', 'something unknown in an attempt'], ['erase.js', 'ticked.voice === true && !removeVoice', '!removeVoice'],
  ['renderer/erase.js', 'data-yes="erase:go:${esc(id)}"', ''], ['renderer/erase.js', 'if (e.isTrusted && !b.disabled) fn(b);', 'if (!b.disabled) fn(b);'], ['renderer/erase.js', 'await kit.sync();', ''], ['renderer/erase.js', 'recent = o && now - o.seen <= RECENT', 'recent = !!o', 'R23-R1: a device not seen for long'],
];
const to = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-erase-guards-')), skip = new Set(['node_modules', 'dist', 'erase-shots']);
// only these ("5,31"), or one part of them all ("2/6": CI runs the parts side by side)
const only = process.argv[2], part = /^(\d+)\/(\d+)$/.exec(only || ''); let bad = 0, done = 0;
const run = (dir, show) => new Promise((r) => { const p = spawn(process.execPath, ['--no-warnings', '--import', './test/offline.mjs', '--test', 'test/erase.test.mjs'], { cwd: dir, windowsHide: true, stdio: show ? 'inherit' : 'ignore', env: { ...process.env, NODE_TEST_CONTEXT: undefined } }), t = setTimeout(() => p.kill(), 300_000); p.on('close', (c) => { clearTimeout(t); r(c === 0 ? 0 : 1); }); });   // (tests that never end didn't pass)
try {
  const work = G.map((g, i) => [i, g]).filter(([i]) => (part ? i % part[2] === part[1] % part[2] : !only || only.split(',').includes(String(i)))), hand = async (k) => {
    const dir = path.join(to, 'w' + k); fs.cpSync(from, dir, { recursive: true, filter: (f) => !skip.has(path.basename(f)) });
    if (k === 0 && (await run(dir, true)) !== 0) throw new Error('the tests fail with every guard in place');
    for (let w; (w = work.shift());) {
      const [i, [f, a, b, name]] = w, at = path.join(dir, f), was = fs.readFileSync(at, 'utf8').replace(/\r\n/g, '\n');   // (Windows' git may have changed the line ends)
      if (was.split(a).length < 2) { bad++; console.log(`FAIL ${i}: not in ${f} any more: ${a}`); continue; }
      fs.writeFileSync(at, was.replace(a, () => b)); const code = await run(dir); fs.writeFileSync(at, was); done++;
      if (code === 0) bad++; console.log(`${code === 0 ? 'FAIL nobody noticed' : 'ok   noticed'} ${i}: ${f}: ${name || a.trim().slice(0, 90)}`);
    }
  };
  await hand(0); await Promise.all([1, 2].map(hand).concat(hand(3)));
} finally { fs.rmSync(to, { recursive: true, force: true }); }
console.log(`${done} guards taken away, ${bad} unnoticed`); process.exit(bad ? 1 : 0);

