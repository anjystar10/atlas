// What the PC really sends for a few questions, with a full life around them (reminders, memories, an evening's chat): the real brain.js, this version or
// another (VOICE_SIM_ROOT: its renderer folder). Writes <out>/<name>.json, one request body each. Everything in it is made up.
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
const [, , simFile, out] = process.argv; fs.mkdirSync(out, { recursive: true });
const sim = await import(pathToFileURL(path.resolve(simFile)).href), { brain, store, router } = sim;
const root = process.env.VOICE_SIM_ROOT || path.join(path.dirname(path.resolve(simFile)), '..', 'renderer');
for (const f of ['mail', 'trade', 'selfwire', 'projects', 'attachsend']) await import(pathToFileURL(path.join(root, f + '.js')).href).catch(() => {});
const rules = await import(pathToFileURL(path.join(root, 'rules.js')).href).catch(() => null);
sim.fresh();
store.db.prefs.custom_services = [{ id: 'c_n', name: 'NVIDIA', base: 'https://integrate.api.nvidia.com/v1', model: 'nvidia/nemotron-3-ultra-550b-a55b' }];
store.db.prefs.keys = { c_n: [{ key: 'pretend-nvidia' }] }; store.db.prefs.provider = 'c_n';
for (let i = 0; i < 8; i++) store.createTask(`A reminder about thing number ${i + 1}`, { startAt: Date.now() + (i + 1) * 5400000 });
for (let i = 0; i < 15; i++) store.remember(`He told Atlas a lasting fact, number ${i + 1}, in a short sentence like this one`);
for (let i = 0; i < 12; i++) store.db.chat.push({ id: 'u' + i, user: true, text: `An earlier question of his, number ${i + 1}, about this and that?`, at: Date.now(), steps: [] },
  { id: 'a' + i, user: false, text: `Atlas's earlier answer number ${i + 1}. It is two or three sentences long, as spoken answers are. It ends about here.`, source: 'NVIDIA', at: Date.now(), steps: [] });
const ask = { plain: "What's the capital of Peru?", mail: 'Any new mail from Tunde?', trade: 'How are my trades doing?', doubt: 'Sort that thing out for me' };
for (const [name, text] of Object.entries(ask)) {
  router.bodies.length = 0; sim.set({ ai: { turns: [{ text: 'Fine.' }] } });
  const chat = store.db.chat.slice(); await sim.runTo(brain.send(text, { spoken: true })); store.db.chat = chat;
  await sim.runTo(new Promise((r) => setTimeout(r, 10 * 60000)));   // (long enough apart that nothing is carried over)
  fs.writeFileSync(path.join(out, name + '.json'), JSON.stringify(router.bodies[0]));
}
console.log(`${out}: Rust ${rules && rules.status().loaded ? 'answers' : 'is not in this one'}`); process.exit(0);
