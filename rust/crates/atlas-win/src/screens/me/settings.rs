//! # The settings the Me page shows, and their stand-in
//!
//! The Me page (app.js renderMe) is mostly settings that belong to the brain (which AI service, its keys, its model,
//! whether Atlas may switch services), the voice (speaking, voices, speed, language, patience, words to know) and
//! this PC (the corner orb, reminders ringing here, the alarm sound, your name). None of that is in the shell's
//! services yet. [`MeSettings`] is the interface the page needs; it's asked of p7 for `services.rs` (wave 2 serves it
//! from `atlas-brain`, `atlas-voice` and `atlas-core`'s preferences).
//!
//! [`StandIn`] answers it for now, in memory, with the Electron app's words. Keys get the care they will get for
//! real: the page hands a key over once and gets back only its masked form (`AIza••••x9Q2`); the stand-in doesn't
//! even keep the key, only that mask (it can't use a key anyway), and nothing here logs anything.

use std::cell::RefCell;

/// An AI service as a chip.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Service {
    /// "gemini".
    pub id: String,
    /// "Gemini".
    pub name: String,
    /// Its one line ("Google. Free tier with limits; the best all-rounder for Atlas").
    pub note: String,
}

/// A saved key as the page sees it: never the key itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    /// "AIza••••x9Q2".
    pub masked: String,
    /// "In use", "Ready", "Ran out · back at 14:00", "Turned down: …".
    pub status: String,
    /// ok, muted or bad.
    pub tone: &'static str,
}

/// A voice to choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voice {
    /// Stable id.
    pub id: String,
    /// "Atlas (British, calm)".
    pub label: String,
    /// One line about it.
    pub about: String,
    /// The one in use.
    pub chosen: bool,
}

/// Everything the Me page shows, in words.
#[allow(clippy::struct_excessive_bools)] // each is a switch on the page
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// "Gemini · gemini-3.8-flash", or "Not set up".
    pub brain: String,
    /// The line under it; `brain_ok` draws it in the "done" colour.
    pub brain_note: String,
    /// A brain is set up.
    pub brain_ok: bool,
    /// The services in view as chips (yours, the active one, the one shown).
    pub services: Vec<Service>,
    /// The rest, for More Services.
    pub more: Vec<Service>,
    /// The service whose details are shown.
    pub shown: Service,
    /// The shown service is the model on this PC (no keys).
    pub local: bool,
    /// "Paste a Gemini key (AIza…)".
    pub key_hint: String,
    /// The shown service has a page to get a key from.
    pub key_url: bool,
    /// Its keys.
    pub keys: Vec<Key>,
    /// The shown service isn't the active one but could be.
    pub can_use: bool,
    /// Its model, or "Not set".
    pub model: String,
    /// "Don't Switch Services".
    pub dont_switch: bool,
    /// What that means now, in words.
    pub dont_switch_note: String,
    /// Where keys live and what goes where.
    pub keys_note: String,
    /// This PC's hardware, line by line.
    pub device: Vec<String>,
    /// What Atlas does with that.
    pub device_note: String,
    /// Voice: replies spoken.
    pub speak_replies: bool,
    /// Voice: a natural voice rather than the system's.
    pub natural: bool,
    /// Which voice speaks and why, in words.
    pub voice_note: String,
    /// The voice services as chips.
    pub engines: Vec<Service>,
    /// The one in use.
    pub engine: String,
    /// Its voices.
    pub voices: Vec<Voice>,
    /// The "AI system" finish on natural voices.
    pub finish: bool,
    /// Call me "Sir".
    pub sir: bool,
    /// slow, normal or fast.
    pub speed: String,
    /// Listen again after a spoken answer.
    pub keep_listening: bool,
    /// The languages, as chips.
    pub languages: Vec<Service>,
    /// The one you speak ("auto" for any).
    pub language: String,
    /// Wait longer through pauses.
    pub patient: bool,
    /// What that does, with the pace learnt so far.
    pub patient_note: String,
    /// Words Atlas should know, one per line.
    pub words: String,
    /// What the ElevenLabs key does, or how many there are.
    pub eleven_note: String,
    /// There are ElevenLabs keys (the button says Remove Keys).
    pub eleven_keys: bool,
    /// The small orb over everything.
    pub on_screen: bool,
    /// Reminders ring on this PC too.
    pub ring_here: bool,
    /// The alarm makes a sound.
    pub alarm_sound: bool,
    /// What Atlas calls you, or "Not set".
    pub name: String,
}

