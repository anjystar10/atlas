//! Schedules in plain words: "every weekday at 8am", "every 2 hours", "every month on the 1st at 9am".
//!
//! From `desktop/renderer/botx.js` (`parseSchedule`, `describeSchedule`, `nextRun`) and the phone's
//! `BotExtras.Rules`. A schedule is stored as JSON: `{kind:'interval', everyMin}`, `{kind:'daily', time:'HH:MM',
//! days:[1..7]}` (Monday = 1; empty = every day) or `{kind:'monthly', day, time}`.
//!
//! Interval schedules run on a fixed grid of the epoch (not "N minutes after it was set"), so the phone and the
//! laptop agree on every slot and the cloud claim lets only one of them run it. Daily and monthly ones are wall-clock
//! times in the device's own time zone, with JavaScript's `Date` rules for clock changes: a time skipped by a change
//! moves forward by the gap, a time that happens twice is the earlier one.

use crate::js::{self, js_re};
use crate::when::Zone;
use serde_json::{Value, json};

/// The shortest interval a routine may have, in minutes.
pub const MIN_INTERVAL_MIN: i64 = 5;
const DAY_NAMES: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const DAY_SHORT: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const PARTS: [(&str, &str); 8] = [
    ("morning", "08:00"),
    ("noon", "12:00"),
    ("midday", "12:00"),
    ("afternoon", "14:00"),
    ("evening", "18:00"),
    ("night", "21:00"),
    ("tonight", "21:00"),
    ("midnight", "00:00"),
];

js_re!(T_HM, r"\b(?:at\s+)?(\d{1,2})[:.](\d{2})\s*(am|pm)?\b");
js_re!(T_H_AMPM, r"\b(?:at\s+)?(\d{1,2})()\s*(am|pm)\b");
js_re!(T_AT_H, r"\bat\s+(\d{1,2})()()\b");
js_re!(SEPARATORS, r"[,;]", "g");
js_re!(SPACES, r"\s+", "g");
js_re!(EVERY_N, r"\b(?:every|each)\s+(\d+)\s*(minutes?|mins?|hours?|hrs?)\b");
js_re!(HOURLY, r"\bhourly\b|\bevery hour\b|\beach hour\b");
js_re!(HALF_HOURLY, r"\bevery half[- ]hour\b|\bevery half an hour\b");
js_re!(MONTHLY, r"\b(every|each) month\b|\bmonthly\b");
js_re!(MONTH_DAY, r"\bon the (\d{1,2})(?:st|nd|rd|th)?\b|\b(\d{1,2})(?:st|nd|rd|th)\b");
js_re!(WEEKDAYS, r"\bweekdays?\b|\bwork ?days?\b");
js_re!(WEEKENDS, r"\bweekends?\b");
js_re!(EVERY_DAY, r"\b(every|each) (day|morning|evening|night|afternoon)\b|\bdaily\b|\bevery ?day\b");
js_re!(WEEKLY, r"\bweekly\b|\b(every|each) week\b");
js_re!(DAY_WORDS, r"\b(every|each|weekly|on|weekdays?|weekends?)\b");

fn pad(n: i64) -> String {
    js::pad2(n)
}

/// The time of day a schedule names ("at 7:30", "8pm", "at 9", "evening"), as "HH:MM".
fn time_in(t: &str) -> Option<String> {
    let m = js::exec(&T_HM, t).or_else(|| js::exec(&T_H_AMPM, t)).or_else(|| js::exec(&T_AT_H, t));
    if let Some(m) = m {
        let mut hh = js::to_num(Some(&json!(m[1].unwrap_or("")))) as i64;
        let mm = m[2].filter(|s| !s.is_empty()).map_or(0, |s| s.parse::<i64>().unwrap_or(0));
        let ampm = m.get(3).copied().flatten().unwrap_or("");
        if ampm == "pm" && hh < 12 {
            hh += 12;
        }
        if ampm == "am" && hh == 12 {
            hh = 0;
        }
        if hh > 23 || mm > 59 {
            return None;
        }
        return Some(format!("{}:{}", pad(hh), pad(mm)));
    }
    PARTS.iter().find(|(w, _)| js::test(&js::re(&format!(r"\b{w}\b"), ""), t)).map(|(_, v)| (*v).to_owned())
}

