//! Turning "when" into an exact time, and when a repeating reminder comes round again.
//!
//! From `desktop/renderer/when.js` and `core/When.kt` (cases: `tools/accuracy-fixtures.json`), plus `nextOcc` from
//! `desktop/renderer/store.js` / `core/Engine.kt` (reminder recurrence). The model is good at language and bad at
//! calendar arithmetic, so the tools take what the user said ("tomorrow at 6pm", "in 90 minutes", "monday 9am",
//! "2026-11-14 18:00") and this works out the exact moment from the device clock and its time zone. Anything
//! unreadable, impossible (31 April, 25:00) or already past is refused with a precise message instead of guessed.
//!
//! Time zones come from the operating system's own database (Android's updatable tzdata, `/usr/share/zoneinfo`;
//! bundled on Windows), so a zone whose rules change is right as soon as the phone's tzdata update lands.

use crate::js::{self, js_re};
use jiff::civil::{Date, DateTime};
use jiff::tz::{TimeZone, TimeZoneDatabase};
use jiff::{Timestamp, ToSpan};
use std::sync::OnceLock;

/// Android's live tzdata since Android 10: the Play-updated APEX. jiff on its own reads only the copy frozen in the
/// system image (`/system/usr/share/zoneinfo/tzdata`), which bionic keeps as the last fallback, so after a country
/// changes its rules the core and the phone's own `ZoneId` would disagree.
#[cfg(target_os = "android")]
const ANDROID_TZDATA: &str = "/apex/com.android.tzdata/etc/tz/tzdata";

fn zones() -> &'static (TimeZoneDatabase, &'static str) {
    static DB: OnceLock<(TimeZoneDatabase, &'static str)> = OnceLock::new();
    DB.get_or_init(|| {
        #[cfg(target_os = "android")]
        {
            if let Ok(db) = TimeZoneDatabase::from_concatenated_path(ANDROID_TZDATA)
                && !db.is_definitively_empty()
            {
                return (db, ANDROID_TZDATA);
            }
        }
        (jiff::tz::db().clone(), "system")
    })
}

/// Where the time zone rules come from: the Android tzdata APEX file, or `"system"` (jiff's own search: the system
/// image's tzdata on Android, `/usr/share/zoneinfo`, or the bundled copy on Windows). The phone logs it at start.
pub fn zone_rules() -> &'static str {
    zones().1
}

const DAY: i64 = 86_400_000;
const MIN: i64 = 60_000;
const WEEKDAYS: [&str; 7] = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A time zone, by its IANA name ("Africa/Lagos").
#[derive(Clone, Debug)]
pub struct Zone(TimeZone);

/// The wall-clock parts of an instant in a zone (`partsIn`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts {
    /// Year.
    pub y: i64,
    /// Month, 1–12.
    pub mo: i64,
    /// Day of the month.
    pub d: i64,
    /// Hour, 0–23.
    pub h: i64,
    /// Minute.
    pub mi: i64,
    /// Second.
    pub s: i64,
    /// Millisecond.
    pub ms: i64,
    /// Weekday, Sunday = 0.
    pub wd: i64,
}

impl Parts {
    /// Monday = 1 … Sunday = 7.
    pub fn iso_weekday(&self) -> i64 {
        (self.wd + 6) % 7 + 1
    }
}

impl Zone {
    /// The zone named `name`, from the system's database (see [`zone_rules`]); `None` when there is no such zone.
    pub fn named(name: &str) -> Option<Zone> {
        zones().0.get(name).ok().map(Zone)
    }

    /// UTC.
    pub fn utc() -> Zone {
        Zone(TimeZone::UTC)
    }

    /// A fixed offset from UTC, in minutes east (for tests and devices that report only an offset).
    pub fn fixed(minutes: i32) -> Zone {
        Zone(jiff::tz::Offset::from_seconds(minutes * 60).map_or(TimeZone::UTC, TimeZone::fixed))
    }

    /// The wall-clock parts of `ms` here.
    pub fn parts(&self, ms: i64) -> Parts {
        let ts = Timestamp::from_millisecond(ms).unwrap_or(Timestamp::UNIX_EPOCH);
        let dt = self.0.to_datetime(ts);
        Parts {
            y: i64::from(dt.year()),
            mo: i64::from(dt.month()),
            d: i64::from(dt.day()),
            h: i64::from(dt.hour()),
            mi: i64::from(dt.minute()),
            s: i64::from(dt.second()),
            ms: i64::from(dt.millisecond()),
            wd: i64::from(dt.weekday().to_sunday_zero_offset()),
        }
    }

