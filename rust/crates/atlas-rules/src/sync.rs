//! The rules of syncing, apart from files and the network: what changed here, tombstones, who wins a conflict,
//! where to pull from next, how to batch a send, problems in plain words, the shared profile, and "Share My AI Keys".
//!
//! From `desktop/renderer/sync.js`, `desktop/renderer/keyshare.js`, `SyncPlan.kt` and `KeyShare.kt` (cases:
//! `tools/sync-fixtures.json`). The transport and the crypto are phase 2 (`atlas-sync`).
//!
//! Words: "sent" is what the cloud is known to hold of ours (`kind:id` → fingerprint); "dirty" is what changed here
//! and hasn't been sent yet (`kind:id` → `{at, fp}` or a tombstone `{at, del: true}`). The time of the edit travels
//! with a record, so the newest edit wins even if it was made offline and sent hours later.

use crate::js::{self, Obj, js_re};
use serde_json::{Map, Value, json};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fmt::Write as _;

/// Kinds whose absence here means they were deleted (chat and Log entries only when Atlas says so).
pub const IMPLICIT_DELETES: [&str; 2] = ["task", "memory"];
/// Kinds of which only the newest part is kept in sync.
pub const WINDOWED: [&str; 2] = ["chat", "log"];

/// Does this device's unsent edit beat the one from the cloud? Newer wins; a dead heat goes to the higher device id
/// (the cloud uses the same rule).
pub fn mine_wins(my_at: f64, me: &str, their_at: f64, their_device: &str) -> bool {
    my_at > their_at || (my_at == their_at && js_gt(me, their_device))
}

/// JavaScript's `a > b` on strings (UTF-16 code units).
fn js_gt(a: &str, b: &str) -> bool {
    a.encode_utf16().cmp(b.encode_utf16()) == std::cmp::Ordering::Greater
}

/// When a record was last edited, by its own account (0 if it doesn't say).
pub fn own_time(j: &Value) -> f64 {
    ["updatedAt", "at", "createdAt", "updated_ms"].iter().map(|k| js::num_or0(j.get(*k))).fold(0.0, f64::max)
}

/// One record in the synced window: its fingerprint and its own time.
#[derive(Clone, Debug, PartialEq)]
pub struct Local {
    /// Fingerprint of its canonical JSON.
    pub fp: String,
    /// [`own_time`].
    pub own_time: f64,
}

fn kind_of(k: &str) -> &str {
    k.find(':').map_or("", |i| &k[..i])
}

fn is_del(d: Option<&Value>) -> bool {
    d.is_some_and(|d| js::truthy(d.get("del")))
}

/// Notes what changed here since the last sync, before talking to the cloud (`sent` and `dirty` are updated in
/// place). `local`: every record in the synced window; `gone`: deletions Atlas recorded itself (`kind:id` → when);
/// `first`: nothing synced yet (a new link: records keep their own times, so an old copy here can't beat a newer one
/// there); `skip`: kinds that couldn't be read just now (left exactly as they are); `extra_implicit`: more kinds
/// whose absence means deleted.
#[allow(clippy::too_many_arguments)]
pub fn stamp(
    sent: &mut Map<String, Value>,
    dirty: &mut Map<String, Value>,
    local: &[(String, Local)],
    gone: &[(String, f64)],
    now: f64,
    first: bool,
    skip: &[String],
    extra_implicit: &[String],
) {
    let skipped = |k: &str| skip.iter().any(|s| s == kind_of(k));
    let here: HashSet<&str> = local.iter().map(|(k, _)| k.as_str()).collect();
    for (k, l) in local {
        if sent.get(k).and_then(Value::as_str) == Some(l.fp.as_str()) {
            dirty.shift_remove(k);
            continue;
        }
        let d = dirty.get(k);
        if d.is_none_or(|d| {
            !js::truthy(Some(d))
                || js::truthy(d.get("del"))
                || d.get("fp").and_then(Value::as_str) != Some(l.fp.as_str())
        }) {
            let at = if first { l.own_time.max(1.0) } else { now };
            dirty.insert(k.clone(), json!({ "at": js::num(at), "fp": l.fp }));
        }
    }
    for (k, at) in gone {
        if here.contains(k.as_str()) || skipped(k) {
            continue;
        }
        if sent.contains_key(k) || dirty.get(k).is_some_and(|d| js::truthy(Some(d)) && !is_del(Some(d))) {
            dirty.insert(k.clone(), json!({ "at": js::num(*at), "del": true }));
        }
    }
    let implicit = |k: &str| IMPLICIT_DELETES.contains(&kind_of(k)) || extra_implicit.iter().any(|x| x == kind_of(k));
    let keys: Vec<String> = sent.keys().cloned().collect();
    for k in keys {
        if here.contains(k.as_str()) || skipped(&k) {
            continue;
        }
        if is_del(dirty.get(&k)) {
            continue;
        }
        if implicit(&k) {
            dirty.insert(k, json!({ "at": js::num(now), "del": true }));
        } else {
            sent.shift_remove(&k); // scrolled out of the synced window: forgotten here, not deleted there
        }
    }
    let keys: Vec<String> = dirty.keys().cloned().collect();
    for k in keys {
        if here.contains(k.as_str()) || skipped(&k) {
            continue;
        }
        if !is_del(dirty.get(&k)) {
            dirty.shift_remove(&k);
        }
    }
}

