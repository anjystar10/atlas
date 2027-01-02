// An AI service's answer, read while it is being written, and put back together as the same object the service would have
// sent in one piece: so brain.js handles both alike. Checked against the services' own documentation in December 2026:
//   Gemini     models/…:streamGenerateContent?alt=sse   each "data:" is a whole GenerateContentResponse with the next parts;
//              a thought signature may come alone, in a part with empty text, and goes back as it came
//   Claude     "stream": true   message_start, content_block_start/_delta/_stop, message_delta, message_stop, ping, error
//   OpenAI     "stream": true   choices[0].delta.content and .tool_calls (by index, arguments in pieces), finish_reason
import { maskExact, maskSoFar } from './keyecho.js';

const CLAUDE_CODES = { invalid_request_error: 400, authentication_error: 401, billing_error: 402, permission_error: 403, not_found_error: 404, request_too_large: 413, rate_limit_error: 429, api_error: 500, timeout_error: 504, overloaded_error: 529 };
/** The HTTP code an error inside a stream stands for (the stream itself began with 200). */
export function errorCode(e) {
  for (const c of [e && e.code, e && e.status, e && e.status_code]) if (Number(c) >= 400 && Number(c) < 600) return Number(c);
  const w = `${(e && e.type) || ''} ${(e && e.code) || ''} ${(e && e.status) || ''}`.toLowerCase();
  for (const [k, v] of Object.entries(CLAUDE_CODES)) if (w.includes(k)) return v;
  return /rate_?limit|quota|exhausted/.test(w) ? 429 : /auth|api_key/.test(w) ? 401 : 500;
}

const gemini = () => {
  const have = { content: { role: 'model', parts: [] } }, r = { candidates: [] }, parts = have.content.parts; let over = false;
  const plain = (x) => x && typeof x.text === 'string' && Object.keys(x).every((k) => k === 'text' || k === 'thought');
  return {
    take(o) {
      if (o.promptFeedback) { r.promptFeedback = o.promptFeedback; over = over || !!o.promptFeedback.blockReason; }
      const c = (o.candidates || [])[0]; if (!c) return;
      r.candidates[0] = have;
      for (const p of (c.content && c.content.parts) || []) {
        const last = parts[parts.length - 1];
        if (plain(p) && plain(last) && !!p.thought === !!last.thought) last.text += p.text; else parts.push({ ...p });
      }
      if (c.finishReason) { have.finishReason = c.finishReason; over = true; }
    },
    text: () => parts.map((p) => (p.thought ? '' : p.text || '')).join(''),
    clean: (f) => { for (const p of parts) if (typeof p.text === 'string') p.text = f(p.text); },
    get over() { return over; }, result: () => r,
  };
};
const claude = () => {
  let r = { content: [] }, over = false, broken = false; const json = [];
  return {
    take(o) {
      const b = r.content[o.index];
      if (o.type === 'message_start') r = { ...o.message, content: [] };
      else if (o.type === 'content_block_start') { r.content[o.index] = { ...o.content_block }; json[o.index] = ''; }
      else if (o.type === 'content_block_delta' && b) {
        const d = o.delta || {};
        if (d.type === 'text_delta') b.text = (b.text || '') + d.text;
        else if (d.type === 'input_json_delta') json[o.index] += d.partial_json;
        else if (d.type === 'thinking_delta') b.thinking = (b.thinking || '') + d.thinking;
        else if (d.type === 'signature_delta') b.signature = (b.signature || '') + d.signature;
        else if (d.type === 'citations_delta') b.citations = [...(b.citations || []), d.citation];
      } else if (o.type === 'message_delta') Object.assign(r, o.delta);
      else if (o.type === 'message_stop') over = true;
    },
    text: () => r.content.map((b) => (b && b.type === 'text' ? b.text || '' : '')).join(''),
    clean(f) { r.content = r.content.filter(Boolean); for (const b of r.content) if (b.type === 'text') b.text = f(b.text || ''); },
    get over() { return over; }, get broken() { return broken; },
    result(f) {
      // a tool call cut short must never run with half its words
      r.content.forEach((b, i) => { if (b && b.type === 'tool_use' && json[i]) { try { b.input = JSON.parse(f(json[i])); } catch { broken = true; } } });
      return r;
    },
  };
};
const openai = () => {
  const m = { role: 'assistant', content: null }; let over = false, any = false, finish = null;
  return {
    take(o) {
      const c = (o.choices || [])[0]; if (!c) return; any = true;
      const d = c.delta || c.message || {};
      const t = typeof d.content === 'string' ? d.content : Array.isArray(d.content) ? d.content.map((x) => (x && x.type === 'text' ? x.text || '' : '')).join('') : '';
      if (t) m.content = (m.content || '') + t;
      for (const tc of d.tool_calls || []) {
        const all = m.tool_calls || (m.tool_calls = []);
        const at = Number.isInteger(tc.index) ? tc.index : tc.id && !all.some((x) => x && x.id === tc.id) ? all.length : Math.max(0, all.length - 1);
        const { index: _i, function: f = {}, ...rest } = tc, was = all[at] || (all[at] = { type: 'function', function: { name: '', arguments: '' } });
        for (const [k, v] of Object.entries(rest)) if (v != null) was[k] = v;
        if (f.name) was.function.name = was.function.name || f.name;
        if (f.arguments) was.function.arguments += typeof f.arguments === 'string' ? f.arguments : JSON.stringify(f.arguments);
      }
      if (c.finish_reason) { finish = c.finish_reason; over = true; }
    },
    end() { if (any) over = true; },
    text: () => m.content || '',
    clean(f) { if (m.content) m.content = f(m.content); if (m.tool_calls) { m.tool_calls = m.tool_calls.filter(Boolean); for (const t of m.tool_calls) t.function.arguments = f(t.function.arguments); } },
    get over() { return over; }, result: () => ({ choices: any ? [{ message: m, finish_reason: finish }] : [] }),
  };
};

