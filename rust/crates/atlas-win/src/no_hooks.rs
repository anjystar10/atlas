//! # What the shell asks of the platform, when the platform hasn't answered yet
//!
//! The desktop integrations (R10, `src/platform/`) plug in the way screens do: by existing. If
//! `src/platform/shell_hooks.rs` is there, `build.rs` makes `crate::hooks` that module; otherwise it is this one,
//! where every hook does nothing. Both have the same functions, which are the contract
//! (docs/rewrite/phase-7.md "Platform hooks").

use std::any::Any;
use std::process::ExitCode;

/// First thing in `main`: installer runs and the process's identity. `Some(code)`: exit with it, open no window.
#[must_use]
pub fn startup() -> Option<ExitCode> {
    None
}

/// One Atlas at a time. `Err(())`: another copy is running and was asked to show itself (unless `hidden`), so exit.
/// `Ok(guard)`: keep the guard until the app ends. `on_show` may run on any thread.
#[allow(clippy::result_unit_err)]
pub fn claim(_hidden: bool, _on_show: impl Fn() + Send + 'static) -> Result<Option<Box<dyn Any>>, ()> {
    Ok(None)
}

/// Once, when the app is up: notifications. `on_click(tag)` may run on any thread; it may only show the window and
/// open the page the tag names.
pub fn start_notifications(_on_click: impl Fn(String) + Send + Sync + 'static) {}

/// Shows a system notification. `false`: it couldn't (the shell shows its own toast either way).
pub fn notify(_title: &str, _body: &str, _tag: &str) -> bool {
    false
}

/// Lines for the "This PC" card: name, whether it works, and a sentence saying so plainly.
#[must_use]
pub fn capabilities() -> Vec<(String, bool, String)> {
    let later = "Comes with the desktop integrations";
    vec![
        ("Notifications".into(), false, later.into()),
        ("Screen control".into(), false, later.into()),
        ("Updates".into(), false, later.into()),
    ]
}

/// The version to show in About.
#[must_use]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}