    /// The offset at `ms`, in ms (`offsetAt`: whole seconds, as JavaScript's Intl gives them).
    fn offset_at(&self, ms: i64) -> i64 {
        let p = self.parts(ms);
        utc_ms(p.y, p.mo, p.d, p.h, p.mi, p.s) - ms.div_euclid(1000) * 1000
    }

    /// The moment a wall-clock time happens here, with java.time's rules so both devices agree (`zonedToMs`): a time
    /// skipped by a clock change moves forward by the gap; a time that happens twice takes the earlier one.
    pub fn zoned_to_ms(&self, y: i64, mo: i64, d: i64, h: i64, mi: i64) -> i64 {
        let wall = utc_ms(y, mo, d, h, mi, 0);
        let mut offs: Vec<i64> = Vec::new();
        for o in [self.offset_at(wall - DAY), self.offset_at(wall), self.offset_at(wall + DAY)] {
            if !offs.contains(&o) {
                offs.push(o);
            }
        }
        let hits: Vec<i64> = offs
            .iter()
            .map(|o| wall - o)
            .filter(|&ms| {
                let p = self.parts(ms);
                p.y == y && p.mo == mo && p.d == d && p.h == h && p.mi == mi
            })
            .collect();
        if let Some(&first) = hits.iter().min() {
            return first;
        }
        wall - self.offset_at(wall - DAY)
    }

    /// `new Date(y, mo - 1, d, h, mi).getTime()` with this as the local zone: out-of-range parts roll over
    /// (day 32 is next month), and clock changes resolve as JavaScript's do (forward over a gap, earlier in an overlap).
    pub fn local_to_ms_lenient(&self, y: i64, mo: i64, d: i64, h: i64, mi: i64) -> i64 {
        let (yy, mm) = add_months(y, 1, mo - 1);
        let Ok(first) = Date::new(clamp_i16(yy), clamp_i8(mm), 1) else { return 0 };
        // try_*: a part past what a span can hold (a stored "99999999:00") is no time, where .hours() would panic
        let add = |dt: DateTime, span: Result<jiff::Span, jiff::Error>| span.and_then(|s| dt.checked_add(s)).ok();
        let midnight = first.to_datetime(jiff::civil::Time::midnight());
        let Some(start) = add(midnight, jiff::Span::new().try_days(d.saturating_sub(1))) else { return 0 };
        let Some(dt) =
            add(start, jiff::Span::new().try_hours(h)).and_then(|x| add(x, jiff::Span::new().try_minutes(mi)))
        else {
            return 0;
        };
        self.civil_to_ms(dt)
    }

    fn civil_to_ms(&self, dt: DateTime) -> i64 {
        self.0.to_ambiguous_timestamp(dt).compatible().map_or(0, Timestamp::as_millisecond)
    }
}

fn clamp_i16(x: i64) -> i16 {
    i16::try_from(x).unwrap_or(if x < 0 { i16::MIN } else { i16::MAX })
}
fn clamp_i8(x: i64) -> i8 {
    i8::try_from(x).unwrap_or(1)
}

