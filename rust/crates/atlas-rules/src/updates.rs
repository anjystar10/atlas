//! Atlas knows itself: its version, what changed in each update, whether a newer release is out.
//!
//! From `desktop/renderer/updates.js` and `core/Updates.kt` (cases: `tools/updates-fixtures.json` with
//! `tools/updates-changelog-fixture.json`). `CHANGELOG.json` (repo root, bundled into both apps) is the one source;
//! `latest.json` (published by CI on every release) says what the newest release is. Installing always needs the
//! user's own tap.

use crate::js::{self, js_re};
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::fmt::Write as _;

/// Days the "Recent updates" note stays in the brief.
pub const RECENT_DAYS: f64 = 5.0;
/// How often the background check runs at most.
pub const CHECK_EVERY_MS: f64 = 12.0 * 3_600_000.0;
/// The longest the brief's self part may be, in UTF-16 units.
pub const BRIEF_MAX: usize = 700;

js_re!(VERSION, r"^\s*v?(\d+)(?:\.(\d+))?(?:\.(\d+))?");

/// "0.10.2" → [0, 10, 2]; anything else → `None`. A "-beta" style suffix is ignored.
pub fn parse_version(v: &str) -> Option<[f64; 3]> {
    let m = js::exec(&VERSION, v)?;
    let n = |i: usize| m[i].map_or(0.0, js::str_to_num);
    Some([n(1), n(2), n(3)])
}

fn version_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        v => js::to_str(v),
    }
}

/// -1, 0 or 1; an unreadable version is older than any readable one.
pub fn compare_versions(a: &str, b: &str) -> i32 {
    match (parse_version(a), parse_version(b)) {
        (Some(x), Some(y)) => {
            for i in 0..3 {
                if x[i] != y[i] {
                    return if x[i] < y[i] { -1 } else { 1 };
                }
            }
            0
        }
        (Some(_), None) => 1,
        (None, Some(_)) => -1,
        (None, None) => 0,
    }
}

/// One version in the changelog.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// "0.11.0".
    pub version: String,
    /// Android's versionCode.
    pub version_code: f64,
    /// Release date, or "".
    pub date: String,
    /// False while it's only on a branch.
    pub released: bool,
    /// For the user.
    pub notes: Vec<String>,
    /// For Atlas itself.
    pub abilities: Vec<String>,
}

fn strings(v: Option<&Value>) -> Vec<String> {
    js::arr(v).iter().map(|x| js::to_str(Some(x))).filter(|s| !s.is_empty()).collect()
}

/// The changelog's versions, newest first, each cleaned up (the parsed JSON or its text).
pub fn parse_changelog(src: &Value) -> Vec<Entry> {
    let parsed;
    let o = match src {
        Value::String(t) => match serde_json::from_str::<Value>(t) {
            Ok(v) => {
                parsed = v;
                &parsed
            }
            Err(_) => return vec![],
        },
        v => v,
    };
    let list = match o {
        Value::Array(a) => a.as_slice(),
        _ => js::arr(o.get("versions")),
    };
    let mut out: Vec<Entry> = list
        .iter()
        .filter(|e| js::truthy(Some(e)) && parse_version(&version_text(e.get("version"))).is_some())
        .map(|e| {
            let code = js::to_num(e.get("versionCode"));
            Entry {
                version: js::trim(&js::to_str(e.get("version"))).to_owned(),
                version_code: if code.is_finite() { code } else { 0.0 },
                date: js::str_or_empty(e.get("date")),
                released: e.get("released") != Some(&Value::Bool(false)),
                notes: strings(e.get("notes")),
                abilities: strings(e.get("abilities")),
            }
        })
        .collect();
    out.sort_by(|a, b| match compare_versions(&b.version, &a.version) {
        -1 => Ordering::Less,
        1 => Ordering::Greater,
        _ => Ordering::Equal,
    });
    out
}

/// The entry for `version`, if any.
pub fn entry_for<'a>(cl: &'a [Entry], version: &str) -> Option<&'a Entry> {
    cl.iter().find(|e| compare_versions(&e.version, version) == 0)
}

