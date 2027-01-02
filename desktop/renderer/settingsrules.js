// Atlas's own settings: finding one from his words, and deciding a change. The list itself is settingslist.js, a copy of
// the Rust core's (rust/crates/atlas-rules/src/settings.json), and these are the same rules as its settings.rs, in
// JavaScript because this app has no Rust in it: tools/settings-fixtures.json holds the answers all of them must give.
//
// The AI's word is never enough for a change, because a page or an email it has just read could have put the idea there.
// Atlas changes a setting at once only when it is one he lets Atlas change and his own latest message names it. The rest
// waits for his yes, or is his to do by hand. A setting that isn't on the list can't be changed.
import LIST from './settingslist.js';

const ALL = LIST.settings;
const MAX_OWN = 300;   // his own words longer than this are more likely pasted than said
const STOP = new Set(['the', 'my', 'a', 'to', 'is', 'it', 'on', 'off', 'turn', 'set', 'setting', 'settings', 'change', 'switch', 'me', 'of', 'in', 'for', 'please', 'atlas', 'your', 'i', 'want', 'open', 'show', 'what', 'which', 'are', 'and']);
const ASKS = new Set(['is', 'are', 'what', 'whats', 'which', 'how', 'hows', 'why', 'does', 'did', 'when', 'who', 'where', 'wheres']);
const UNDO = ['undo', 'revert', 'restore', 'put back', 'change back', 'go back', 'turn back', 'switch back', 'set back', 'bring back', 'as it was', 'how it was', 'like before'];
const NOT = ['dont', 'never', 'not'];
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
/** His own words in a message: its first line, without code, quoted text and > lines. Nothing when that line is long enough to be pasted. */
export function ownWords(text) {
  let t = '', rest = str(text);
  for (let i; (i = rest.indexOf('```')) >= 0;) { t += rest.slice(0, i) + ' '; const after = rest.slice(i + 3), j = after.indexOf('```'); rest = j < 0 ? '' : after.slice(j + 3); }
  let own = (t + rest).split('\n').map(trim).find((l) => l && !l.startsWith('>')) || '';
  if (own.length > MAX_OWN) return '';
  for (const [a, b] of [['`', '`'], ['"', '"'], ['“', '”'], ['«', '»']]) own = cutBetween(own, a, b);
  return trim(own);
}

// ---------------------------------------------------------------- the list

const here = (s, device) => typeof s.where[device] === 'string';
const phrases = (s) => [s.name, s.id.replace(/_/g, ' '), ...strs(s.words)];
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
/** The value as the setting takes it, or null when it can't be one. */
function normal(s, value, choices) {
  switch (s.kind) {
    case 'flag': { const v = tokens(value).join(' '); return ON.has(v) ? 'on' : OFF.has(v) ? 'off' : null; }
    case 'choice': return oneOf(s, value);
    case 'pick': return pick(choices, value);
    case 'language': { const v = trimAll(value); return oneOf(s, v) ?? (/^[A-Za-z]{2,3}(-[A-Za-z]{2})?$/.test(v) ? v : null); }
    // eslint-disable-next-line no-control-regex
    case 'text': { const v = value.replace(/[\x00-\x1f]/g, ' ').replace(/^ +| +$/g, ''); return v && v.length <= (s.max || 40) ? v : null; }
    case 'list': { const items = value.split(/[\n,;]/).map(trimAll).filter(Boolean); return items.length && items.length <= 60 ? items.join('\n') : null; }
    default: return null;
  }
}
function allowed(s, choices) {
  switch (s.kind) {
    case 'flag': return 'on or off';
    case 'choice': return s.values.map((v) => v.id).join(', ');
    case 'pick': return choices.length ? choices.join(', ') : 'nothing to choose from right now';
    case 'language': return 'a language code such as en, en-GB, fr or yo, or auto';
    case 'list': return 'up to 60 words or names, with commas';
    default: return `text of up to ${s.max || 40} characters`;
  }
}

// ---------------------------------------------------------------- deciding

