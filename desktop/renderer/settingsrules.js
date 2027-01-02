// Atlas's own settings: what his words mean, and whether a change may be made. Asked of Rust (rust/crates/atlas-rules/src/settings.rs), as on the
// phone, and with no copy behind it: without Rust nothing is changed, and he does it by hand in Me. The list itself is data: settingslist.js.
import LIST from './settingslist.js';
import { only } from './rules.js';

const ALL = LIST.settings, here = (s, device) => typeof s.where[device] === 'string', may = (s) => s.who === 'free' || s.who === 'ask';
const list = (x) => { if (!Array.isArray(x) || x.some((v) => typeof v !== 'string')) throw new Error('no answer'); return x; };
export const byId = (id) => ALL.find((s) => s.id === id) || null;
export const idsOn = (device) => ALL.filter((s) => may(s) && here(s, device)).map((s) => s.id);

/** The settings his words mean, best first. */
export const find = (words, device = '') => only('settings.find', () => ({ words: String(words || ''), device }), () => [], list);
/** The setting the AI named: by its id, or by a name only one setting has. */
export const resolve = (name) => byId(only('settings.resolve', () => ({ name: String(name ?? '') }), () => null, (o) => (typeof o === 'string' ? o : null)));

const DOES = new Set(['change', 'ask', 'same', 'refuse', 'bad']);
const off = () => ({ do: 'refuse', id: '', value: '', why: 'off', where: 'Me', say: "The part of Atlas that checks his words isn't running, so Atlas changes nothing itself. By hand: Me." });
/** A change may be made only for a setting that is on the list and his to let Atlas change, whatever came back. */
const decided = (o) => { if (!o || !DOES.has(o.do) || typeof o.id !== 'string' || typeof o.say !== 'string') throw new Error('no answer'); if (o.do === 'change' && !(byId(o.id) && may(byId(o.id)))) throw new Error('not a setting Atlas may change'); return o; };
/** What to do about a change the AI asked for: { do: change | ask | same | refuse | bad, id, value, say, where, ... }. */
export const decide = (x) => only('settings.decide', () => x, off, decided);
/** The same for "put it back". */
export const undo = (x) => only('settings.undo', () => x, off, decided);
/** What each of his AI services is called. Without Rust: by its name alone, and never its address, which can hold a key. */
export const labels = (services) => only('settings.labels', () => ({ list: services.map((p) => ({ name: p.name, base: p.base })) }), () => services.map((p, i) => `${p.name} (number ${i + 1})`), (o) => { if (list(o).length !== services.length) throw new Error('no answer'); return o; });
/** The settings with their values now, for the AI. */
export const describe = (x) => only('settings.describe', () => x, () => "- Atlas can't look at its settings just now. They are in Me.", (o) => { if (typeof o !== 'string') throw new Error('no answer'); return o; });
