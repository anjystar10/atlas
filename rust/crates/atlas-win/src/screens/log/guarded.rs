//! # The Log's book behind the gate
//!
//! Atlas can control the screen, so a press may be a bot's. The shell's gate (`src/gate.rs`) covers the shell's own
//! services; [`LogBook`] is this screen's, so it's covered here, in the same way: the check sits in the service, not
//! in the buttons, and a new button can't forget it. The gate tells you why itself, so a refusal is an empty message.
//!
//! Asks: remembering, adding or changing a reminder, forgetting, deleting, starting one now. Never asks: cancelling a
//! reminder, and reading.

use std::rc::Rc;

use super::book::{Action, Item, LogBook, Reminder};

/// Whether the press may go ahead (the gate's `open`, which tells you when it may not).
pub type Ask = Rc<dyn Fn() -> bool>;

/// A [`LogBook`] that asks first.
pub struct Guarded {
    inner: Rc<dyn LogBook>,
    ask: Ask,
}

impl Guarded {
    /// Puts `inner` behind `ask`.
    #[must_use]
    pub fn new(inner: Rc<dyn LogBook>, ask: Ask) -> Self {
        Self { inner, ask }
    }

    fn allowed(&self) -> Result<(), String> {
        if (self.ask)() { Ok(()) } else { Err(String::new()) }
    }
}

impl LogBook for Guarded {
    fn items(&self) -> Vec<Item> {
        self.inner.items()
    }
    fn remember(&self, text: &str) -> Result<(), String> {
        self.allowed()?;
        self.inner.remember(text)
    }
    fn reminder(&self, id: &str) -> Option<Reminder> {
        self.inner.reminder(id)
    }
    fn save(&self, id: Option<&str>, r: &Reminder) -> Result<(), String> {
        self.allowed()?;
        self.inner.save(id, r)
    }
    fn act(&self, id: &str, action: Action) -> Result<String, String> {
        if action != Action::Cancel {
            self.allowed()?;
        }
        self.inner.act(id, action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::chat::tests::undecided;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Spy(RefCell<Vec<String>>);
    impl LogBook for Spy {
        fn items(&self) -> Vec<Item> {
            vec![]
        }
        fn remember(&self, _: &str) -> Result<(), String> {
            self.0.borrow_mut().push("remember".into());
            Ok(())
        }
        fn reminder(&self, _: &str) -> Option<Reminder> {
            None
        }
        fn save(&self, _: Option<&str>, _: &Reminder) -> Result<(), String> {
            self.0.borrow_mut().push("save".into());
            Ok(())
        }
        fn act(&self, _: &str, a: Action) -> Result<String, String> {
            self.0.borrow_mut().push(format!("{a:?}"));
            Ok(String::new())
        }
    }

    fn press_everything(b: &dyn LogBook) {
        let _ = b.remember("x");
        let _ = b.save(None, &Reminder::default());
        for a in [Action::Forget, Action::Delete, Action::Now, Action::Cancel] {
            let _ = b.act("1", a);
        }
    }

    #[test]
    fn a_closed_gate_lets_only_cancel_through() {
        let spy = Rc::new(Spy::default());
        press_everything(&Guarded::new(spy.clone(), Rc::new(|| false)));
        assert_eq!(*spy.0.borrow(), ["Cancel"]);
        spy.0.borrow_mut().clear();
        press_everything(&Guarded::new(spy.clone(), Rc::new(|| true)));
        assert_eq!(spy.0.borrow().len(), 6);
    }

    #[test]
    fn every_method_has_been_decided_on() {
        let decided = ["remember", "save", "act", "items", "reminder"];
        assert_eq!(undecided(include_str!("book.rs"), "LogBook", &decided), Vec::<String>::new());
    }
}
