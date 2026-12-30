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
