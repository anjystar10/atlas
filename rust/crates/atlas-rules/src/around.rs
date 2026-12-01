//! What's around Atlas right now, and the awareness brief's own rules.
//!
//! From `desktop/renderer/around.js` and `core/Around.kt` (cases: `tools/around-fixtures.json`): one short line in
//! front of every turn (time, battery, network, sound mode, what's in front…), the few things worth saying out loud,
//! each mentioned once, and everything for the `whats_around` tool. Plus the pure parts of `aware.js` /
//! `Situation` (`pick`, `cap`): which waiting approval a plain "yes" answers, and the brief's length cap.
//!
//! Facts only come from what the device already lets Atlas see; the app gathers them and passes them in.

use crate::js;
use serde_json::Value;

/// The longest the "Around you" section may be.
pub const SECTION_MAX: usize = 450;

fn has(v: Option<&Value>) -> bool {
    !matches!(v, None | Some(Value::Null)) && v.and_then(Value::as_str) != Some("")
}

fn pct(v: Option<&Value>) -> f64 {
    js::round(js::to_num(v))
}

fn net(v: Option<&Value>) -> String {
    match v.and_then(Value::as_str) {
        Some("wifi") => "Wi-Fi".into(),
        Some("mobile") => "mobile data".into(),
        Some("ethernet") => "Ethernet".into(),
        Some("none") => "offline".into(),
        _ => js::to_str(v),
    }
}

/// `f`: `{time, zone, battery, charging, network, dnd, ringer, audio, foreground, notifications, cpu, ram, gpu, thermal}`.
pub fn now_line(f: &Value) -> String {
    let g = |k: &str| f.get(k);
    let s = |k: &str| js::to_str(g(k));
    let mut p: Vec<String> = Vec::new();
    if has(g("time")) {
        p.push(format!("{}{}", s("time"), if has(g("zone")) { format!(" ({})", s("zone")) } else { String::new() }));
    }
    if has(g("battery")) {
        p.push(format!(
            "battery {}%{}",
            js::num_str(pct(g("battery"))),
            if g("charging") == Some(&Value::Bool(true)) { " charging" } else { "" }
        ));
    }
    if has(g("network")) {
        p.push(net(g("network")));
    }
    if g("dnd") == Some(&Value::Bool(true)) {
        p.push("Do Not Disturb".into());
    } else if matches!(g("ringer").and_then(Value::as_str), Some("silent" | "vibrate")) {
        p.push(s("ringer"));
    }
    match g("audio").and_then(Value::as_str) {
        Some("bluetooth") => p.push("Bluetooth audio".into()),
        Some("headphones") => p.push("headphones".into()),
        _ => {}
    }
    if has(g("foreground")) {
        p.push(format!("in {}", js::take(&s("foreground"), 40)));
    }
    if js::to_num(g("notifications")) > 0.0 {
        let n = pct(g("notifications"));
        p.push(format!("{} notification{}", js::num_str(n), if n == 1.0 { "" } else { "s" }));
    }
    let mut load = Vec::new();
    for (k, label) in [("cpu", "CPU"), ("ram", "RAM"), ("gpu", "GPU")] {
        if js::to_num(g(k)) >= 70.0 {
            load.push(format!("{label} {}%", js::num_str(pct(g(k)))));
        }
    }
    if !load.is_empty() {
        p.push(load.join(", "));
    }
    if js::truthy(g("thermal"))
        && !matches!(g("thermal").and_then(Value::as_str), Some("cool" | "unknown" | "slightly warm"))
    {
        p.push(s("thermal"));
    }
    p.join(" · ")
}

/// One thing worth saying out loud, with a key so it's mentioned once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alert {
    /// battery-low, offline, storage, thermal or load.
    pub key: String,
    /// What to say.
    pub text: String,
}

