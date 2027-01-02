//! # What a reminder does
//!
//! Making one, changing it, answering it, the next one of a series, and which are due now: the one source for the phone
//! (`core/Engine.kt`, `Reminders.kt`) and the PC (`store.js`). Both keep their old copy behind this one, because a reminder has to ring
//! whatever happens. Ringing, the files and syncing stay with each app.
//!
//! A reminder is the record both devices keep and sync. It is changed field by field, so what a newer Atlas added to it stays. Every
//! answer says what to write in the Log as well: `{type, taskId, title, detail}`; the app adds its own id and the time.

use crate::js;
use crate::when::{self, Zone};
use serde_json::{Map, Value, json};
use std::collections::HashSet;

const MIN: i64 = 60_000;
/// A reminder rings up to this long before its time, so that one look a minute is enough.
pub const EARLY: i64 = 30_000;
/// Found later than this after its time, it doesn't ring any more: the Log says that it was missed.
pub const STALE: i64 = 6 * 60 * MIN;
/// The ones that still want something from him.
pub const OPEN: [&str; 4] = ["planned", "active", "awaiting", "blocked"];
const REPEATS: [&str; 3] = ["daily", "weekdays", "weekly"];

/// A reminder's record, or `null`.
type Record = Map<String, Value>;

/// Which device this is, and when.
#[derive(Clone, Copy, Debug)]
pub struct Here<'a> {
    /// The id of this device, kept with whatever it changes.
    pub device: &'a str,
    /// Now, in milliseconds.
    pub now: i64,
    /// This device's time zone.
    pub zone: &'a Zone,
}

/// What a reminder needs to be made.
#[derive(Clone, Debug, Default)]
pub struct New<'a> {
    /// Its id.
    pub id: &'a str,
    /// What it's about.
    pub title: &'a str,
    /// When; `None`: no time yet.
    pub start: Option<i64>,
    /// How long it takes, in minutes.
    pub minutes: Option<i64>,
    /// Anything he added.
    pub notes: &'a str,
    /// `high` rings as an alarm.
    pub priority: &'a str,
    /// `none`, `daily`, `weekdays` or `weekly`.
    pub repeat: &'a str,
    /// The series it continues.
    pub series: Option<&'a str>,
}

/// What came of a change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Done {
    /// The reminder as it is now.
    pub task: Value,
    /// The next one of its series, made with it.
    pub next: Option<Value>,
    /// What the Log gets, in order.
    pub log: Vec<Value>,
}

fn int(v: Option<&Value>) -> Option<i64> {
    let v = v?;
    #[allow(clippy::cast_possible_truncation)] // a time in milliseconds
    v.as_i64().or_else(|| v.as_f64().filter(|x| x.is_finite()).map(|x| x as i64))
}
fn text<'a>(t: &'a Record, k: &str) -> &'a str {
    t.get(k).and_then(Value::as_str).unwrap_or("")
}
fn is_open(t: &Record) -> bool {
    OPEN.contains(&text(t, "status"))
}
fn entry(kind: &str, t: &Record, detail: impl Into<String>) -> Value {
    json!({ "type": kind, "taskId": text(t, "id"), "title": text(t, "title"), "detail": detail.into() })
}
fn minutes(v: Option<i64>) -> i64 {
    v.filter(|m| *m > 0).map_or(30, |m| m.clamp(5, 720))
}
/// Only what has a time can repeat.
fn repeats(start: Option<i64>, repeat: &str) -> &str {
    if start.is_some() && REPEATS.contains(&repeat) { repeat } else { "none" }
}
fn title(t: &str) -> Result<&str, String> {
    Some(js::trim(t)).filter(|t| !t.is_empty()).ok_or_else(|| "Give the reminder a title.".into())
}
fn set(t: &mut Record, k: &str, v: impl Into<Value>) {
    t.insert(k.to_owned(), v.into());
}
fn touch(t: &mut Record, here: &Here<'_>) {
    let version = int(t.get("version")).filter(|v| *v > 0).unwrap_or(1) + 1;
    set(t, "updatedAt", here.now);
    set(t, "version", version);
    set(t, "deviceId", here.device);
}
/// As if it had never rung.
fn unrung(t: &mut Record) {
    for k in ["remindedAt", "nextCheckAt", "promptedAt"] {
        set(t, k, Value::Null);
    }
    set(t, "followUpsSent", 0);
}
fn record(task: &Value) -> Result<Record, String> {
    task.as_object().cloned().ok_or_else(|| "Reminder not found.".into())
}