/// The settings behind the Me page. Every call returns at once; `Err` and `Ok` texts are what to tell you.
pub trait MeSettings {
    /// What the page shows.
    fn snapshot(&self) -> Snapshot;
    /// Show this service's details.
    fn show(&self, id: &str);
    /// Add a key to the shown service. The key is handed over once; it's never given back.
    fn add_key(&self, key: &str) -> Result<String, String>;
    /// The address of the shown service's key page, to open in the browser.
    fn key_url(&self) -> Option<String>;
    /// Try key `i` of the shown service again.
    fn try_key(&self, i: usize) -> String;
    /// Remove a key of the shown service: the one that was at `i` and showed as `masked` when you were asked. If it
    /// isn't there any more, nothing is removed (`Err`, in words).
    fn remove_key(&self, i: usize, masked: &str) -> Result<(), String>;
    /// Think with the shown service.
    fn use_shown(&self);
    /// The shown service's model.
    fn set_model(&self, model: &str) -> Result<(), String>;
    /// A switch: `dont_switch`, `speak_replies`, `natural`, `finish`, `sir`, `keep_listening`, `patient`,
    /// `on_screen`, `ring_here`, `alarm_sound`.
    fn set(&self, what: &str, on: bool);
    /// A choice: `engine`, `speed` or `language`.
    fn pick(&self, what: &str, id: &str);
    /// Hear a voice (and choose it).
    fn preview(&self, id: &str);
    /// Test each voice; the answer, in words.
    fn test_voices(&self) -> String;
    /// Add an ElevenLabs key.
    fn add_eleven_key(&self, key: &str) -> Result<String, String>;
    /// Remove the ElevenLabs keys.
    fn remove_eleven_keys(&self);
    /// Words Atlas should know.
    fn set_words(&self, words: &str) -> Result<(), String>;
    /// What Atlas calls you.
    fn set_name(&self, name: &str) -> Result<(), String>;
}

struct Provider {
    id: &'static str,
    name: &'static str,
    model: &'static str,
    hint: &'static str,
    url: &'static str,
    note: &'static str,
}

/// The services of brain.js PROVIDERS that the stand-in offers (the real list is atlas-brain's, as data).
const PROVIDERS: &[Provider] = &[
    Provider {
        id: "gemini",
        name: "Gemini",
        model: "gemini-3.8-flash",
        hint: "AIza…",
        url: "https://aistudio.google.com/apikey",
        note: "Google. Free tier with limits; the best all-rounder for Atlas",
    },
    Provider {
        id: "openai",
        name: "OpenAI",
        model: "gpt-6-sol",
        hint: "sk-…",
        url: "https://platform.openai.com/api-keys",
        note: "Paid",
    },
    Provider {
        id: "anthropic",
        name: "Claude",
        model: "claude-sonnet-5-5",
        hint: "sk-ant-…",
        url: "https://console.anthropic.com/settings/keys",
        note: "Paid",
    },
    Provider {
        id: "openrouter",
        name: "OpenRouter",
        model: "openrouter/auto",
        hint: "sk-or-…",
        url: "https://openrouter.ai/keys",
        note: "Many models behind one key; some free",
    },
    Provider {
        id: "groq",
        name: "Groq",
        model: "openai/gpt-oss-120b",
        hint: "gsk_…",
        url: "https://console.groq.com/keys",
        note: "Very fast; free tier with limits",
    },
    Provider {
        id: "deepseek",
        name: "DeepSeek",
        model: "deepseek-chat",
        hint: "sk-…",
        url: "https://platform.deepseek.com/api_keys",
        note: "Cheap; paid",
    },
    Provider { id: "xai", name: "xAI Grok", model: "grok-4.7", hint: "xai-…", url: "https://console.x.ai", note: "Paid" },
    Provider {
        id: "local",
        name: "Local model",
        model: "",
        hint: "",
        url: "",
        note: "A model running on this PC (Ollama or LM Studio)",
    },
];

