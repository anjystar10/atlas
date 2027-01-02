//! # How a screen plugs into the shell (the Rust half of the contract)
//!
//! A screen is a page of the classic window (Atlas, Log, Bots, Me, and the pages they open) built by its own team in
//! its own files (`ui/screens/<id>.slint`, `src/screens/<id>.rs`); see docs/rewrite/phase-7.md "Screens". The build
//! script finds `src/screens/*.rs` and lists them in `crate::screens::all()`; the shell then:
//!
//! 1. calls [`Screen::attach`] once, after the window exists, so the screen connects its `<Id>Data` global's
//!    callbacks to the services;
//! 2. calls [`Screen::refresh`] with [`Event::All`] once, then with every event the services send, always on the
//!    UI thread, so the screen re-reads what changed and fills its global.
//!
//! A screen never blocks: services return at once and answer later through events. A screen decides nothing: it
//! shows what the services say (ARCHITECTURE.md §1).

use crate::AppWindow;
use crate::gate::Gate;
use crate::services::{Event, Services};

/// What every screen is given.
#[derive(Clone)]
pub struct Ctx {
    /// The services (chat, bots, voice, link, log, commands, trade, projects, mail).
    pub services: Services,
    /// For screens with service traits of their own: `if !ctx.gate.open() { return; }` first in everything that
    /// approves, widens or sends words as yours. `services` above asks by itself.
    pub gate: Gate,
}

/// A state of a page for the screenshot suite: the picture's file name, and what to do to a fresh window to get there.
pub type ExtraScene = (&'static str, fn(&AppWindow));

/// A page of the app. Implemented in `src/screens/<id>.rs` (by the screen's owner), exported as
/// `pub fn screen() -> Box<dyn Screen>`.
pub trait Screen {
    /// The page id: "home", "chat", "log", "bots", "me", "trade", "link", "projects", "email", or "terminal".
    fn id(&self) -> &'static str;
    /// Once, after the window exists: connect the `<Id>Data` callbacks to the services.
    fn attach(&self, ui: &AppWindow, ctx: &Ctx);
    /// On the UI thread, for every event (and [`Event::All`] once after `attach`): re-read what changed.
    fn refresh(&self, ui: &AppWindow, ctx: &Ctx, event: &Event);
    /// More states of this page for the screenshot suite: a file name ("chat-streaming") and what to do to the
    /// freshly built window to get there.
    fn scenes(&self) -> Vec<ExtraScene> {
        Vec::new()
    }
}
