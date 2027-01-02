//! # Me's settings behind the gate
//!
//! The same lock as the Log's book (`log/guarded.rs`), for this screen's [`MeSettings`]: which brain Atlas thinks
//! with, whose keys it uses and how it behaves only change by your hand. Every change asks, and so does trying a key
//! (it's sent to the service). Silencing Atlas (turning Speak Replies off) always works, as muting does.

use std::rc::Rc;

use super::settings::{MeSettings, Snapshot};
use crate::guarded;

guarded! {
    impl MeSettings for Rc {
        reads fn snapshot(&self) -> Snapshot;
        // only which service's details are in view
        narrows fn show(&self, id: &str);
        asks fn add_key(&self, key: &str) -> Result<String, String> => Err(String::new());
        reads fn key_url(&self) -> Option<String>;
        asks fn try_key(&self, i: usize) -> String => String::new();
        asks fn remove_key(&self, i: usize, masked: &str) -> Result<(), String> => Err(String::new());
        asks fn use_shown(&self);
        asks fn set_model(&self, model: &str) -> Result<(), String> => Err(String::new());
        asks if (on || what != "speak_replies") fn set(&self, what: &str, on: bool);
        asks fn pick(&self, what: &str, id: &str);
        asks fn preview(&self, id: &str);
        reads fn test_voices(&self) -> String;
        asks fn add_eleven_key(&self, key: &str) -> Result<String, String> => Err(String::new());
        asks fn remove_eleven_keys(&self);
        asks fn set_words(&self, words: &str) -> Result<(), String> => Err(String::new());
        asks fn set_name(&self, name: &str) -> Result<(), String> => Err(String::new());
    }
}

#[cfg(test)]
mod tests {
    use crate::screens::chat::tests::asks;

    /// What the gate does with these marks is tested in `gate.rs`; this holds the marks themselves in place.
    #[test]
    fn every_change_asks_except_silencing_atlas() {
        assert_eq!(
            asks(include_str!("guarded.rs")),
            [
                "add_key",
                "try_key",
                "remove_key",
                "use_shown",
                "set_model",
                "set if (on || what != \"speak_replies\")",
                "pick",
                "preview",
                "add_eleven_key",
                "remove_eleven_keys",
                "set_words",
                "set_name",
            ]
        );
    }
}
