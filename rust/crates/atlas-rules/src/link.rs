//! Device Link rules with no platform in them: which messages are ours, where a remote tap lands, and what a remote
//! input may do here.
//!
//! From `desktop/renderer/linkcore.js` and `LinkCore.kt` (cases: `tools/link-fixtures.json`, `inputs`; the link
//! crypto in the same file is phase 2, `atlas-sync`).

use crate::js::{self, js_re};
use serde_json::{Value, json};

/// The message format version.
pub const VERSION: i64 = 1;
/// Base64 characters of a file per message (the relay takes up to 1.5 MB).
pub const PIECE: usize = 600_000;
/// The largest file sent over the link, in bytes.
pub const MAX_FILE: usize = 10 * 1024 * 1024;
/// A device counts as online when it checked in within this long.
pub const ONLINE_MS: i64 = 75_000;
/// A remote-screen session ends when the viewer hasn't been heard from for this long.
pub const SESSION_IDLE_MS: i64 = 20_000;
const ACTS: [&str; 10] = [
    "back",
    "home",
    "recents",
    "notifications",
    "lock",
    "volume_up",
    "volume_down",
    "mute",
    "show_desktop",
    "task_manager",
];

/// A point given as fractions of the frame (0–1) in real screen pixels, clamped inside the screen (an unreadable
/// fraction is the middle).
pub fn to_screen(fx: f64, fy: f64, real_w: i64, real_h: i64) -> (i64, i64) {
    let cl = |v: f64| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 };
    let x = (js::round(cl(fx) * real_w as f64) as i64).min(real_w - 1);
    let y = (js::round(cl(fy) * real_h as f64) as i64).min(real_h - 1);
    (x, y)
}

/// Where a touch at (px, py) inside a picture drawn at (draw_w × draw_h) lands, as fractions; `None` when outside.
pub fn to_fraction(px: f64, py: f64, draw_w: f64, draw_h: f64) -> Option<(f64, f64)> {
    if !(draw_w > 0.0 && draw_h > 0.0) || px < 0.0 || py < 0.0 || px > draw_w || py > draw_h {
        return None;
    }
    Some((px / draw_w, py / draw_h))
}

/// Base64 text split into pieces for `file` messages.
pub fn pieces(b64: &str, size: usize) -> Vec<&str> {
    if b64.is_empty() || size == 0 {
        return vec![""];
    }
    b64.as_bytes().chunks(size).map(|c| std::str::from_utf8(c).unwrap_or("")).collect()
}

/// Whether a decrypted message is one of ours for device `me` (right version, has a kind and an id, addressed here).
pub fn accept(msg: &Value, me: &str) -> bool {
    if !msg.is_object()
        || !js::strict_eq(msg.get("v"), Some(&json!(VERSION)))
        || !msg.get("k").is_some_and(Value::is_string)
        || !js::truthy(msg.get("id"))
    {
        return false;
    }
    let to = msg.get("to");
    !js::truthy(to) || matches!(to.and_then(Value::as_str), Some(t) if t == "*" || t == me)
}

/// Whether a remote-screen session is still alive at `t`.
pub fn session_alive(last_keep: Option<i64>, t: i64) -> bool {
    last_keep.is_some_and(|k| t - k < SESSION_IDLE_MS)
}

js_re!(KEY, r"^[a-z0-9+]+$");

/// What a remote input turns into on this screen (pixels); `None` when it's malformed or not allowed.
pub fn input_plan(inp: &Value, real_w: i64, real_h: i64) -> Option<Value> {
    let t = inp.get("t")?.as_str()?;
    let n = |k: &str| js::to_num(inp.get(k));
    let p = |x: f64, y: f64| to_screen(x, y, real_w, real_h);
    match t {
        "tap" | "long" | "double" | "right" => {
            let (x, y) = p(n("x"), n("y"));
            Some(json!({ "t": t, "x": x, "y": y }))
        }
        "drag" => {
            let (x, y) = p(n("x"), n("y"));
            let (x2, y2) = p(n("x2"), n("y2"));
            Some(json!({ "t": "drag", "x": x, "y": y, "x2": x2, "y2": y2 }))
        }
        "scroll" => {
            let or_half = |k: &str| if inp.get(k).is_none_or(Value::is_null) { 0.5 } else { n(k) };
            let (x, y) = p(or_half("x"), or_half("y"));
            let dy = js::round(js::num_or0(inp.get("dy"))).clamp(-20.0, 20.0) as i64;
            if dy == 0 { None } else { Some(json!({ "t": "scroll", "x": x, "y": y, "dy": dy })) }
        }
        "text" => {
            let s = js::take(&js::str_unless_null(inp.get("text")), 2000).to_owned();
            if s.is_empty() { None } else { Some(json!({ "t": "text", "text": s })) }
        }
        "key" => {
            let k = js::take(&js::lower(&js::str_or_empty(inp.get("key"))), 40).to_owned();
            if js::test(&KEY, &k) { Some(json!({ "t": "key", "key": k })) } else { None }
        }
        "act" => {
            let a = js::str_or_empty(inp.get("act"));
            if ACTS.contains(&a.as_str()) { Some(json!({ "t": "act", "act": a })) } else { None }
        }
        _ => None,
    }
}