/// `Date.UTC(y, mo - 1, d, h, mi, s)` for in-range parts.
fn utc_ms(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> i64 {
    days_from_civil(y, mo, d) * DAY + h * 3_600_000 + mi * MIN + s * 1000
}

/// Days since 1970-01-01 of a proleptic Gregorian date (rolls over out-of-range days like `Date.UTC`).
fn days_from_civil(y: i64, mo: i64, d: i64) -> i64 {
    let (y, mo) = add_months(y, 1, mo - 1);
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468 + (d - 1)
}

/// The (year, month) `n` months after (y, mo); month is 1–12.
pub fn add_months(y: i64, mo: i64, n: i64) -> (i64, i64) {
    let total = y * 12 + (mo - 1) + n;
    (total.div_euclid(12), total.rem_euclid(12) + 1)
}

/// Days in a month (1–12).
pub fn days_in_month(y: i64, mo: i64) -> i64 {
    days_from_civil(y, mo + 1, 1) - days_from_civil(y, mo, 1)
}

/// (y, mo, d) plus `n` days, rolled over.
fn add_days(y: i64, mo: i64, d: i64, n: i64) -> (i64, i64, i64) {
    let days = days_from_civil(y, mo, d) + n;
    let ms = days * DAY;
    let p = Zone::utc().parts(ms);
    (p.y, p.mo, p.d)
}

fn pad(n: i64) -> String {
    js::pad2(n)
}

/// "2026-11-14 18:00".
pub fn fmt_local(ms: i64, z: &Zone) -> String {
    let p = z.parts(ms);
    format!("{}-{}-{} {}:{}", p.y, pad(p.mo), pad(p.d), pad(p.h), pad(p.mi))
}

/// "Fri 13 Nov 2026, 18:00": the form tools report back, so the model quotes the stored time, not its own guess.
pub fn fmt_long(ms: i64, z: &Zone) -> String {
    let p = z.parts(ms);
    let w = WEEKDAYS[usize::try_from(p.wd).unwrap_or(0)];
    format!(
        "{}{} {} {} {}, {}:{}",
        js::upper(&w[..1]),
        &w[1..3],
        p.d,
        MONTHS[usize::try_from(p.mo - 1).unwrap_or(0)],
        p.y,
        pad(p.h),
        pad(p.mi)
    )
}

/// "today", "tomorrow", "in 3 days", "yesterday", "2 days ago".
pub fn relative_day(ms: i64, now: i64, z: &Zone) -> String {
    let (a, b) = (z.parts(ms), z.parts(now));
    let diff = days_from_civil(a.y, a.mo, a.d) - days_from_civil(b.y, b.mo, b.d);
    match diff {
        0 => "today".into(),
        1 => "tomorrow".into(),
        -1 => "yesterday".into(),
        d if d > 1 => format!("in {d} days"),
        d => format!("{} days ago", -d),
    }
}

/// What [`parse_clock`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// A time of day: hour, minute.
    At(i64, i64),
    /// It reads as a time but isn't a real one ("13pm", "24:00").
    Bad,
}

js_re!(SPACES, r"\s+", "g");
js_re!(CLOCK_12, r"^(\d{1,2})(?:[:.](\d{2}))? ?(am|pm|a\.m\.|p\.m\.)$");
js_re!(CLOCK_24, r"^(\d{1,2})[:.](\d{2})$");
js_re!(CLOCK_4, r"^(\d{2})(\d{2})$");

/// "6pm", "6:30 pm", "18:00", "18.30", "noon", "midnight" → a time of day; `None` when it isn't one.
pub fn parse_clock(s: &str) -> Option<Clock> {
    let t = js::replace_all(&SPACES, &js::lower(js::trim(s)), " ");
    if t == "noon" || t == "midday" {
        return Some(Clock::At(12, 0));
    }
    if t == "midnight" {
        return Some(Clock::At(0, 0));
    }
    if let Some(m) = js::exec(&CLOCK_12, &t) {
        let mut h: i64 = m[1].unwrap_or("0").parse().unwrap_or(0);
        let mi: i64 = m[2].map_or(0, |x| x.parse().unwrap_or(0));
        if !(1..=12).contains(&h) || mi > 59 {
            return Some(Clock::Bad);
        }
        let pm = m[3].unwrap_or("").starts_with('p');
        if h == 12 {
            h = if pm { 12 } else { 0 };
        } else if pm {
            h += 12;
        }
        return Some(Clock::At(h, mi));
    }
    let m = js::exec(&CLOCK_24, &t).or_else(|| js::exec(&CLOCK_4, &t))?;
    let h: i64 = m[1].unwrap_or("0").parse().unwrap_or(0);
    let mi: i64 = m[2].unwrap_or("0").parse().unwrap_or(0);
    if h > 23 || mi > 59 {
        return Some(Clock::Bad);
    }
    Some(Clock::At(h, mi))
}

/// A time [`resolve`] worked out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// The instant, ms since the epoch.
    pub ms: i64,
    /// "2026-11-14 18:00".
    pub local: String,
    /// "Sat 14 Nov 2026, 18:00".
    pub long: String,
    /// "today", "tomorrow", "in 3 days"…
    pub relative: String,
}

