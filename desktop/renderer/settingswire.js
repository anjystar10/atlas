// Atlas changes its own settings on this PC (the change_setting tool). What may change is decided in settingsrules.js; this
// file only knows how each setting is read and set here. The app plugs its parts in with wire(), as for aware.js.
import * as R from './settingsrules.js';

const KEEP = 10;   // how many of Atlas's own changes can be put back

/**
 * parts: { brain, voice, aware, store, host, hud, themes: { all, find, current }, applyTheme, refresh(all) }
 * → { run(args) → { out, step }, text() for the prompt, MAP (for the tests: every setting it can reach) }
 */
export function wire({ brain, voice, aware, store, host, hud, themes, applyTheme, refresh }) {
  const { pref, setPref } = store, S = () => store.db.state.settings, onOff = (b) => (b ? 'on' : 'off');
  let autostart = null;   // asked from Windows; null until it has answered
  const startAsk = async () => { try { autostart = !!(await host.autostart()); } catch { autostart = null; } };
  startAsk();
  const flag = (k, d) => ({ get: () => onOff(pref(k, d)), set: (on) => setPref(k, on) });
  const state = (k, d) => ({ get: () => onOff(S()[k] ?? d), set: (on) => { S()[k] = on; store.saveState(); } });
  const ownVoice = () => { const e = voice.engine(); return e && e !== 'device' ? e : null; };
  const services = () => brain.PROVIDERS.filter((p) => (p.local ? !!brain.modelOf(p) : brain.keys(p.id).some((e) => !e.bad) && (!p.custom || brain.baseOf(p))));
  /** What each is called: its name, and when another has the same one, its address too (without a sign-in or what follows the path). */
  function called(list) {
    const low = (t) => t.trim().toLowerCase(), twice = (l, t) => l.filter((y) => low(y) === low(t)).length > 1;
    const one = list.map((p) => p.name), two = list.map((p, i) => (twice(one, one[i]) ? `${p.name} at ${brain.baseOf(p).replace(/^[a-z]+:\/\//i, '').replace(/^[^/@]*@/, '').replace(/[?#].*$/, '')}` : p.name));
    return two.map((t, i) => (twice(two, t) ? `${t} (number ${two.slice(0, i + 1).filter((y) => low(y) === low(t)).length})` : t));
  }
  const nameOf = (p) => { const list = services(), i = list.findIndex((y) => y.id === p.id); return i < 0 ? p.name : called(list)[i]; };
  /** The service he chose, if it can be used; else the one in use. Its keys may be resting: then another stands in, and the choice stays his. */
  const chosen = () => services().find((p) => p.id === pref('provider', '')) || brain.active();
  const need = (ok, why) => { if (!ok) throw new Error(why); };

  // a voice he downloaded speaks: what would take its place, or stop it, is his to choose (Me → Voices)
  const OWN = 'A downloaded voice is in use. You choose those by hand: Me → Voices.', LOST = "Atlas can't read which downloaded voices are here just now, and one was in use. You choose those by hand: Me → Voices.";
  // (until the list of them has been read, the one he chose counts as in use)
  const own = () => (voice.deviceInUse() ? OWN : pref('voiceDevice', '') && !voice.device.status ? LOST : '');
  // blocked: why it can't be changed here now, or ''. of: the service it belongs to now
  // get: its value now; set: a flag gets true or false, the rest the value (throw when it can't be done here now); names: what there is to choose from
  const MAP = {
    speak_replies: flag('speakReplies', false),
    natural_voice: { blocked: own, get: () => onOff(voice.naturalOn()), set: (on) => voice.setNatural(on) },
    voice: { blocked: own, of: () => (ownVoice() ? voice.engineName(ownVoice()) : ''), ofId: () => ownVoice() || '', get: () => (voice.engine() ? voice.current(voice.engine()).label : "Windows' voice"), names: () => (ownVoice() ? voice.voices(ownVoice()).map((v) => v.label) : []),
      none: () => 'Natural voices need an ElevenLabs, Gemini or OpenAI key: Me → Brain.',
      set: (label) => { const e = ownVoice(), v = e && voice.voices(e).find((x) => x.label === label); need(v, `There's no voice called ${label} now.`); setPref('voice_' + e, v.id); } },
    voice_service: { blocked: own, get: () => voice.engineName(voice.engine()), names: () => voice.choices().filter((e) => e !== 'device').map(voice.engineName), ids: () => voice.choices().filter((e) => e !== 'device'), id: () => voice.engine() || '',
      set: (name) => { const e = voice.choices().find((x) => x !== 'device' && voice.engineName(x) === name); need(e, `${name} can't speak now.`); voice.setEngine(e); } },
    voice_finish: { get: () => onOff(voice.finishOn()), set: (on) => voice.setFinish(on) },
    call_me_sir: { get: () => onOff(voice.sir()), set: (on) => voice.setSir(on) },
    speaking_speed: { get: () => voice.speed(), set: (v) => voice.setSpeed(v) },
    keep_listening: flag('keepTalking', true),
    laptop_hearing: { get: () => onOff(voice.localEarsOn()), set: async (on) => {
      const st = host.atlasHear ? await host.atlasHear.detect() : null;
      need(st && st.phase === 'installed', "Hearing on this laptop isn't set up yet: Me → Voice.");
      voice.setLocalEars(on); const r = await (on ? host.atlasHear.start() : host.atlasHear.stop()); await voice.refreshEars(); need(!on || !r || !r.error, `it couldn't start: ${r && r.error}.`); } },
    other_languages: { get: () => onOff(voice.alsoSpeaks()), set: (on) => voice.setAlsoSpeaks(on) },
    listen_language: { get: () => voice.language() || 'auto', set: (v) => voice.setLanguage(v) },
    time_to_finish: { get: () => onOff(voice.patient()), set: (on) => voice.setPatient(on) },
    known_words: { get: () => voice.taughtWords().join('\n'), set: (v) => voice.setTaughtWords(v.split('\n')) },
    theme: { get: () => pref('theme', 'dark'), set: (v) => { setPref('theme', v); applyTheme(); return v === 'light' && hud.active() ? 'The HUD itself stays dark: it shows in the normal window.' : ''; } },
    color_theme: { get: () => themes.current().name, names: () => themes.all.map((t) => t.name), set: (name) => { setPref('palette', themes.all.find((t) => t.name === name).id); applyTheme(); refresh(true); } },
    on_screen: { get: () => onOff(pref('onScreen', true)), set: (on) => { setPref('onScreen', on); host.showOrb(on); } },
    alarm_sound: state('sound', true),
    ring_here: flag('ringHere', true),
    start_with_windows: { get: () => (autostart == null ? null : onOff(autostart)), set: async (on) => { autostart = !!(await host.autostart(on)); need(autostart === on, "Windows didn't take it: try Me → On This PC."); } },
    full_screen_look: { get: () => onOff(hud.active()), set: (on) => (on ? hud.enter() : hud.exit()) },
    mute: { get: () => onOff(pref('voiceMuted', false)), set: (on) => { setPref('voiceMuted', on); if (on) voice.hush(); } },
    your_name: { get: () => S().name || '', set: (v) => { S().name = v.slice(0, 40); store.saveState(); } },
    pc_name: { get: () => pref('deviceName', '') || 'Laptop', set: (v) => setPref('deviceName', v.slice(0, 40)) },
    dont_switch: flag('dont_switch', false),
    ai_service: { get: () => (chosen() ? nameOf(chosen()) : ''), id: () => (chosen() ? chosen().id : ''), names: () => called(services()), ids: () => services().map((p) => p.id),
      set: (name, id) => { const p = services().find((x) => x.id === id); need(p, `${name} isn't ready: Me → Brain.`); setPref('provider', p.id); const now = brain.active(); return now && now.id !== p.id ? `Its keys are resting, so ${nameOf(now)} answers until they're back.` : ''; } },
    ai_model: { of: () => (brain.active() ? nameOf(brain.active()) : ''), ofId: () => (brain.active() ? brain.active().id : ''), get: () => (brain.active() ? brain.modelOf(brain.active()) : ''), set: (v) => { const p = brain.active(); need(p, 'No AI service is set up: Me → Brain.'); setPref('model_' + p.id, v.trim()); } },
  };
  const get = (id) => { try { const v = MAP[id].get(); return typeof v === 'string' ? v : null; } catch { return null; } };
  const names = (id) => { try { return MAP[id] && MAP[id].names ? MAP[id].names() : []; } catch { return []; } };
  const ask = (id, k, none) => { try { const v = MAP[id] && MAP[id][k] ? MAP[id][k]() : none; return v ?? none; } catch { return none; } };
  const each = (k, none) => Object.fromEntries(Object.keys(MAP).filter((id) => MAP[id][k]).map((id) => [id, ask(id, k, none)]));
  const of = (id) => { try { return MAP[id] && MAP[id].of ? MAP[id].of() : ''; } catch { return ''; } };
  const now = () => Object.fromEntries(Object.keys(MAP).map((id) => [id, get(id)]).filter(([, v]) => v !== null));
  const choices = () => Object.fromEntries(Object.keys(MAP).filter((id) => MAP[id].names).map((id) => [id, names(id)]));
  const text = (words = '') => R.describe({ device: 'pc', words, now: now(), choices: choices() });
  const history = () => { const h = pref('selfUndo', []); return Array.isArray(h) ? h : []; };

  // "the gold theme" is a colour theme, "green" is one's other name, and "deeper" is how a voice is described
  function meant(a) {
    let setting = String(a.setting ?? ''), value = String(a.value ?? ''); const id = (R.resolve(setting) || {}).id;
    if (id === 'theme' && !/light|dark/i.test(value)) { const t = themes.find(value.replace(/theme|the /gi, '').trim()); if (t) { setting = 'color_theme'; value = t.name; } }
    else if (id === 'color_theme') { const t = themes.find(value); if (t) value = t.name; }
    else if (id === 'voice' && ownVoice()) {
      const n = value.toLowerCase(), vs = voice.voices(ownVoice());
      const v = vs.find((x) => x.id === n || x.label.toLowerCase() === n) || vs.find((x) => n.includes(x.id)) || vs.find((x) => x.about.split(/[ ,]+/).some((w) => w.length > 3 && n.includes(w)));
      if (v) value = v.label;
    }
    return { setting, value };
  }

  const no = (why, where = '') => ({ out: `Error: nothing was changed. ${why}${/\bMe\b|by hand/i.test(why) || !/^(Me|HUD|Ctrl)/.test(where) ? '' : ` By hand: ${where}.`} Tell them that plainly.` });
  /** Makes a decided change (d.do is 'change'), reads it back, and remembers it. What isn't so afterwards isn't said, and what went wrong is. */
  async function apply(d, undoing) {
    const m = MAP[d.id];
    if (!m) return no("It can't be reached here.", d.where);
    if (m.blocked && m.blocked()) return no(m.blocked());
    if (ask(d.id, 'ofId', '') !== d.of_id) return no('The service it belongs to has changed.', d.where);
    const from = get(d.id), from_id = ask(d.id, 'id', ''), name = R.byId(d.id).name;
    let note = '', failed = '';   // note: what he should know with it, in the setting's own words
    try { note = await m.set(R.byId(d.id).kind === 'flag' ? d.value === 'on' : d.value, d.value_id); } catch (e) { failed = e.message || String(e); }
    const to = get(d.id), to_id = ask(d.id, 'id', ''), took = d.value_id ? to_id === d.value_id : to === d.value, moved = from_id && to_id ? from_id !== to_id : from !== to;
    if (from !== null && to !== null && moved) { const rest = history().filter((e, i) => !(undoing && e.id === d.id && history().findIndex((y) => y.id === d.id) === i)); setPref('selfUndo', [{ id: d.id, from, to, of: d.of, of_id: d.of_id, from_id, to_id }, ...rest].slice(0, KEEP)); }
    refresh(false);
    if (!took) {
      if (to !== null && !moved) return no(failed || `${name} is still ${to || 'not set'}.`, d.where);
      return { out: `Error: it didn't work as asked. ${failed} ${to === null ? `Atlas can't tell what ${name} is now.` : `${name} is now ${to || 'not set'}.`}${/^Me/.test(d.where) ? ` By hand: ${d.where}.` : ''} Tell them that plainly.` };
    }
    const say = typeof note === 'string' && / /.test(note) ? `${d.say} ${note}` : d.say;
    if (failed) return { out: `${say} But something went wrong with it: ${failed} Tell them both plainly.`, step: `${say} But something went wrong with it.` };
    return { out: `${say} Tell them so in one short line${undoing ? '' : ', and that they can say “put it back”'}.`, step: say };
  }
  async function change(a, undoing) {
    await startAsk();
    const want = undoing ? {} : meant(a), own = aware.ownRequest(), id = undoing ? '' : (R.resolve(want.setting) || {}).id;
    const decide = (yes) => (undoing ? R.undo({ device: 'pc', ...own, yes, history: history(), now: now(), now_id: each('id', ''), choices: choices(), choice_ids: each('ids', []), of: each('of', ''), of_id: each('ofId', '') })
      : R.decide({ device: 'pc', ...want, ...own, yes, current: get(id), current_id: ask(id, 'id', ''), choices: names(id), choice_ids: ask(id, 'ids', []), of: of(id), of_id: ask(id, 'ofId', '') }));
    const d = decide(null), m = MAP[d.id];
    if (m && m.blocked && d.why !== 'elsewhere' && m.blocked()) return no(m.blocked());
    if (d.do === 'change') return apply(d, undoing);
    if (d.do === 'ask') {
      // his yes is for this very question: it is worked out again with it, and anything that has changed since is a no
      const ref = aware.addAsk(d.say, async () => { await startAsk(); const again = decide(d); return again.do === 'change' ? apply(again, undoing) : again.do === 'same' ? { out: `Nothing was changed: ${again.say}` } : no(again.say, again.where); });
      return { out: `Needs the user's OK first [${ref}]: ${d.say}. Ask them in one short line; when they say yes, call answer_approval with ref ${ref}.`, step: 'Waiting for your OK: ' + d.say };
    }
    if (d.do === 'same') return { out: d.say };
    const none = d.do === 'bad' && m && m.none && !names(d.id).length ? m.none() : '';
    return no(none || d.say, d.where);
  }

  return { MAP, text, run: async (a = {}) => {
    const action = String(a.action || (a.value === undefined ? 'list' : 'change'));
    if (action === 'change') return change(a, false);
    if (action === 'undo') return change(a, true);
    if (action === 'list') { await startAsk(); return { out: text(String(a.setting ?? '')) }; }
    return { out: 'Error: action is list, change or undo.' };
  } };
}
