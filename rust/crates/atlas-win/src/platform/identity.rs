//! # Who this app is to the operating system (and how it stays apart from the Electron app)
//!
//! Until the switch-over (ROADMAP M7: "installed side by side with the Electron app first"), two Atlases live on the
//! same PC: today's Electron app and this native one. Everything the OS keys on must be different, or one would
//! overwrite the other's settings, steal its notifications or refuse to start because "Atlas is already running".
//! This file is the one list of those names, so the installer config, the autostart entry, the single-instance pipe
//! and the toasts can't drift apart.
//!
//! | What | Electron app (today) | This app |
//! |---|---|---|
//! | Install folder (per user, no admin) | `%LOCALAPPDATA%\Programs\Atlas` (NSIS) | `%LOCALAPPDATA%\AtlasNative` (Velopack) |
//! | Start-menu entry | "Atlas" | "Atlas Native" |
//! | Settings and data | `%APPDATA%\Atlas` | `%APPDATA%\Atlas Native` |
//! | AppUserModelID (toasts, taskbar) | `com.anjy.atlas.desktop` | `velopack.AtlasNative` (what the installer stamps on its shortcut) |
//! | Start with Windows (`HKCU\…\Run` value) | `com.anjy.atlas.desktop` (Electron names it after the AUMID) | `Atlas Native` |
//! | Single-instance lock | Electron's own lock | `\\.\pipe\com.anjy.atlas.native-<user>-<session>` |
//! | Release assets (GitHub release `desktop`) | `Atlas-Setup.exe`, `latest.json` | `AtlasNative-*`, `latest-native-<os>.json` |
//!
//! The one thing both can't have at once is the global hotkey (Ctrl+Shift+Space): Windows gives it to whichever
//! starts first, and the other says so plainly in Me → This PC ([`super::hotkey`]).

/// The installer's package id (Velopack `--packId`): also the install folder's name under `%LOCALAPPDATA%`.
pub const PACKAGE_ID: &str = "AtlasNative";

/// The name people see: the Start-menu entry, the uninstall list, the autostart entry, toasts.
pub const DISPLAY_NAME: &str = "Atlas Native";

/// The Windows AppUserModelID. Toasts are shown under it and clicks come back to it; the taskbar groups by it.
/// Velopack's installer stamps `velopack.<package id>` on the Start-menu and desktop shortcuts it creates (vpk 1.2
/// has no option to change it), so the running app uses the same one: a pinned shortcut and the running window are
/// one taskbar button, and toasts carry the shortcut's name and icon. Electron's is `com.anjy.atlas.desktop`
/// (desktop/main.js), so the two never share notifications.
pub const AUMID: &str = "velopack.AtlasNative";

/// The folder name for settings and data (`%APPDATA%\…` on Windows; `$XDG_CONFIG_HOME/…` on Linux uses
/// [`LINUX_DIR`]).
pub const WINDOWS_DIR: &str = "Atlas Native";

/// The folder and file stem on Linux (settings folder, autostart file, single-instance socket).
pub const LINUX_DIR: &str = "atlas-native";

/// The single-instance pipe or socket's name stem.
pub const INSTANCE_NAME: &str = "com.anjy.atlas.native";

/// The GitHub release the PC app updates from: the same channel as the Electron app's (`desktop`), with this
/// app's own files in it. Test builds from other branches go to `desktop-test`, which the update check never reads
/// (as desktop.yml does today).
pub const RELEASE_BASE: &str = "https://github.com/anjystar10/atlas/releases/download/desktop/";

/// Every download the updater makes must start with this: Atlas's own releases, nothing else (selfhost.js's rule).
pub const RELEASE_PREFIX: &str = "https://github.com/anjystar10/atlas/releases/download/";

/// The release channel's name, as signed release descriptions state it.
pub const CHANNEL: &str = "desktop";

/// This OS's name in signed release descriptions.
pub const OS: &str = if cfg!(windows) { "win" } else { "linux" };

/// The release description for this OS (the native app's `latest.json`).
#[must_use]
pub fn latest_name() -> &'static str {
    if cfg!(windows) { "latest-native-win.json" } else { "latest-native-linux.json" }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names the Electron app uses (desktop/main.js, desktop/package.json): none may be reused here.
    const ELECTRON: [&str; 4] = ["com.anjy.atlas.desktop", "Atlas", "Atlas-Setup.exe", "latest.json"];

    #[test]
    fn nothing_is_shared_with_the_electron_app() {
        for ours in [PACKAGE_ID, DISPLAY_NAME, AUMID, WINDOWS_DIR, LINUX_DIR, INSTANCE_NAME, latest_name()] {
            assert!(!ELECTRON.contains(&ours), "{ours} is the Electron app's name too");
        }
    }

    #[test]
    fn the_release_base_is_inside_the_allowed_prefix() {
        assert!(RELEASE_BASE.starts_with(RELEASE_PREFIX));
        assert!(RELEASE_BASE.ends_with('/'));
    }
}
