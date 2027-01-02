// Every local file the main process require()s must be packed into the installer.
// 0.11.0 shipped without attach.js and crashed on launch ("Cannot find module './attach'"); this stops that recurring.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const pkg = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8'));
const files = pkg.build.files.filter(f => !f.startsWith('!'));

function packed(rel) {
  return files.some(f => {
    if (f === rel) return true;
    if (f.endsWith('/**/*')) return rel.startsWith(f.slice(0, -4));
    return false;
  });
}

// walk require('./x') from main.js through every local file it reaches
function localRequires(file) {
  const src = fs.readFileSync(path.join(root, file), 'utf8');
  const out = [];
  for (const m of src.matchAll(/require\(\s*['"](\.{1,2}\/[^'"]+)['"]\s*\)/g)) {
    let rel = path.posix.normalize(path.posix.join(path.posix.dirname(file), m[1]));
    if (!/\.(js|json|node)$/.test(rel)) rel += fs.existsSync(path.join(root, rel + '.js')) ? '.js' : (fs.existsSync(path.join(root, rel, 'index.js')) ? '/index.js' : '.js');
    out.push(rel);
  }
  return out;
}

test('everything main.js loads is inside the installer', () => {
  const seen = new Set();
  const queue = [pkg.main || 'main.js', 'preload.js'];
  const missing = [];
  while (queue.length) {
    const f = queue.shift();
    if (seen.has(f)) continue;
    seen.add(f);
    // (the native parts are built by `npm ci` on Windows; the last tests here check them)
    if (!f.startsWith('hand/build/') && !f.startsWith('rulecore/build/')) assert.ok(fs.existsSync(path.join(root, f)), `${f} is required but does not exist`);
    if (!packed(f)) missing.push(f);
    if (f.endsWith('.js')) queue.push(...localRequires(f));
  }
  assert.deepEqual(missing, [], `not in package.json build.files: ${missing.join(', ')}`);
  assert.ok(seen.size > 10, 'walked the require graph');
});

// The app's own pages forbid inline scripts (script-src 'self'): an inline <script> there never runs.
// The floating orb shipped like that and was a dead, invisible box on top of the screen.
test("the app's pages keep their scripts in files their CSP allows", () => {
  for (const f of fs.readdirSync(path.join(root, 'renderer')).filter((n) => n.endsWith('.html'))) {
    const html = fs.readFileSync(path.join(root, 'renderer', f), 'utf8');
    const csp = (html.match(/Content-Security-Policy" content="([^"]*)"/) || [])[1] || '';
    if (!/script-src[^;]*'self'/.test(csp) || /script-src[^;]*'unsafe-inline'/.test(csp)) continue;
    const inline = [...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/g)].filter((m) => !/\bsrc=/.test(m[1]) && m[2].trim());
    assert.equal(inline.length, 0, `${f} has an inline <script> its CSP blocks`);
    for (const m of html.matchAll(/<script\b[^>]*\bsrc="([^"]+)"/g)) assert.ok(fs.existsSync(path.join(root, 'renderer', m[1])), `${f} loads ${m[1]}, which is missing`);
  }
});

// 2026-12-24: one apostrophe in crewui.js kept the whole window from loading, and no test here opens that file.
test('every file of the app can be read as JavaScript', async () => {
  // one program for all of them, hidden: one for each file put a window on the screen for every one of them
  const { spawnSync } = await import('node:child_process');
  const read = `const fs = require('fs'), path = require('path'), vm = require('vm'), bad = [];
    for (const [dir, module] of [['.', false], ['voices', false], ['renderer', true]]) for (const f of fs.readdirSync(dir)) if (f.endsWith('.js')) {
      const rel = path.posix.join(dir, f), text = fs.readFileSync(rel, 'utf8');
      try { if (module) new vm.SourceTextModule(text); else vm.compileFunction(text); } catch (e) { bad.push(rel + ': ' + e); }
    }
    console.log(JSON.stringify(bad));`;
  const r = spawnSync(process.execPath, ['--no-warnings', '--experimental-vm-modules', '-e', read], { cwd: root, encoding: 'utf8', windowsHide: true });
  assert.equal(r.status, 0, r.stderr); assert.deepEqual(JSON.parse(r.stdout), []);
});

test('the check for his own hand is built and goes into the installer (R31)', { skip: process.platform !== 'win32' || !process.env.CI ? 'built on Windows, in CI' : false }, () => {
  const f = 'hand/build/atlas_hand.node'; assert.ok(pkg.build.files.includes(f) && pkg.build.asarUnpack.includes(f));
  const n = createRequire(import.meta.url)(path.join(root, f)); assert.equal(n.start(), true); assert.deepEqual(n.notes(), []);
});
test('the shared rules in Rust are built, go into the installer, and answer', { skip: process.platform !== 'win32' || !process.env.CI ? 'built on Windows, in CI' : false }, () => {
  const f = 'rulecore/build/atlas_rules.node'; assert.ok(pkg.build.files.includes(f) && pkg.build.asarUnpack.includes(f));
  assert.equal(createRequire(import.meta.url)(path.join(root, f)).call('consent.userSaid', '{"text":"yes"}'), '"yes"');
});
test('a release asks the packed and the installed app whether Rust answers, before anything is published (PC-R4)', () => {
  const steps = fs.readFileSync(path.join(root, '..', '.github', 'workflows', 'desktop.yml'), 'utf8').replace(/\r\n/g, '\n').split(/\n {6}- /);
  const at = (re) => steps.findIndex((s) => re.test(s)), asks = at(/run: \.\/scripts\/check-rules\.ps1 -Setup dist\\Atlas-Setup\.exe/), out = at(/gh release upload/);
  assert.ok(asks > at(/electron-builder --win nsis/) && asks < out, 'it asks after the app is built and before it is published');
  // (PC-R7) the installer is run again only after the known crash, and the summary says how often
  const script = fs.readFileSync(path.join(root, 'scripts', 'check-rules.ps1'), 'utf8');
  assert.match(script, /\$code -ne \$knownCrash\) \{ throw/); assert.match(script, /The installer: \$tries/);
  assert.doesNotMatch(steps[asks], /continue-on-error|\n {8}if:/, 'and a failed answer stops the job'); assert.doesNotMatch(steps[out], /\n {8}if:/);
});