/** The messages of an event stream, from its lines as they come: each(object) for every one but the closing [DONE] (that's each(null)). */
export function sse(each) {
  let data = [], rest = '';
  const event = () => {
    if (!data.length) return; const t = data.join('\n'); data = [];
    if (t.trim() === '[DONE]') return each(null);
    let o; try { o = JSON.parse(t); } catch { return; }
    if (o && typeof o === 'object') each(o);
  };
  const line = (l) => { if (!l) event(); else if (l.startsWith('data:')) data.push(l.slice(l[5] === ' ' ? 6 : 5)); };
  return {
    part(text) { rest += text; const ls = rest.split(/\r\n|\n|\r(?!$)/); rest = ls.pop(); ls.forEach(line); },
    end() { if (rest) line(rest); rest = ''; event(); },
  };
}

/** Is this message a piece of the model's thinking? (Its words are never read here, so they can't reach the answer.) */
function thinking(o) {
  const d = ((o.choices || [])[0] || {}).delta; if (d) return d.reasoning || d.reasoning_content || (Array.isArray(d.reasoning_details) && d.reasoning_details.length) ? 'apart' : /^\s*<think>/.test(d.content || '') ? 'text' : '';
  if (o.type === 'content_block_start') return /thinking/.test((o.content_block || {}).type || '') ? 'apart' : '';
  return (((((o.candidates || [])[0] || {}).content || {}).parts) || []).some((p) => p.thought) ? 'apart' : '';
}
/**
 * Reads one answer. [style]: 'gemini', 'anthropic' or 'openai'; [secrets]: what the request was sent with;
 * [onText](text): this answer's words so far, with no key in them and no beginning of one. [onThink](apart): it began to think, in a field of its own or in the text.
 */
export function reader(style, secrets, onText = () => {}, onThink = () => {}, every = 50) {
  const a = style === 'gemini' ? gemini() : style === 'anthropic' ? claude() : openai();
  let error = null, shown = '', thinks = false, last = 0, due = 0;
  // the words so far are worked out at most [every] so many ms: a long answer isn't gone through again at every word (R34-R10)
  const show = () => { clearTimeout(due); due = 0; const now = maskSoFar(a.text(), secrets); if (now !== shown) { last = Date.now(); shown = now; onText(now); } };
  const lines = sse((o) => {
    if (!o) { if (a.end) a.end(); return; }
    if (o.error) { error = error || o; return; }
    if (error) return;
    a.take(o); const t = !thinks && thinking(o); if (t) { thinks = true; onThink(t === 'apart'); }
    if (Date.now() - last >= every) show(); else if (!due) due = setTimeout(show, every);
  });
  return {
    part: lines.part,
    /** The answer is complete, whether or not the connection is. */
    get over() { return a.over || !!error; },
    stop() { clearTimeout(due); due = 0; },
    /** { error, code } (what the service said), { cut: true } (it stopped before the end), { broken: true }, or { answer }. */
    done() {
      clearTimeout(due); due = 0; lines.end(); clearTimeout(due); due = 0;
      if (error) return { error: error.error, code: errorCode(error.error) };
      if (!a.over) return { cut: true };
      const f = (t) => maskExact(t, secrets), answer = a.result(f);
      if (a.broken) return { broken: true };
      a.clean(f); return { answer };
    },
  };
}
