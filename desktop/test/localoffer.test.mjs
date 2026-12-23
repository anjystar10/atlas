// With no AI connected, Atlas finds the models already on this PC and asks before using one (0.12.5).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { choose, canChat, worthAsking, seenKey, offerText } from '../renderer/localoffer.js';

const can = (...c) => ['completion', ...c];
const M = { oss: { id: 'gpt-oss:20b', sizeMb: 13154, can: can('tools') }, r1: { id: 'deepseek-r1:8b', sizeMb: 4983, can: can('tools') }, coder: { id: 'qwen2.5-coder:7b', sizeMb: 4466, can: can('tools') },
  embed: { id: 'qwen3-embedding:0.6b', sizeMb: 610, can: ['embedding', 'tools'] }, qwen: { id: 'qwen3.5:9b', sizeMb: 6294, can: can('vision', 'tools') }, plain: { id: 'gemma3:4b', sizeMb: 3200, can: can() } };
const pc = (free, card, ...models) => ({ totalRamMb: 16000, freeRamMb: free, gpus: card ? [{ name: 'RTX', vramTotalMb: 6144, vramFreeMb: card }] : [], runtimes: [{ name: 'Ollama', base: 'http://localhost:11434/v1', models }] });

test('a model that cannot chat is never offered, even when it is the only one that fits', () => {
  assert.equal(canChat(M.embed), false); assert.equal(canChat(M.qwen), true);
  for (const id of ['nomic-embed-text', 'bge-m3', 'whisper-large', 'jina-reranker']) assert.equal(canChat({ id }), false, id);
  for (const id of ['llama-3.2-3b', 'mistral-7b']) assert.equal(canChat({ id }), true, id);
  const r = choose(pc(4000, 0, M.embed, M.oss)); assert.equal(r.best, null); assert.equal(r.tooBig.id, 'gpt-oss:20b');
});

test('the one offered fits now, can use the tools, and is made for talking', () => {
  assert.equal(choose(pc(12000, 5500, M.coder, M.embed, M.r1, M.qwen, M.oss)).best.id, 'qwen3.5:9b');
  assert.equal(choose(pc(12000, 5500, M.plain, M.r1)).best.id, 'deepseek-r1:8b', 'tools matter more than running on the card');
  assert.equal(choose(pc(12000, 5500, M.plain)).best.id, 'gemma3:4b'); assert.match(offerText(choose(pc(12000, 5500, M.plain)).best).note, /can’t use Atlas’s tools/);
  assert.equal(choose(pc(12000, 5500, M.coder, M.r1)).others, 1);
});

test('nothing that would freeze the PC is offered: it says which one and leaves it', () => {
  const r = choose(pc(2885, 5585, M.coder, M.r1, M.qwen, M.oss, M.embed));   // this laptop, 23 December
  assert.equal(r.best, null); assert.equal(r.tooBig.id, 'deepseek-r1:8b');
  assert.deepEqual(choose(null), { best: null, others: 0, tooBig: null }); assert.deepEqual(choose({}), { best: null, others: 0, tooBig: null });
});

test('"Not now" is remembered until there is a new model', () => {
  const a = pc(12000, 5500, M.r1), declined = seenKey(a);
  assert.equal(worthAsking(a, null), true); assert.equal(worthAsking(a, declined), false); assert.equal(worthAsking(pc(9000, 0, M.r1, M.embed), declined), false);
  assert.equal(worthAsking(pc(12000, 5500, M.r1, M.qwen), declined), true);
});

test('Atlas never picks one by itself: only a press uses it, and only the known Ollama app can be opened', () => {
  const app = readFileSync(new URL('../renderer/app.js', import.meta.url), 'utf8'), dev = readFileSync(new URL('../device.js', import.meta.url), 'utf8'), main = readFileSync(new URL('../main.js', import.meta.url), 'utf8');
  assert.equal([...app.matchAll(/useLocal\(/g)].length, 3, 'its definition, the button on Home, and the box');
  assert.match(app, /yes\.onclick = \(\) => useLocal\(p\.best\)/); assert.match(app, /primary: 'Use It', secondary: 'Not Now', safe: true \}\)\) \{ useLocal\(p\.best\); return true; \}/);
  assert.match(dev, /'Programs', 'Ollama', 'ollama app\.exe'/); assert.match(main, /'device:start-ollama', async \(e\) => \{ if \(!fromMain\(e\)\) return false;/);
});
