// Did he ask Atlas to do something, or only to tell him something? (King Anjy's money, review R34-R16.) No list of ways to say
// "done" is ever complete, so this looks at his words instead of Atlas's. For a reply to something that sends, pays, trades,
// orders, books, posts, deletes or changes anything, nothing is said or shown early: every turn waits until it's over.
// Questions, prices and explanations keep the early start. In doubt it's an action: waiting costs a moment, and is what
// Atlas always did before. Plain logic; tools/voice-stream.json holds the phone to the same answers.
import { claims, MONEY } from './claims.js';
import { sentences } from './speech.js';

const VERBS = 'send|resend|forward|reply|respond|text|message|email|mail|dm|call|ring|phone|invite|notify|alert|post|tweet|publish|share|upload|download|submit|comment|follow|unfollow|like|pay|repay|refund|transfer|wire|deposit|withdraw|donate|tip|charge|convert|swap|exchange|buy|purchase|sell|trade|order|bid|long|short|flatten|flat|exit|enter|close|open|scale|trim|hedge|roll|cover|reverse|fill|execute|place|book|reserve|rent|subscribe|unsubscribe|renew|join|register|sign|apply|cancel|delete|remove|erase|clear|trash|archive|empty|wipe|uninstall|install|update|upgrade|change|edit|rename|replace|move|copy|paste|save|store|add|create|make|build|set|reset|adjust|raise|lower|increase|decrease|reduce|turn|switch|enable|disable|activate|deactivate|block|unblock|mute|unmute|lock|unlock|pin|connect|disconnect|link|unlink|pair|allow|approve|accept|confirm|agree|deny|reject|decline|sync|restart|reboot|shut|start|stop|pause|resume|play|skip|run|launch|deploy|schedule|reschedule|postpone|remind|snooze|dismiss|log|record|note|remember|forget|click|press|tap|type|scroll|drag|print|do|finish|fix|put|take|get|grab|bring|give|cut|double|use|try|let|keep|leave|push|pull|merge|commit|sort|organi[sz]e|clean|handle|arrange|settle|drop|go|proceed|continue|hold|undo|redo|retry|repeat|tell|ask|have|help';
const ACTS = new RegExp(`^(?:${VERBS})\\b`), ANYWHERE = new RegExp(`\\b(?:(?:${VERBS.split('|').filter((v) => !/^(?:do|get|go|have|help|tell|ask|give|let|use|try|like|long|short|flat|note|link|post|text|mail|sign|share|order|trade|record|log|charge|play|take|make|put|keep|leave|hold|open|close|store|start|continue|repeat|change)$/.test(v)).join('|')})(?:e?d|ing|s)?|do (?:it|that|this|so)|make (?:it|sure)|get (?:it|me|rid)|take (?:profit|it|half)|put (?:it|a|in|on)|go (?:long|short|flat|ahead)|(?:close|open|change|start|text|post|share|trade|order|tell|ask|record|log|play|hold|leave|keep) (?:it|that|this|them|him|her|my|the|a|an|one|two|all|both|everything|[a-z]+ing)|sending|buying|selling|booking|paying|closing|cancell?ing|deleting|posting|moving|ordering)\\b`);
// asked politely, or in his own way: "abeg send Bob…", "bro just close it", "I want you to…"
const LEAD = /^(?:(?:hey|hi|yo|ok|okay|alright|right|so|now|then|well|please|pls|kindly|just|quickly|quick|actually|also|and|but|wait|atlas|bro|bros|man|boss|guy|fam|sir|abeg|oya|biko|jare|sha|e?jo+|yes|yeah|yep|sure|go ahead(?: and)?|go and|you (?:should|can|need to|must|have to)|i (?:want|need)(?: you)? to|i(?:'d| would) like(?: you)? to|i(?:'d| would) love(?: you)? to|(?:can|could|will|would) you(?: please| just| kindly)?|help me(?: to| and)?|make you|make sure(?: you| to)?|don'?t forget to|try to|let'?s|we should|it'?s time to)\b[\s,.!:-]*)+/;
/** Only words for him: "tell me", "explain", "what's gold at?", "write me a poem". */
const TELLS = /^(?:tell (?:me|us)|remind me (?:what|who|when|where|why|how)|ask me|give (?:me|us) (?:a|an|the|some|your|two|three|five|ten|more)?\s?(?:\w+\s)?(?:idea|summary|overview|example|reason|price|list|update|rundown|answer|explanation|opinion|recipe|name|tip|joke|quote|definition|news|weather|time|date|score|detail|breakdown|run-?through)|explain|describe|define|summari[sz]e|translate|compare|calculate|work out|figure out|spell|show (?:me|us)|read|check|look|search|find|google|see if|list|count|recommend|suggest|describe|analy[sz]e|review|think|guess|talk|say|sing|imagine|teach|walk me|help me (?:understand|think|decide|choose|see|learn|figure|with)|(?:write|draft|compose|generate|make up|tell)(?: me| us)? (?:a|an|some|the|two|three)\b(?!.*\b(?:to (?:the|my|a) (?:file|folder|log|desktop|calendar)|and (?:send|post|save)))|help me (?:write|draft)|do you|do i|do we|do they|do people|have (?:you|i|we|they)|let me (?:know|see|hear)|keep going|go on|continue|repeat that|say (?:it|that) again|give me (?:it|that) again)\b/;
const ASKS = /^(?:what|whats|who|whos|whom|whose|when|where|why|how|which|is|are|am|was|were|does|did|has|had|isn|aren|wasn|doesn|didn|don|hasn|haven|should i|should we|shall i|must i|may i|might|any|anything|do you|do i|do we|do they|does|have (?:you|i|we|they))\b/;
/** A question that is a request all the same: "why don't you close it?", "do you mind sending it?", "can I get a table booked?" */
const ASKED = /^(?:why (?:don'?t|not)|how about|what about you|what if you|do you mind|would you mind|are you able|can|could|will|would|shall|may i|should (?:you|atlas))\b/;
const CHAT = /^(?:hello|hi|hey|good (?:morning|afternoon|evening|night|day)|thanks|thank you|cheers|nice|cool|wow|great|lol|haha|interesting|i (?:am|feel|think|love|hate|miss|wonder|know|don'?t know|was|had|saw|heard|like|can'?t believe)|i'?m|it'?s|that'?s|this is|there'?s|my|he|she|they|we|people|nobody|everyone)\b/;
/** "Yes", "do it", "the second one", "at six": an answer to Atlas, so it belongs to what was asked before. */
const YES = /^(?:yes|yeah|yep|yup|ya|sure|ok|okay|alright|do it|do that|do so|go|go ahead|go for it|please do|please|correct|exactly|confirm(?:ed)?|approved?|that one|this one|both|all of (?:it|them)|same|again|carry on|no|nope|nah)\b[\s\w,.!]{0,24}$/;

/** Behind a question, spoken without its comma ("why is it still open close it"): money, trade and sending words count anywhere … */
const RISKY = /\b(?:send|text|email|forward|wire|pay|transfer|buy|sell|cancel|flatten|withdraw|deposit|refund|sending|paying|buying|selling|cancell?ing|closing|closed|cancell?ed|(?:close|order|book|message|trade|post|dm|call) (?:it|that|this|them|him|her|me|my|the|all|both|everything|one|two|\d+))\b/;
/** … unless it asks how, whether he should, or what was; and "the last email" is a thing, not a request. */
const WONDERS = /\b(?:how (?:do|does|did|can|could|would|should|to)|did (?:i|we|you|he|she|it|they|my|the|\w+)|should (?:i|we)|what happens (?:if|when)|what does)\b/;
const THING = /\b(?:the|my|a|an|any|no|your|his|her|their|this|that|last|latest|next|new|first|which|what) (?:(?:last|latest|next|new|first|other|same) )?(?:email|text|transfer|refund|deposit|pay|order|trade|message|post|call)\b/g;
const risky = (t) => !WONDERS.test(t) && RISKY.test(t.replace(THING, ' '));
/** "Say yes to Bob", "write a message to Bob": words for someone else. */
const FOR_OTHERS = /\bsay\b.*\bto (?!me\b|us\b)\p{L}|\b(?:write|draft|compose)\b.*\b(?:message|text|email|reply|note|dm|letter)\b.*\bto (?!me\b|us\b)\p{L}/u;
/** A price, the news, a sum, the best of something: a question without a question word. */
const LOOKUP = /\bprices?(?: (?:now|today|right now|please))?[?.!]*$|^(?:the |any )?(?:(?:latest|today's|todays) )?news(?: today| please)?[?.!]*$|^(?:the |what's the )?best\b.*\b(?:in|for|near|around)\b/;
const SUM = /^\s*(?:what'?s |what is )?[$£€₦(]?\s*\d[\d.,%)]*(?:\s*(?:of|plus|minus|times|divided by|x|[-+*×/÷^])\s*[$£€₦(]?\s*\d[\d.,%)]*)+\s*[=?]*\s*$/i;
/** Does [text] ask for something to be done? [before]: his message before it, for one that only follows it up. */
export function asksAction(text, before = '') {
  const t = String(text || '').toLowerCase().replace(/[’‘`´]/g, "'").replace(/[^\p{L}\p{N}'.,!?;:$£€₦%\n -]/gu, ' ').replace(/\s+/g, ' ').trim(); if (!t) return true;
  if (YES.test(t)) return true;
  // each part by itself: "what's gold at, and buy one if it's under two thousand"
  const parts = t.split(/[.!?;\n]+(?=\s|$)|,\s+|\s+(?:and|then|also|but|so|or)\s+/).map((p) => p.trim()).filter(Boolean);
  const acts = (p) => { const x = p.replace(LEAD, ''); return !!x && ACTS.test(x) && !TELLS.test(x) && !TELLS.test(p); };
  const first = parts[0] || t, bare = first.replace(LEAD, '') || first;
  if (parts.some((p, i) => (i || !ASKS.test(p) || LEAD.test(p)) && acts(p))) return true;
  if (ASKED.test(first) && ANYWHERE.test(t) && !TELLS.test(bare)) return true;
  if (risky(t) || FOR_OTHERS.test(t)) return true;
  if (before && t.split(' ').length <= 3 && !ASKS.test(bare) && !TELLS.test(bare) && !CHAT.test(t) && asksAction(before)) return true;   // "one more?", "es?", "Tunde?"
  if (before && t.split(' ').length <= 5 && /^(?:and|also|what about|how about|same|now|then|the|this|that|him|her|them|it)\b/.test(t) && asksAction(before)) return true;
  if (ASKS.test(first) || ASKS.test(bare) || TELLS.test(first) || TELLS.test(bare)) return false;
  if (ASKED.test(first)) return false;
  if (ANYWHERE.test(t)) return true;
  if (LOOKUP.test(t) || SUM.test(String(text))) return false;
  if (CHAT.test(t) && /\b(?:trades?|positions?|orders?)\b/.test(t)) return true;   // "I'm done with this trade"
  return !(CHAT.test(t) || /[?？؟]\s*$/.test(t));
}

/** Tools that only look. Any other one, known or not, may change something. */
const LOOKS = /^(?:read_\w+|list_\w+|web_search|look_at_screen|whats_around|wait|trade_(?:accounts?|quote|history))$/;
export const changes = (tool) => !LOOKS.test(String(tool || ''));

/** For the AI, with every request: what it writes before a tool call may never reach him (R34-R21). */
export const TOOL_LINE = 'What you write before a tool call in the same turn may not reach the user. Put every warning, question or result they need to know into your finished reply.';
const RISK = /\b(?:delet|eras|remov|wip|overwrit|uninstall|trash|empt)\w*/, AHEAD = /\b(?:will|would|going to|can'?t be undone|cannot be undone|careful|warning|beware|permanent\w*|irreversible|risks?|lose|costs?|fees?|charged?)\b|'ll\b/, COMING = /\b(?:will|would|going to|can'?t|cannot)\b|'ll\b/;
/**
 * A warning about deleting or money among the words before a tool call that he was not given ([wrote], of which [said] was),
 * to be put under the finished [reply]; '' when there is none, or the reply says it itself. Never a claim that something was done.
 */
export function lostWarning(wrote, said, reply) {
  const has = (where, s) => plain(where).includes(plain(s));
  const lost = sentences(String(wrote || '')).filter((s) => { const p = plain(s); return (RISK.test(p) || MONEY.test(p)) && AHEAD.test(p) && (!claims(s) || COMING.test(p)) && !has(said, s) && !has(reply, s); });
  return lost.length ? `**Before I did this:** ${lost.slice(0, 2).join(' ').slice(0, 300)}` : '';
}
const NEUTRAL = /^(?:on it|right away|at once|one moment|just a moment|a moment|one second|just a second|give me a (?:moment|second|minute)|working on it|let me (?:check|look|see)|i'll (?:check|look|see to it|get on it|do (?:it|that)(?: now)?|have a look)|very good|certainly|of course|understood|sure|okay|ok|will do)(?:[, ]+(?:sir|please|now|for you|right away))*[.!…]+$/;
const PLANS = /^(?:let me|i'll|i will|i'm going to|i am going to|going to|i need to|first,? (?:let me|i'll))\b/;
const plain = (s) => String(s).toLowerCase().replace(/[’‘]/g, "'").replace(/[*_]/g, '').trim();
/** Of the words so far in a reply to an action: a first line that says nothing yet ("On it."), or ''. */
export function neutralStart(text) { const m = /^\s*[^.!…\n]{1,40}[.!…]+(?=\s)/.exec(String(text || '')); return m && NEUTRAL.test(plain(m[0])) ? m[0].trim() : ''; }
/**
 * The words before a tool call in such a reply that may be said while it runs: only what Atlas is about to do, up to the first
 * comma, dash or "and", since a result may stand behind it ("I'll send it now — Bob has it.": R34-R20).
 */
export function planOnly(text) {
  const out = [];
  for (const s of sentences(String(text || ''))) {
    if (/[?？؟\n|]/.test(s)) break; if (NEUTRAL.test(plain(s))) { out.push(s); continue; }
    const cut = s.search(/,|\s-+\s|\s*[–—]|\s+and\b/i), part = cut < 0 ? s : s.slice(0, cut).trimEnd() + '.';
    if (!PLANS.test(plain(part)) || part.split(/\s+/).length < 3 || claims(part)) break;
    out.push(part); if (cut >= 0) break;
  }
  return out.join(' ');
}
