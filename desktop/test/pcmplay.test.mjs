// The finish on speech that is still arriving (R34) must sound as it did on the whole clip: measured on Atlas's own voice.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { process as whole, DEFAULT, LIGHT } from '../renderer/finish.js';
import { FinishLive, levels } from '../renderer/pcmplay.js';
import { createRequire } from 'node:module';
globalThis.window = { atlasHost: {} };
const { wavPcm } = createRequire(import.meta.url)('../atlasvoice.js');
const { pcm, rate } = wavPcm(readFileSync(new URL('../voice-server/atlas-voice.wav', import.meta.url)));
const x = new Float64Array(pcm.length >> 1); for (let i = 0; i < x.length; i++) x[i] = pcm.readInt16LE(2 * i) / 32768;
const rms = (v, a = 0, b = v.length) => { let s = 0; for (let i = a; i < b; i++) s += v[i] * v[i]; return Math.sqrt(s / (b - a)); };
const live = (f, sizes) => { const out = []; let k = 0; for (let i = 0; i < x.length;) { const n = sizes[k++ % sizes.length]; out.push(...f.push(x.subarray(i, i + n))); i += n; } out.push(...f.end()); return out; };

test('at the same level it is the same sound, however it arrives', () => {
  for (const a of [DEFAULT, LIGHT]) {
    const want = whole(x, rate, a);
    // the level the whole clip got: found from the two outputs before the limiter had anything to do
    const one = new FinishLive(rate, a, 'k', 1); const flat = live(one, [4800]);
    const g = Math.sqrt(one.sumIn / one.sumOut);
    for (const sizes of [[4800], [1, 777, 3001, 240]]) {
      const got = live(new FinishLive(rate, a, 'k', g), sizes); assert.equal(got.length, want.length);
      let worst = 0; for (let i = 0; i < want.length; i++) worst = Math.max(worst, Math.abs(got[i] - want[i])); assert.ok(worst < 1e-6, `differs by ${worst}`);
    }
    assert.equal(flat.length, want.length);
  }
});
test('and its level stays within half a decibel of the whole clip’s, from the second piece on', (t) => {
  const want = whole(x, rate), off = (got) => { let m = 0; const w = Math.floor(rate / 2); for (let i = 0; i + w <= x.length; i += w) if (rms(want, i, i + w) > 0.01) m = Math.max(m, Math.abs(20 * Math.log10(rms(got, i, i + w) / rms(want, i, i + w)))); return m; };
  levels.clear(); const first = off(live(new FinishLive(rate, DEFAULT, 'v'), [2400])), second = off(live(new FinishLive(rate, DEFAULT, 'v'), [2400]));
  t.diagnostic(`furthest from the whole clip's level: ${first.toFixed(2)} dB on the first piece ever, ${second.toFixed(2)} dB after`);
  assert.ok(first < 1, `${first} dB`); assert.ok(second < 0.5, `${second} dB`);
});