/// A new reminder.
///
/// # Errors
/// It has no title; the words are for him.
pub fn make(n: &New<'_>, here: &Here<'_>) -> Result<Done, String> {
    let title = title(n.title)?;
    let repeat = repeats(n.start, n.repeat);
    let task = json!({
        "id": n.id, "title": title, "notes": n.notes, "priority": n.priority, "startAt": n.start, "durationMin": minutes(n.minutes),
        "recurrence": repeat, "status": "planned", "createdAt": here.now, "updatedAt": here.now, "version": 1, "deviceId": here.device,
        "completedAt": null, "blockedReason": "", "skipReason": "", "seriesId": n.series,
        "seriesAt": if repeat == "none" { None } else { n.start },
        "remindedAt": null, "nextCheckAt": null, "promptedAt": null, "followUpsSent": 0
    });
    let log = task.as_object().map(|t| entry("created", t, "")).into_iter().collect();
    Ok(Done { task, next: None, log })
}

/// Changes what `to` names (`title`, `startAt`, `durationMin`, `notes`, `priority`, `recurrence`) and nothing else. With another time or
/// length it rings again.
///
/// # Errors
/// It would have no title, or there is no such reminder; the words are for him.
pub fn change(task: &Value, to: &Value, here: &Here<'_>) -> Result<Done, String> {
    let mut t = record(task)?;
    let was = (int(t.get("startAt")), int(t.get("durationMin")));
    if let Some(v) = to.get("title") {
        set(&mut t, "title", title(v.as_str().unwrap_or(""))?);
    }
    for k in ["notes", "priority"] {
        if let Some(v) = to.get(k).and_then(Value::as_str) {
            set(&mut t, k, v);
        }
    }
    if to.get("durationMin").is_some() {
        set(&mut t, "durationMin", minutes(int(to.get("durationMin"))));
    }
    if let Some(v) = to.get("startAt") {
        set(&mut t, "startAt", int(Some(v)));
    }
    if to.get("startAt").is_some() || to.get("recurrence").is_some() {
        let start = int(t.get("startAt"));
        let wish = to.get("recurrence").and_then(Value::as_str).unwrap_or(text(&t, "recurrence"));
        let repeat = repeats(start, wish).to_owned();
        set(&mut t, "seriesAt", if repeat == "none" { None } else { start });
        set(&mut t, "recurrence", repeat);
    }
    let moved = was != (int(t.get("startAt")), int(t.get("durationMin")));
    if moved && ["planned", "active", "awaiting"].contains(&text(&t, "status")) {
        set(&mut t, "status", "planned");
        unrung(&mut t);
    }
    touch(&mut t, here);
    let log = vec![entry("edited", &t, "")];
    Ok(Done { task: Value::Object(t), next: None, log })
}

/// He called it off.
///
/// # Errors
/// There is no such reminder.
pub fn cancel(task: &Value, here: &Here<'_>) -> Result<Done, String> {
    let mut t = record(task)?;
    set(&mut t, "status", "cancelled");
    touch(&mut t, here);
    let log = vec![entry("cancelled", &t, "")];
    Ok(Done { task: Value::Object(t), next: None, log })
}

/// The series a reminder belongs to: its first one's id.
fn series_of(t: &Record) -> &str {
    t.get("seriesId").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(text(t, "id"))
}