/** Whether his own words ask for this change: they name the setting or the value, aren't a question, and don't say the opposite. */
function askedFor(s, v, own) {
  const t = tokens(own); if (!t.length || ASKS.has(t[0])) return false;
  const said = new Set(t);
  const byValue = s.kind === 'choice' || s.kind === 'language' ? (s.values || []).some((x) => x.id === v && valuePhrases(x).some((p) => holds(said, p) > 0)) : s.kind === 'pick' && holds(said, v) > 0;
  if (!score(s, said) && !byValue) return false;
  if (s.inverse === true) return true;
  if (NOT.some((w) => said.has(w)) && v !== 'off') return false;
  if (s.kind === 'flag') {
    const turn = said.has('turn') || said.has('switch');
    const on = (turn && said.has('on')) || said.has('enable'), off = (turn && said.has('off')) || said.has('disable');
    if (on !== off && on !== (v === 'on')) return false;
  }
  return true;
}
const whereOf = (s, device) => s.where[device] ?? s.where[device === 'pc' ? 'phone' : 'pc'] ?? '';
const shown = (s, v) => (s.kind === 'list' ? v.replace(/\n/g, ', ') : v);
const answer = (act, s, value, why, where, say) => ({ do: act, id: s ? s.id : '', value, why, where, say });
function refuse(s, why, device) {
  const where = whereOf(s, device);
  const say = why === 'elsewhere' ? (device === 'pc' ? `${s.name} is on your phone, not this PC: ${where} there.` : `${s.name} is on your PC, not this phone: ${where} there.`)
    : where === 'nowhere yet' ? `I can't change ${s.name}, and there's no page for it yet.` : `I can't change ${s.name} myself. You can, by hand: ${where}.`;
  return answer('refuse', s, '', why, where, say);
}
const barred = (s, device) => (!may(s) ? refuse(s, 'never', device) : here(s, device) ? null : refuse(s, 'elsewhere', device));
const wish = (s, v) => (s.kind === 'flag' ? `Turn ${s.name} ${v}` : `Change ${s.name} to ${shown(s, v)}`);
const done = (s, v) => `${s.name} is now ${v === '' ? 'empty' : shown(s, v)}.`;

/**
 * Decides one change the AI asked for. x: { device, setting, value, current, choices, said, hand, sure, approved }.
 * said: his latest message; hand: his own hand wrote it, or he said it; sure: it was heard surely enough; approved: he
 * said yes to this very change. What's missing counts against it. → { do: change|ask|same|bad|refuse, id, value, why, where, say }
 */
export function decide(x) {
  const device = str(x.device), s = resolve(x.setting);
  if (!s) return answer('refuse', null, '', 'unknown', '', "There's no setting called that, so nothing was changed.");
  const no = barred(s, device); if (no) return no;
  const where = whereOf(s, device), choices = strs(x.choices), v = normal(s, str(x.value), choices);
  if (v === null) return answer('bad', s, '', 'value', where, `${s.name} can be: ${allowed(s, choices)}.`);
  if (x.current === v) return answer('same', s, v, '', where, `${s.name} is already ${shown(s, v)}.`);
  const why = x.approved === true ? '' : s.who === 'ask' || strs(s.ask_when).includes(v) ? 'choice' : x.hand !== true ? 'hand' : x.sure !== true ? 'unsure' : askedFor(s, v, ownWords(x.said)) ? '' : 'words';
  return why ? answer('ask', s, v, why, where, wish(s, v)) : answer('change', s, v, '', where, done(s, v));
}

/** Decides "put it back". x: { device, setting, history: [{ id, from, to }] newest first, now: { id: value }, said, hand, sure, approved }. */
export function undo(x) {
  const device = str(x.device), history = Array.isArray(x.history) ? x.history : [], said = new Set(tokens(ownWords(x.said)));
  const at = (e) => resolve(e && e.id);
  let e;
  if (str(x.setting) === '') e = history.find((c) => { const s = at(c); return !!s && score(s, said) > 0; }) || history[0];
  else { const want = resolve(x.setting); e = want ? history.find((c) => c.id === want.id) : null; }
  const s = e ? at(e) : null;
  if (!s) return answer('refuse', null, '', 'nothing', '', "There's no change of mine to put back.");
  const no = barred(s, device); if (no) return no;
  const where = whereOf(s, device), v = str(e.from), now = (x.now || {})[s.id];
  if (now === v) return answer('same', s, v, '', where, `${s.name} is already back as it was.`);
  const why = x.approved === true ? '' : x.hand !== true ? 'hand' : x.sure !== true ? 'unsure'
    : !UNDO.some((p) => holds(said, p) > 0) || NOT.some((w) => said.has(w)) ? 'words' : now !== str(e.to) ? 'moved' : '';
  return why ? answer('ask', s, v, why, where, wish(s, v)) : answer('change', s, v, '', where, done(s, v));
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
