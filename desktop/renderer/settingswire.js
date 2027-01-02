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
  const services = () => brain.PROVIDERS.filter((p) => (p.local ? !!brain.modelOf(p) : brain.keys(p.id).some((e) => !e.bad)));
  const need = (ok, why) => { if (!ok) throw new Error(why); };

  // a voice he downloaded speaks: what would take its place, or stop it, is his to choose (Me → Voices)
  const OWN = 'A downloaded voice is in use. You choose those by hand: Me → Voices.', own = () => (voice.deviceInUse() ? OWN : '');
  // blocked: why it can't be changed here now, or ''. of: the service it belongs to now
  // get: its value now; set: a flag gets true or false, the rest the value (throw when it can't be done here now); names: what there is to choose from
  const MAP = {
    speak_replies: flag('speakReplies', false),
    natural_voice: { blocked: own, get: () => onOff(voice.naturalOn()), set: (on) => voice.setNatural(on) },
    voice: { blocked: own, of: () => (ownVoice() ? voice.engineName(ownVoice()) : ''), get: () => (voice.engine() ? voice.current(voice.engine()).label : "Windows' voice"), names: () => (ownVoice() ? voice.voices(ownVoice()).map((v) => v.label) : []),
      none: () => 'Natural voices need an ElevenLabs, Gemini or OpenAI key: Me → Brain.',
      set: (label) => { const e = ownVoice(), v = e && voice.voices(e).find((x) => x.label === label); need(v, `There's no voice called ${label} now.`); setPref('voice_' + e, v.id); } },
    voice_service: { blocked: own, get: () => voice.engineName(voice.engine()), names: () => voice.choices().filter((e) => e !== 'device').map(voice.engineName),
      set: (name) => { const e = voice.choices().find((x) => x !== 'device' && voice.engineName(x) === name); need(e, `${name} can't speak now.`); voice.setEngine(e); } },
    voice_finish: { get: () => onOff(voice.finishOn()), set: (on) => voice.setFinish(on) },
    call_me_sir: { get: () => onOff(voice.sir()), set: (on) => voice.setSir(on) },
    speaking_speed: { get: () => voice.speed(), set: (v) => voice.setSpeed(v) },
    keep_listening: flag('keepTalking', true),
    laptop_hearing: { get: () => onOff(voice.localEarsOn()), set: async (on) => {
      const st = host.atlasHear ? await host.atlasHear.detect() : null;
      need(st && st.phase === 'installed', "Hearing on this laptop isn't set up yet: Me → Voice.");
      voice.setLocalEars(on); await (on ? host.atlasHear.start() : host.atlasHear.stop()); voice.refreshEars(); } },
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
    ai_service: { get: () => (brain.active() ? brain.active().name : ''), names: () => services().map((p) => p.name), set: (name) => { const p = services().find((x) => x.name === name); need(p, `${name} isn't ready: Me → Brain.`); setPref('provider', p.id); } },
    ai_model: { of: () => (brain.active() ? brain.active().name : ''), get: () => (brain.active() ? brain.modelOf(brain.active()) : ''), set: (v) => { const p = brain.active(); need(p, 'No AI service is set up: Me → Brain.'); setPref('model_' + p.id, v.trim()); } },
  };
  const get = (id) => { try { const v = MAP[id].get(); return typeof v === 'string' ? v : null; } catch { return null; } };
  const names = (id) => { try { return MAP[id] && MAP[id].names ? MAP[id].names() : []; } catch { return []; } };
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

  /** Makes a decided change (d.do is 'change'), reads it back, and remembers it. What isn't so afterwards isn't said. */
  async function apply(d, undoing) {
    const m = MAP[d.id], no = (why) => ({ out: `Error: nothing was changed. ${why} Tell them that plainly.` });
    if (!m) return no("It can't be reached here.");
    if (m.blocked && m.blocked()) return no(m.blocked());
    if (of(d.id) !== d.of) return no('The service it belongs to has changed.');
    const from = get(d.id), name = R.byId(d.id).name;
    let note = '', failed = '';   // note: what he should know with it, in the setting's own words
    try { note = await m.set(R.byId(d.id).kind === 'flag' ? d.value === 'on' : d.value); } catch (e) { failed = e.message; }
    const to = get(d.id);
    if (from !== null && to !== null && from !== to) { const rest = history().filter((e, i) => !(undoing && e.id === d.id && history().findIndex((y) => y.id === d.id) === i)); setPref('selfUndo', [{ id: d.id, from, to, of: d.of }, ...rest].slice(0, KEEP)); }
    refresh(false);
    if (to !== d.value) {
      if (to !== null && to === from) return no(failed || `${name} is still ${to || 'not set'}.`);
      return { out: `Error: it didn't work as asked. ${failed} ${to === null ? `Atlas can't tell what ${name} is now.` : `${name} is now ${to || 'not set'}.`} Tell them that plainly.` };
    }
    const say = typeof note === 'string' && / /.test(note) ? `${d.say} ${note}` : d.say;
    return { out: `${say} Tell them so in one short line${undoing ? '' : ', and that they can say “put it back”'}.`, step: say };
  }
  async function change(a, undoing) {
    await startAsk();
    const want = undoing ? {} : meant(a), own = aware.ownRequest(), id = undoing ? '' : (R.resolve(want.setting) || {}).id;
    const decide = (yes) => (undoing ? R.undo({ device: 'pc', ...own, yes_to: yes, history: history(), now: now(), of: Object.fromEntries(Object.keys(MAP).map((k) => [k, of(k)])) })
      : R.decide({ device: 'pc', ...want, ...own, yes_to: yes, current: get(id), choices: names(id), of: of(id) }));
    const d = decide(''), m = MAP[d.id];
    if (m && m.blocked && d.why !== 'elsewhere' && m.blocked()) return { out: `Error: nothing was changed. ${m.blocked()} Tell them that plainly.` };
    if (d.do === 'change') return apply(d, undoing);
    if (d.do === 'ask') {
      // his yes is for these very words: it is worked out again with them, and anything that has changed since is a no
      const ref = aware.addAsk(d.say, async () => { await startAsk(); const again = decide(d.say); return again.do === 'change' ? apply(again, undoing) : { out: again.do === 'same' ? again.say : `Error: nothing was changed. ${again.say} Tell them that plainly.` }; });
      return { out: `Needs the user's OK first [${ref}]: ${d.say}. Ask them in one short line; when they say yes, call answer_approval with ref ${ref}.`, step: 'Waiting for your OK: ' + d.say };
    }
    if (d.do === 'same') return { out: d.say };
    const none = d.do === 'bad' && m && m.none && !names(d.id).length ? m.none() : '';
    return { out: `Error: nothing was changed. ${none || d.say} Tell them that plainly.` };
  }

  return { MAP, text, run: async (a = {}) => {
    const action = String(a.action || (a.value === undefined ? 'list' : 'change'));
    if (action === 'change') return change(a, false);
    if (action === 'undo') return change(a, true);
    if (action === 'list') { await startAsk(); return { out: text(String(a.setting ?? '')) }; }
    return { out: 'Error: action is list, change or undo.' };
  } };
}