/// The next one of `t`'s series after `after`, unless it's there already, and what the Log gets. It is made as soon as `t` rings, so a
/// reminder left unanswered still comes round again. Its id is the same on both devices (each rings it and makes the next one), so the
/// sync takes them as one. It goes by the slot `t` was made for: putting one off never moves the series.
fn next_one(t: &Record, others: &[&Record], after: i64, here: &Here<'_>) -> Option<(Value, Vec<Value>)> {
    let start = int(t.get("seriesAt")).or_else(|| int(t.get("startAt")))?;
    let repeat = text(t, "recurrence");
    if !REPEATS.contains(&repeat) {
        return None;
    }
    let (me, series) = (text(t, "id"), series_of(t));
    let later = |o: &Record| series_of(o) == series && is_open(o) && int(o.get("startAt")).unwrap_or(0) > start;
    if others.iter().any(|o| text(o, "id") != me && later(o)) {
        return None;
    }
    let mut at = when::next_occurrence(start, repeat, here.zone)?;
    let mut missed = 0;
    while at <= after && missed < 1000 {
        at = when::next_occurrence(at, repeat, here.zone)?;
        missed += 1;
    }
    let id = format!("{series}@{at}");
    if others.iter().any(|o| text(o, "id") == id) {
        return None;
    }
    let new = New {
        id: &id,
        title: text(t, "title"),
        start: Some(at),
        minutes: int(t.get("durationMin")),
        notes: text(t, "notes"),
        priority: t.get("priority").and_then(Value::as_str).unwrap_or("normal"),
        repeat,
        series: Some(series),
    };
    let made = make(&new, here).ok()?;
    let mut log = made.log;
    if missed > 0 {
        let s = if missed == 1 { "" } else { "s" };
        let words = format!("{missed} past occurrence{s} passed while Atlas was off");
        log.extend(made.task.as_object().map(|n| entry("note", n, words)));
    }
    Some((made.task, log))
}

/// His answer.
#[derive(Clone, Copy, Debug, Default)]
pub struct Answer<'a> {
    /// `done`, `progress` (still at it), `delay`, `unblock`, `blocked` or `skipped`.
    pub kind: &'a str,
    /// With `progress`: when to ask again.
    pub minutes: Option<i64>,
    /// With `delay` and `unblock`: the new time.
    pub start: Option<i64>,
    /// With `blocked` and `skipped`: why.
    pub reason: &'a str,
}

/// What an answer does to a reminder. `others`: his other reminders (those of the same series are enough).
///
/// # Errors
/// There is no such reminder or answer, or the new time is missing or past; the words are for him.
pub fn answer(task: &Value, a: &Answer<'_>, others: &[Value], here: &Here<'_>) -> Result<Done, String> {
    let mut t = record(task)?;
    let now = here.now;
    let reason = js::trim(a.reason);
    let (kind, detail) = match a.kind {
        "done" => {
            set(&mut t, "completedAt", now);
            set(&mut t, "status", "done");
            ("done", String::new())
        }
        "progress" => {
            let m = a.minutes.unwrap_or(15).clamp(5, 240);
            set(&mut t, "status", "active");
            set(&mut t, "nextCheckAt", now + m * MIN);
            set(&mut t, "promptedAt", Value::Null);
            set(&mut t, "followUpsSent", 0);
            if int(t.get("remindedAt")).is_none() {
                set(&mut t, "remindedAt", now);
            }
            ("progress", format!("check again in {m} min"))
        }
        "delay" | "unblock" => {
            if a.kind == "delay" && a.start.is_none() {
                return Err("Pick a new time.".into());
            }
            if a.start.is_some_and(|s| s < now - MIN) {
                return Err("The new time is in the past.".into());
            }
            set(&mut t, "startAt", a.start);
            if a.start.is_none() {
                set(&mut t, "recurrence", "none");
            }
            set(&mut t, "status", "planned");
            set(&mut t, "blockedReason", "");
            unrung(&mut t);
            let to = a.start.map_or_else(|| "unscheduled".to_owned(), |s| s.to_string());
            (if a.kind == "delay" { "delayed" } else { "unblocked" }, to)
        }
        "blocked" => {
            set(&mut t, "status", "blocked");
            set(&mut t, "blockedReason", reason);
            ("blocked", reason.to_owned())
        }
        "skipped" => {
            set(&mut t, "status", "skipped");
            set(&mut t, "skipReason", reason);
            ("skipped", reason.to_owned())
        }
        _ => return Err("Unknown response.".into()),
    };
    touch(&mut t, here);
    let mut log = vec![entry(kind, &t, detail)];
    let mut next = None;
    if matches!(a.kind, "done" | "skipped") {
        let others: Vec<&Record> = others.iter().filter_map(Value::as_object).collect();
        if let Some((n, l)) = next_one(&t, &others, now, here) {
            next = Some(n);
            log.extend(l);
        }
    }
    Ok(Done { task: Value::Object(t), next, log })
}

