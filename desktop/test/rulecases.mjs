// What the PC's JavaScript answers to thousands of made-up questions (rules-cases.mjs), one JSON line each, whole: with this PC's time zone, the
// bots and the templates the questions are about, which the Rust test (differential_rules.rs) adds by itself. For rustrules.test.mjs and pc-rules.yml.
// node test/rulecases.mjs [how many per rule] [file]
import fs from 'node:fs';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { TEMPLATES } from '../renderer/bottemplates.js';

const BOTS = [{ id: 'bot-reels', name: 'Reel Poster' }, { id: 'sp-research', name: 'Research Bot' }, { id: 'bot-inbox', name: 'Inbox' }, { id: 'b.x', name: 'Ẹ Bot' }];
export function cases(count = 300) {
  const gen = fileURLToPath(new URL('../../rust/crates/atlas-rules/tests/js/rules-cases.mjs', import.meta.url));
  const r = spawnSync(process.execPath, ['--no-warnings', gen, String(count), '20270102'], { encoding: 'utf8', windowsHide: true, maxBuffer: 1 << 28, env: { ...process.env, ATLAS_RULES: 'js' } });
  if (r.status !== 0) throw new Error(r.stderr);
  const tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
  return r.stdout.split('\n').filter(Boolean).map((l) => {
    const c = JSON.parse(l); if (!c.args.tz) c.args.tz = tz; c.args.bots = BOTS; if (c.rule.startsWith('templates.')) c.args.templates = TEMPLATES;
    return JSON.stringify(c);
  }).join('\n');
}
if (process.argv[1] === fileURLToPath(import.meta.url)) fs.writeFileSync(process.argv[3], cases(Number(process.argv[2])));