/// The entries after `from` up to and including `to`, newest first (`from` none: just `to`'s own entry).
pub fn between<'a>(cl: &'a [Entry], from: Option<&str>, to: &str) -> Vec<&'a Entry> {
    match from.filter(|f| !f.is_empty()) {
        None => entry_for(cl, to).into_iter().collect(),
        Some(f) => {
            cl.iter().filter(|e| compare_versions(&e.version, f) > 0 && compare_versions(&e.version, to) <= 0).collect()
        }
    }
}

/// What to do at launch: (kind: fresh, same, updated or downgraded; from). `last`: the version this device last
/// ran; `had_data`: Atlas was already in use here, so a missing `last` means an update from before this feature.
pub fn launch_state(last: Option<&str>, current: &str, had_data: bool) -> (&'static str, Option<String>) {
    let Some(last) = last.filter(|l| !l.is_empty()) else {
        return (if had_data { "updated" } else { "fresh" }, None);
    };
    let kind = match compare_versions(current, last) {
        0 => "same",
        c if c > 0 => "updated",
        _ => "downgraded",
    };
    (kind, Some(last.to_owned()))
}

/// The one chat message after an update, in Atlas's voice (`where_`: "on your phone").
pub fn updated_message(cl: &[Entry], from: Option<&str>, to: &str, where_: &str) -> String {
    let notes: Vec<&String> = between(cl, from, to).iter().flat_map(|e| &e.notes).collect();
    let mut head = format!("I've been updated to {to}");
    if !where_.is_empty() {
        head.push(' ');
        head.push_str(where_);
    }
    if let Some(f) = from.filter(|f| !f.is_empty()) {
        let _ = write!(head, " (from {f})");
    }
    head.push('.');
    if notes.is_empty() {
        return head;
    }
    let shown: Vec<String> = notes.iter().take(5).map(|n| format!("- {n}")).collect();
    let more = if notes.len() > 5 {
        format!("\n- …and {} more (ask me what's new)", notes.len() - 5)
    } else {
        String::new()
    };
    format!("{head} New:\n{}{more}", shown.join("\n"))
}

/// "You are Atlas 0.11.0 on the phone." Always in the system context.
pub fn identity_line(version: &str, device: &str) -> String {
    format!("You are Atlas {} on {device}.", if version.is_empty() { "(unknown version)" } else { version })
}

/// latest.json from CI, cleaned; `None` when it isn't usable (no readable version, no https URL).
pub fn parse_latest(src: &Value) -> Option<Value> {
    let parsed;
    let o = match src {
        Value::String(t) => {
            parsed = serde_json::from_str::<Value>(t).ok()?;
            &parsed
        }
        v => v,
    };
    if !js::truthy(Some(o)) || parse_version(&version_text(o.get("version"))).is_none() {
        return None;
    }
    let url = o.get("url")?.as_str()?;
    if !url.starts_with("https://") {
        return None;
    }
    let sha = js::lower(&js::str_or_empty(o.get("sha256")));
    let sha_ok = sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit());
    let code = js::to_num(o.get("versionCode"));
    Some(json!({
        "version": js::trim(&js::to_str(o.get("version"))),
        "versionCode": js::num(if code.is_finite() { code } else { 0.0 }),
        "url": url,
        "sha256": if sha_ok { sha } else { String::new() },
        "size": js::num(js::num_or0(o.get("size"))),
        "notes": strings(o.get("notes")),
        "builtFrom": js::str_or_empty(o.get("builtFrom")),
    }))
}

/// Is `latest` newer than what's installed? versionCode decides when both have one (the phone); else the version.
pub fn is_newer(latest: &Value, installed: &Value) -> bool {
    if !js::truthy(Some(latest)) || !js::truthy(Some(installed)) {
        return false;
    }
    let (lc, ic) = (js::to_num(latest.get("versionCode")), js::to_num(installed.get("versionCode")));
    if lc > 0.0 && ic > 0.0 && lc != ic {
        return lc > ic;
    }
    compare_versions(&version_text(latest.get("version")), &version_text(installed.get("version"))) > 0
}

/// Time for a background check? (Not more than every [`CHECK_EVERY_MS`]; a clock that went backwards counts as due.)
pub fn check_due(last_check: f64, now: f64) -> bool {
    last_check == 0.0 || last_check.is_nan() || now - last_check >= CHECK_EVERY_MS || now < last_check
}

