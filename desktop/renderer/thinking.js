// Thinking models (R34). King Anjy's brain thinks before it answers, silently; read aloud, that is just waiting. So a
// spoken request asks for no thinking, in the way each service documents (checked December 2026), and only there: an
// address that isn't known to take a setting never gets one. Typed chat keeps its thinking. And thinking that arrives,
// in a field of its own or inside the text, is never shown or said as the answer.
//   OpenRouter  "reasoning": { "effort": "none" }                      openrouter.ai/docs/guides/best-practices/reasoning-tokens
//   NVIDIA      "chat_template_kwargs": { "enable_thinking": false }   docs.api.nvidia.com/nim/reference/nvidia-nemotron-3-ultra-550b-a55b-infer
// Pure logic, held to tools/voice-stream.json like the phone's.

const hostOf = (base) => { const m = /^https:\/\/([^/:?#@]+)(?::443)?(?:[/?#]|$)/i.exec(String(base || '').trim()); return m ? m[1].toLowerCase() : ''; };
/** What to add to a spoken request so the model answers at once, or null: this service documents no way to ask. */
export function noThinking(base, model) {
  const h = hostOf(base);
  if (h === 'openrouter.ai') return { reasoning: { effort: 'none' } };
  if (h === 'integrate.api.nvidia.com' && /nemotron/i.test(model)) return { chat_template_kwargs: { enable_thinking: false } };
  return null;
}
/** The name under which it's remembered that a model wouldn't have it. */
export const thinkerId = (base, model) => `${hostOf(base)}|${model}`;

/** Thinking some hosts leave in the text with only its end marked ("… so five.</think>It is five."): what comes after it. */
export const afterThinking = (text) => { const t = String(text || ''), end = t.lastIndexOf('</think>'); return end >= 0 && !t.slice(0, end).includes('<think>') ? t.slice(end + 8).trimStart() : t; };

/**
 * Did the service turn the setting itself down, by name? Only its message is read ("message" or "detail", and, behind
 * OpenRouter, the host's own), not the names of the fields around it, and a word of refusal must stand beside the name:
 * "context length exceeded; reasoning tokens 0" is none. Anything else that went wrong once says nothing about the model.
 */
export function refusesQuick(body) {
  const text = String(body || ''); let said = text;
  if (/^\s*[{[]/.test(text)) {
    try {
      const o = JSON.parse(text), e = o.error && typeof o.error === 'object' ? o.error : o, list = [].concat(o.detail || [], e === o ? [] : e.detail || []);
      said = [o.error, e.message, e.metadata && e.metadata.raw, ...list.map((d) => (d && typeof d === 'object' ? `${[].concat(d.loc || []).join(' ')} ${d.msg || ''}` : d))].filter((x) => typeof x === 'string').join('\n');
    } catch { said = (/"(?:message|detail)"\s*:\s*"((?:[^"\\]|\\.)*)/.exec(text) || [])[1] || ''; }
  }
  return said.replace(/reasoning[ _]tokens?/gi, '').split(/[;\n]|\.\s/).some((c) => /\breasoning(?:[._ ]effort)?\b|\bthinking\b|\b(?:enable_thinking|chat_template(?:_kwargs)?)\b/i.test(c)
    && /\b(?:not|cannot|can't|doesn't|isn't|un(?:supported|known|recogni[sz]ed|expected)|invalid|mandatory|required|must|extra|forbidden)\b/i.test(c));
}
/** What is remembered of a model that wouldn't go without thinking: { misses in a row, until }. A refusal by name counts at once, any other failure after three in a row; it's forgotten after a day. */
export const DAY = 24 * 3600_000, MISSES = 3;
export const mustThink = (was, now) => !!was && now < (was.until || 0);
export function afterMiss(was, named, now) { const n = named ? MISSES : ((was && !was.until && was.misses) || 0) + 1; return n >= MISSES ? { misses: 0, until: now + DAY } : { misses: n }; }

/** Models known to think, by name. Until it has been seen how such a model's thinking arrives here, its first words are held back once. */
export const thinker = (model) => /nemotron|deepseek|r1\b|qwq|qwen-?3|think|reason|glm|magistral|minimax|kimi|gpt-oss|gemma-?4/i.test(String(model || ''));
/**
 * How a model's thinking arrives: null (not seen yet), { apart: true } (never in the text) or { text: true, clean } (left in
 * the text; [clean] answers in a row without any). [marked]: this finished answer had some in its text.
 */
export const afterAnswer = (was, marked) => (marked ? { text: true, clean: 0 } : was && was.text && was.clean < 4 ? { text: true, clean: was.clean + 1 } : { apart: true });
/** May the words so far be shown and said? */
export const wordsReady = (was, model, text, apartNow) => text.includes('</think>') || (was ? !was.text : apartNow || !thinker(model));
