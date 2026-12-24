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
  ['erase.js', 'if (within(up, root) || (bots && within(up, bots)))', 'if (bots && within(up, bots))'], ['erase.js', 'if (within(up, root) || (bots && within(up, bots)))', 'if (within(up, root))'],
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
  ['renderer/erase.js', 'data-yes="erase:go:${esc(id)}"', ''], ['renderer/erase.js', 'if (e.isTrusted && !b.disabled) fn(b);', 'if (!b.disabled) fn(b);'], ['renderer/erase.js', 'await kit.sync();', ''], ['renderer/erase.js', 'recent = o && now - o.seen <= RECENT', 'recent = !!o', 'R23-R1: a device not seen for long'],
];
const to = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-erase-guards-')), skip = new Set(['node_modules', 'dist', 'erase-shots']);
const only = process.argv[2]; let bad = 0, done = 0;
const run = (dir) => new Promise((r) => { const p = spawn(process.execPath, ['--no-warnings', '--test', 'test/erase.test.mjs'], { cwd: dir, stdio: 'ignore', env: { ...process.env, NODE_TEST_CONTEXT: undefined } }); p.on('close', r); });
try {
  const work = G.map((g, i) => [i, g]).filter(([i]) => !only || only.split(',').includes(String(i))), hand = async (k) => {
    const dir = path.join(to, 'w' + k); fs.cpSync(from, dir, { recursive: true, filter: (f) => !skip.has(path.basename(f)) });
    if (k === 0 && (await run(dir)) !== 0) throw new Error('the tests fail with every guard in place');
    for (let w; (w = work.shift());) {
      const [i, [f, a, b, name]] = w, at = path.join(dir, f), was = fs.readFileSync(at, 'utf8');
      if (was.split(a).length < 2) { bad++; console.log(`FAIL ${i}: not in ${f} any more: ${a}`); continue; }
      fs.writeFileSync(at, was.replace(a, () => b)); const code = await run(dir); fs.writeFileSync(at, was); done++;
      if (code === 0) bad++; console.log(`${code === 0 ? 'FAIL nobody noticed' : 'ok   noticed'} ${i}: ${f}: ${name || a.trim().slice(0, 90)}`);
    }
  };
  await hand(0); await Promise.all([1, 2].map(hand).concat(hand(3)));
} finally { fs.rmSync(to, { recursive: true, force: true }); }
console.log(`${done} guards taken away, ${bad} unnoticed`); process.exit(bad ? 1 : 0);
