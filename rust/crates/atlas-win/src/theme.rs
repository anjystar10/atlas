//! # The colour themes
//!
//! The four themes (Midnight & Gold, Graphite & Cyan, Forest & Coral, Indigo), each in a night and a day version,
//! come from `tools/themes.json`: the same file the phone's `Design.kt` and the Electron app's `style.css` are
//! generated from, so the native app can't drift from them. It's compiled into the binary and read once.
//!
//! This module only parses and looks up; `app.rs` copies a palette into the UI's `Theme` global.

use serde_json::Value;

/// The theme file, as the other two apps use it.
const THEMES_JSON: &str = include_str!("../../../../tools/themes.json");

/// An sRGB colour, 8 bits per channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// One look (night or day) of one theme: every colour `ui/theme.slint` takes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(missing_docs)] // the names are the theme file's keys, documented there
pub struct Colors {
    pub bg: Rgb,
    pub surface: Rgb,
    pub surface2: Rgb,
    pub line: Rgb,
    pub fg: Rgb,
    pub muted: Rgb,
    pub faint: Rgb,
    pub accent: Rgb,
    pub accent_ink: Rgb,
    pub blue: Rgb,
    pub warm: Rgb,
    pub done: Rgb,
    pub danger: Rgb,
    pub primary_top: Rgb,
    pub primary_bottom: Rgb,
    pub on_primary: Rgb,
    pub nav: Rgb,
    pub aurora1: Rgb,
    pub aurora2: Rgb,
}

/// A theme: its id, its name for people, and its two looks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    /// "midnight", "graphite"…
    pub id: String,
    /// "Midnight & Gold"…
    pub name: String,
    /// The night look.
    pub dark: Colors,
    /// The day look.
    pub light: Colors,
}

impl Palette {
    /// The look for night (`dark`) or day.
    #[must_use]
    pub fn colors(&self, dark: bool) -> &Colors {
        if dark { &self.dark } else { &self.light }
    }
}

/// "#RRGGBB" (the theme file's colours) or "r,g,b" (its aurora lights).
#[allow(clippy::many_single_char_names)]
fn parse_color(s: &str) -> Option<Rgb> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() != 6 {
            return None;
        }
        let v = u32::from_str_radix(hex, 16).ok()?;
        let [_, r, g, b] = v.to_be_bytes();
        return Some(Rgb(r, g, b));
    }
    let mut parts = s.split(',').map(|p| p.trim().parse::<u8>());
    let (r, g, b) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
    if parts.next().is_some() {
        return None;
    }
    Some(Rgb(r, g, b))
}

fn parse_colors(v: &Value) -> Option<Colors> {
    let c = |k: &str| v.get(k).and_then(Value::as_str).and_then(parse_color);
    Some(Colors {
        bg: c("bg")?,
        surface: c("surface")?,
        surface2: c("surface2")?,
        line: c("line")?,
        fg: c("fg")?,
        muted: c("muted")?,
        faint: c("faint")?,
        accent: c("accent")?,
        accent_ink: c("accentInk")?,
        blue: c("blue")?,
        warm: c("warm")?,
        done: c("done")?,
        danger: c("danger")?,
        primary_top: c("primaryTop")?,
        primary_bottom: c("primaryBottom")?,
        on_primary: c("onPrimary")?,
        nav: c("nav")?,
        aurora1: c("aurora1")?,
        aurora2: c("aurora2")?,
    })
}

/// Every theme in the file, in its order. A theme with a missing or malformed colour is left out (the file is
/// checked by the tests below, so that can only happen to a hand-edited copy).
#[must_use]
pub fn palettes() -> Vec<Palette> {
    let Ok(root) = serde_json::from_str::<Value>(THEMES_JSON) else {
        return Vec::new();
    };
    root.get("themes")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|t| {
                    Some(Palette {
                        id: t.get("id")?.as_str()?.to_owned(),
                        name: t.get("name")?.as_str()?.to_owned(),
                        dark: parse_colors(t.get("dark")?)?,
                        light: parse_colors(t.get("light")?)?,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The theme a fresh install starts with (the file's `default`).
#[must_use]
pub fn default_id() -> String {
    serde_json::from_str::<Value>(THEMES_JSON)
        .ok()
        .and_then(|v| v.get("default").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_else(|| "midnight".to_owned())
}

/// The theme with this id, or the default one if there's no such theme.
#[must_use]
pub fn find(id: &str) -> Option<Palette> {
    let all = palettes();
    let default = default_id();
    all.iter().find(|p| p.id == id).or_else(|| all.iter().find(|p| p.id == default)).or_else(|| all.first()).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_in_the_file_parses() {
        let all = palettes();
        let raw: Value = serde_json::from_str(THEMES_JSON).unwrap_or(Value::Null);
        let count = raw.get("themes").and_then(Value::as_array).map_or(0, Vec::len);
        assert!(count >= 4, "the theme file has its four themes");
        assert_eq!(all.len(), count, "no theme was dropped for a bad colour");
    }

    #[test]
    fn indigo_is_the_default_since_0_12_5() {
        assert_eq!(default_id(), "indigo");
        assert_eq!(find("indigo").map(|p| p.id), Some("indigo".to_owned()));
    }

    #[test]
    fn midnight_matches_style_css() {
        let m = find("midnight").unwrap_or_else(|| palettes().remove(0));
        // style.css: --bg: #0A0D16; --accent: #E8B65A (night); --bg: #EEE8DB (day)
        assert_eq!(m.dark.bg, Rgb(0x0A, 0x0D, 0x16));
        assert_eq!(m.dark.accent, Rgb(0xE8, 0xB6, 0x5A));
        assert_eq!(m.light.bg, Rgb(0xEE, 0xE8, 0xDB));
        assert_eq!(m.dark.aurora2, Rgb(110, 139, 255));
    }

    #[test]
    fn an_unknown_theme_falls_back_to_the_default() {
        assert_eq!(find("no-such-theme").map(|p| p.id), Some(default_id()));
    }

    /// P7-R11: signs none of the embedded fonts has show as an empty box (seen on the laptop). They are drawn instead
    /// (`Arrow`, `Star` in widgets.slint) or written with one the fonts have.
    #[test]
    fn no_text_uses_a_sign_the_fonts_dont_have() {
        fn walk(dir: &std::path::Path, wrong: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, wrong);
                    continue;
                }
                if !p.extension().is_some_and(|x| x == "slint" || x == "rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&p).unwrap_or_default();
                let bad = |l: &&str| l.contains(['\u{25b8}', '\u{25be}', '\u{2605}', '\u{22ef}', '\u{2713}']);
                let code = text.lines().filter(|l| !l.trim_start().starts_with("//")).filter(bad);
                wrong.extend(code.map(|l| format!("{}: {}", p.display(), l.trim())));
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut wrong = Vec::new();
        walk(&root.join("ui"), &mut wrong);
        walk(&root.join("src"), &mut wrong);
        assert_eq!(wrong, Vec::<String>::new());
    }

    #[test]
    fn colours_parse_strictly() {
        assert_eq!(parse_color("#ff8000"), Some(Rgb(255, 128, 0)));
        assert_eq!(parse_color("1, 2,3"), Some(Rgb(1, 2, 3)));
        assert_eq!(parse_color("#fff"), None);
        assert_eq!(parse_color("1,2,3,4"), None);
        assert_eq!(parse_color("300,2,3"), None);
    }
}
