//! # The operating system's side: start with the system, where settings live, what works here
//!
//! - **Start with Windows**: a value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` that starts the app
//!   with `--hidden` (tray only), as the Electron app's `setLoginItemSettings` does. It's named "Atlas Native" so the
//!   side-by-side install doesn't overwrite the Electron app's own entry. Written with `reg.exe` (no window flashes:
//!   the process is created without a console).
//! - **Start with Linux**: an XDG autostart file, `~/.config/autostart/atlas-native.desktop`, which every major
//!   desktop reads at log-in.
//! - **Settings folder**: `%APPDATA%\Atlas Native` on Windows, `$XDG_CONFIG_HOME/atlas-native` (or
//!   `~/.config/atlas-native`) on Linux.

use std::path::PathBuf;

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
        std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Atlas Native"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|d| d.join("atlas-native"))
    }
}

/// Does the app start with the system?
#[must_use]
pub fn starts_with_system() -> bool {
    imp::enabled()
}

/// Turns starting with the system on or off. Returns what is now true, or an error in words.
pub fn set_start_with_system(on: bool) -> Result<bool, String> {
    imp::set(on)?;
    Ok(imp::enabled())
}

#[cfg(windows)]
mod imp {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "Atlas Native";
    /// CREATE_NO_WINDOW: reg.exe runs without flashing a console.
    const NO_WINDOW: u32 = 0x0800_0000;

    pub fn enabled() -> bool {
        Command::new("reg")
            .args(["query", KEY, "/v", VALUE])
            .creation_flags(NO_WINDOW)
            .output()
            .is_ok_and(|o| o.status.success())
    }

    pub fn set(on: bool) -> Result<(), String> {
        let out = if on {
            let exe = std::env::current_exe().map_err(|e| format!("Couldn't find Atlas's own file ({e})"))?;
            let data = format!("\"{}\" --hidden", exe.display());
            Command::new("reg")
                .args(["add", KEY, "/v", VALUE, "/t", "REG_SZ", "/d", &data, "/f"])
                .creation_flags(NO_WINDOW)
                .output()
        } else {
            Command::new("reg").args(["delete", KEY, "/v", VALUE, "/f"]).creation_flags(NO_WINDOW).output()
        };
        match out {
            Ok(o) if o.status.success() || !on => Ok(()),
            Ok(_) => Err("Windows didn't accept the start-up setting".into()),
            Err(e) => Err(format!("Couldn't change the start-up setting ({e})")),
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::PathBuf;

    fn file() -> Option<PathBuf> {
        let dir = super::config_dir()?.parent()?.join("autostart");
        Some(dir.join("atlas-native.desktop"))
    }

    pub fn enabled() -> bool {
        file().is_some_and(|f| f.is_file())
    }

    pub fn set(on: bool) -> Result<(), String> {
        let f = file().ok_or("No home folder to keep the start-up setting in")?;
        if !on {
            return match std::fs::remove_file(&f) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(format!("Couldn't remove the start-up file ({e})")),
            };
        }
        let exe = std::env::current_exe().map_err(|e| format!("Couldn't find Atlas's own file ({e})"))?;
        if let Some(dir) = f.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("Couldn't create {} ({e})", dir.display()))?;
        }
        // the desktop entry spec: the path is quoted, and quotes inside it escaped
        let exe = exe.display().to_string().replace('\\', "\\\\").replace('"', "\\\"");
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Atlas\nComment=Atlas, quietly in the tray\nExec=\"{exe}\" --hidden\n\
             Terminal=false\nX-GNOME-Autostart-enabled=true\n"
        );
        std::fs::write(&f, entry).map_err(|e| format!("Couldn't write {} ({e})", f.display()))
    }
}
