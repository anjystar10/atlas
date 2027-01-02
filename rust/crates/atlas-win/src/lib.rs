//! # atlas-win
//!
//! Atlas for the PC (Windows x64 and Linux): the native app that replaces the Electron app (`desktop/`), rewrite
//! phase 7. One process, drawn by Skia through Slint, no browser inside (ARCHITECTURE.md §4).
//!
//! The crate is the **shell**: the window and its two faces (the classic window with its sidebar, and the HUD), the
//! theme, the orb, the HUD core, the terminal pane, the tray icon and the global hotkey. The pages inside the
//! classic window are **screens**, built by their own teams in `ui/screens/` and `src/screens/` and plugged in by
//! the build script ([`shell`], docs/rewrite/phase-7.md "Screens"). Everything the UI shows comes from the
//! [`services`] traits; in this phase they are [`mock`]s, and wave 2 implements them on the real crates.
//!
//! Map of the code:
//!
//! - [`app`]: the controller: builds the window, connects services and screens, keeps the HUD and terminal current,
//!   tracks whether the window can be seen (so nothing animates while it can't);
//! - [`orb`]: the orb's shader, ported to Rust, rendering the frames the UI cross-fades;
//! - [`covered`]: whether another window hides ours (Windows), so a covered Atlas stops drawing;
//! - [`gate`]: the lock that keeps Atlas's own screen control from approving things;
//! - `presses`: each press at its own place and time, not at the pointer's last known one (Windows);
//! - [`onscreen`]: whether another program's window lies over a part of ours;
//! - [`steady`]: the rule of every yes button (in its place, in view, for a moment, never a second click);
//! - [`rows`]: lists on screen, changed in place, so a button never vanishes under a press;
//! - [`hudpaths`]: the HUD core's tick ring as path strings;
//! - [`theme`], [`prefs`]: the colour themes (from `tools/themes.json`) and this window's own choices;
//! - [`platform`]: the global hotkey and start-with-the-system (Windows and Linux);
//! - [`shots`]: the headless screenshot suite and the measurement mode used by CI.

#[allow(
    missing_docs,
    unsafe_code,
    unused_qualifications,
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::todo,
    clippy::dbg_macro,
    clippy::print_stdout,
    clippy::print_stderr
)]
mod ui {
    slint::include_modules!();
}
pub use ui::*;

pub mod app;
pub mod covered;
pub mod gate;
pub mod hudpaths;
pub mod mock;
pub mod no_hooks;
pub mod onscreen;
pub mod orb;
pub mod prefs;
#[cfg(windows)]
pub mod presses;
pub mod renderer;
pub mod rows;
pub mod services;
pub mod shell;
pub mod shots;
pub mod steady;
pub mod theme;
pub mod tray;
pub mod written;

/// The operating system's side: hotkey, start with the system, one copy at a time, notifications, the installer
/// and updater, screen control. Owned by the desktop-integrations item R10 (src/platform/mod.rs).
pub mod platform;

/// The platform hooks in use: `platform::shell_hooks` if it exists, [`no_hooks`] otherwise (build.rs decides).
pub mod hooks {
    include!(concat!(env!("OUT_DIR"), "/hooks.rs"));
}

/// The screens that have a Rust file (`src/screens/*.rs`), found by the build script.
#[allow(missing_docs)]
pub mod screens {
    include!(concat!(env!("OUT_DIR"), "/screens.rs"));
}