const LANGUAGES: &[(&str, &str)] = &[
    ("auto", "Any"),
    ("en", "English"),
    ("en-GB", "English (UK)"),
    ("en-NG", "English (Nigeria)"),
    ("fr", "French"),
    ("es", "Spanish"),
    ("pt", "Portuguese"),
    ("ar", "Arabic"),
    ("ha", "Hausa"),
    ("yo", "Yoruba"),
    ("ig", "Igbo"),
];

struct State {
    shown: String,
    active: Option<String>,
    /// per service: the masks of its keys
    keys: Vec<(String, Vec<String>)>,
    models: Vec<(String, String)>,
    dont_switch: bool,
    switches: Vec<(&'static str, bool)>,
    engine: String,
    voice: String,
    speed: String,
    language: String,
    words: String,
    eleven: usize,
    name: String,
}

/// The stand-in settings: in memory, with the Electron app's words.
pub struct StandIn {
    st: RefCell<State>,
}

impl Default for StandIn {
    fn default() -> Self {
        Self {
            st: RefCell::new(State {
                shown: "gemini".into(),
                active: None,
                keys: Vec::new(),
                models: Vec::new(),
                dont_switch: false,
                switches: vec![
                    ("speak_replies", false),
                    ("natural", true),
                    ("finish", true),
                    ("sir", false),
                    ("keep_listening", true),
                    ("patient", false),
                    ("on_screen", true),
                    ("ring_here", true),
                    ("alarm_sound", true),
                ],
                engine: "windows".into(),
                voice: "default".into(),
                speed: "normal".into(),
                language: "auto".into(),
                words: String::new(),
                eleven: 0,
                name: String::new(),
            }),
        }
    }
}

fn provider(id: &str) -> &'static Provider {
    PROVIDERS.iter().find(|p| p.id == id).unwrap_or(&PROVIDERS[0])
}

fn service(p: &Provider) -> Service {
    Service { id: p.id.into(), name: p.name.into(), note: p.note.into() }
}

/// "AIza••••x9Q2": enough to tell keys apart, never enough to use one.
#[must_use]
pub fn mask(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() > 10 {
        let head: String = chars[..4].iter().collect();
        let tail: String = chars[chars.len() - 4..].iter().collect();
        format!("{head}••••{tail}")
    } else {
        "••••".into()
    }
}

impl State {
    fn on(&self, what: &str) -> bool {
        self.switches.iter().find(|s| s.0 == what).is_some_and(|s| s.1)
    }

    fn keys_of(&self, id: &str) -> &[String] {
        self.keys.iter().find(|k| k.0 == id).map_or(&[], |k| k.1.as_slice())
    }

    fn model_of(&self, p: &Provider) -> String {
        self.models.iter().find(|m| m.0 == p.id).map_or_else(|| p.model.to_owned(), |m| m.1.clone())
    }
}

