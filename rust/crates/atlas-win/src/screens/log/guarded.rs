//! # The Log's book behind the gate
//!
//! Atlas can control the screen, so a press may be a bot's. The shell's gate (`src/gate.rs`) stands in front of every
//! service; this decides, for each method of this screen's own [`LogBook`], what it may do while the gate is closed.
//! The gate tells you why itself, so a refusal comes back as an empty message and the screen adds nothing.

use std::rc::Rc;

use super::book::{Action, Item, LogBook, Reminder};
use crate::guarded;

guarded! {
    impl LogBook for Rc {
        reads fn items(&self) -> Vec<Item>;
        asks fn remember(&self, text: &str) -> Result<(), String> => Err(String::new());
        reads fn reminder(&self, id: &str) -> Option<Reminder>;
        asks fn save(&self, id: Option<&str>, r: &Reminder) -> Result<(), String> => Err(String::new());
        // Cancel always works; Forget, Delete and Doing It Now ask
        asks if (action != Action::Cancel) fn act(&self, id: &str, action: Action) -> Result<String, String> => Err(String::new());
    }
}

#[cfg(test)]
mod tests {
    use crate::screens::chat::tests::asks;

    /// What the gate does with these marks is tested in `gate.rs`; this holds the marks themselves in place.
    #[test]
    fn whatever_changes_the_log_asks_and_cancel_does_not() {
        assert_eq!(asks(include_str!("guarded.rs")), ["remember", "save", "act if (action != Action::Cancel)"]);
    }
}
