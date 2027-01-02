// Atlas's own settings: finding one from his words, and deciding a change. The list itself is settingslist.js, a copy of
// the Rust core's (rust/crates/atlas-rules/src/settings.json), and these are the same rules as its settings.rs, in
// JavaScript. It isn't in the app, which asks Rust (renderer/settingsrules.js): make-settings-fixtures.mjs makes the shared
// cases with it, tools/settings-fixtures.json, which Rust and the phone's Kotlin must answer the same.
//
// The AI's word is never enough for a change, because a page or an email it has just read could have put the idea there.
// Atlas changes a setting at once only when it is one he lets Atlas change and his own latest message asks for it: the
// request, the setting and the new value are all in his words. The rest
// waits for his yes, or is his to do by hand. A setting that isn't on the list can't be changed.
import LIST from '../renderer/settingslist.js';

const ALL = LIST.settings;
const MAX_OWN = 300;   // his own words longer than this are more likely pasted than said
const STOP = new Set(['the', 'my', 'a', 'to', 'is', 'it', 'on', 'off', 'turn', 'set', 'setting', 'settings', 'change', 'switch', 'me', 'of', 'in', 'for', 'please', 'atlas', 'your', 'i', 'want', 'open', 'show', 'what', 'which', 'are', 'and']);
const ASKS = new Set(['is', 'are', 'what', 'whats', 'which', 'how', 'hows', 'why', 'does', 'did', 'when', 'who', 'where', 'wheres']);
const UNDO = ['undo', 'revert', 'put back', 'change back', 'set back', 'bring back', 'set as it was', 'put as it was', 'go back how it was', 'change how it was'];
const NOT_A_NAME = new Set('tomorrow today tonight later now soon when if at in on up out back again after before by with for about the a an maybe whatever anything something not never no morning afternoon evening night noon midnight monday tuesday wednesday thursday friday saturday sunday week weekend hour hours minute minutes home work office mobile phone cell taxi cab uber doctor police please once every until'.split(' '));   // after "call me": then it is about a time, a place or a thing
const FILL = new Set('please can could would will you hey atlas ok okay now just i id im like want need to the a an my your it its be me for in into so lets let again thanks thank kindly mode setting settings go back this app one too abeg'.split(' '));   // small words that change nothing about a request
const VERBS = new Set('turn switch change set make put use enable disable start stop keep give get want need please'.split(' '));   // a request to change something has one of these
const HOLD = new Set('dont never not no cancel wait nevermind mind actually unless if when whenever except but later tomorrow tonight until after before once every'.split(' '));   // beside a request, these may take it back or put it off
const UNDO_WORDS = new Set('undo revert restore put change go turn switch set bring back as was how like before that what last'.split(' '));
const str = (v) => (typeof v === 'string' ? v : '');
const strs = (v) => (Array.isArray(v) ? v.filter((x) => typeof x === 'string') : []);

// ---------------------------------------------------------------- words