/// How far back each pull looks again: two devices sending at the same moment can have their records numbered out
/// of order.
pub const OVERLAP_MS: f64 = 30_000.0;

/// Where to pull from next time. `recent`: pulls made lately as (when, highest number seen). Positions older than
/// [`OVERLAP_MS`] become the kept cursor; a position from the future (the clock was moved back) does too.
pub fn advance(cursor: f64, recent: &[(f64, f64)], now: f64) -> (f64, Vec<(f64, f64)>) {
    let mut c = cursor;
    let mut keep = Vec::new();
    for &(t, rev) in recent {
        if t <= now - OVERLAP_MS || t > now + 60_000.0 {
            c = c.max(rev);
        } else {
            keep.push((t, rev));
        }
    }
    let n = keep.len();
    (c, keep.split_off(n.saturating_sub(20)))
}

/// A record already taken in at this number or later (the overlap pulls it again): skip it.
pub fn already_taken(seen_rev: f64, rev: f64) -> bool {
    rev > 0.0 && seen_rev >= rev
}

/// The cloud refuses a single record longer than 1,500,000 characters; a little room is kept.
pub const MAX_RECORD: usize = 1_400_000;
/// Records per send.
pub const MAX_BATCH: usize = 400;
/// Characters per send (about).
pub const MAX_BATCH_CHARS: usize = 1_800_000;

/// Splits records of these sizes (encrypted length) into sends, as lists of indices.
pub fn batches(sizes: &[usize]) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let mut cur: Vec<usize> = Vec::new();
    let mut chars = 0;
    for (i, &n) in sizes.iter().enumerate() {
        if !cur.is_empty() && (cur.len() >= MAX_BATCH || chars + n > MAX_BATCH_CHARS) {
            out.push(std::mem::take(&mut cur));
            chars = 0;
        }
        cur.push(i);
        chars += n;
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// What went wrong, in plain words: (kind, text, fix).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// offline, paused, refused, outdated, cloud or other.
    pub kind: &'static str,
    /// What to tell the user.
    pub text: String,
    /// What they can do about it, if anything.
    pub fix: Option<&'static str>,
}

/// What went wrong, from the cloud's answer (status 0: no answer at all).
pub fn problem(status: i64, body: &str) -> Problem {
    let b = js::lower(body);
    let p = |kind, text: &str, fix| Problem { kind, text: text.to_owned(), fix };
    if status == 0 {
        return p("offline", "Offline. Changes wait here and go up as soon as you're back online.", None);
    }
    if status == 540 || b.contains("paused") || (b.contains("restore") && b.contains("project")) {
        return p(
            "paused",
            "The sync cloud is asleep: Supabase pauses free projects after a week without use.",
            Some("Open supabase.com, sign in, open the project “Atlas” and choose Restore project. Then tap Sync Now."),
        );
    }
    if status == 401 || status == 403 {
        return p("refused", "The sync cloud turned Atlas away.", Some("Update Atlas on both devices."));
    }
    if status == 404 || b.contains("could not find the function") {
        return p(
            "outdated",
            "The sync cloud doesn't have something this version of Atlas needs.",
            Some("Update Atlas on both devices."),
        );
    }
    if (500..=599).contains(&status) {
        return p("cloud", "The sync cloud is having trouble right now. Atlas keeps trying by itself.", None);
    }
    Problem { kind: "other", text: format!("Couldn't sync (the cloud answered {status})."), fix: None }
}

