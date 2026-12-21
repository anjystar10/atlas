//! # The Log as the page needs it, and its stand-in
//!
//! The shell's `Log` service (src/services.rs) has the entries in words and `remember`. The page needs more, as the
//! Electron app has it: an id per entry so a click can act on it, whether it's a memory or a reminder that's still
//! planned, its tag and the tag's colour, and the reminder actions (add, edit, cancel, delete, forget). [`LogBook`]
//! is that interface; it's asked of p7 for `services.rs` (docs/rewrite/ui-a.md "Requests from R7").
//!
//! Until it lands, [`StandInBook`] serves it: the shell's entries as they are (read-only: acting on them says it
//! isn't possible yet), plus the reminders made on this page, kept in memory with the Electron app's rules for what a
//! reminder needs. The rules are here, in the service's place, not in the screen: the screen only shows the answers.

use std::cell::RefCell;
use std::sync::Arc;

use crate::services::{Log, LogEntry};

/// An entry as the page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Stable id.
    pub id: String,
    /// What it is.
    pub title: String,
    /// The line under it (when it rings, how often, notes, when it was logged).
    pub meta: String,
    /// Its tag: Memory, Alarm, Upcoming, Rang, Done, Not doing, Cancelled, Note.
    pub label: String,
    /// The tag's colour: ok, accent, warn, bad or muted.
    pub tone: &'static str,
    /// Settled (done, skipped, cancelled): drawn muted.
    pub dim: bool,
    /// A memory (a click offers Forget).
    pub memory: bool,
    /// A reminder that hasn't happened yet (a click also offers Doing It Now and Cancel It).
    pub planned: bool,
}

/// A reminder as the sheet edits it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reminder {
    /// What.
    pub title: String,
    /// When, as you wrote it ("Tomorrow 18:00"); empty with `no_alarm`.
    pub when: String,
    /// Just a note, nothing rings.
    pub no_alarm: bool,
    /// none, daily, weekdays or weekly.
    pub repeat: String,
    /// Rings as an alarm (important) rather than a notification.
    pub alarm: bool,
    /// Notes.
    pub notes: String,
}

/// What can be done to an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Forget a memory.
    Forget,
    /// Cancel a planned reminder.
    Cancel,
    /// Delete a reminder.
    Delete,
    /// Start doing it now (focus mode).
    Now,
}

/// The Log, as the page needs it. Every call returns at once. (The stand-in answers on the spot and the screen
/// re-reads; the real one will announce its changes with `Event::Log`.)
pub trait LogBook {
    /// Every entry, newest first.
    fn items(&self) -> Vec<Item>;
    /// Remember something you wrote. `Err` says why not, in words.
    fn remember(&self, text: &str) -> Result<(), String>;
    /// A reminder to edit.
    fn reminder(&self, id: &str) -> Option<Reminder>;
    /// Add a reminder (`id` none) or change one. `Err` says what's missing, in words.
    fn save(&self, id: Option<&str>, r: &Reminder) -> Result<(), String>;
    /// Act on an entry. `Ok` is what to tell you ("Cancelled"), `Err` why it can't be done.
    fn act(&self, id: &str, action: Action) -> Result<String, String>;
}

struct Made {
    id: String,
    r: Reminder,
    state: &'static str,
}

/// The stand-in: the shell's Log, plus reminders made here, in memory.
pub struct StandInBook {
    log: Arc<dyn Log>,
    made: RefCell<Vec<Made>>,
    next: RefCell<u32>,
}

impl StandInBook {
    /// Serves the page from `log`.
    #[must_use]
    pub fn new(log: Arc<dyn Log>) -> Self {
        Self { log, made: RefCell::default(), next: RefCell::new(1) }
    }
}

/// The tag and colour of one of the shell's entries, from its tag word.
fn from_entry(i: usize, e: &LogEntry) -> Item {
    let tag = e.tag.to_lowercase();
    let (label, tone) = match tag.as_str() {
        "memory" => ("Memory", "accent"),
        "alarm" => ("Alarm", "accent"),
        "reminder" | "upcoming" => ("Upcoming", "accent"),
        "done" => ("Done", "ok"),
        "rang" => ("Rang", "muted"),
        "cancelled" => ("Cancelled", "muted"),
        "skipped" => ("Not doing", "muted"),
        _ => ("Note", "muted"),
    };
    Item {
        id: format!("log:{i}"),
        title: e.title.clone(),
        meta: e.meta.clone(),
        label: label.into(),
        tone,
        dim: matches!(tag.as_str(), "done" | "cancelled" | "skipped"),
        memory: tag == "memory",
        planned: matches!(tag.as_str(), "alarm" | "reminder" | "upcoming"),
    }
}

/// The line under a reminder (app.js entryRow's meta).
fn meta(r: &Reminder) -> String {
    let mut parts = Vec::new();
    if !r.no_alarm && !r.when.trim().is_empty() {
        parts.push(format!("⏰ {}", r.when.trim()));
    }
    let repeat = match r.repeat.as_str() {
        "daily" => "Daily",
        "weekdays" => "Weekdays",
        "weekly" => "Weekly",
        _ => "",
    };
    if !repeat.is_empty() {
        parts.push(repeat.to_owned());
    }
    if !r.notes.trim().is_empty() {
        parts.push(r.notes.trim().to_owned());
    }
    parts.push("Logged just now".into());
    parts.join(" · ")
}

const NOT_YET: &str = "Changing entries from the Log service comes with the next update.";