/// A schedule from words (`parseSchedule`): `Some(json)`; `Some({error})` when it is one but not allowed (too
/// often, too rare); `None` when it isn't a schedule. `now` and `zone` only matter for "weekly" (today's weekday).
pub fn parse(text: &str, now: i64, zone: &Zone) -> Option<Value> {
    let t0 = js::lower(text);
    let t1 = js::replace_all(&SEPARATORS, &t0, " ");
    let t = format!(" {} ", js::trim(&js::replace_all(&SPACES, &t1, " ")));
    if js::trim(&t).is_empty() {
        return None;
    }
    let m = js::exec(&EVERY_N, &t);
    if m.is_some() || js::test(&HOURLY, &t) || js::test(&HALF_HOURLY, &t) {
        let every = match &m {
            Some(m) => {
                let n: i64 = m[1].unwrap_or("0").parse().unwrap_or(i64::MAX / 120);
                n.saturating_mul(if m[2].unwrap_or("").starts_with('h') { 60 } else { 1 })
            }
            None if t.contains("half") => 30,
            None => 60,
        };
        if every < MIN_INTERVAL_MIN {
            return Some(json!({ "error": format!("Routines can run every {MIN_INTERVAL_MIN} minutes at most.") }));
        }
        if every > 7 * 24 * 60 {
            return Some(
                json!({ "error": "For something that rare, name the day instead (like \"every Monday at 9am\")." }),
            );
        }
        return Some(json!({ "kind": "interval", "everyMin": every }));
    }
    if js::test(&MONTHLY, &t) {
        let m = js::exec(&MONTH_DAY, &t);
        let day: i64 = m.as_ref().map_or(1, |m| m[1].or(m[2]).unwrap_or("0").parse().unwrap_or(0));
        if !(1..=31).contains(&day) {
            return None;
        }
        let rest = match &m {
            Some(m) => t.replacen(m[0].unwrap_or(""), " ", 1),
            None => t.clone(),
        };
        return Some(
            json!({ "kind": "monthly", "day": day, "time": time_in(&rest).unwrap_or_else(|| "09:00".into()) }),
        );
    }
    let mut days: Vec<i64> = Vec::new();
    let add = |d: i64, days: &mut Vec<i64>| {
        if !days.contains(&d) {
            days.push(d);
        }
    };
    if js::test(&WEEKDAYS, &t) {
        for d in 1..=5 {
            add(d, &mut days);
        }
    }
    if js::test(&WEEKENDS, &t) {
        add(6, &mut days);
        add(7, &mut days);
    }
    for (i, n) in DAY_NAMES.iter().enumerate() {
        let r = js::re(&format!(r"\b({n}|{}|{})s?\b", &n[..3], &n[..4]), "");
        if js::test(&r, &t) {
            add(i as i64 + 1, &mut days);
        }
    }
    let every_day = js::test(&EVERY_DAY, &t);
    let weekly = js::test(&WEEKLY, &t);
    if days.is_empty() && !every_day && !weekly {
        return None;
    }
    if !days.is_empty()
        && !js::test(&DAY_WORDS, &t)
        && !DAY_NAMES.iter().any(|n| js::test(&js::re(&format!(r"\b{n}s\b"), ""), &t))
    {
        return None;
    }
    if days.is_empty() && weekly {
        days.push(zone.parts(now).iso_weekday());
    }
    days.sort_unstable();
    let days = if !days.is_empty() && days.len() < 7 { days } else { Vec::new() };
    Some(json!({ "kind": "daily", "time": time_in(&t).unwrap_or_else(|| "09:00".into()), "days": days }))
}

/// `intOr` in `botx.js` (Kotlin's `toIntOrNull() ?: d`): an optionally signed whole number that fits 32 bits.
fn int_or(x: &str, d: i64) -> i64 {
    let digits = x.strip_prefix(['+', '-']).unwrap_or(x);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return d;
    }
    x.parse::<i64>().ok().filter(|n| i32::try_from(*n).is_ok()).unwrap_or(d)
}

