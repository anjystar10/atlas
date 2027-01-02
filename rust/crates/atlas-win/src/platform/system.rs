//! # The operating system's side: start with the system, where settings live, what works here
//!
//! - **Start with Windows**: a value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` that starts the app
//!   with `--hidden` (tray only), as the Electron app's `setLoginItemSettings` does. It's named "Atlas Native"
//!   ([`identity::DISPLAY_NAME`]) so the side-by-side install never touches the Electron app's own entry. Written
//!   through the registry API (no `reg.exe` child process, no console flash). Task Manager's Startup tab can switch
//!   an entry off without deleting it (`…\Explorer\StartupApproved\Run`); that counts as off here too, and turning it
//!   back on in Atlas clears the mark, so the switch in Me always tells the truth.
//! - **Start with Linux**: an XDG autostart file, `~/.config/autostart/atlas-native.desktop`, which every major
//!   desktop reads at log-in. When Atlas runs as an AppImage, the entry points at the AppImage file itself
//!   (`$APPIMAGE`), not at the temporary folder it is mounted on for this run (a different path every time).
//! - **Settings folder**: `%APPDATA%\Atlas Native` on Windows, `$XDG_CONFIG_HOME/atlas-native` (or
//!   `~/.config/atlas-native`) on Linux.

use std::path::PathBuf;

use super::identity;

/// The OS's name, for "Start With Windows" / "Start With Linux".
#[must_use]
pub fn name() -> &'static str {
    if cfg!(windows) {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Linux"
    }
}

/// Where this app keeps its settings (created on first write).
#[must_use]
pub fn config_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(identity::WINDOWS_DIR))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|d| d.join(identity::LINUX_DIR))
    }
}

/// The file to start at log-in: the AppImage when running from one (its mount point changes every run), else this
/// executable. Under the Windows installer this is `%LOCALAPPDATA%\AtlasNative\current\atlas.exe`, which stays the
/// same across updates (the installer swaps `current` as a whole).
pub fn launch_path() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_absolute() && p.is_file()) {
        return Ok(p);
    }
    std::env::current_exe().map_err(|e| format!("Couldn't find Atlas's own file ({e})"))
}

/// Does the app start with the system (and would the system actually start it)?
#[must_use]
pub fn starts_with_system() -> bool {
    launch_path().is_ok_and(|exe| imp::enabled(&exe))
}

/// Turns starting with the system on or off. Returns what is now true, or an error in words.
pub fn set_start_with_system(on: bool) -> Result<bool, String> {
    let exe = launch_path()?;
    imp::set(on, &exe)?;
    Ok(imp::enabled(&exe))
}

/// Removes the autostart entry whatever it points at (the uninstaller's clean-up; see `update::startup`).
pub fn forget_start_with_system() {
    let _ = imp::remove();
}

