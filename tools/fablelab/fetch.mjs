// Downloads Atlas's own voice files (tools/voices.json, same addresses, sizes and checksums as the app) plus the full-size
// Kokoro model for the comparison, into <dir>. CI only: nothing here is part of the app.
import fs from 'node:fs'; import path from 'node:path'; import crypto from 'node:crypto';
const dir = process.argv[2], list = JSON.parse(fs.readFileSync(new URL('../voices.json', import.meta.url), 'utf8'));
const fable = list.voices.find((v) => v.id === 'kokoro-bm_fable');
const files = [...(process.platform === 'win32' ? list.parts['engine-win-x64'].files : []), ...list.parts['kokoro-v1.0-q8'].files, ...list.parts['say-en-gb'].files, ...fable.files];
const rev = 'https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/1939ad2a8e416c0acfeecc08a694d14ef25f2231/onnx/';
files.push({ path: 'model.onnx', url: rev + 'model.onnx', size: 325532232, sha256: '8fbea51ea711f2af382e88c833d9e288c6dc82ce5e98421ea61c058ce21a34cb' });
fs.mkdirSync(dir, { recursive: true });
for (const f of files) {
  const r = await fetch(f.url); if (!r.ok) throw new Error(`${f.path}: ${r.status}`);
  const b = Buffer.from(await r.arrayBuffer()), h = crypto.createHash('sha256').update(b).digest('hex');
  if (b.length !== f.size || h !== f.sha256) throw new Error(`${f.path} isn't the expected file`);
  fs.writeFileSync(path.join(dir, f.path), b); console.log('ok', f.path, b.length);
}
