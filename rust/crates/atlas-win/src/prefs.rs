//! # The window's own preferences
//!
//! HUD or classic, the colour theme, day or night, less motion: small choices about how this PC shows Atlas, kept
//! in `prefs.json` in the settings folder ([`crate::system::config_dir`]). Wave 2 moves them into `atlas-core`'s
//! store with the rest of the settings; until then this file is the whole story, and a missing or unreadable file
//! simply means the defaults (nothing here is worth losing a start over).

use serde_json::{Value, json};

use crate::platform::system;

/// How this PC shows Atlas.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // switches on the Me page
pub struct Prefs {
    /// HUD mode (the Electron app's default on the PC) or the classic window.
    pub hud: bool,
    /// The colour theme's id.
    pub palette: String,
    /// The day look.
    pub light: bool,
    /// Less motion: the orb and the core hold still.
    pub reduce_motion: bool,
    /// Draw on the processor even with a graphics chip (from the next start; `crate::renderer`).
    pub on_processor: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { hud: true, palette: crate::theme::default_id(), light: false, reduce_motion: false, on_processor: false }
    }
}

impl Prefs {
    /// Reads the file, or the defaults.
    #[must_use]
    pub fn load() -> Self {
        let mut p = Self::default();
        let Some(v) = system::config_dir()
            .and_then(|d| std::fs::read_to_string(d.join("prefs.json")).ok())
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        else {
            return p;
        };
        if let Some(b) = v.get("hud").and_then(Value::as_bool) {
            p.hud = b;
        }
        if let Some(s) = v.get("palette").and_then(Value::as_str) {
            s.clone_into(&mut p.palette);
        }
        if let Some(b) = v.get("light").and_then(Value::as_bool) {
            p.light = b;
        }
        if let Some(b) = v.get("reduceMotion").and_then(Value::as_bool) {
            p.reduce_motion = b;
        }
        if let Some(b) = v.get("onProcessor").and_then(Value::as_bool) {
            p.on_processor = b;
        }
        p
    }

    /// Writes the file (a temporary file first, then renamed over the old one, so a crash mid-write leaves the
    /// previous settings whole). Failing to save is not worth bothering you about: the choice holds until you quit.
    pub fn save(&self) {
        let Some(dir) = system::config_dir() else { return };
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let v = json!({ "hud": self.hud, "palette": self.palette, "light": self.light, "reduceMotion": self.reduce_motion, "onProcessor": self.on_processor });
        let tmp = dir.join("prefs.json.tmp");
        if std::fs::write(&tmp, v.to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join("prefs.json"));
        }
    }
}