/** The a-z and 0-9 words of a text; apostrophes vanish, everything else separates. */
const tokens = (t) => str(t).replace(/['’‘]/g, '').replace(/[A-Z]/g, (c) => c.toLowerCase()).split(/[^a-z0-9]+/).filter(Boolean);
/** All the words of [phrase] are in [said]: how many letters they have together, else 0. */
const holds = (said, phrase) => { const p = tokens(phrase); return p.length && p.every((w) => said.has(w)) ? p.join('').length : 0; };
function cutBetween(line, open, close) {
  let out = '', rest = line;
  for (let i; (i = rest.indexOf(open)) >= 0;) {
    out += rest.slice(0, i) + ' '; const after = rest.slice(i + 1), j = after.indexOf(close);
    if (j < 0) return out;
    rest = after.slice(j + 1);
  }
  return out + rest;
}
const trim = (s) => s.replace(/^[ \t\r]+|[ \t\r]+$/g, '');
/** His own words in a message, without code, quoted text and > lines. Nothing when it has more than one line, or one long enough to be pasted. */
export function ownWords(text) {
  let t = '', rest = str(text);
  for (let i; (i = rest.indexOf('```')) >= 0;) { t += rest.slice(0, i) + ' '; const after = rest.slice(i + 3), j = after.indexOf('```'); rest = j < 0 ? '' : after.slice(j + 3); }
  const lines = (t + rest).split('\n').map(trim).filter(Boolean); let own = lines[0] || '';
  if (lines.length > 1 || own.startsWith('>') || own.length > MAX_OWN) return '';
  for (const [a, b] of [['`', '`'], ['"', '"'], ['“', '”'], ['«', '»']]) own = cutBetween(own, a, b);
  return trim(own);
}
/** His words cut into single requests: at punctuation, "and", "then" and "also". */
function clauses(own) {
  const out = [];
  for (const part of own.split(/[.,;:!?…—–]/)) {
    let raw = [];
    for (const w of [...part.split(/[ \t]/).filter(Boolean), 'and']) {
      if (!/^(and|then|also)$/i.test(w)) { raw.push(w); continue; }
      const text = raw.join(' '); if (text) out.push([text, tokens(text)]); raw = [];
    }
  }
  return out;
}
/** Letters these rules can't read (another script, an emoji): then they can't say what was asked either. */
// eslint-disable-next-line no-control-regex
const unreadable = (t) => /[^\x00-\x7f’‘]/.test(t);
/** Where [phrase] stands in [t], word for word: [from, to], or null. */
function placeIn(t, phrase) {
  const p = tokens(phrase); if (!p.length) return null;
  for (let i = 0; i + p.length <= t.length; i++) if (p.every((w, k) => t[i + k] === w)) return [i, i + p.length];
  return null;
}
const fill = (t) => t.every((w) => FILL.has(w));

// ---------------------------------------------------------------- the list

const here = (s, device) => typeof s.where[device] === 'string';
const phrases = (s) => [s.name, s.id.replace(/_/g, ' '), ...strs(s.words), ...strs(s.reverse)];
const score = (s, said) => Math.max(0, ...phrases(s).map((p) => holds(said, p)));
const may = (s) => s.who === 'free' || s.who === 'ask';   // anything but a clear yes is a no
export const byId = (id) => ALL.find((s) => s.id === id) || null;
export const idsOn = (device) => ALL.filter((s) => may(s) && here(s, device)).map((s) => s.id);

/** The settings his words mean, best first: those he names, or else those with words that begin like his. */
export function find(words, device = '') {
  const said = new Set(tokens(words)), on = ALL.filter((s) => !device || here(s, device));
  const hits = on.map((s) => [score(s, said), s]).filter(([n]) => n > 0).sort((a, b) => b[0] - a[0]);
  if (hits.length) return hits.map(([, s]) => s.id);
  const q = tokens(words).filter((w) => !STOP.has(w)); if (!q.length) return [];
  return on.filter((s) => { const have = phrases(s).flatMap(tokens); return q.every((w) => have.some((x) => x.startsWith(w))); }).map((s) => s.id);
}
/** The setting the AI named: by its id, or by a name only one setting has. */
export function resolve(name) {
  const t = tokens(name), id = t.join('_'); if (!id) return null;
  const s = byId(id); if (s) return s;
  const named = ALL.filter((x) => phrases(x).some((p) => tokens(p).join(' ') === t.join(' ')));
  return named.length === 1 ? named[0] : null;
}

// ---------------------------------------------------------------- values

const ON = new Set(['on', 'true', 'yes', 'enable', 'enabled', '1']), OFF = new Set(['off', 'false', 'no', 'disable', 'disabled', '0']);
const valuePhrases = (v) => [v.id, ...strs(v.words)];
function oneOf(s, value) {
  const t = tokens(value), vs = s.values || [];
  const exact = vs.find((v) => valuePhrases(v).some((p) => tokens(p).join(' ') === t.join(' '))); if (exact) return exact.id;
  const set = new Set(t), hits = vs.filter((v) => valuePhrases(v).some((p) => holds(set, p) > 0));
  return hits.length === 1 ? hits[0].id : null;
}
function pick(choices, value) {
  const t = tokens(value); if (!t.length) return null;
  const exact = choices.find((c) => tokens(c).join(' ') === t.join(' ')); if (exact !== undefined) return exact;
  const set = new Set(t), hits = choices.filter((c) => { const ct = tokens(c); return ct.length && (ct.every((w) => set.has(w)) || t.every((w) => ct.includes(w))); });
  return hits.length === 1 ? hits[0] : null;
}
const trimAll = (s) => s.replace(/^[ \t\r\n]+|[ \t\r\n]+$/g, '');
/** Characters that don't show, or turn the text around: a question that holds one isn't what he sees. */
// eslint-disable-next-line no-control-regex
const hidden = (v) => /[\u007f-\u009f\u00ad\u061c\u200b-\u200f\u2028-\u202e\u2060-\u206f\ufeff]/.test(v);
/** The value as the setting takes it, or null when it can't be one. */
function normal(s, value, choices) {
  switch (s.kind) {
    case 'flag': { const v = tokens(value).join(' '); return ON.has(v) ? 'on' : OFF.has(v) ? 'off' : null; }
    case 'choice': return oneOf(s, value);
    case 'pick': return pick(choices, value);
    case 'language': { const v = trimAll(value); return oneOf(s, v) ?? (/^[A-Za-z]{2,3}(-[A-Za-z]{2})?$/.test(v) ? v : null); }
    // eslint-disable-next-line no-control-regex
    case 'text': { if (hidden(value)) return null; const v = value.replace(/[\x00-\x1f]/g, ' ').replace(/^ +| +$/g, ''); return v && v.length <= (s.max || 40) ? v : null; }
    case 'list': {
      if (hidden(value)) return null;
      const items = [], low = (i) => i.replace(/[A-Z]/g, (c) => c.toLowerCase());
      for (const i of value.split(/[\n,;]/).map(trimAll).filter(Boolean)) if (!items.some((y) => low(y) === low(i))) items.push(i);
      // eslint-disable-next-line no-control-regex
      const all = items.join('\n'); return items.length && items.length <= 60 && all.length <= 600 && items.every((i) => i.length <= 40 && !/[\x00-\x1f]/.test(i)) ? all : null;
    }
    default: return null;
  }
}
function allowed(s, choices) {
  switch (s.kind) {
    case 'flag': return 'on or off';
    case 'choice': return s.values.map((v) => v.id).join(', ');
    case 'pick': return choices.length ? choices.join(', ') : 'nothing to choose from right now';
    case 'language': return 'a language code such as en, en-GB, fr or yo, or auto';
    case 'list': return 'up to 60 words or names, with commas, each up to 40 characters and all of them up to 600';
    default: return `text of up to ${s.max || 40} characters`;
  }
}

// ---------------------------------------------------------------- deciding

/** Whether one of these whole requests is all that [t] says. */
const says = (t, list) => strs(list).some((p) => { const at = placeIn(t, p); return !!at && fill(t.slice(0, at[0])) && fill(t.slice(at[1])); });
/** The direction in a request, without the words of the setting's own name ("Atlas On Screen" has an "on"). */
function direction(s, t) {
  const said = new Set(t); let name = [], best = 0;
  for (const p of phrases(s)) { const n = holds(said, p); if (n > best) { best = n; name = tokens(p); } }
  const rest = [...t]; for (const w of name) { const i = rest.indexOf(w); if (i >= 0) rest.splice(i, 1); }
  const has = (...words) => rest.some((w) => words.includes(w));
  if (has('dont', 'never', 'no', 'not')) return null;   // "don't turn off X" must never turn X off
  const on = has('on', 'enable', 'start'), off = has('off', 'disable', 'stop'); return on === off ? null : on ? 'on' : 'off';
}
/** Whether he used a name that means the opposite ("silent alarms" for Alarm Sound), beside the setting's own name. */
function reversed(s, t) {
  const at = placeIn(t, s.name), said = new Set(at ? [...t.slice(0, at[0]), ...t.slice(at[1])] : t);
  return strs(s.reverse).some((p) => holds(said, p) > 0);
}
const WAYS = ['on', 'off', 'enable', 'disable', 'start', 'stop'];
/** The words of the value that are his own, or null when the value isn't in his words. */
function valueSaid(s, v, text, t, x) {
  const said = new Set(t), whole = (w) => (!unreadable(w) || text.includes(w)) && holds(said, w) > 0;
  switch (s.kind) {
    case 'flag': return direction(s, t) === v ? WAYS : null;
    case 'choice': case 'language': {
      const known = (s.values || []).find((y) => y.id === v); let best = null, n = 0;
      for (const p of known ? valuePhrases(known) : [v]) { const m = holds(said, p); if (m > 0 && m >= n) { best = tokens(p); n = m; } }
      return best;
    }
    case 'pick': {   // a word only this one of the names has, and that isn't about the setting itself
      const about = new Set(phrases(s).flatMap(tokens)), choices = strs(x.choices).map(tokens);
      return tokens(v).some((w) => said.has(w) && !STOP.has(w) && !about.has(w) && choices.filter((c) => c.includes(w)).length === 1) ? tokens(v) : null;
    }
    case 'text': { const name = tokens(v); return whole(v) && name.length <= 3 && !name.some((w) => NOT_A_NAME.has(w) || /[0-9]/.test(w)) ? name : null; }
    default: return null;
  }
}
/** One clause is the request, and no other may take it back, put it off or hang it on something. */
const only = (own, isIt) => { const all = clauses(own); return all.some(isIt) && all.every((c) => isIt(c) || !c[1].some((w) => HOLD.has(w))); };
/**
 * Whether his own words are a request for this very change. One clause must ask for a change, name the setting and hold
 * the new value, with no word left over: "read this page about voice" names Voice, but asks for something else.
 */
const askedFor = (s, v, own, x) => only(own, ([text, t]) => {
  if (!t.length || ASKS.has(t[0])) return false;
  if (unreadable(s.kind === 'text' ? text.split(v).join('') : text)) return false;
  if (s.says) { if (says(t, s.says[v])) return true; if (Object.keys(s.says).some((k) => k !== v && says(t, s.says[k]))) return false; }
  if (reversed(s, t)) return false;
  let start = null; for (const p of strs(s.starts)) { const at = placeIn(t, p); if (at && fill(t.slice(0, at[0]))) { start = at; break; } }
  const rest = start ? t.slice(start[1]) : t;
  if (!start && (!score(s, new Set(t)) || !t.some((w) => VERBS.has(w)))) return false;
  const value = valueSaid(s, v, text, rest, x); if (!value) return false;
  const name = new Set(phrases(s).flatMap(tokens));
  return rest.every((w) => name.has(w) || value.includes(w) || FILL.has(w) || (w === 'on' && s.kind === 'choice') || (VERBS.has(w) && (w !== 'stop' || s.kind === 'flag')));
});
/** Whether his words ask to have [s] back as it was, and nothing else ("put it back", "change my name back"). */
function undoAsked(s, own) {
  const name = new Set(phrases(s).flatMap(tokens));
  return only(own, ([text, t]) => { const said = new Set(t); return !unreadable(text) && t.length > 0 && !ASKS.has(t[0]) && UNDO.some((p) => holds(said, p) > 0) && t.every((w) => name.has(w) || FILL.has(w) || UNDO_WORDS.has(w)); });
}
const whereOf = (s, device) => s.where[device] ?? s.where[device === 'pc' ? 'phone' : 'pc'] ?? '';
const shown = (s, v) => (s.kind === 'list' ? v.replace(/\n/g, ', ') : v);
const answer = (act, s, value, why, where, say) => ({ do: act, id: s ? s.id : '', value, why, where, say });
/** Where he can do it himself, as a last sentence; nothing when there is no such page. */
const byHand = (s, device) => { const where = whereOf(s, device); return ['', 'by asking Atlas', 'nowhere yet'].includes(where) ? '' : ` By hand: ${where}.`; };
function refuse(s, why, device) {
  const where = whereOf(s, device);
  const say = why === 'elsewhere' ? (device === 'pc' ? `${s.name} is on your phone, not this PC: ${where} there.` : `${s.name} is on your PC, not this phone: ${where} there.`)
    : where === 'nowhere yet' ? `I can't change ${s.name}, and there's no page for it yet.` : `I can't change ${s.name} myself. You can, by hand: ${where}.`;
  return answer('refuse', s, '', why, where, say);
}
const barred = (s, device) => (!may(s) ? refuse(s, 'never', device) : here(s, device) ? null : refuse(s, 'elsewhere', device));
/** Whether this value waits for his yes even when he asked for it in so many words. */
const needsYes = (s, v) => s.who === 'ask' || strs(s.ask_when).includes(v) || (Array.isArray(s.ask_unless) && !s.ask_unless.includes(v.split('-')[0].replace(/[A-Z]/g, (c) => c.toLowerCase())));
/** Its name, with the service it belongs to: "Model (Gemini)". */
const called = (s, of) => (s.of === true ? `${s.name} (${of})` : s.name);
/** What he is asked: "Turn Speak Replies on (it is off now)", "Change Model (Gemini) from a to b". His yes is for these very words, old value and service included. */
function wish(s, v, now, of) {
  const name = called(s, of), named = (w) => (w === '' ? 'not set' : shown(s, w));
  if (s.kind === 'flag') return `Turn ${name} ${v} (${now === null ? "Atlas can't tell what it is now" : `it is ${named(now)} now`})`;
  const out = `Change ${name} from ${now === null ? "a value Atlas can't read" : named(now)} to ${named(v)}`; if (s.kind !== 'list') return out;
  const had = (now || '').split('\n').filter(Boolean), want = v.split('\n').filter(Boolean);
  return `${out} (adds ${want.filter((i) => !had.includes(i)).join(', ') || 'nothing'}; takes out ${had.filter((i) => !want.includes(i)).join(', ') || 'nothing'})`;
}
// where this device has no page that shows it, it says so: his only way to see it is to ask
const done = (s, v, device, of) => `${called(s, of)} is now ${v === '' ? 'empty' : shown(s, v)}.${whereOf(s, device) === 'by asking Atlas' ? ' No page here shows it, so ask me to see or change it.' : ''}`;

/** The answer once a change is worked out: done if nothing stands in its way or he said yes to this very question. aim: what it belongs to and aims at, by id where there is one (two services of his can have the same name). */
function settle(x, s, v, now, aim, why) {
  const device = str(x.device), asks = wish(s, v, now, aim.of), yes = x.yes && typeof x.yes === 'object' && !Array.isArray(x.yes) ? x.yes : null;
  const same = !!yes && str(yes.say) === asks && str(yes.of_id) === aim.of_id && str(yes.value_id) === aim.value_id;
  const [act, reason, say] = yes && !same ? ['refuse', 'moved', `That isn't what they said yes to any more: it would now be “${asks}”. Nothing was changed.${byHand(s, device)}`]
    : !yes && why ? ['ask', why, asks] : ['change', '', done(s, v, device, aim.of)];
  return { ...answer(act, s, v, reason, whereOf(s, device), say), ...aim };
}
/** The refusal when a setting belongs to a service and none is in use, or null. */
const noService = (s, of, device) => (s.of === true && !of ? answer('refuse', s, '', 'service', whereOf(s, device), `${s.name} belongs to a service, and none is in use now, so nothing was changed.${byHand(s, device)}`) : null);
/** Whether two values are the same one: by id when both have one, else by what they read. */
const sameValue = (a, b, aId, bId) => (aId && bId ? aId === bId : a === b);

/**
 * Decides one change the AI asked for. x: { device, setting, value, current, choices, of, said, hand, sure, yes }, and by
 * id, where there is one, { choice_ids, current_id, of_id }. said: his latest message; hand: his own hand wrote it, or he
 * said it; sure: it was typed, or heard with a good score; of: the service it belongs to now; yes: the earlier answer
 * whose question he said yes to. What's missing counts against it.
 * → { do: change|ask|same|bad|refuse, id, value, why, where, say }, and of, of_id and value_id with change and ask
 */
export function decide(x) {
  const device = str(x.device), s = resolve(x.setting);
  if (!s) return answer('refuse', null, '', 'unknown', '', "There's no setting called that, so nothing was changed. All of them are in Me.");
  const no = barred(s, device); if (no) return no;
  const where = whereOf(s, device), choices = strs(x.choices), v = normal(s, str(x.value), choices), of = str(x.of);
  if (v === null) return answer('bad', s, '', 'value', where, `${s.name} can be: ${allowed(s, choices)}.${byHand(s, device)}`);
  const none = noService(s, of, device); if (none) return none;
  const now = typeof x.current === 'string' ? x.current : null, value_id = str((x.choice_ids || [])[choices.indexOf(v)]);
  if (sameValue(now, v, str(x.current_id), value_id)) return answer('same', s, v, '', where, `${called(s, of)} is already ${shown(s, v)}.`);
  return settle(x, s, v, now, { of, of_id: str(x.of_id), value_id }, needsYes(s, v) ? 'choice' : x.hand !== true ? 'hand' : x.sure !== true ? 'unsure' : askedFor(s, v, ownWords(x.said), x) ? '' : 'words');
}

/** What to say when none of Atlas's changes is the one he wants back. */
function nothing(s, history, device) {
  const l = byId(str((history[0] || {}).id));
  if (s && l && !barred(l, device)) return answer('refuse', s, '', 'nothing', whereOf(s, device), `I haven't changed ${s.name}, so there's nothing to put back there. My last change was ${l.name}: “put ${l.name} back” undoes that.${byHand(s, device)}`);
  return answer('refuse', null, '', 'nothing', '', "There's no change of mine to put back. They can change anything by hand in Me.");
}
/**
 * Decides "put it back". x: { device, history, now, of, said, hand, sure, yes }, and by id { choices, choice_ids, now_id, of_id }.
 * history: Atlas's own changes, newest first, { id, from, to, of, from_id, to_id, of_id }; the rest maps the settings' ids to
 * their values, choices and services now. Which change: the newest, or, when his own words name settings, the newest of
 * those. The AI has no say in it. A value that needs his yes needs it here too, and so does one that was changed again since.
 */
export function undo(x) {
  const device = str(x.device), history = Array.isArray(x.history) ? x.history : [], own = ownWords(x.said), said = new Set(tokens(own));
  const named = ALL.map((s) => [may(s) ? score(s, said) : 0, s]).filter(([n]) => n > 0).sort((a, b) => b[0] - a[0]).map(([, s]) => s);
  const e = history.find((c) => !named.length || named.some((s) => s.id === (c || {}).id)), s = e ? byId(e.id) : null;
  if (!s) return nothing(named[0], history, device);
  const no = barred(s, device); if (no) return no;
  const where = whereOf(s, device), way = byHand(s, device), at = (k) => (x[k] || {})[s.id];
  let v = str(e.from); const from_id = str(e.from_id);
  if (['flag', 'choice', 'language'].includes(s.kind) && normal(s, v, []) !== v) return nothing(null, history, device);
  if (from_id) {   // the one he had, whatever it is called now
    const i = strs(at('choice_ids')).indexOf(from_id), label = i < 0 ? null : (at('choices') || [])[i];
    if (typeof label !== 'string') return answer('refuse', s, '', 'gone', where, `${v} isn't there to go back to any more, so ${s.name} wasn't changed.${way}`);
    v = label;
  }
  const of = str(at('of')), of_id = str(at('of_id')), none = noService(s, of, device); if (none) return none;
  if (s.of === true && (str(e.of_id) !== of_id || (!of_id && str(e.of) !== of))) return answer('refuse', s, '', 'service', where, `I changed ${s.name} for ${str(e.of) || 'another service'}, and ${of} is in use now, so there's nothing to put back there.${way}`);
  const had = at('now'), now = typeof had === 'string' ? had : null, now_id = str(at('now_id'));
  if (sameValue(now, v, now_id, from_id)) return answer('same', s, v, '', where, `${called(s, of)} is already back as it was.`);
  return settle(x, s, v, now, { of, of_id, value_id: from_id }, needsYes(s, v) ? 'choice' : x.hand !== true ? 'hand' : x.sure !== true ? 'unsure' : !undoAsked(s, own) ? 'words' : !sameValue(now, str(e.to), now_id, str(e.to_id)) ? 'moved' : '');
}

/**
 * The host and port of a service's address, for showing; '' when that can't be told for sure. Some services carry their
 * key in the path, and a sign-in can stand before the host, so nothing else of an address is ever shown: what is shown
 * goes to the AI as well.
 */
export function address(base) {
  const m = /^https?:\/\/([^/\\?#]*)([^]*)$/i.exec(trimAll(str(base))); if (!m || m[2].includes('@')) return '';   // (an "@" further on: unclear where the host begins)
  const site = m[1].slice(m[1].lastIndexOf('@') + 1).replace(/[A-Z]/g, (c) => c.toLowerCase()), p = /^(.*):([^\]]*)$/.exec(site), host = p ? p[1] : site;
  if (p && !/^[0-9]{1,5}$/.test(p[2])) return '';
  return /^\[(?=[^\]]*:)[0-9a-f:.]+\]$/.test(host) || host.split('.').every((l) => /^[a-z0-9-]{1,40}$/.test(l)) ? site : '';
}
/** What each of his AI services is called. list: [{ name, base }]. Its name; when another has the same one, its host and port too; and a number when that still doesn't tell them apart. */
export function labels(list) {
  const low = (t) => t.replace(/^ +| +$/g, '').replace(/[A-Z]/g, (c) => c.toLowerCase()), same = (l, t) => l.filter((y) => low(y) === low(t)).length;
  const names = list.map((p) => str(p.name)), full = list.map((p, i) => { const at = same(names, names[i]) > 1 ? address(p.base) : ''; return at ? `${names[i]} at ${at}` : names[i]; });
  return full.map((t, i) => (same(full, t) > 1 ? `${t} (number ${same(full.slice(0, i + 1), t)})` : t));
}

/** The settings with their values now, for the AI. x: { device, now, choices: { id: [names] }, words }. */
export function describe(x) {
  const device = str(x.device), found = str(x.words) ? find(x.words, device) : null, out = [], his = [];
  for (const s of ALL.filter((y) => here(y, device))) {
    if (found && !found.includes(s.id)) continue;
    if (!may(s)) { his.push(found ? `${s.name} (${whereOf(s, device)})` : s.name); continue; }
    const values = s.kind === 'flag' ? 'on/off' : s.kind === 'choice' || s.kind === 'pick' ? allowed(s, strs((x.choices || {})[s.id])) : 'text';
    const v = (x.now || {})[s.id], now = typeof v !== 'string' ? 'not known' : shown(s, v) || 'not set';
    out.push(`- ${s.id} (${values}): ${s.name}, ${s.about} — now ${now}${s.who === 'ask' ? '; needs their yes' : ''}`);
  }
  if (his.length) out.push(`- Only they can change, by hand: ${his.join(', ')}`);
  return out.length ? out.join('\n') : '- No setting like that here.';
}