/// Should the user hear about `latest` now? Once per version.
pub fn should_announce(latest: &Value, installed: &Value, announced_version: Option<&str>) -> bool {
    is_newer(latest, installed) && announced_version != latest.get("version").and_then(Value::as_str)
}

/// The one chat line when an update is out.
pub fn available_message(latest: &Value, installed: &Value, where_: &str) -> String {
    let notes = strings(latest.get("notes"));
    let notes: Vec<&String> = notes.iter().take(3).collect();
    let mut s = format!("Atlas {} is out", js::to_str(latest.get("version")));
    if !where_.is_empty() {
        let _ = write!(s, " for {where_}");
    }
    let _ = write!(s, " (you have {}).", js::to_str(installed.get("version")));
    if !notes.is_empty() {
        let _ = write!(s, " New: {}.", notes.iter().map(|n| n.as_str()).collect::<Vec<_>>().join("; "));
    }
    s.push_str(" Say \"update Atlas\" when you want it.");
    s
}

fn who(o: &Value, long: bool) -> String {
    match o.get("platform").and_then(Value::as_str) {
        Some("android") => (if long { "phone" } else { "Phone" }).into(),
        Some("windows") => "PC".into(),
        _ if js::truthy(o.get("name")) => js::to_str(o.get("name")),
        _ => (if long { "other device" } else { "Other device" }).into(),
    }
}

/// The brief's lines about Atlas itself: recent updates (for [`RECENT_DAYS`] after one), the other device's
/// version, an available update. `s`: `{version, versionCode, device, updatedAt, from, now, others, latest}`.
pub fn brief_lines(cl: &[Entry], s: &Value, now_fallback: f64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let now = if js::truthy(s.get("now")) { js::to_num(s.get("now")) } else { now_fallback };
    let version = js::to_str(s.get("version"));
    let updated_at = js::num_or0(s.get("updatedAt"));
    let from = s.get("from").and_then(Value::as_str).filter(|f| !f.is_empty());
    if updated_at != 0.0 && now - updated_at < RECENT_DAYS * 86_400_000.0 {
        let abil: Vec<&String> = between(cl, from, &version).iter().flat_map(|e| &e.abilities).collect();
        let days = ((now - updated_at) / 86_400_000.0).floor();
        let when = if days <= 0.0 {
            "today".to_owned()
        } else if days == 1.0 {
            "yesterday".to_owned()
        } else {
            format!("{} days ago", js::num_str(days))
        };
        let from_s = from.map(|f| format!(" from {f}")).unwrap_or_default();
        out.push(format!(
            "Updated to {version}{from_s} {when}. New since then (use these; about_atlas has the full list):"
        ));
        for a in abil.iter().take(4) {
            out.push(format!("  {}", js::take(a, 160)));
        }
    }
    for o in js::arr(s.get("others")) {
        if !js::truthy(o.get("app")) {
            continue;
        }
        let app = js::to_str(o.get("app"));
        let c = compare_versions(&app, &version);
        if c != 0 {
            let rel = if c < 0 { "older than this one: tell the user if it matters" } else { "newer than this one" };
            out.push(format!("The {} runs Atlas {app} ({rel}).", who(o, true)));
        }
    }
    if let Some(latest) = s.get("latest").filter(|l| js::truthy(Some(l))) {
        let installed = json!({ "version": s.get("version"), "versionCode": s.get("versionCode") });
        if is_newer(latest, &installed) {
            out.push(format!(
                "Update available: Atlas {} (this is {version}). Mention it once if it fits; update_atlas when the user says to.",
                js::to_str(latest.get("version"))
            ));
        }
    }
    let mut text = out.join("\n");
    if js::len(&text) > BRIEF_MAX {
        let head = js::take(&text, BRIEF_MAX - 1);
        let cut = match head.rfind('\n') {
            Some(i) if i > 0 => &text[..i],
            _ => js::take(&text, BRIEF_MAX - 2),
        };
        text = format!("{cut}\n…");
    }
    if text.is_empty() { vec![] } else { text.split('\n').map(str::to_owned).collect() }
}
