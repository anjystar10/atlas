//! # The platform's side of the shell's hooks
//!
//! The shell (p7) calls these functions; `build.rs` picks this file because it exists, and `src/no_hooks.rs` is the
//! contract (docs/rewrite/phase-7.md "Platform hooks"). Nothing here decides anything: it connects the shell to
//! the modules next to it.

use std::any::Any;
use std::sync::OnceLock;
use std::sync::mpsc::{Sender, channel};

use super::gate;
use super::instance::{self, Claim, Request};
use super::notify::{Status, Toaster};
use super::screen::Screen;
use super::{update, verify};

pub use super::startup;

/// Why the one-copy check couldn't run, if it couldn't.
static UNCHECKED: OnceLock<String> = OnceLock::new();

/// One Atlas at a time (see [`instance`]).
#[allow(clippy::result_unit_err)] // the shell's contract
pub fn claim(hidden: bool, on_show: impl Fn() + Send + 'static) -> Result<Option<Box<dyn Any>>, ()> {
    match instance::claim(!hidden, move |Request::Show| on_show()) {
        Claim::First(guard) => Ok(Some(Box::new(guard))),
        Claim::AlreadyRunning => Err(()),
        Claim::NoAnswer => {
            // you started Atlas and nothing would happen: say why (a start with the system stays quiet)
            if !hidden {
                let _ = Toaster::new(|_| {}).show(
                    "Atlas is already running",
                    "It isn't answering. Look for its icon in the tray, or end Atlas and start it again.",
                    "",
                );
            }
            Err(())
        }
        // running without the check beats not starting at all; the "This PC" card says so
        Claim::Unchecked(why) => {
            let _ = UNCHECKED.set(why);
            Ok(None)
        }
    }
}

/// A notification to show: title, body, tag.
type Note = (String, String, String);

static NOTES: OnceLock<Sender<Note>> = OnceLock::new();

/// Starts the notification thread. Showing one can wait on the desktop, so it never happens on the UI thread; the
/// thread sleeps on its channel until there is something to show, and holds the shown ones so their clicks arrive.
pub fn start_notifications(on_click: impl Fn(String) + Send + Sync + 'static) {
    // the window exists from here on: the gate can ask its thread for a pass
    gate::set_ui(|| slint::invoke_from_event_loop(|| {}).is_ok());
    NOTES.get_or_init(|| {
        let (tx, rx) = channel::<Note>();
        let _ = std::thread::Builder::new().name("atlas-toasts".into()).spawn(move || {
            let toaster = Toaster::new(on_click);
            for (title, body, tag) in rx {
                let _ = toaster.show(&title, &body, &tag);
            }
        });
        tx
    });
}

/// Hands a notification to that thread. `false`: notifications weren't started, or their thread is gone.
pub fn notify(title: &str, body: &str, tag: &str) -> bool {
    NOTES.get().is_some_and(|tx| tx.send((title.to_owned(), body.to_owned(), tag.to_owned())).is_ok())
}

/// What works on this PC, for the "This PC" card.
#[must_use]
pub fn capabilities() -> Vec<(String, bool, String)> {
    let line = |name: &str, r: Result<String, String>| {
        let ok = r.is_ok();
        (name.to_owned(), ok, r.unwrap_or_else(|why| why))
    };
    let screen = Screen::abilities();
    let notes = match Toaster::new(|_| {}).status() {
        Status::Active(how) => Ok(how),
        Status::Missing(why) => Err(why),
    };
    let updates = update::Installed::detect().and_then(|_| {
        verify::release_key()
            .map(|_| "Signed by Atlas's own key; installed only when you say so".to_owned())
            .ok_or_else(|| verify::Refusal::NoKey.to_string())
    });
    let mut lines = vec![
        line("Notifications", notes),
        line("Reading the screen", screen.read.map(str::to_owned).map_err(str::to_owned)),
        line("Mouse and keyboard", screen.input.map(str::to_owned).map_err(str::to_owned)),
        line("Updates", updates),
    ];
    if let Some(why) = UNCHECKED.get() {
        lines.push(line("One Atlas at a time", Err(why.clone())));
    }
    lines
}

/// Must an approving or widening control, or sending a chat message, refuse the press it just got? See
/// [`gate::locked`]. Stop, Deny and Cancel never ask.
#[must_use]
pub fn locked() -> bool {
    gate::locked()
}

/// Must the key now arriving at the window be dropped? See [`gate::drop_key`].
#[must_use]
pub fn drop_key(escape: bool) -> bool {
    gate::drop_key(escape)
}

/// Stop: ends whatever screen control is doing, before its next event.
pub fn stop_screen_control() {
    gate::stop();
}

/// The event loop starts a pass (winit's `new_events`); see [`gate::round_began`].
pub fn round_began() {
    gate::round_began();
}

/// The pass is over (winit's `about_to_wait`); see [`gate::round_ended`].
pub fn round_ended() {
    gate::round_ended();
}

/// The version to show in About.
#[must_use]
pub fn version() -> String {
    update::app_version().to_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_developer_build_says_it_does_not_update_itself() {
        let caps = super::capabilities();
        let (_, ok, why) = caps.iter().find(|c| c.0 == "Updates").unwrap();
        assert!(!ok && why.contains("developer build"), "{why}");
        assert!(caps.iter().all(|c| !c.2.is_empty()));
    }
}