/// The alerts (`c`: `{botsRunning, tradingRunning}`).
pub fn alerts(f: &Value, c: &Value) -> Vec<Alert> {
    let g = |k: &str| f.get(k);
    let mut out = Vec::new();
    let bots = js::num_or0(c.get("botsRunning"));
    let trading = js::truthy(c.get("tradingRunning"));
    let running = if trading {
        "the trading bot is".to_owned()
    } else if bots == 1.0 {
        "a bot is".to_owned()
    } else {
        format!("{} bots are", js::num_str(bots))
    };
    if has(g("battery")) && g("charging") == Some(&Value::Bool(false)) {
        let b = pct(g("battery"));
        let bs = js::num_str(b);
        if b <= 15.0 && (bots > 0.0 || trading) {
            out.push(Alert {
                key: "battery-low".into(),
                text: format!(
                    "Battery at {bs}% and not charging while {running} running: it stops if the device dies."
                ),
            });
        } else if b <= 10.0 {
            out.push(Alert { key: "battery-low".into(), text: format!("Battery at {bs}% and not charging.") });
        }
    }
    if g("network").and_then(Value::as_str) == Some("none") {
        let text = if bots > 0.0 || trading {
            format!("No internet: {running} running but can't reach anything until it's back.")
        } else {
            "No internet right now: only the offline brain works.".into()
        };
        out.push(Alert { key: "offline".into(), text });
    }
    if has(g("storageFreeGb")) && js::to_num(g("storageFreeGb")) < 1.0 {
        out.push(Alert {
            key: "storage".into(),
            text: format!(
                "Storage almost full: {} GB free, so downloads and recordings may fail.",
                js::to_fixed(js::to_num(g("storageFreeGb")), 1)
            ),
        });
    }
    if matches!(g("thermal").and_then(Value::as_str), Some("hot" | "very hot" | "dangerously hot")) {
        out.push(Alert {
            key: "thermal".into(),
            text: format!("The device is {}: heavy work is held back.", js::to_str(g("thermal"))),
        });
    }
    if js::to_num(g("cpu")) >= 90.0 || js::to_num(g("ram")) >= 90.0 {
        let p0 = |k: &str| js::num_str(js::round(if js::truthy(g(k)) { js::to_num(g(k)) } else { 0.0 }));
        out.push(Alert {
            key: "load".into(),
            text: format!("The PC is under heavy load (CPU {}%, RAM {}%).", p0("cpu"), p0("ram")),
        });
    }
    out
}

/// Marks alerts not mentioned yet (`seen`: keys already told). Returns the lines and the new seen list: only keys
/// still true stay, so an alert that clears and comes back is new again.
pub fn mark_new(list: &[Alert], seen: &[String]) -> (Vec<String>, Vec<String>) {
    let lines = list
        .iter()
        .map(|a| {
            if seen.contains(&a.key) {
                a.text.clone()
            } else {
                format!("{} (NEW: mention it briefly if it matters)", a.text)
            }
        })
        .collect();
    (lines, list.iter().map(|a| a.key.clone()).collect())
}

/// The brief's "Around you" part: the now line and the alerts, kept under [`SECTION_MAX`].
pub fn section(f: &Value, c: &Value, seen: &[String]) -> (Vec<String>, Vec<String>) {
    let n = now_line(f);
    let (alert_lines, seen) = mark_new(&alerts(f, c), seen);
    let mut lines = Vec::new();
    if !n.is_empty() {
        lines.push(format!("Now: {n}"));
    }
    lines.extend(alert_lines);
    let mut kept = Vec::new();
    let mut len = 0;
    for l in lines {
        let n = js::len(&l);
        if len + n + 1 > SECTION_MAX {
            break;
        }
        len += n + 1;
        kept.push(l);
    }
    (kept, seen)
}