/// What a schedule's fields mean when missing or unreadable (a model or a sync can send any), the same in
/// [`next_run`] and [`describe`] so it runs when it says: every 5 minutes at least, day 1-31 (1 when unreadable),
/// and a clock time with the hour 9 and the minutes 0 when unreadable, each clamped to its range.
fn every_of(s: &Value) -> f64 {
    let n = js::to_num(s.get("everyMin")).trunc();
    (MIN_INTERVAL_MIN as f64).max(if n.is_nan() || n == 0.0 { 0.0 } else { n })
}

fn day_of_month(s: &Value) -> i64 {
    let n = js::to_num(s.get("day")).trunc();
    (if n.is_nan() || n == 0.0 { 1.0 } else { n }).clamp(1.0, 31.0) as i64
}

fn clock_of(s: &Value) -> (i64, i64) {
    let t = s.get("time");
    let time = if js::truthy(t) { js::to_str(t) } else { "09:00".into() };
    let mut parts = time.split(':');
    let hh = int_or(parts.next().unwrap_or(""), 9).clamp(0, 23);
    let mm = int_or(parts.next().unwrap_or(""), 0).clamp(0, 59);
    (hh, mm)
}

/// A schedule in words for the bot's settings (`describeSchedule`).
pub fn describe(s: Option<&Value>) -> String {
    let Some(s) = s.filter(|v| js::truthy(Some(v))) else { return String::new() };
    let kind = js::as_str(s.get("kind"));
    if kind == Some("interval") {
        let e = every_of(s);
        return if e % 60.0 == 0.0 {
            if e == 60.0 { "Every hour".into() } else { format!("Every {} hours", js::num_str(e / 60.0)) }
        } else {
            format!("Every {} minutes", js::num_str(e))
        };
    }
    let (hh, mm) = clock_of(s);
    let time = format!("{hh:02}:{mm:02}");
    if kind == Some("monthly") {
        let d = day_of_month(s) as f64;
        let suf = if d % 10.0 == 1.0 && d != 11.0 {
            "st"
        } else if d % 10.0 == 2.0 && d != 12.0 {
            "nd"
        } else if d % 10.0 == 3.0 && d != 13.0 {
            "rd"
        } else {
            "th"
        };
        return format!("Every month on the {}{suf} at {time}", js::num_str(d));
    }
    let d = js::arr(s.get("days"));
    let joined = d.iter().map(|x| js::to_str(Some(x))).collect::<Vec<_>>().join(",");
    let which = if d.is_empty() || d.len() == 7 {
        "Every day".to_owned()
    } else if joined == "1,2,3,4,5" {
        "Every weekday".to_owned()
    } else if joined == "6,7" {
        "Every weekend".to_owned()
    } else {
        let names: Vec<String> = d
            .iter()
            .map(|x| {
                let i = js::to_num(Some(x)) - 1.0;
                if (0.0..7.0).contains(&i) && js::is_integer(i) {
                    DAY_SHORT[i as usize].to_owned()
                } else {
                    "undefined".into()
                }
            })
            .collect();
        format!("Every {}", names.join(", "))
    };
    format!("{which} at {time}")
}

/// The next time `s` is due strictly after `after` (ms) in `zone` (`nextRun`); 0 when there is none.
pub fn next_run(s: Option<&Value>, after: i64, zone: &Zone) -> i64 {
    let Some(s) = s.filter(|v| js::truthy(Some(v))) else { return 0 };
    let kind = js::as_str(s.get("kind"));
    if kind == Some("interval") {
        let p = every_of(s) * 60_000.0;
        return ((after as f64 / p).floor() * p + p) as i64;
    }
    let (hh, mm) = clock_of(s);
    let a = zone.parts(after);
    if kind == Some("monthly") {
        let day = day_of_month(s);
        for i in 0..14 {
            let (y, mo) = crate::when::add_months(a.y, a.mo, i);
            let d = day.min(crate::when::days_in_month(y, mo));
            let t = zone.local_to_ms_lenient(y, mo, d, hh, mm);
            if t > after {
                return t;
            }
        }
        return 0;
    }
    let days = js::arr(s.get("days"));
    for i in 0..9 {
        let t = zone.local_to_ms_lenient(a.y, a.mo, a.d + i, hh, mm);
        let dow = zone.parts(t).iso_weekday();
        let ok = days.is_empty() || days.iter().any(|x| js::strict_eq(Some(x), Some(&json!(dow))));
        if t > after && ok {
            return t;
        }
    }
    0
}
