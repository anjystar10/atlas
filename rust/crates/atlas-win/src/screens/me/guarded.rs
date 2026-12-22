//! # Me's settings behind the gate
//!
//! The same lock as the Log's book (`log/guarded.rs`) and the shell's services (`src/gate.rs`), for this screen's
//! [`MeSettings`]: which brain Atlas thinks with, whose keys it uses and what it may do on its own must only change by
//! your hand. Every change asks, and so does trying a key (it's sent to the service). Never asks: silencing Atlas (turning
//! Speak Replies off), looking at another service, hearing the voices, and reading.

use super::settings::{MeSettings, Snapshot};
use crate::screens::log::guarded::Ask;
use std::rc::Rc;

/// [`MeSettings`] that ask first.
pub struct Guarded {
    inner: Rc<dyn MeSettings>,
    ask: Ask,
}

impl Guarded {
    /// Puts `inner` behind `ask`.
    #[must_use]
    pub fn new(inner: Rc<dyn MeSettings>, ask: Ask) -> Self {
        Self { inner, ask }
    }

    fn allowed(&self) -> Result<(), String> {
        if (self.ask)() { Ok(()) } else { Err(String::new()) }
    }
}

impl MeSettings for Guarded {
    fn snapshot(&self) -> Snapshot {
        self.inner.snapshot()
    }
    fn show(&self, id: &str) {
        self.inner.show(id);
    }
    fn add_key(&self, key: &str) -> Result<String, String> {
        self.allowed()?;
        self.inner.add_key(key)
    }
    fn key_url(&self) -> Option<String> {
        self.inner.key_url()
    }
    fn try_key(&self, i: usize) -> String {
        if (self.ask)() { self.inner.try_key(i) } else { String::new() }
    }
    fn remove_key(&self, i: usize) {
        if (self.ask)() {
            self.inner.remove_key(i);
        }
    }
    fn use_shown(&self) {
        if (self.ask)() {
            self.inner.use_shown();
        }
    }
    fn set_model(&self, model: &str) -> Result<(), String> {
        self.allowed()?;
        self.inner.set_model(model)
    }
    fn set(&self, what: &str, on: bool) {
        // silencing Atlas always works, as muting does
        if (what == "speak_replies" && !on) || (self.ask)() {
            self.inner.set(what, on);
        }
    }
    fn pick(&self, what: &str, id: &str) {
        if (self.ask)() {
            self.inner.pick(what, id);
        }
    }
    fn preview(&self, id: &str) {
        if (self.ask)() {
            self.inner.preview(id);
        }
    }
    fn test_voices(&self) -> String {
        self.inner.test_voices()
    }
    fn add_eleven_key(&self, key: &str) -> Result<String, String> {
        self.allowed()?;
        self.inner.add_eleven_key(key)
    }
    fn remove_eleven_keys(&self) {
        if (self.ask)() {
            self.inner.remove_eleven_keys();
        }
    }
    fn set_words(&self, words: &str) -> Result<(), String> {
        self.allowed()?;
        self.inner.set_words(words)
    }
    fn set_name(&self, name: &str) -> Result<(), String> {
        self.allowed()?;
        self.inner.set_name(name)
    }
}

#[cfg(test)]
mod tests {
    use super::super::settings::StandIn;
    use super::*;
    use crate::screens::chat::tests::undecided;

    const KEY: &str = "AIzaSyDUMMYKEY0123456789x9Q2";

    /// Everything that must be refused, by name.
    type Press = (&'static str, fn(&dyn MeSettings));
    const ASKS: &[Press] = &[
        ("add_key", |s| drop(s.add_key(KEY))),
        ("remove_key", |s| s.remove_key(0)),
        ("use_shown", |s| s.use_shown()),
        ("set_model", |s| drop(s.set_model("other"))),
        ("set", |s| s.set("dont_switch", true)),
        ("pick", |s| s.pick("speed", "fast")),
        ("preview", |s| s.preview("warm")),
        ("add_eleven_key", |s| drop(s.add_eleven_key(KEY))),
        ("remove_eleven_keys", |s| s.remove_eleven_keys()),
        ("set_words", |s| drop(s.set_words("Atlas"))),
        ("set_name", |s| drop(s.set_name("Ada"))),
    ];

    /// Settings where every press in `ASKS` changes something: a Gemini key in use, an ElevenLabs key, Groq shown.
    fn ready() -> Rc<dyn MeSettings> {
        let s = StandIn::default();
        let _ = (s.add_key(KEY), s.add_eleven_key(KEY));
        Rc::new(s)
    }

    #[test]
    fn a_closed_gate_changes_nothing_and_an_open_one_does() {
        for (name, press) in ASKS {
            let inner = ready();
            if *name == "use_shown" {
                inner.show("groq");
            }
            let before = inner.snapshot();
            press(&Guarded::new(inner.clone(), Rc::new(|| false)));
            assert_eq!(inner.snapshot(), before, "{name} got past a closed gate");
            press(&Guarded::new(inner.clone(), Rc::new(|| true)));
            assert_ne!(inner.snapshot(), before, "{name} does nothing even when allowed");
        }
        assert_eq!(Guarded::new(ready(), Rc::new(|| false)).try_key(0), "");
    }

    #[test]
    fn silencing_atlas_always_works() {
        let inner = ready();
        inner.set("speak_replies", true);
        let shut = Guarded::new(inner.clone(), Rc::new(|| false));
        shut.set("speak_replies", false);
        assert!(!inner.snapshot().speak_replies);
        shut.set("speak_replies", true);
        assert!(!inner.snapshot().speak_replies);
    }

    #[test]
    fn every_method_has_been_decided_on() {
        let free = ["try_key", "snapshot", "show", "key_url", "test_voices"];
        let decided: Vec<&str> = ASKS.iter().map(|a| a.0).chain(free).collect();
        assert_eq!(undecided(include_str!("settings.rs"), "MeSettings", &decided), Vec::<String>::new());
    }
}
