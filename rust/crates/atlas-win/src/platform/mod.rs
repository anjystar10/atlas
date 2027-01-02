//! # The operating system's side of Atlas on the PC (Windows x64 and Linux)
//!
//! Everything that talks to the OS rather than drawing: the global hotkey, starting with the system, one copy at a
//! time, notifications, installing and updating, and controlling the PC for you (UI Automation on Windows). Phase 7
//! seeded the hotkey and autostart; the desktop-integrations item (R10, `docs/rewrite/p7-int.md`) owns this folder.
//!
//! Map:
//!
//! - [`identity`]: the names that keep this app apart from the Electron app while both are installed;
//! - [`startup`]: the first thing `main` calls (installer hooks, the process's identity);
//! - [`hotkey`]: Ctrl+Shift+Space from anywhere;
//! - [`system`]: start with Windows / Linux, the settings folder;
//! - [`instance`]: one Atlas at a time; a second start brings the first forward;
//! - [`notify`]: notifications (toasts) whose click opens Atlas;
//! - [`update`] and [`verify`]: the updater (same release channel as today, SHA-256 and signature checked, installs
//!   only when you say so);
//! - [`shell_hooks`]: what the shell calls (its contract: `src/no_hooks.rs`);
//! - [`gate`]: while Atlas makes input, its own windows, approvals and hotkey ignore input;
//! - [`process`]: which program a process runs (so Atlas's own windows can be told apart);
//! - [`screen`]: seeing and using the PC's screen (UI Automation and input on Windows; input on Linux X11).
//!
//! Rules every file here keeps (ROADMAP §2): nothing polls (threads sleep in the kernel until the OS wakes them);
//! nothing brings Atlas's window forward except you (hotkey, tray, a notification you click, a second start); no
//! outside input (a pipe message, a notification, a command-line argument) can approve or change anything; no key
//! or secret is written anywhere.

pub mod gate;
pub mod hotkey;
pub mod identity;
pub mod instance;
pub mod notify;
pub mod process;
pub mod screen;
pub mod shell_hooks;
pub mod system;
pub mod update;
pub mod verify;

/// Atlas's icon (the notification icon on Windows).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) const ICON_PNG: &[u8] = include_bytes!("../../ui/images/icon.png");

/// Run this first in `main`, before anything else. When the installer started Atlas only to run one of its hooks
/// (after installing or updating, before uninstalling), it does that and returns the exit code: return it from
/// `main` straight away, without making a window. Otherwise it sets the process's identity (Windows: the
/// AppUserModelID the Start-menu entry and the toasts use, so the taskbar groups them) and returns `None`.
#[must_use]
pub fn startup() -> Option<std::process::ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).take(2).collect();
    if let Some(code) = update::run_installer_hook(&args) {
        return Some(code);
    }
    #[cfg(windows)]
    set_process_identity();
    None
}

#[cfg(windows)]
#[allow(unsafe_code)] // one Win32 call with a string we own
fn set_process_identity() {
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    use windows::core::HSTRING;
    // SAFETY: the HSTRING outlives the call
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(identity::AUMID)) };
}
