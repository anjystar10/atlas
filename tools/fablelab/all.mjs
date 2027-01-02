// Runs every version in versions.json, one process each:  node all.mjs <voice files> <out dir> <phone.json>
import { execFileSync } from 'node:child_process'; import fs from 'node:fs'; import path from 'node:path'; import { fileURLToPath } from 'node:url';
const here = path.dirname(fileURLToPath(import.meta.url)), [, , files, out, phone] = process.argv;
for (const [n, o] of Object.entries(JSON.parse(fs.readFileSync(path.join(here, 'versions.json'), 'utf8')))) execFileSync(process.execPath, [path.join(here, 'gen.mjs'), files, path.join(out, n), n, JSON.stringify(o), phone], { stdio: 'inherit' });
