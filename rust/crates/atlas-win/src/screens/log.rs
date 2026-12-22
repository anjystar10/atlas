//! # The Log page
//!
//! The Rust half of `ui/screens/log.slint`: fills `LogData` from the Log and sends what you do back to it. The page
//! decides nothing: which tag an entry wears, what a reminder needs and what an action does are the Log's answers
//! ([`book::LogBook`]); the screen shows them and says them back in a toast.
//!
//! The shell's `Log` service has only the entries and `remember`, so the page talks to [`book::StandInBook`] until
//! `LogBook` is in the services (asked of p7): the shell's entries plus reminders made here, in memory.

#[path = "log/book.rs"]
pub mod book;
#[path = "log/guarded.rs"]
pub mod guarded;

use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use self::book::{Action, Item, LogBook, Reminder, StandInBook};
use crate::services::Event;
use crate::shell::{Ctx, ExtraScene, Screen};
use crate::{AppWindow, LogData, LogItem, Shell};

/// The Log screen, for the shell to attach.
#[must_use]
pub fn screen() -> Box<dyn Screen> {
    Box::new(LogScreen { book: std::cell::OnceCell::new() })
}

struct LogScreen {
    /// Made at attach, from the services the shell gives.
    book: std::cell::OnceCell<Rc<dyn LogBook>>,
}

/// How many entries the Log shows before Full History.
const LATEST: usize = 4;

fn to_item(i: &Item) -> LogItem {
    LogItem {
        id: i.id.as_str().into(),
        title: i.title.as_str().into(),
        meta: i.meta.as_str().into(),
        label: i.label.as_str().into(),
        tone: i.tone.into(),
        dim: i.dim,
        memory: i.memory,
        planned: i.planned,
    }
}

/// Fills the lists from the book.
fn fill(ui: &AppWindow, book: &dyn LogBook) {
    let items: Vec<LogItem> = book.items().iter().map(to_item).collect();
    let data = ui.global::<LogData>();
    data.set_latest(ModelRc::new(VecModel::from(items.iter().take(LATEST).cloned().collect::<Vec<_>>())));
    data.set_items(ModelRc::new(VecModel::from(items)));
}

fn toast(ui: &AppWindow, text: &str) {
    // an empty message is the gate's refusal: it has told you itself
    if text.is_empty() {
        return;
    }
    ui.global::<Shell>().invoke_toast(SharedString::from(text));
}

/// Opens the reminder sheet with `r` in it.
fn open_sheet(ui: &AppWindow, new: bool, r: &Reminder) {
    let d = ui.global::<LogData>();
    d.set_edit_new(new);
    d.set_ed_title(r.title.as_str().into());
    d.set_ed_when(r.when.as_str().into());
    d.set_ed_no_alarm(r.no_alarm);
    d.set_ed_repeat(if r.repeat.is_empty() { "none".into() } else { r.repeat.as_str().into() });
    d.set_ed_alarm(r.alarm);
    d.set_ed_notes(r.notes.as_str().into());
    d.set_ed_error(SharedString::new());
    d.set_editing(true);
}