impl LogBook for StandInBook {
    fn items(&self) -> Vec<Item> {
        let made = self.made.borrow();
        let mine = made.iter().rev().map(|m| {
            let planned = m.state == "planned";
            let (label, tone) = match m.state {
                "planned" if m.r.no_alarm => ("Note", "muted"),
                "planned" if m.r.alarm => ("Alarm", "accent"),
                "planned" => ("Upcoming", "accent"),
                "cancelled" => ("Cancelled", "muted"),
                _ => ("Done", "ok"),
            };
            Item {
                id: m.id.clone(),
                title: m.r.title.clone(),
                meta: meta(&m.r),
                label: label.into(),
                tone,
                dim: !planned,
                memory: false,
                planned: planned && !m.r.no_alarm,
            }
        });
        mine.chain(self.log.entries().iter().enumerate().map(|(i, e)| from_entry(i, e))).collect()
    }

    fn remember(&self, text: &str) -> Result<(), String> {
        let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() {
            return Err("Write what to remember first.".into());
        }
        let known = self.log.entries().iter().any(|e| e.tag == "memory" && e.title.trim().eq_ignore_ascii_case(&t));
        if known {
            return Err("Already remembered.".into());
        }
        self.log.remember(&t);
        Ok(())
    }

    fn reminder(&self, id: &str) -> Option<Reminder> {
        self.made.borrow().iter().find(|m| m.id == id).map(|m| m.r.clone())
    }

    fn save(&self, id: Option<&str>, r: &Reminder) -> Result<(), String> {
        // app.js editTask's checks
        if r.title.trim().is_empty() {
            return Err("Give it a title.".into());
        }
        let timed = !r.no_alarm && !r.when.trim().is_empty();
        if r.repeat != "none" && !r.repeat.is_empty() && !timed {
            return Err("A repeating reminder needs a day and time.".into());
        }
        let r = Reminder { title: r.title.trim().to_owned(), ..r.clone() };
        match id {
            Some(id) => {
                let mut made = self.made.borrow_mut();
                let m = made.iter_mut().find(|m| m.id == id).ok_or_else(|| NOT_YET.to_owned())?;
                m.r = r;
            }
            None => {
                let n = {
                    let mut next = self.next.borrow_mut();
                    *next += 1;
                    *next
                };
                self.made.borrow_mut().push(Made { id: format!("made:{n}"), r, state: "planned" });
            }
        }
        Ok(())
    }

    fn act(&self, id: &str, action: Action) -> Result<String, String> {
        if action == Action::Now {
            return Err("Focus mode comes to the native app with the next update.".into());
        }
        let mut made = self.made.borrow_mut();
        let Some(pos) = made.iter().position(|m| m.id == id) else { return Err(NOT_YET.into()) };
        let said = match action {
            Action::Cancel => {
                made[pos].state = "cancelled";
                "Cancelled"
            }
            Action::Delete => {
                made.remove(pos);
                "Deleted"
            }
            Action::Forget | Action::Now => return Err(NOT_YET.into()),
        };
        Ok(said.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::{MockAtlas, Scenario};
    use crate::services::Hub;

    fn book(s: Scenario) -> StandInBook {
        StandInBook::new(MockAtlas::new(s, Hub::new()).services().log)
    }

    fn r(title: &str, when: &str, repeat: &str) -> Reminder {
        Reminder { title: title.into(), when: when.into(), repeat: repeat.into(), alarm: true, ..Reminder::default() }
    }

    #[test]
    fn the_shells_entries_come_tagged() {
        let items = book(Scenario::Busy).items();
        assert_eq!(items.len(), 3);
        assert_eq!((items[0].label.as_str(), items[0].tone, items[0].planned), ("Alarm", "accent", true));
        assert!(items[1].memory && items[1].label == "Memory");
        assert_eq!(items[2].label, "Upcoming");
    }

    #[test]
    fn a_reminder_needs_a_title_and_a_repeat_needs_a_time() {
        let b = book(Scenario::Fresh);
        assert_eq!(b.save(None, &r("  ", "Tomorrow", "none")), Err("Give it a title.".into()));
        assert_eq!(b.save(None, &r("Gym", "", "daily")), Err("A repeating reminder needs a day and time.".into()));
        assert_eq!(b.save(None, &r("Gym", "Tomorrow 07:00", "daily")), Ok(()));
        let items = b.items();
        assert_eq!(items[0].title, "Gym");
        assert_eq!(items[0].meta, "⏰ Tomorrow 07:00 · Daily · Logged just now");
        assert_eq!(items[0].label, "Alarm");
    }

    #[test]
    fn reminders_made_here_can_be_edited_cancelled_and_deleted() {
        let b = book(Scenario::Fresh);
        assert!(b.save(None, &r("Call mum", "Tomorrow 18:00", "none")).is_ok());
        let id = b.items()[0].id.clone();
        assert!(b.save(Some(&id), &r("Call mum and dad", "Tomorrow 18:00", "none")).is_ok());
        assert_eq!(b.reminder(&id).map(|r| r.title), Some("Call mum and dad".into()));
        assert_eq!(b.act(&id, Action::Cancel), Ok("Cancelled".into()));
        assert!(b.items()[0].dim && !b.items()[0].planned);
        assert_eq!(b.act(&id, Action::Delete), Ok("Deleted".into()));
        assert!(b.items().is_empty());
    }

    #[test]
    fn the_shells_entries_say_they_cant_change_yet() {
        let b = book(Scenario::Busy);
        assert!(b.act("log:1", Action::Forget).is_err());
        assert!(b.act("log:0", Action::Now).is_err());
    }

    #[test]
    fn remembering_twice_is_noticed() {
        let b = book(Scenario::Busy);
        assert_eq!(b.remember("locker code is on the fridge"), Err("Already remembered.".into()));
        assert_eq!(b.remember("   "), Err("Write what to remember first.".into()));
        assert_eq!(b.remember("My bike is blue"), Ok(()));
    }
}