fn int_or(v: Option<&Value>, d: i64) -> Value {
    let n = js::to_num(v);
    let blank = v.is_none_or(Value::is_null) || v.and_then(Value::as_str) == Some("");
    if n.is_finite() && !blank { js::num(n.trunc()) } else { json!(d) }
}

/// What is the same on both devices: the name and how reminders behave (the look, voice, orb and Hey Atlas stay each
/// device's own). A name that isn't set is left out, so it can never blank the other's.
pub fn profile_of(s: &Value) -> Value {
    let mut o = Obj::new();
    let name = js::trim(&js::str_or_empty(s.get("name"))).to_owned();
    if !name.is_empty() {
        o.insert("name".into(), json!(name));
    }
    let text = |k: &str, d: &str| match s.get(k) {
        None | Some(Value::Null) => json!(d),
        v => json!(js::to_str(v)),
    };
    o.insert("tone".into(), text("tone", "firm"));
    o.insert("quietStart".into(), text("quietStart", "22:30"));
    o.insert("quietEnd".into(), text("quietEnd", "06:30"));
    o.insert("graceMin".into(), int_or(s.get("graceMin"), 15));
    o.insert("followUps".into(), int_or(s.get("followUps"), 1));
    Value::Object(o)
}

/// A profile nobody has touched here (no name, every setting at its default): a fresh install's. It isn't sent, so
/// linking a new device can never reset the name and reminder settings the other device already has.
pub fn untouched_profile(p: &Value) -> bool {
    let is = |k: &str, v: Value| js::strict_eq(p.get(k), Some(&v));
    !js::truthy(p.get("name"))
        && is("tone", json!("firm"))
        && is("quietStart", json!("22:30"))
        && is("quietEnd", json!("06:30"))
        && is("graceMin", json!(15))
        && is("followUps", json!(1))
}

js_re!(HM, r"^\d{1,2}:\d{2}$");

/// The fields of a profile from the other device that may be taken in (an older Atlas sends only the name).
pub fn profile_fields(rec: &Value) -> Value {
    let mut out = Obj::new();
    if !rec.is_object() {
        return Value::Object(out);
    }
    let s = |k: &str| rec.get(k).and_then(Value::as_str);
    let int = |k: &str| rec.get(k).and_then(Value::as_f64).filter(|x| js::is_integer(*x));
    if let Some(n) = s("name").map(js::trim).filter(|n| !n.is_empty() && js::len(n) <= 60) {
        out.insert("name".into(), json!(n));
    }
    if let Some(t) = s("tone").filter(|t| !js::trim(t).is_empty() && js::len(t) <= 20) {
        out.insert("tone".into(), json!(t));
    }
    for k in ["quietStart", "quietEnd"] {
        if let Some(v) = s(k).filter(|v| js::test(&HM, v)) {
            out.insert(k.into(), json!(v));
        }
    }
    if let Some(g) = int("graceMin").filter(|g| (0.0..=240.0).contains(g)) {
        out.insert("graceMin".into(), js::num(g));
    }
    if let Some(f) = int("followUps").filter(|f| (0.0..=10.0).contains(f)) {
        out.insert("followUps".into(), js::num(f));
    }
    Value::Object(out)
}

/// The sync rules this version follows; a device on a lower number is told to update.
pub const PROTOCOL: i64 = 3;
/// How often a device says it's still here.
pub const PRESENCE_EVERY_MS: f64 = 600_000.0;

/// Time to say this device is still here? (A clock that went backwards counts as due.)
pub fn presence_due(last_said: f64, now: f64) -> bool {
    last_said <= 0.0 || now - last_said >= PRESENCE_EVERY_MS || now < last_said
}

/// This device's data has a different device id from the one the last sync saw: it was made anew since.
pub fn fresh_start(last_device: Option<&str>, me: &str) -> bool {
    last_device.is_some_and(|d| !d.is_empty() && d != me)
}

