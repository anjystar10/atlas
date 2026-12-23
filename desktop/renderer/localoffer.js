// "Use a model that's already on this PC?" With no AI key and no model chosen, Atlas looks for local models by itself and
// asks before it uses one. The rules, with no screen in them; what fits comes from fit.js, measured now.
import { rank, sizeFromName } from './fit.js';

/** Can it hold a conversation? Embedding, reranking and speech models can't. Ollama says so; others are judged by name. */
export function canChat(m) {
  const can = Array.isArray(m && m.can) ? m.can : [];
  if (can.length) return can.includes('completion');
  return !/embed|rerank|(^|[/_-])bge|nomic|whisper|(^|[/_-])tts|clip/i.test(String((m && m.id) || ''));
}
const usesTools = (m) => (Array.isArray(m.can) && m.can.length ? m.can.includes('tools') : null);
const forCode = (m) => /cod(e|er|ing)|starcoder|sql/i.test(m.id);
const PLACE = { gpu: 3, split: 2, cpu: 1, unknown: 0 };

/**
 * [prof]: device.js's profile. Returns { best, others, tooBig }: the one to offer (null when none fits now), how many more
 * would work, and the smallest of those too big right now. Better first: it can use Atlas's tools, it is made for talking
 * rather than code, then where it would run, then size.
 */
export function choose(prof) {
  const all = ((prof && prof.runtimes) || []).flatMap((r) => (r.models || []).map((m) => ({ ...m, server: r.name, base: r.base }))).filter((m) => m.id && canChat(m));
  if (!all.length) return { best: null, others: 0, tooBig: null };
  const size = (m) => (m.sizeMb > 0 ? m.sizeMb : sizeFromName(m.id));
  const ranked = rank(prof, all), ok = ranked.filter((m) => m.fit.ok);
  const score = (m) => (usesTools(m) === false ? 0 : 100) + (forCode(m) ? 0 : 10) + PLACE[m.fit.place];
  ok.sort((a, b) => score(b) - score(a) || size(b) - size(a));
  const no = ranked.filter((m) => !m.fit.ok).sort((a, b) => forCode(a) - forCode(b) || size(a) - size(b));
  return { best: ok[0] || null, others: Math.max(0, ok.length - 1), tooBig: ok.length ? null : no[0] || null };
}

/** One "not now" covers the models that were there then; a new model is worth asking about again. */
export const seenKey = (prof) => ((prof && prof.runtimes) || []).flatMap((r) => (r.models || []).filter(canChat).map((m) => r.name + '/' + m.id)).sort();
export const worthAsking = (prof, declined) => { const was = new Set(Array.isArray(declined) ? declined : []); return seenKey(prof).some((k) => !was.has(k)); };

const SPEED = { gpu: 'It should answer quickly on your graphics card.', split: 'It works here, but answers will be slower.', cpu: 'It works here, but slowly.', unknown: 'I can’t tell how fast it will be.' };
export function offerText(m) {
  return { title: `Use ${m.id} to think?`, note: `It’s already on this PC, in ${m.server}. Free, private and works offline. ${SPEED[m.fit.place] || ''}`.trim() + (usesTools(m) === false ? ' It can talk, but can’t use Atlas’s tools.' : '') };
}