impl MeSettings for StandIn {
    fn snapshot(&self) -> Snapshot {
        let st = self.st.borrow();
        let shown = provider(&st.shown);
        let active = st.active.as_deref().map(provider);
        let mine: Vec<Service> = PROVIDERS
            .iter()
            .filter(|p| p.id == shown.id || Some(p.id) == active.map(|a| a.id) || !st.keys_of(p.id).is_empty())
            .map(service)
            .collect();
        let more: Vec<Service> =
            PROVIDERS.iter().filter(|p| !mine.iter().any(|m| m.id == p.id)).map(service).collect();
        let keys: Vec<Key> = st
            .keys_of(shown.id)
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let in_use = i == 0 && active.is_some_and(|a| a.id == shown.id);
                Key { masked: m.clone(), status: if in_use { "In use" } else { "Ready" }.into(), tone: "ok" }
            })
            .collect();
        let (brain, brain_note) = match active {
            Some(a) => (
                format!("{} · {}", a.name, st.model_of(a)),
                format!(
                    "Atlas thinks with {}. Add as many keys as you like: when one runs out, Atlas switches to the next and carries on{}",
                    a.name,
                    if st.dont_switch { "." } else { ", then to another service." }
                ),
            ),
            None => ("Not set up".into(), "Add a key from any AI service, or use a model running on this PC.".into()),
        };
        let engine_name = |e: &str| match e {
            "atlas" => "Atlas Voice",
            "elevenlabs" => "ElevenLabs",
            "gemini" => "Gemini",
            "openai" => "OpenAI",
            _ => "Windows",
        };
        let voice_note = if !st.on("natural") {
            "Using Windows' own voice.".to_owned()
        } else if st.engine == "windows" {
            "Natural voices come from ElevenLabs, Gemini or OpenAI: add one of their keys. Until then, the best Windows voice.".into()
        } else {
            format!("A human-sounding voice from {}.", engine_name(&st.engine))
        };
        let voices = [
            ("default", "The best Windows voice", "Clear and steady; works offline"),
            ("calm", "Calm (British)", "Refined and unhurried"),
            ("warm", "Warm", "Friendly, a little slower"),
        ]
        .iter()
        .map(|(id, label, about)| Voice {
            id: (*id).into(),
            label: (*label).into(),
            about: (*about).into(),
            chosen: st.voice == *id,
        })
        .collect();
        Snapshot {
            brain,
            brain_note,
            brain_ok: active.is_some(),
            services: mine,
            more,
            shown: service(shown),
            local: shown.id == "local",
            key_hint: format!("Paste a {} key ({})", shown.name, shown.hint),
            key_url: !shown.url.is_empty(),
            keys,
            can_use: !st.keys_of(shown.id).is_empty() && active.is_none_or(|a| a.id != shown.id),
            model: if shown.id == "local" {
                st.model_of(shown)
            } else {
                Some(st.model_of(shown)).filter(|m| !m.is_empty()).unwrap_or_else(|| "Not set".into())
            },
            dont_switch: st.dont_switch,
            dont_switch_note: if st.dont_switch {
                format!(
                    "Atlas stays on {}, even when it runs out or you're offline (no local model either). Your other keys for it can still take over.",
                    active.map_or("the service you chose", |a| a.name)
                )
            } else {
                "Off: when a service keeps failing (Atlas tries it 3 times first) or all its keys run out, Atlas moves to another service, or a local model when offline, and carries on.".into()
            },
            keys_note: "Keys stay on this PC (they don't sync unless you turn on Share My AI Keys under Your Devices). When Atlas thinks online, what you say goes to that service.".into(),
            device: vec![
                // no made-up numbers: until something measures this PC, the card says so
                "The native app doesn't measure this PC's memory, processor and graphics yet.".into(),
            ],
            device_note: "Before every local answer Atlas checks the model fits what's free, so it never makes the PC freeze; bots run one at a time when memory is short. These checks stay on this PC.".into(),
            speak_replies: st.on("speak_replies"),
            natural: st.on("natural"),
            voice_note,
            engines: ["windows", "elevenlabs", "gemini", "openai"]
                .iter()
                .map(|e| Service { id: (*e).into(), name: engine_name(e).into(), note: String::new() })
                .collect(),
            engine: st.engine.clone(),
            voices,
            finish: st.on("finish"),
            sir: st.on("sir"),
            speed: st.speed.clone(),
            keep_listening: st.on("keep_listening"),
            languages: LANGUAGES
                .iter()
                .map(|(id, name)| Service { id: (*id).into(), name: (*name).into(), note: String::new() })
                .collect(),
            language: st.language.clone(),
            patient: st.on("patient"),
            patient_note: format!(
                "Atlas waits much longer through pauses before it takes it you've finished: for a stammer, a slow or careful way of speaking, or thinking mid-sentence. It also learns your pace by itself (now {} s).",
                if st.on("patient") { "2.4" } else { "1.2" }
            ),
            words: st.words.clone(),
            eleven_note: if st.eleven > 0 {
                format!("{} ElevenLabs key{} added.", st.eleven, if st.eleven == 1 { "" } else { "s" })
            } else {
                "With an ElevenLabs key Atlas designs its own voice there (refined, calm, British) and speaks with it. Voice Design may need a paid ElevenLabs plan.".into()
            },
            eleven_keys: st.eleven > 0,
            on_screen: st.on("on_screen"),
            ring_here: st.on("ring_here"),
            alarm_sound: st.on("alarm_sound"),
            name: if st.name.is_empty() { "Not set".into() } else { st.name.clone() },
        }
    }

    fn show(&self, id: &str) {
        self.st.borrow_mut().shown = provider(id).id.into();
    }

    fn add_key(&self, key: &str) -> Result<String, String> {
        let key = key.trim();
        if key.chars().count() < 16 {
            return Err("That doesn't look like a whole key.".into());
        }
        let mut st = self.st.borrow_mut();
        let id = st.shown.clone();
        let masked = mask(key);
        match st.keys.iter_mut().find(|k| k.0 == id) {
            Some(k) => k.1.push(masked),
            None => st.keys.push((id.clone(), vec![masked])),
        }
        st.active = Some(id);
        Ok("Key added. (The stand-in can't test it: the real brain comes with the next update.)".into())
    }

    fn key_url(&self) -> Option<String> {
        let p = provider(&self.st.borrow().shown);
        (!p.url.is_empty()).then(|| p.url.to_owned())
    }

    fn try_key(&self, _i: usize) -> String {
        "The stand-in can't test keys: the real brain comes with the next update.".into()
    }

    fn remove_key(&self, i: usize, masked: &str) -> Result<(), String> {
        let mut st = self.st.borrow_mut();
        let id = st.shown.clone();
        let gone = || Err("That key isn't there any more, so nothing was removed.".to_owned());
        let Some(k) = st.keys.iter_mut().find(|k| k.0 == id) else { return gone() };
        let at = if k.1.get(i).is_some_and(|m| m == masked) {
            i
        } else {
            // the list changed while the question was up: only a key that can't be mistaken for another
            let same: Vec<usize> = (0..k.1.len()).filter(|&j| k.1[j] == masked).collect();
            let [only] = same[..] else { return gone() };
            only
        };
        k.1.remove(at);
        if k.1.is_empty() && st.active.as_deref() == Some(id.as_str()) {
            st.active = None;
        }
        Ok(())
    }

    fn use_shown(&self) {
        let mut st = self.st.borrow_mut();
        st.active = Some(st.shown.clone());
    }

    fn set_model(&self, model: &str) -> Result<(), String> {
        let mut st = self.st.borrow_mut();
        let id = st.shown.clone();
        st.models.retain(|m| m.0 != id);
        st.models.push((id, model.trim().to_owned()));
        Ok(())
    }

    fn set(&self, what: &str, on: bool) {
        let mut st = self.st.borrow_mut();
        if what == "dont_switch" {
            st.dont_switch = on;
        } else if let Some(s) = st.switches.iter_mut().find(|s| s.0 == what) {
            s.1 = on;
        }
    }

    fn pick(&self, what: &str, id: &str) {
        let mut st = self.st.borrow_mut();
        match what {
            "engine" => st.engine = id.into(),
            "speed" if matches!(id, "slow" | "normal" | "fast") => st.speed = id.into(),
            "language" if LANGUAGES.iter().any(|l| l.0 == id) => st.language = id.into(),
            _ => {}
        }
    }

    fn preview(&self, id: &str) {
        self.st.borrow_mut().voice = id.into();
    }

    fn test_voices(&self) -> String {
        "Windows: speaks (the stand-in plays nothing)\nElevenLabs: no key\nGemini: no key\nOpenAI: no key".into()
    }

    fn add_eleven_key(&self, key: &str) -> Result<String, String> {
        if key.trim().chars().count() < 20 {
            return Err("That doesn't look like a whole key.".into());
        }
        let mut st = self.st.borrow_mut();
        st.eleven += 1;
        st.engine = "elevenlabs".into();
        Ok("ElevenLabs key added. Atlas designs its voice the first time it speaks.".into())
    }

    fn remove_eleven_keys(&self) {
        self.st.borrow_mut().eleven = 0;
    }

    fn set_words(&self, words: &str) -> Result<(), String> {
        self.st.borrow_mut().words =
            words.lines().map(str::trim).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("\n");
        Ok(())
    }

    fn set_name(&self, name: &str) -> Result<(), String> {
        self.st.borrow_mut().name = name.trim().chars().take(40).collect();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_pc_has_no_brain_and_offers_gemini_first() {
        let s = StandIn::default().snapshot();
        assert_eq!(s.brain, "Not set up");
        assert!(!s.brain_ok);
        assert_eq!(s.services.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Gemini"]);
        assert_eq!(s.key_hint, "Paste a Gemini key (AIza…)");
        assert_eq!(s.model, "gemini-3.8-flash");
    }

    #[test]
    fn a_key_is_kept_only_as_its_mask() {
        let me = StandIn::default();
        assert!(me.add_key("short").is_err());
        let key = "AIzaSyDUMMYKEY0123456789x9Q2";
        assert!(me.add_key(key).is_ok());
        let s = me.snapshot();
        assert_eq!(s.brain, "Gemini · gemini-3.8-flash");
        assert_eq!(s.keys, vec![Key { masked: "AIza••••x9Q2".into(), status: "In use".into(), tone: "ok" }]);
        // nowhere in what the page gets is the key
        assert!(!format!("{s:?}").contains(key));
    }

    /// UIA-R3: the question was about one key; the list changed while it was up.
    #[test]
    fn removing_a_key_takes_the_one_you_were_asked_about_or_none() {
        let me = StandIn::default();
        for k in ["AIzaSyDUMMYKEY0123456789aaaa", "AIzaSyDUMMYKEY0123456789bbbb", "AIzaSyDUMMYKEY0123456789cccc"] {
            assert!(me.add_key(k).is_ok());
        }
        let left = || me.snapshot().keys.into_iter().map(|k| k.masked).collect::<Vec<_>>();
        let [a, b, c] = ["AIza••••aaaa", "AIza••••bbbb", "AIza••••cccc"];
        assert!(me.remove_key(0, a).is_ok());
        // you were asked about b when it was the second; it is the first now
        assert!(me.remove_key(1, b).is_ok());
        assert_eq!(left(), [c]);
        // asked about a key that is gone: the one in its place stays
        assert!(me.remove_key(0, a).is_err());
        assert_eq!(left(), [c]);
        // two that look the same, and neither where it was: better none than the wrong one
        assert!(me.add_key("AIzaSyDUMMYKEY9876543210cccc").is_ok());
        assert!(me.remove_key(7, c).is_err());
        assert_eq!(left(), [c, c]);
    }

    #[test]
    fn showing_another_service_keeps_yours_in_view() {
        let me = StandIn::default();
        assert!(me.add_key("AIzaSyDUMMYKEY0123456789x9Q2").is_ok());
        me.show("groq");
        let s = me.snapshot();
        let names: Vec<&str> = s.services.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["Gemini", "Groq"]);
        assert!(!s.can_use, "no Groq key yet");
        assert!(s.more.iter().all(|m| m.id != "gemini" && m.id != "groq"));
    }

    #[test]
    fn switches_and_choices_stick() {
        let me = StandIn::default();
        me.set("dont_switch", true);
        me.set("sir", true);
        me.pick("speed", "fast");
        me.pick("speed", "warp");
        me.pick("language", "yo");
        assert!(me.set_name("  A name far longer than the forty characters a name may have  ").is_ok());
        let s = me.snapshot();
        assert!(s.dont_switch && s.sir);
        assert!(s.dont_switch_note.starts_with("Atlas stays on"));
        assert_eq!((s.speed.as_str(), s.language.as_str()), ("fast", "yo"));
        assert_eq!(s.name.chars().count(), 40);
    }
}