// ---------------------------------------------------------------- where the records come from

/// May sync's place be used with the records that are here now?
///
/// The place says "this device has these", so what is missing reads as deleted by him, on every device. That is only true while
/// the records are the ones the place was saved for, or later ones. They can come from somewhere else: an older database that
/// opens again, a backup, a file that was put back. So both carry a mark: the records get a higher one, on the disk, before the
/// place that describes them is saved with the same. Records with a lower mark than the place are older than it: sync starts over,
/// and nothing that is missing counts as deleted (KEPT-R1).
///
/// 0 is no mark. Neither has one: both are from an Atlas before the marks. Only one has: they aren't from the same hand.
pub fn same_records(place: i64, records: i64) -> bool {
    records >= place && (place > 0 || records <= 0)
}

/// The next mark: higher than both, and higher than any given before (by the clock), also by records or a place that are gone.
pub fn next_mark(place: i64, records: i64, now: i64) -> i64 {
    now.max(place.saturating_add(1)).max(records.saturating_add(1))
}

// ---------------------------------------------------------------- the record fingerprint

/// The same fingerprint text whatever order a record's fields are in (`canonical`): keys sorted as JavaScript sorts
/// them (UTF-16 code units), strings written as `JSON.stringify` writes them, numbers as `String(n)`.
pub fn canonical(v: &Value) -> String {
    let mut out = String::new();
    write_canonical(v, &mut out);
    out
}

fn write_canonical(v: &Value, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&js::num_str(n.as_f64().unwrap_or(f64::NAN))),
        Value::String(s) => quote_units(&s.encode_utf16().collect::<Vec<_>>(), out),
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(x, out);
            }
            out.push(']');
        }
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            out.push('{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                quote_units(&k.encode_utf16().collect::<Vec<_>>(), out);
                out.push(':');
                write_canonical(&o[*k], out);
            }
            out.push('}');
        }
    }
}

/// `JSON.stringify` of a string given as UTF-16 units (lone surrogates written as `\udxxx`, as ES2019 does).
fn quote_units(units: &[u16], out: &mut String) {
    out.push('"');
    let mut i = 0;
    while i < units.len() {
        let u = units[i];
        match u {
            0x22 => out.push_str("\\\""),
            0x5C => out.push_str("\\\\"),
            0x08 => out.push_str("\\b"),
            0x0C => out.push_str("\\f"),
            0x0A => out.push_str("\\n"),
            0x0D => out.push_str("\\r"),
            0x09 => out.push_str("\\t"),
            0xD800..=0xDBFF if units.get(i + 1).is_some_and(|n| (0xDC00..=0xDFFF).contains(n)) => {
                out.extend(char::decode_utf16([u, units[i + 1]]).filter_map(Result::ok));
                i += 1;
            }
            // other control characters, and half of a surrogate pair
            0..=0x1F | 0xD800..=0xDFFF => {
                let _ = write!(out, "\\u{u:04x}");
            }
            _ => out.extend(char::decode_utf16([u]).filter_map(Result::ok)),
        }
        i += 1;
    }
    out.push('"');
}

/// [`canonical`] of a record given as JSON text, which (unlike a Rust string) may hold half of a surrogate pair:
/// JavaScript keeps it, so the fingerprint must too. `None` when the text isn't JSON.
pub fn canonical_text(json_text: &str) -> Option<String> {
    let mut p = Parser { s: json_text.as_bytes(), i: 0 };
    let v = p.value(0)?;
    p.ws();
    if p.i != p.s.len() {
        return None;
    }
    let mut out = String::new();
    v.write(&mut out);
    Some(out)
}

/// Whether `sent` is the note of this very bots' conversation as 0.12.5's PC made it: with an empty `links`, which is no
/// part of the record (SY-R5). It isn't an edit made now: sent as one, it would undo what the other device did to the
/// conversation meanwhile (SY-R8).
pub fn noted_with_links(sent: &str, thread: &Value) -> bool {
    let Value::Object(o) = thread else { return false };
    let mut old = o.clone();
    old.insert("links".into(), Value::Null);
    sent != fingerprint(&canonical(thread)) && sent == fingerprint(&canonical(&Value::Object(old)))
}