js_re!(COMMAS, r",", "g");
js_re!(AT_WORD, r"\bat\b ", "g");
js_re!(ON_START, r"^on ");
js_re!(EXACT, r"^(\d{4})-(\d{1,2})-(\d{1,2})(?:[ t](\d{1,2}):(\d{2})(?::(\d{2}))?)?$");
js_re!(IN_START, r"^in ");
js_re!(HALF_HOUR, r"\bhalf an hour\b");
js_re!(AN_HOUR, r"\ban hour\b");
js_re!(A_MINUTE, r"\ba minute\b");
js_re!(AND, r"\band\b", "g");
js_re!(DURATION, r"(\d+(?:\.\d+)?) ?(hours?|hrs?|h|minutes?|mins?|m|days?|d)(?=\d|\s|$)", "g");
js_re!(
    DAY_CLOCK,
    r"^(today|tonight|this evening|this afternoon|this morning|tomorrow(?: morning| afternoon| evening| night)?|(?:next |this )?(sun|mon|tue|tues|wed|thu|thur|thurs|fri|sat)[a-z]*)?(?: )?(.*)$"
);
js_re!(EVENING_WORD, r"^(tonight|this evening|this afternoon|tomorrow (evening|night|afternoon))$");
js_re!(BARE_HOUR, r"^\d{1,2}$");
js_re!(MORNING_END, r"morning$");
js_re!(TODAY_ISH, r"^(today|tonight|this )");
js_re!(WHITESPACE, r"\s", "g");

fn short_day(key: &str) -> Option<i64> {
    Some(match key {
        "sun" => 0,
        "mon" => 1,
        "tue" | "tues" => 2,
        "wed" => 3,
        "thu" | "thur" | "thurs" => 4,
        "fri" => 5,
        "sat" => 6,
        _ => return None,
    })
}