/// The command line the entry runs: the program, quoted, then `--hidden` (Windows; Linux writes a desktop entry).
#[cfg_attr(not(windows), allow(dead_code))]
fn command_line(exe: &std::path::Path) -> String {
    format!("\"{}\" --hidden", exe.display())
}

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use windows_registry::CURRENT_USER;

    use super::identity::DISPLAY_NAME;

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// Task Manager's on/off marks for Run entries: a binary value whose first byte is odd means "disabled".
    const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

    pub fn enabled(exe: &Path) -> bool {
        let Ok(value) = CURRENT_USER.open(RUN).and_then(|k| k.get_string(DISPLAY_NAME)) else { return false };
        // an entry left by another copy (a moved or older build) doesn't start this one
        let ours = value.trim().to_lowercase().starts_with(&format!("\"{}\"", exe.display()).to_lowercase());
        ours && !switched_off_in_task_manager()
    }

    fn switched_off_in_task_manager() -> bool {
        CURRENT_USER
            .open(APPROVED)
            .and_then(|k| k.get_value(DISPLAY_NAME))
            .is_ok_and(|v| v.first().is_some_and(|b| b & 1 == 1))
    }

    pub fn set(on: bool, exe: &Path) -> Result<(), String> {
        if !on {
            return remove();
        }
        let key = CURRENT_USER.create(RUN).map_err(|e| format!("Windows didn't let Atlas change start-up ({e})"))?;
        key.set_string(DISPLAY_NAME, super::command_line(exe))
            .map_err(|e| format!("Windows didn't accept the start-up setting ({e})"))?;
        // switched off in Task Manager earlier: turning it on here means on (no mark = enabled)
        if let Ok(k) = CURRENT_USER.create(APPROVED) {
            let _ = k.remove_value(DISPLAY_NAME);
        }
        Ok(())
    }

    pub fn remove() -> Result<(), String> {
        let Ok(key) = CURRENT_USER.create(RUN) else { return Ok(()) };
        match key.remove_value(DISPLAY_NAME) {
            Ok(()) => Ok(()),
            // already gone (ERROR_FILE_NOT_FOUND) is what we wanted
            Err(e) if e.code().0 == windows_result_not_found() => Ok(()),
            Err(e) => Err(format!("Couldn't remove the start-up entry ({e})")),
        }
    }

    /// HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND).
    const fn windows_result_not_found() -> i32 {
        0x8007_0002_u32.cast_signed()
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::{Path, PathBuf};

    fn file() -> Option<PathBuf> {
        let dir = super::config_dir()?.parent()?.join("autostart");
        Some(dir.join(format!("{}.desktop", super::identity::LINUX_DIR)))
    }

    pub fn enabled(exe: &Path) -> bool {
        let Some(text) = file().and_then(|f| std::fs::read_to_string(f).ok()) else { return false };
        let exec = format!("Exec={}", desktop_exec(exe).unwrap_or_default());
        let hidden = text.lines().any(|l| l.trim().eq_ignore_ascii_case("Hidden=true"));
        text.lines().any(|l| l.trim() == exec) && !hidden
    }

    pub fn set(on: bool, exe: &Path) -> Result<(), String> {
        if !on {
            return remove();
        }
        let f = file().ok_or("No home folder to keep the start-up setting in")?;
        let exec = desktop_exec(exe).ok_or("Atlas's file has a name the desktop can't start (a line break in it)")?;
        if let Some(dir) = f.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("Couldn't create {} ({e})", dir.display()))?;
        }
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName={}\nComment=Atlas, quietly in the tray\nExec={exec}\n\
             Terminal=false\nX-GNOME-Autostart-enabled=true\n",
            super::identity::DISPLAY_NAME
        );
        let tmp = f.with_extension("desktop.tmp");
        std::fs::write(&tmp, entry).map_err(|e| format!("Couldn't write {} ({e})", f.display()))?;
        std::fs::rename(&tmp, &f).map_err(|e| format!("Couldn't write {} ({e})", f.display()))
    }

    pub fn remove() -> Result<(), String> {
        let Some(f) = file() else { return Ok(()) };
        match std::fs::remove_file(&f) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("Couldn't remove the start-up file ({e})")),
        }
    }

    /// The `Exec=` value for `exe --hidden`, escaped as the Desktop Entry spec asks: inside the quoted argument,
    /// `"`, `` ` ``, `$` and `\` get a backslash; then, because the value is itself a string in the file, every
    /// backslash is doubled; and `%` (a field code) is written `%%`. `None` for a path with a line break (it can't
    /// be written on one line).
    pub(super) fn desktop_exec(exe: &Path) -> Option<String> {
        let path = exe.to_string_lossy();
        if path.contains(['\n', '\r']) {
            return None;
        }
        let mut quoted = String::with_capacity(path.len() + 8);
        for c in path.chars() {
            if matches!(c, '"' | '`' | '$' | '\\') {
                quoted.push('\\');
            }
            quoted.push(c);
        }
        let value = quoted.replace('\\', "\\\\").replace('%', "%%");
        Some(format!("\"{value}\" --hidden"))
    }
}

#[cfg(test)]
mod tests {
    #[cfg(not(windows))]
    #[test]
    fn desktop_exec_escapes_what_the_spec_asks() {
        use std::path::Path;
        let e = |p: &str| super::imp::desktop_exec(Path::new(p));
        assert_eq!(e("/opt/Atlas/atlas").as_deref(), Some("\"/opt/Atlas/atlas\" --hidden"));
        // a quote, a dollar and a backtick get a backslash, which the file then doubles
        assert_eq!(e("/a\"b$c`d").as_deref(), Some("\"/a\\\\\"b\\\\$c\\\\`d\" --hidden"));
        // a backslash becomes \\ in the argument, \\\\ in the file
        assert_eq!(e("/a\\b").as_deref(), Some("\"/a\\\\\\\\b\" --hidden"));
        assert_eq!(e("/100%/atlas").as_deref(), Some("\"/100%%/atlas\" --hidden"));
        assert_eq!(e("/a\nb"), None);
    }

    #[test]
    fn the_command_line_quotes_the_program() {
        assert_eq!(super::command_line(std::path::Path::new("/x y/atlas")), "\"/x y/atlas\" --hidden");
    }

    /// Changes this user's real start-up settings (and puts them back): CI runs it.
    #[test]
    #[ignore = "changes the user's start-up settings; CI runs it"]
    fn start_with_the_system_round_trip() {
        let was = super::starts_with_system();
        assert_eq!(super::set_start_with_system(true), Ok(true));
        assert!(super::starts_with_system());
        #[cfg(windows)]
        {
            // switched off in Task Manager: off here too; turning it on here clears the mark
            let approved = windows_registry::CURRENT_USER
                .create(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run")
                .unwrap();
            approved
                .set_bytes(
                    super::identity::DISPLAY_NAME,
                    windows_registry::Type::Bytes,
                    &[3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                )
                .unwrap();
            assert!(!super::starts_with_system());
            assert_eq!(super::set_start_with_system(true), Ok(true));
        }
        assert_eq!(super::set_start_with_system(false), Ok(false));
        assert!(!super::starts_with_system());
        super::forget_start_with_system();
        if was {
            let _ = super::set_start_with_system(true);
        }
    }
}