/// Everything known, for the `whats_around` tool.
pub fn detail(f: &Value) -> String {
    let g = |k: &str| f.get(k);
    let s = |k: &str| js::to_str(g(k));
    let fixed = |k: &str, d: usize| js::to_fixed(js::to_num(g(k)), d);
    let mut l: Vec<String> = Vec::new();
    let mut row = |label: &str, v: String| {
        if !v.is_empty() {
            l.push(format!("{label}: {v}"));
        }
    };
    row(
        "Time",
        if has(g("time")) {
            format!("{}{}", s("time"), if has(g("zone")) { format!(" ({})", s("zone")) } else { String::new() })
        } else {
            String::new()
        },
    );
    let charging = match g("charging") {
        Some(Value::Bool(true)) => ", charging",
        Some(Value::Bool(false)) => ", not charging",
        _ => "",
    };
    row(
        "Battery",
        if has(g("battery")) { format!("{}%{charging}", js::num_str(pct(g("battery")))) } else { String::new() },
    );
    let metered = if g("metered") == Some(&Value::Bool(true)) { " (metered)" } else { "" };
    row("Network", if has(g("network")) { format!("{}{metered}", net(g("network"))) } else { String::new() });
    let ringer = if has(g("ringer")) { format!(", ringer {}", s("ringer")) } else { String::new() };
    row(
        "Sound",
        if g("dnd") == Some(&Value::Bool(true)) {
            format!("Do Not Disturb on{ringer}")
        } else if has(g("ringer")) {
            format!("ringer {}", s("ringer"))
        } else {
            String::new()
        },
    );
    row(
        "Audio out",
        match g("audio").and_then(Value::as_str) {
            Some("bluetooth") => "Bluetooth".into(),
            Some("headphones") => "headphones".into(),
            Some("speaker") => "speaker".into(),
            _ => String::new(),
        },
    );
    row(
        "Screen",
        match g("screenOn") {
            Some(Value::Bool(true)) => "on".into(),
            Some(Value::Bool(false)) => "off".into(),
            _ => String::new(),
        },
    );
    let raw = |k: &str| if has(g(k)) { s(k) } else { String::new() };
    row("In front", raw("foreground"));
    row("Active window", raw("activeWindow"));
    let apps = js::arr(g("notifApps"));
    let notif = if js::to_num(g("notifications")) > 0.0 {
        let names = if apps.is_empty() {
            String::new()
        } else {
            format!(" ({})", apps.iter().take(6).map(|x| js::to_str(Some(x))).collect::<Vec<_>>().join(", "))
        };
        format!("{}{names}", js::num_str(pct(g("notifications"))))
    } else if js::strict_eq(g("notifications"), Some(&Value::from(0))) {
        "none".into()
    } else {
        String::new()
    };
    row("Notifications", notif);
    row("Next alarm", raw("nextAlarm"));
    let events = match g("nextEvents") {
        Some(Value::Array(a)) => a.iter().take(3).map(|x| js::to_str(Some(x))).collect::<Vec<_>>().join("; "),
        _ => raw("nextEvents"),
    };
    row("Next events", events);
    row("Approximate location", raw("location"));
    row(
        "Storage free",
        if has(g("storageFreeGb")) { format!("{} GB", fixed("storageFreeGb", 1)) } else { String::new() },
    );
    row("Temperature", raw("thermal"));
    row("CPU", if has(g("cpu")) { format!("{}%", js::num_str(pct(g("cpu")))) } else { String::new() });
    let total = if has(g("ramTotalGb")) { format!(" of {} GB", fixed("ramTotalGb", 0)) } else { String::new() };
    row("Memory", if has(g("ram")) { format!("{}% used{total}", js::num_str(pct(g("ram")))) } else { String::new() });
    let gpu_name = if has(g("gpuName")) { format!(" ({})", s("gpuName")) } else { String::new() };
    row("GPU", if has(g("gpu")) { format!("{}%{gpu_name}", js::num_str(pct(g("gpu")))) } else { String::new() });
    row("Jobs running", raw("jobs"));
    row("Other device", raw("other"));
    if l.is_empty() { "Nothing known about the surroundings right now.".into() } else { l.join("\n") }
}

/// Which waiting approval a reply answers (`refs`: the waiting approvals' refs, like "bot:4f2a…"). A ref picks
/// exactly, or by the start of its id (at least 4 characters); with no ref, a plain yes answers the only one waiting.
pub fn pick(refs: &[String], r: Option<&str>) -> Option<usize> {
    let r = js::trim(r.unwrap_or(""));
    if r.is_empty() {
        return if refs.len() == 1 { Some(0) } else { None };
    }
    let id = if r.contains(':') { r.split(':').nth(1).unwrap_or("") } else { r };
    refs.iter().position(|p| p == r).or_else(|| {
        if js::len(id) >= 4 {
            refs.iter().position(|p| p.split(':').nth(1).is_some_and(|x| x.starts_with(id)))
        } else {
            None
        }
    })
}

/// The brief cut at a line end under `max` UTF-16 units, with "…" to show it was cut.
pub fn cap(s: &str, max: usize) -> String {
    if js::len(s) <= max {
        return s.to_owned();
    }
    let head = js::take(s, max.saturating_sub(1));
    let cut = head
        .rfind('\n')
        .filter(|&i| js::len(&s[..i]) * 2 > max)
        .unwrap_or_else(|| js::take(s, max.saturating_sub(2)).len());
    format!("{}\n…", &s[..cut])
}