impl Screen for LogScreen {
    fn id(&self) -> &'static str {
        "log"
    }

    fn attach(&self, ui: &AppWindow, ctx: &Ctx) {
        let book: Rc<dyn LogBook> = self.book.get_or_init(|| {
            let gate = ctx.gate.clone();
            let book = Rc::new(StandInBook::new(ctx.services.log.clone()));
            Rc::new(guarded::Guarded::new(book, Rc::new(move || gate.open())))
        }).clone();
        let data = ui.global::<LogData>();

        let (b, weak) = (book.clone(), ui.as_weak());
        data.on_remember(move |text| {
            let Some(ui) = weak.upgrade() else { return };
            let before = b.items().len();
            match b.remember(&text) {
                // asked, not yet done: a locked Log refuses quietly, so the words stay until the entry is there
                Ok(()) => SAVING.with(|s| s.set(Some(before))),
                Err(why) => toast(&ui, &why),
            }
        });

        // a new reminder rings in an hour unless you say otherwise (app.js editTask: now + 1 h)
        let weak = ui.as_weak();
        data.on_new_reminder(move || {
            let Some(ui) = weak.upgrade() else { return };
            let r = Reminder { when: "In an hour".into(), repeat: "none".into(), ..Reminder::default() };
            EDITING.with(|e| *e.borrow_mut() = None);
            open_sheet(&ui, true, &r);
        });

        let (b, weak) = (book.clone(), ui.as_weak());
        data.on_edit(move |id| {
            let Some(ui) = weak.upgrade() else { return };
            match b.reminder(&id) {
                Some(r) => {
                    // which reminder the sheet edits stays on this side
                    EDITING.with(|e| *e.borrow_mut() = Some(id.to_string()));
                    open_sheet(&ui, false, &r);
                }
                None => toast(&ui, "Changing entries from the Log service comes with the next update."),
            }
        });

        let (b, weak) = (book.clone(), ui.as_weak());
        data.on_save(move || {
            let Some(ui) = weak.upgrade() else { return };
            let d = ui.global::<LogData>();
            let r = Reminder {
                title: d.get_ed_title().into(),
                when: d.get_ed_when().into(),
                no_alarm: d.get_ed_no_alarm(),
                repeat: d.get_ed_repeat().into(),
                alarm: d.get_ed_alarm(),
                notes: d.get_ed_notes().into(),
            };
            let id = if d.get_edit_new() { None } else { EDITING.with(|e| e.borrow().clone()) };
            match b.save(id.as_deref(), &r) {
                Ok(()) => {
                    d.set_editing(false);
                    d.set_ed_error(SharedString::new());
                    EDITING.with(|e| *e.borrow_mut() = None);
                    fill(&ui, b.as_ref());
                }
                Err(why) => d.set_ed_error(why.into()),
            }
        });

        let (b, weak) = (book, ui.as_weak());
        data.on_act(move |id, action| {
            let Some(ui) = weak.upgrade() else { return };
            let action = match action.as_str() {
                "forget" => Action::Forget,
                "cancel" => Action::Cancel,
                "delete" => Action::Delete,
                _ => Action::Now,
            };
            match b.act(&id, action) {
                Ok(said) => {
                    toast(&ui, &said);
                    fill(&ui, b.as_ref());
                }
                Err(why) => toast(&ui, &why),
            }
        });
    }

    fn scenes(&self) -> Vec<ExtraScene> {
        vec![
            ("log-history", |ui| ui.global::<LogData>().set_full(true)),
            ("log-reminder", |ui| ui.global::<LogData>().invoke_new_reminder()),
        ]
    }

    fn refresh(&self, ui: &AppWindow, _ctx: &Ctx, event: &Event) {
        if matches!(event, Event::All | Event::Log)
            && let Some(book) = self.book.get() {
                fill(ui, book.as_ref());
                if SAVING.get().is_some_and(|before| book.items().len() > before) {
                    SAVING.set(None);
                    ui.global::<LogData>().set_memo(SharedString::new());
                    toast(ui, "Saved");
                }
            }
    }
}

thread_local! {
    /// Save to Memory was asked for when the Log had this many entries (UI thread only).
    static SAVING: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    /// The id of the reminder the sheet is editing (UI thread only).
    static EDITING: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_are_the_first_four() {
        let items: Vec<Item> = (0..6)
            .map(|i| Item {
                id: format!("{i}"),
                title: format!("t{i}"),
                meta: String::new(),
                label: "Note".into(),
                tone: "muted",
                dim: false,
                memory: false,
                planned: false,
            })
            .collect();
        let shown: Vec<LogItem> = items.iter().take(LATEST).map(to_item).collect();
        assert_eq!(shown.len(), 4);
        assert_eq!(shown[3].title, "t3");
    }
}