/// The SHA-1 fingerprint (hex) of a record's canonical text, as both 0.11 apps compute it.
pub fn fingerprint(canonical: &str) -> String {
    hex(&Sha1::digest(canonical.as_bytes()))
}

fn hex(b: &[u8]) -> String {
    b.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

/// JSON with strings kept as UTF-16 units.
enum Raw {
    Lit(&'static str),
    Num(f64),
    Str(Vec<u16>),
    Arr(Vec<Raw>),
    Obj(Vec<(Vec<u16>, Raw)>),
}

impl Raw {
    fn write(&self, out: &mut String) {
        match self {
            Raw::Lit(l) => out.push_str(l),
            Raw::Num(n) => out.push_str(&js::num_str(*n)),
            Raw::Str(u) => quote_units(u, out),
            Raw::Arr(a) => {
                out.push('[');
                for (i, x) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    x.write(out);
                }
                out.push(']');
            }
            Raw::Obj(o) => {
                // JSON.parse keeps the last of duplicate keys
                let mut keys: Vec<&Vec<u16>> = Vec::new();
                for (k, _) in o {
                    if !keys.contains(&k) {
                        keys.push(k);
                    }
                }
                keys.sort();
                out.push('{');
                for (i, k) in keys.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    quote_units(k, out);
                    out.push(':');
                    if let Some((_, v)) = o.iter().rev().find(|(kk, _)| kk == *k) {
                        v.write(out);
                    }
                }
                out.push('}');
            }
        }
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

/// How deep arrays and objects may nest. Records nest a dozen levels at most; the limit keeps the recursion inside a
/// phone thread's stack (a stack overflow aborts the app, past any catch_unwind), where JSON.parse would go on.
const MAX_DEPTH: usize = 256;

/// A JSON number exactly as RFC 8259 writes it (`-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?`): JSON.parse
/// rejects "+5", "01", "1." and ".5", which Rust's float parser takes.
fn json_number(b: &[u8]) -> bool {
    let digits = |i: &mut usize| {
        let s = *i;
        while b.get(*i).is_some_and(u8::is_ascii_digit) {
            *i += 1;
        }
        *i > s
    };
    let mut i = usize::from(b.first() == Some(&b'-'));
    match b.get(i) {
        Some(b'0') => i += 1,
        Some(b'1'..=b'9') => {
            digits(&mut i);
        }
        _ => return false,
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        if !digits(&mut i) {
            return false;
        }
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if !digits(&mut i) {
            return false;
        }
    }
    i == b.len()
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.s.get(self.i).is_some_and(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }
    fn eat(&mut self, lit: &str) -> bool {
        if self.s[self.i..].starts_with(lit.as_bytes()) {
            self.i += lit.len();
            true
        } else {
            false
        }
    }
    fn value(&mut self, depth: usize) -> Option<Raw> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.ws();
        match *self.s.get(self.i)? {
            b'n' if self.eat("null") => Some(Raw::Lit("null")),
            b't' if self.eat("true") => Some(Raw::Lit("true")),
            b'f' if self.eat("false") => Some(Raw::Lit("false")),
            b'"' => self.string().map(Raw::Str),
            b'[' => {
                self.i += 1;
                let mut a = Vec::new();
                self.ws();
                if self.eat("]") {
                    return Some(Raw::Arr(a));
                }
                loop {
                    a.push(self.value(depth + 1)?);
                    self.ws();
                    if self.eat("]") {
                        return Some(Raw::Arr(a));
                    }
                    if !self.eat(",") {
                        return None;
                    }
                }
            }
            b'{' => {
                self.i += 1;
                let mut o = Vec::new();
                self.ws();
                if self.eat("}") {
                    return Some(Raw::Obj(o));
                }
                loop {
                    self.ws();
                    let k = self.string()?;
                    self.ws();
                    if !self.eat(":") {
                        return None;
                    }
                    o.push((k, self.value(depth + 1)?));
                    self.ws();
                    if self.eat("}") {
                        return Some(Raw::Obj(o));
                    }
                    if !self.eat(",") {
                        return None;
                    }
                }
            }
            _ => {
                let start = self.i;
                while self
                    .s
                    .get(self.i)
                    .is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.' | b'e' | b'E'))
                {
                    self.i += 1;
                }
                let text = &self.s[start..self.i];
                if !json_number(text) {
                    return None;
                }
                std::str::from_utf8(text).ok()?.parse::<f64>().ok().map(Raw::Num)
            }
        }
    }
    fn string(&mut self) -> Option<Vec<u16>> {
        if !self.eat("\"") {
            return None;
        }
        let mut out = Vec::new();
        loop {
            let c = *self.s.get(self.i)?;
            match c {
                b'"' => {
                    self.i += 1;
                    return Some(out);
                }
                b'\\' => {
                    let e = *self.s.get(self.i + 1)?;
                    self.i += 2;
                    match e {
                        b'"' => out.push(0x22),
                        b'\\' => out.push(0x5C),
                        b'/' => out.push(0x2F),
                        b'b' => out.push(0x08),
                        b'f' => out.push(0x0C),
                        b'n' => out.push(0x0A),
                        b'r' => out.push(0x0D),
                        b't' => out.push(0x09),
                        b'u' => {
                            let h = std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?;
                            out.push(u16::from_str_radix(h, 16).ok()?);
                            self.i += 4;
                        }
                        _ => return None,
                    }
                }
                _ => {
                    // the input is a &str and `i` sits on a character boundary
                    let rest = std::str::from_utf8(&self.s[self.i..]).ok()?;
                    let ch = rest.chars().next()?;
                    let mut buf = [0u16; 2];
                    out.extend_from_slice(ch.encode_utf16(&mut buf));
                    self.i += ch.len_utf8();
                }
            }
        }
    }
}

// ---------------------------------------------------------------- "Share My AI Keys"
//
// One record per service: {added: {key: when}, removed: {fingerprint of key: when}}. The devices merge rather than
// overwrite each other, so neither can lose a key: a key stays while its newest "added" is later than its newest
// "removed". Keys are never logged; a removed key is kept only as its fingerprint.

/// A key's fingerprint for the "removed" list (the first 32 hex digits of SHA-256 of "atlas-keyshare:" + key).
pub fn key_fingerprint(key: &str) -> String {
    let d = Sha256::digest(format!("atlas-keyshare:{key}").as_bytes());
    hex(&d)[..32].to_owned()
}

fn newest(a: Option<&Value>, b: Option<&Value>) -> Obj {
    let mut o = Obj::new();
    for m in [a, b] {
        if let Some(Value::Object(m)) = m {
            for (k, t) in m {
                let replace = match o.get(k) {
                    None => true,
                    Some(cur) => js::to_num(Some(t)) > js::to_num(Some(cur)),
                };
                if replace {
                    o.insert(k.clone(), t.clone());
                }
            }
        }
    }
    o
}

/// Both sides' adds and removes together: the newest time of each.
pub fn keys_merge(a: &Value, b: &Value) -> Value {
    json!({ "added": newest(a.get("added"), b.get("added")), "removed": newest(a.get("removed"), b.get("removed")) })
}

/// The keys that are in: added later than they were (last) removed. Sorted.
pub fn keys_present(rec: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(Value::Object(added)) = rec.get("added") {
        for (k, t) in added {
            let r = rec.get("removed").and_then(|r| r.get(key_fingerprint(k)));
            if r.is_none() || js::to_num(Some(t)) > js::to_num(r) {
                out.push(k.clone());
            }
        }
    }
    out.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    out
}

/// Notes adds and removes since last time: the pool `now` against what was `seen` last, stamped `at`.
pub fn keys_observe(rec: &Value, seen: &[String], now: &[String], at: f64) -> Value {
    let mut added = match rec.get("added") {
        Some(Value::Object(o)) => o.clone(),
        _ => Obj::new(),
    };
    let mut removed = match rec.get("removed") {
        Some(Value::Object(o)) => o.clone(),
        _ => Obj::new(),
    };
    // new here (added, or added again after a removal): stamped now
    for k in now {
        if !seen.contains(k) || !added.contains_key(k) {
            added.insert(k.clone(), js::num(at));
        }
    }
    // gone from here since last time: removed now (only its fingerprint is kept, not the key)
    for k in seen {
        if !now.contains(k) {
            removed.insert(key_fingerprint(k), js::num(at));
            added.shift_remove(k);
        }
    }
    json!({ "added": added, "removed": removed })
}