/// What the user said → the exact moment, or the precise reason it can't be used (`resolveWhen`).
/// Understands "YYYY-MM-DD HH:MM" (also T and seconds), "in 90 minutes" / "in 2 hours" / "in 1h30m", "today 6pm",
/// "tonight at 9", "tomorrow at 6:30pm", "monday 9am", "next friday at noon", "6pm" (the next 6pm).
/// `allow_past`: for reading or moving into the past on purpose (not used by reminders).
pub fn resolve(text: &str, now: i64, z: &Zone, allow_past: bool) -> Result<Resolved, String> {
    let raw = js::trim(text);
    if raw.is_empty() {
        return Err("No time was given.".into());
    }
    let s1 = js::replace_all(&SPACES, &js::lower(raw), " ");
    let s2 = js::replace_all(&COMMAS, &s1, "");
    let s3 = js::replace_all(&AT_WORD, &s2, "");
    let s = js::trim(&js::replace(&ON_START, &s3, false, "")).to_owned();
    let n = z.parts(now);
    let mut ms: Option<i64> = None;

    // 1. exact local date and time
    if let Some(m) = js::exec(&EXACT, &s) {
        let num = |i: usize| m[i].map_or(0, |x| x.parse::<i64>().unwrap_or(0));
        let (y, mo, d) = (num(1), num(2), num(3));
        if m[4].is_none() {
            return Err(format!("“{raw}” has a date but no time. Ask the user what time."));
        }
        let (h, mi) = (num(4), num(5));
        if !(1..=12).contains(&mo) || d < 1 || d > days_in_month(y, mo) {
            return Err(format!("“{raw}” isn't a real date."));
        }
        if h > 23 || mi > 59 {
            return Err(format!("“{raw}” isn't a real time."));
        }
        ms = Some(z.zoned_to_ms(y, mo, d, h, mi));
    }

    // 2. "in 90 minutes", "in 2 hours", "in 1 hour 30 minutes", "in 1h30m", "in half an hour", "in an hour"
    if ms.is_none() && js::test(&IN_START, &s) {
        let mut rest = js::replace(&HALF_HOUR, js::skip(&s, 3), false, "30 minutes");
        rest = js::replace(&AN_HOUR, &rest, false, "1 hour");
        rest = js::replace(&A_MINUTE, &rest, false, "1 minute");
        rest = js::replace_all(&AND, &rest, " ");
        let rest = js::trim(&js::replace_all(&SPACES, &rest, " ")).to_owned();
        let mut total = 0.0;
        for x in js::exec_all(&DURATION, &rest) {
            let v = js::str_to_num(x[1].unwrap_or(""));
            let u = x[2].unwrap_or("").chars().next().unwrap_or('m');
            total += match u {
                'h' => v * 60.0,
                'd' => v * 1440.0,
                _ => v,
            };
        }
        let leftover = js::replace_all(&WHITESPACE, &js::replace_all(&DURATION, &rest, ""), "");
        if total == 0.0 || !leftover.is_empty() {
            return Err(format!("Couldn't read “{raw}”. Say it like “in 90 minutes” or “in 2 hours”."));
        }
        if total > 60.0 * 24.0 * 366.0 {
            return Err(format!("“{raw}” is more than a year away. Check it."));
        }
        let mut t = now + js::round(total * MIN as f64) as i64;
        t -= t % MIN; // whole minutes, like every other reminder
        if t <= now {
            t += MIN;
        }
        ms = Some(t);
    }

    // 3. day word + clock: "today 6pm", "tonight 9", "tomorrow 6:30pm", "monday 9am", "next friday noon"
    if ms.is_none() {
        let m = js::exec(&DAY_CLOCK, &s);
        let day_word = m.as_ref().and_then(|m| m[1]).filter(|w| !w.is_empty());
        let clock_text = m.as_ref().map_or(s.as_str(), |m| m[3].unwrap_or(""));
        let mut clock = if clock_text.is_empty() { None } else { parse_clock(clock_text) };
        if clock == Some(Clock::Bad) {
            return Err(format!("“{raw}” isn't a real time."));
        }
        let bare = js::test(&BARE_HOUR, clock_text);
        let bare_n: i64 = clock_text.parse().unwrap_or(0);
        // "tonight 9" / "this evening 7": a bare small hour means pm
        if clock.is_none() && day_word.is_some_and(|w| js::test(&EVENING_WORD, w)) && bare && (1..=11).contains(&bare_n)
        {
            clock = Some(Clock::At(bare_n + 12, 0));
        }
        // "this morning 7" / "tomorrow morning 9": a bare hour means am
        if clock.is_none() && day_word.is_some_and(|w| js::test(&MORNING_END, w)) && bare && (1..=11).contains(&bare_n)
        {
            clock = Some(Clock::At(bare_n, 0));
        }
        if clock.is_none() && day_word.is_some() && bare {
            return Err(format!("“{raw}”: is that {clock_text} in the morning or the evening? Ask the user."));
        }
        if let Some(Clock::At(h, mi)) = clock {
            let (y, mo, d) = (n.y, n.mo, n.d);
            match day_word {
                None => {
                    // a bare time means the next time the clock shows it
                    let mut cand = z.zoned_to_ms(y, mo, d, h, mi);
                    if cand <= now {
                        let (y2, mo2, d2) = add_days(y, mo, d, 1);
                        cand = z.zoned_to_ms(y2, mo2, d2, h, mi);
                    }
                    ms = Some(cand);
                }
                Some(w) if w.starts_with("tomorrow") => {
                    let (y2, mo2, d2) = add_days(y, mo, d, 1);
                    ms = Some(z.zoned_to_ms(y2, mo2, d2, h, mi));
                }
                Some(w) if js::test(&TODAY_ISH, w) => ms = Some(z.zoned_to_ms(y, mo, d, h, mi)),
                Some(w) => {
                    let key = m.as_ref().and_then(|m| m[2]).unwrap_or("");
                    let Some(target) = short_day(key).or_else(|| short_day(js::take(key, 3))) else {
                        return Err(format!("Couldn't read the day in “{raw}”."));
                    };
                    let mut add = (target - n.wd + 7) % 7;
                    let (y2, mo2, d2) = add_days(y, mo, d, add);
                    let cand = z.zoned_to_ms(y2, mo2, d2, h, mi);
                    if add == 0 && cand <= now {
                        add = 7;
                    }
                    if w.starts_with("next ") && add == 0 {
                        add = 7;
                    }
                    let (y3, mo3, d3) = add_days(y, mo, d, add);
                    ms = Some(z.zoned_to_ms(y3, mo3, d3, h, mi));
                }
            }
        } else if day_word.is_some() && clock_text.is_empty() {
            return Err(format!("“{raw}” has a day but no time. Ask the user what time."));
        }
    }

    let Some(ms) = ms else {
        return Err(format!(
            "Couldn't read the time “{raw}”. Use 'YYYY-MM-DD HH:MM', or words like “tomorrow at 6pm” or “in 90 minutes”."
        ));
    };
    if !allow_past && ms < now - MIN {
        return Err(format!(
            "{} has already passed (it's {} now). Use the next time it comes round, or ask the user.",
            fmt_long(ms, z),
            fmt_long(now, z)
        ));
    }
    if ms - now > 5 * 366 * DAY {
        return Err(format!("{} is more than five years away. Check the year.", fmt_long(ms, z)));
    }
    Ok(Resolved { ms, local: fmt_local(ms, z), long: fmt_long(ms, z), relative: relative_day(ms, now, z) })
}

