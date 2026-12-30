// "I've sent it to Bob." Atlas's words are now heard and seen while they're written, so a sentence like that could come
// before the thing was even tried (review R34-R13). The AI is told to act first; this makes sure. A sentence that says
// something was done or found isn't said or shown early: it waits for the end of its turn. If a tool call follows, it isn't
// said at all, and the finished reply speaks for itself. Plain logic, English only (any other language isn't recognised);
// tools/voice-stream.json holds the phone to the same answers. When in doubt it says yes: waiting a moment harms nothing.

// what can have been done: the irregular ones by name, the others by their -ed
const ODD = 'sent|set|saved|put|found|made|did|done|written|wrote|told|given|gave|got|gotten|taken|took|left|cut|paid|bought|sold|begun|began|chosen|chose|drawn|drew|kept|seen|saw|shut|built|sorted|gone|went|run|ran|read|heard|hidden|hid|sung|spoken|spoke|forgotten|undone|reset|rung|rang|caught|brought|held|lost|won|met|laid|dealt|fed|led|split|spent';
const ED = '(?!(?:need|feed|speed|proceed|succeed|exceed|indeed|bleed|seed|weed|hundred|red|bed|naked|wicked|sacred)\\b)[a-z]{2,}ed';
const DONE = `(?:${ODD}|${ED})`;
// of a thing ("it is …"), only what Atlas could have done to it: "it is raining" or "is planned" is just how things are
const STATE = '(?:done|sent|set|saved|booked|paid|deleted|cancell?ed|created|added|removed|moved|updated|changed|scheduled|ordered|posted|uploaded|downloaded|installed|turned|switched|placed|logged|noted|remembered|renamed|finished|completed|sorted|fixed|found|recorded|submitted|published|filed|shared|copied|started|stopped|forwarded|replied|emailed|texted|bought|transferred|told|blocked|unlocked|locked|muted|snoozed|dismissed|cleared|archived|reset|printed|registered|signed|activated|enabled|disabled|connected|reserved|arranged|handled|settled|opened|closed off|taken care of|executed|delivered|complete|confirmed|approved|refunded|processed|filled)';
const BE = "(?:'s|'re| is| are| was| were|'s been|'ve been| has been| have been| had been)", SOFT = '(?:\\s+(?:now|just|already|also|always|all|even|[a-z]+ly))*';
const I = '(?:^|[\\s,;:(“"])(?:i|we)';
const ALWAYS = [
  new RegExp(`${I}(?:'ve| have|'d| had)${SOFT}\\s+(?!not\\b|never\\b)${DONE}\\b`),   // I've sent it, I have just saved it
  new RegExp(`${I}${SOFT}\\s+(?!needed\\b|wanted\\b|hoped\\b)${DONE}\\b`),   // I sent it, I just deleted the old one, what I found
  new RegExp(`${I}'(?:m|re)${SOFT}\\s+(?:done|finished)\\b`), new RegExp(`${I}(?:\\s+can)?\\s+(?:now\\s+)?see\\b`),
];
// these need nothing before them, in their own part of the sentence, that makes it a wish, a plan, a condition or a no: "I'll tell
// you when it's done", "let me see what was sent"; but "No problem, it's sent" and "The note to Bob has been sent" are claims
const UNLESS = /\b(?:can|could|will|would|should|may|might|must|shall|to (?:be|have|get|see|make|do)|let|if|unless|when|once|until|till|before|after|while|whether|not|never|no|want|need|needs|have it|have them|get it|be)\b|'ll\b|n't\b/;
const STATED = [
  new RegExp(`(?:^|\\s)(?:it|that|this|they|he|she|you|everything|both|all|your\\b.{0,60}?|the\\b.{0,60}?)${BE}${SOFT}\\s+${STATE}\\b`),   // it's set, your reminder for six is set
  new RegExp(`(?:'s| has|'ve| have)${SOFT}\\s+been${SOFT}\\s+${DONE}\\b`), /(?:'s| has| have) gone\b/, /\b(?:went|gone) through\b/, /\b(?:has|have|got) (?:your|the|my|his|her) (?:message|e-?mail|note|text|file|invit\w+|money|payment)\b/, /\bon (?:its|their|his|her) way\b/,
  /\byou(?:'re| are)\s+(?:now\s+)?(?:long|short|flat|in|out)\b/, /\byou now (?:own|hold|have)\b/, /^(?:both|all|half) filled\b/,
  /\b(?:it|that|this|everything|all of it)\s+(?:worked|succeeded)\b/, /(?: is| are|'s|'re)\s+(?:now\s+)?(?:on|off)(?:\s+now)?\s*[.!,]/,
  new RegExp(`^(?:all\\s+)?${STATE}\\b`), new RegExp(`^(?!the\\b|a\\b|an\\b|there\\b|he\\b|she\\b|they\\b|you\\b|it\\b)(?:[\\p{L}\\d'-]+\\s+){1,5}${STATE}(?=\\s*(?:[.!,]|$|(?:for|to|at|on|in|from|as)\\b))`, 'u'),   // Done. Reminder set for six. Email sent.
  /^(?:[\p{L}\d'-]+\s+){1,3}(?:closed|made)\s*[.!]*$/u,   // App closed. Change made.
];
const BARE = 3;   // the last three are bare words, which a list may be made of
/**
 * Money is held to more: a sentence about a payment, a trade or an order that has any word of an outcome in it waits, whatever
 * else it says ("was not filled" is an outcome too). Waiting costs a moment; a wrong word about money may cost him money.
 */
export const MONEY = /\b(?:payments?|pay|paid|trades?|orders?|positions?|transfers?|transactions?|withdrawals?|deposits?|refunds?|invoices?|bills?|purchases?|buy|bought|sell|sold|stop-?\s?loss|take-?\s?profit|shares?|stocks?|contracts?|money|funds|btc|bitcoin|eth|usdt|dollars?|pounds?|naira|euros?|nq|mnq|es|mes|gc|mgc)\b|[$£€₦]\s?\d/;
const OUTCOME = /\b(?:is|are|was|were|now|'s|'re) (?:now )?(?:in|live|long|short|flat|through|with)\b|'s (?:now )?(?:in|live|through)\b|\b(?:went to|now own|now hold|made|executed|filled|placed|closed|opened|completed?|success\w*|succeeded|failed|rejected|declined|went through|gone through|confirmed|approved|refunded|charged|debited|credited|sent|done|gone|processed|settled|cleared|submitted|accepted|cancell?ed|triggered|bought|sold|paid|transferred|received|withdrawn|deposited|converted|swapped|liquidated|exited)\b/;
const WHOLE = /(?:'s| is| are| was| were| has| have| went|'ve)\s/;
const OPENER = /^(?:(?:no problem|no worries|no wahala|not to worry|don't worry|ok|okay|sure|right|alright|all right|yes|yep|great|perfect|good|good news|there|there you go|there we go|well|so|now)\b[\s,.!:—–-]*)+/;
/**
 * Does [sentence] say that something was done or found? [listed]: it's an item of a list, where bare words ("Saved searches",
 * "Changed files") are how a list reads; there only a whole statement ("I've saved it", "it's done") counts.
 */
export function claims(sentence, listed = false) {
  const t = String(sentence || '').toLowerCase().replace(/[’‘`´]/g, "'").replace(/[*_~#>]/g, '').replace(/^\s*[-•+]?\s*\[[^\]]?\]/, '').replace(/^\s*\d+[.)]\s+/, '').replace(/^[^\p{L}\p{N}$£€₦]+/u, '').trim(); if (!t) return false;   // (a tick, a box or an arrow in front hides nothing)
  if (ALWAYS.some((r) => r.test(t))) return true;
  if (MONEY.test(t) && OUTCOME.test(t) && (!listed || WHOLE.test(t))) return true;
  return [t, t.replace(OPENER, ''), t.replace(/^.*:\s+/, '')].some((x) => (listed ? STATED.slice(0, -BARE) : STATED).some((r) => { const m = r.exec(x); return !!m && !UNLESS.test(x.slice(0, m.index + m[0].length).split(/[,;:—–]\s*|\s-\s/).pop()); }));
}