/// What a look at the reminders found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Due {
    /// The ids of those marked as rung now (`remindedAt`), late ones and those that rang before included.
    pub rung: Vec<String>,
    /// The ids of those to ring.
    pub ring: Vec<String>,
    /// The next ones of their series, made now.
    pub made: Vec<Value>,
    /// What the Log gets, in order.
    pub log: Vec<Value>,
    /// When the next one is, for the alarm.
    pub next: Option<i64>,
}

/// Which reminders are due. `tasks`: all of his that are open, and every one that belongs to a series. `before`: when one rang already although it couldn't be saved, by
/// `its time:its id`; it doesn't ring twice, and its series goes on from then. `off`: what the Log calls this device (`phone`, `PC`).
pub fn due(tasks: &[Value], before: &Record, off: &str, here: &Here<'_>) -> Due {
    let now = here.now;
    let mut all: Vec<Record> = tasks.iter().filter_map(Value::as_object).cloned().collect();
    let mut out = Due::default();
    let mut seen: HashSet<String> = HashSet::new();
    let waits = |t: &Record| text(t, "status") == "planned" && int(t.get("remindedAt")).is_none();
    loop {
        let found = all.iter().position(|t| {
            waits(t) && int(t.get("startAt")).is_some_and(|s| s <= now + EARLY) && !seen.contains(text(t, "id"))
        });
        let Some(i) = found else { break };
        let t = &mut all[i];
        let (id, start) = (text(t, "id").to_owned(), int(t.get("startAt")).unwrap_or(now));
        seen.insert(id.clone());
        set(t, "remindedAt", now);
        let rang = int(before.get(&format!("{start}:{id}")));
        if rang.is_none() {
            if now.saturating_sub(start) <= STALE {
                out.ring.push(id.clone());
            } else {
                out.log.push(entry("note", t, format!("missed: the {off} was off at its time")));
            }
        }
        out.rung.push(id);
        // counted from when it rang, or a day of failed saves would skip that day's
        let others: Vec<&Record> = all.iter().collect();
        if let Some((n, l)) = next_one(&all[i], &others, rang.unwrap_or(now), here) {
            out.log.extend(l);
            all.extend(n.as_object().cloned());
            out.made.push(n);
        }
    }
    out.next = all.iter().filter(|t| waits(t)).filter_map(|t| int(t.get("startAt"))).filter(|s| *s > now).min();
    out
}

fn here<'a>(x: &'a Value, zone: &'a Zone) -> Here<'a> {
    Here { device: x["device"].as_str().unwrap_or(""), now: int(x.get("now")).unwrap_or(0), zone }
}
fn told(r: Result<Done, String>) -> Value {
    match r {
        Ok(d) => json!({ "task": d.task, "next": d.next, "log": d.log }),
        Err(e) => json!({ "error": e }),
    }
}

/// The same for both apps, as JSON. `None`: there is no such rule.
pub fn call(rule: &str, x: &Value, zone: &Zone) -> Option<Value> {
    let here = here(x, zone);
    let s = |k: &str| x[k].as_str().unwrap_or("");
    let list = |k: &str| x[k].as_array().cloned().unwrap_or_default();
    Some(match rule {
        "remind.make" => told(make(
            &New {
                id: s("id"),
                title: s("title"),
                start: int(x.get("startAt")),
                minutes: int(x.get("durationMin")),
                notes: s("notes"),
                priority: x["priority"].as_str().unwrap_or("normal"),
                repeat: s("recurrence"),
                series: x["seriesId"].as_str(),
            },
            &here,
        )),
        "remind.change" => told(change(&x["task"], &x["to"], &here)),
        "remind.cancel" => told(cancel(&x["task"], &here)),
        "remind.answer" => {
            let a = Answer {
                kind: s("kind"),
                minutes: int(x.get("minutes")),
                start: int(x.get("startAt")),
                reason: s("reason"),
            };
            told(answer(&x["task"], &a, &list("others"), &here))
        }
        "remind.due" => {
            let none = Record::new();
            let d = due(&list("tasks"), x["before"].as_object().unwrap_or(&none), s("off"), &here);
            json!({ "rung": d.rung, "ring": d.ring, "made": d.made, "log": d.log, "next": d.next })
        }
        _ => return None,
    })
}