/// The repeats a reminder can have.
pub const REPEATS: [&str; 4] = ["none", "daily", "weekdays", "weekly"];

js_re!(NOT_LETTER_SPACE, r"[^a-z ]", "g");

/// "every day" / "Daily" / "" → "daily"; `None` when it isn't one Atlas can do.
pub fn norm_repeat(v: &str) -> Option<&'static str> {
    let t = js::replace_all(&NOT_LETTER_SPACE, &js::lower(js::trim(v)), "");
    match t.as_str() {
        "" | "none" | "no" | "once" | "never" => Some("none"),
        "daily" | "every day" | "everyday" | "each day" => Some("daily"),
        "weekdays" | "every weekday" | "weekday" | "mondays to fridays" | "monday to friday" => Some("weekdays"),
        "weekly" | "every week" | "each week" => Some("weekly"),
        _ => None,
    }
}

js_re!(MINUTES, r"^(\d+(?:\.\d+)?) ?(h|hours?|hrs?|m|mins?|minutes?)?$");

/// What [`norm_minutes`] made of a duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Minutes {
    /// Nothing given (`null`).
    None,
    /// A whole number of minutes in range.
    Ok(i64),
    /// Given but unreadable or out of range (`NaN`).
    Bad,
}

/// A whole number of minutes in `[min, max]`. Accepts "30", "30 minutes", "1.5 hours" (`normMinutes`; the text is
/// what `String(v)` gives, `None` for null or "").
pub fn norm_minutes(v: Option<&str>, min: i64, max: i64) -> Minutes {
    let Some(v) = v.filter(|s| !s.is_empty()) else { return Minutes::None };
    let t = js::lower(js::trim(v));
    let Some(m) = js::exec(&MINUTES, &t) else { return Minutes::Bad };
    let hours = m[2].is_some_and(|u| u.starts_with('h'));
    let n = js::round(js::str_to_num(m[1].unwrap_or("")) * if hours { 60.0 } else { 1.0 });
    if n >= min as f64 && n <= max as f64 { Minutes::Ok(n as i64) } else { Minutes::Bad }
}

/// When a repeating reminder at `ms` comes round next (`nextOcc`): the same wall-clock time the next day, the next
/// weekday or a week later, in the device's zone; `None` for anything else.
pub fn next_occurrence(ms: i64, rec: &str, z: &Zone) -> Option<i64> {
    let p = z.parts(ms);
    let step = |d: i64| -> i64 {
        let dt = Date::new(clamp_i16(p.y), clamp_i8(p.mo), clamp_i8(p.d))
            .ok()
            .and_then(|date| date.checked_add(d.days()).ok())
            .and_then(|date| {
                jiff::civil::Time::new(
                    clamp_i8(p.h),
                    clamp_i8(p.mi),
                    clamp_i8(p.s),
                    i32::try_from(p.ms * 1_000_000).unwrap_or(0),
                )
                .ok()
                .map(|t| date.to_datetime(t))
            });
        dt.map_or(0, |dt| z.civil_to_ms(dt))
    };
    match rec {
        "daily" => Some(step(1)),
        "weekly" => Some(step(7)),
        "weekdays" => {
            let mut d = 1;
            loop {
                let wd = (p.wd + d).rem_euclid(7);
                if wd != 0 && wd != 6 {
                    return Some(step(d));
                }
                d += 1;
            }
        }
        _ => None,
    }
}

/// The first occurrence of a series started at `start` that is after `now` (at most 1000 skipped), as the store
/// does when it makes the next reminder of a series (`spawnNext`).
pub fn next_after(start: i64, rec: &str, now: i64, z: &Zone) -> Option<i64> {
    let mut at = next_occurrence(start, rec, z)?;
    let mut missed = 0;
    while at <= now && missed < 1000 {
        at = next_occurrence(at, rec, z)?;
        missed += 1;
    }
    Some(at)
}
