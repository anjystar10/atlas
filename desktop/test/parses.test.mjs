// Every script of the PC app parses as what it is, and every name it imports exists (R13-R17). One page script that doesn't
// parse stops the whole page: Atlas would open with nothing in it working, while every other test stays green. Nothing here
// runs the scripts. Node's module parser is only reachable with a flag, so it is a process of its own.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
const DESKTOP = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

const CHECK = `
const vm = require('node:vm'), fs = require('node:fs'), path = require('node:path'); const bad = [], made = new Map();
const files = JSON.parse(fs.readFileSync(0, 'utf8'));
const get = (f) => { if (!made.has(f)) { let m = null; try { m = new vm.SourceTextModule(fs.readFileSync(f, 'utf8'), { identifier: f }); } catch (e) { bad.push(path.basename(f) + ': ' + e); } made.set(f, m); } return made.get(f); };
(async () => {
  for (const f of files.scripts) { try { vm.compileFunction(fs.readFileSync(f, 'utf8').replace(/^#!.*/, ''), ['exports', 'require', 'module', '__filename', '__dirname'], { filename: f }); } catch (e) { bad.push(path.basename(f) + ': ' + e); } }
  for (const f of files.modules) get(f);
  if (!bad.length) for (const f of files.modules) { const m = get(f); if (m.status === 'unlinked') try { await m.link((name, from) => get(path.resolve(path.dirname(from.identifier), name))); } catch (e) { bad.push(path.basename(f) + ': ' + e); } }
  console.log(JSON.stringify(bad));
})();`;
function problems(files) {
  const r = spawnSync(process.execPath, ['--no-warnings', '--experimental-vm-modules', '-e', CHECK], { input: JSON.stringify({ scripts: [], modules: [], ...files }), encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr); return JSON.parse(r.stdout);
}
const under = (dir) => fs.readdirSync(path.join(DESKTOP, dir), { recursive: true }).map((n) => path.join(DESKTOP, dir, n)).filter((f) => f.endsWith('.js'));

test('every page script and every main-process file parses, and every import exists', () => {
  const modules = under('renderer'), scripts = fs.readdirSync(DESKTOP).filter((n) => n.endsWith('.js')).map((n) => path.join(DESKTOP, n));
  for (const n of ['app.js', 'crewui.js', 'orb-float.js']) assert.ok(modules.some((f) => path.basename(f) === n), n); for (const n of ['main.js', 'preload.js', 'trading.js']) assert.ok(scripts.some((f) => path.basename(f) === n), n);
  assert.deepEqual(problems({ modules, scripts }), []);
});

test('the check sees a stray apostrophe, a missing name, and a module where a script should be', () => {
  const d = fs.mkdtempSync(path.join(os.tmpdir(), 'atlas-parses-')), f = (n, t) => { fs.writeFileSync(path.join(d, n), t); return path.join(d, n); };
  assert.match(problems({ modules: [f('a.js', "export const t = 'it can't';")] })[0], /^a\.js: SyntaxError/);
  f('b.js', 'export const one = 1;'); assert.match(problems({ modules: [f('c.js', "import { two } from './b.js';")] })[0], /two/);
  assert.match(problems({ scripts: [f('d.js', 'export const x = 1;')] })[0], /^d\.js: SyntaxError/); assert.deepEqual(problems({ modules: [path.join(d, 'b.js')], scripts: [f('e.js', 'module.exports = 1; return;')] }), []);
});
