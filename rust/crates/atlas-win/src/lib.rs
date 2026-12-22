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
pub mod orb;
pub mod prefs;
pub mod renderer;
pub mod services;
pub mod shell;
pub mod shots;
pub mod theme;
pub mod tray;

/// The operating system's side: the global hotkey and starting with the system. (Phase 7 seeds it; the desktop
/// integrations item R10 takes it over: toasts, UI Automation, the installer.)
pub mod platform {
    pub mod hotkey;
    pub mod system;
}

/// The platform hooks in use: `platform::shell_hooks` if it exists, [`no_hooks`] otherwise (build.rs decides).
pub mod hooks {
    include!(concat!(env!("OUT_DIR"), "/hooks.rs"));
}

/// The screens that have a Rust file (`src/screens/*.rs`), found by the build script.
#[allow(missing_docs)]
pub mod screens {
    include!(concat!(env!("OUT_DIR"), "/screens.rs"));
}
