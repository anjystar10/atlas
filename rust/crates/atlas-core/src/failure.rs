//! # Failures the user can trust (ARCHITECTURE §2.6)
//!
//! Every crate has its own detailed error enum (made with `thiserror`) for its own code to reason about. When an error
//! leaves the core, toward the phone's Kotlin or the PC's UI, it becomes one [`Failure`]: *what kind* of thing went
//! wrong ([`Kind`]), *which service* (Gemini, Supabase, Bybit…), *when it is worth trying again*, and, for a bug, a
//! short id that also appears in the log line.
//!
//! Why one type: the apps then turn a failure into words from one table ([`Failure::words`]), the same on both
//! devices. There is no path that shows the user a raw error, a JSON body or a stack trace, and none that says "done"
//! for something that failed.
//!
//! A `Failure` never carries a message from the outside world (an HTTP error body, a library's error text): those can
//! contain keys, URLs with keys in them, or the user's data. The detail goes to the (scrubbed) log instead, under the
//! same bug id.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// What kind of thing went wrong, in the terms the user cares about.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "what", rename_all = "snake_case")]
pub enum Kind {
    /// No network, or the service's address couldn't be reached at all.
    Offline,
    /// The service was reached but didn't answer in time.
    TimedOut,
    /// The service said "too many requests" (HTTP 429). `retry_after` says when, if it said.
    RateLimited,
    /// The service refused the key or token (401/402/403): it's wrong, revoked, or out of credit.
    KeyRefused,
    /// The service is reachable but failing (5xx, an HTML error page, a body that isn't what it promised).
    ServiceDown,
    /// Atlas won't do this without the user's own yes first (ROADMAP §2, rules 1–2).
    NeedsApproval,
    /// Android or Windows didn't give a permission Atlas needs; the text names it ("the microphone").
    PermissionDenied(String),
    /// What was asked for doesn't exist (a record, a file, a chat).
    NotFound,
    /// It changed somewhere else first (another device, another edit).
    Conflict,
    /// Too large to send or keep (an attachment over a limit, a body over a cap).
    TooBig,
    /// Atlas's own fault. The `id` is in the log line too, so "something went wrong (A7F3)" can be found.
    Bug,
}

/// One failure, ready to cross to the apps. See the module docs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failure {
    /// What went wrong.
    #[serde(flatten)]
    pub kind: Kind,
    /// Which service, in the words the app shows ("Gemini", "sync"); empty when none applies.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub service: String,
    /// When trying again could help, if the service said (Retry-After) or the core knows.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "secs")]
    pub retry_after: Option<Duration>,
    /// A short id for [`Kind::Bug`] (four hex characters), also written in the log line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
}

impl Failure {
    /// A failure of this kind, with no service named yet.
    pub fn new(kind: Kind) -> Self {
        Failure { kind, service: String::new(), retry_after: None, id: String::new() }
    }

    /// Names the service ("Gemini", "sync", "Bybit").
    #[must_use]
    pub fn service(mut self, service: impl Into<String>) -> Self {
        self.service = service.into();
        self
    }

    /// Says when trying again could help.
    #[must_use]
    pub fn retry_after(mut self, after: Duration) -> Self {
        self.retry_after = Some(after);
        self
    }

    /// Atlas's own fault. `detail` goes to the log (scrubbed, like every line) under a fresh short id; the user sees
    /// only "something went wrong (id)". Keep `detail` free of record bodies and prompts anyway.
    pub fn bug(detail: &str) -> Self {
        let id = bug_id();
        tracing::error!(target: "atlas::bug", bug = %id, "{detail}");
        Failure { kind: Kind::Bug, service: String::new(), retry_after: None, id }
    }

    /// The failure an HTTP status means, for a service that answered. `retry_after` is the parsed Retry-After header.
    /// Statuses that aren't errors, and 4xx statuses that mean Atlas sent something wrong, are bugs.
    pub fn from_status(status: u16, retry_after: Option<Duration>) -> Self {
        let kind = match status {
            401..=403 => Kind::KeyRefused,
            404 | 410 => Kind::NotFound,
            408 => Kind::TimedOut,
            409 | 412 => Kind::Conflict,
            413 => Kind::TooBig,
            429 => Kind::RateLimited,
            500..=599 => Kind::ServiceDown,
            _ => return Failure::bug(&format!("unexpected HTTP status {status}")),
        };
        Failure { kind, service: String::new(), retry_after, id: String::new() }
    }

    /// The failure a `reqwest` error means. Its text is never kept (it can contain the URL, and some services take
    /// the key in the URL); only its class is.
    pub fn from_reqwest(e: &reqwest::Error) -> Self {
        if e.is_timeout() {
            Failure::new(Kind::TimedOut)
        } else if e.is_connect() {
            Failure::new(Kind::Offline)
        } else if let Some(status) = e.status() {
            Failure::from_status(status.as_u16(), None)
        } else if e.is_body() || e.is_decode() {
            // the connection broke mid-body or the body wasn't what the headers promised
            Failure::new(Kind::ServiceDown)
        } else if e.is_request() {
            // DNS failures and refused connections arrive here on some platforms
            Failure::new(Kind::Offline)
        } else {
            Failure::bug(&format!("HTTP client error ({})", classify(e)))
        }
    }

    /// The words the apps show for this failure: one table, the same on both devices.
    pub fn words(&self) -> String {
        let svc = if self.service.is_empty() { "The service" } else { self.service.as_str() };
        let again = match self.retry_after {
            Some(d) if d.as_secs() >= 1 => format!(" Try again in {}.", human(d)),
            _ => String::new(),
        };
        match &self.kind {
            Kind::Offline => format!("No connection: {svc} couldn't be reached.{again}"),
            Kind::TimedOut => format!("{svc} took too long to answer.{again}"),
            Kind::RateLimited => format!("{svc} is busy (too many requests).{again}"),
            Kind::KeyRefused => format!("{svc} refused the key. Check it in Settings."),
            Kind::ServiceDown => format!("{svc} is having problems right now.{again}"),
            Kind::NeedsApproval => "This needs your yes first.".to_owned(),
            Kind::PermissionDenied(what) => format!("Atlas needs permission to use {what}."),
            Kind::NotFound => "That wasn't found.".to_owned(),
            Kind::Conflict => "That changed on another device first. Look again, then retry.".to_owned(),
            Kind::TooBig => "That's too big to send.".to_owned(),
            Kind::Bug => format!("Something went wrong on Atlas's side ({}).", self.id),
        }
    }

    /// Whether trying the same thing again later could work (the retry policy's first question).
    pub fn is_transient(&self) -> bool {
        matches!(self.kind, Kind::Offline | Kind::TimedOut | Kind::RateLimited | Kind::ServiceDown)
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.words())
    }
}

impl std::error::Error for Failure {}

/// The kind of a reqwest error, without its text (see [`Failure::from_reqwest`]).
fn classify(e: &reqwest::Error) -> &'static str {
    if e.is_builder() {
        "builder"
    } else if e.is_redirect() {
        "redirect"
    } else if e.is_upgrade() {
        "upgrade"
    } else {
        "other"
    }
}

fn human(d: Duration) -> String {
    let s = d.as_secs();
    if s < 90 {
        format!("{s} s")
    } else if s < 90 * 60 {
        format!("{} min", s.div_ceil(60))
    } else {
        format!("{} h", s.div_ceil(3600))
    }
}

/// Four hex characters, different for every bug in a process and unlikely to repeat across runs. Not a secret and
/// not an identifier of the user: a needle for the log.
fn bug_id() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    #[allow(clippy::cast_possible_truncation)] // only the low bits matter for mixing
    let mut x = (nanos as u64) ^ N.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    // splitmix64's finalizer: spreads every input bit over the output
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    format!("{:04X}", x & 0xFFFF)
}

/// `Option<Duration>` as whole seconds on the wire.
mod secs {
    use std::time::Duration;

    use serde::{Deserialize, Deserializer, Serializer};

    #[allow(clippy::ref_option)] // serde's `with` hands us a reference to the field
    pub fn serialize<S: Serializer>(d: &Option<Duration>, s: S) -> Result<S::Ok, S::Error> {
        match d {
            Some(d) => s.serialize_u64(d.as_secs()),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Duration>, D::Error> {
        Ok(Option::<u64>::deserialize(d)?.map(Duration::from_secs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_map_to_kinds() {
        assert_eq!(Failure::from_status(401, None).kind, Kind::KeyRefused);
        assert_eq!(Failure::from_status(403, None).kind, Kind::KeyRefused);
        assert_eq!(Failure::from_status(429, Some(Duration::from_secs(7))).retry_after, Some(Duration::from_secs(7)));
        assert_eq!(Failure::from_status(503, None).kind, Kind::ServiceDown);
        assert_eq!(Failure::from_status(529, None).kind, Kind::ServiceDown);
        assert_eq!(Failure::from_status(413, None).kind, Kind::TooBig);
        let b = Failure::from_status(400, None);
        assert_eq!(b.kind, Kind::Bug);
        assert_eq!(b.id.len(), 4);
    }

    #[test]
    fn words_never_empty_and_name_the_service() {
        let f = Failure::new(Kind::RateLimited).service("Gemini").retry_after(Duration::from_secs(30));
        assert_eq!(f.words(), "Gemini is busy (too many requests). Try again in 30 s.");
        assert_eq!(f.to_string(), f.words());
        assert!(Failure::bug("x").words().starts_with("Something went wrong on Atlas's side ("));
        assert_eq!(
            Failure::new(Kind::PermissionDenied("the microphone".into())).words(),
            "Atlas needs permission to use the microphone."
        );
    }

    #[test]
    fn json_shape_is_stable() {
        let f = Failure::new(Kind::RateLimited).service("sync").retry_after(Duration::from_secs(5));
        let j = serde_json::to_string(&f).unwrap_or_default();
        assert_eq!(j, r#"{"kind":"rate_limited","service":"sync","retry_after":5}"#);
        let p = Failure::new(Kind::PermissionDenied("contacts".into()));
        let j = serde_json::to_string(&p).unwrap_or_default();
        assert_eq!(j, r#"{"kind":"permission_denied","what":"contacts"}"#);
        let back: Failure = serde_json::from_str(&j).unwrap_or_else(|_| Failure::bug("parse"));
        assert_eq!(back, p);
    }

    #[test]
    fn bug_ids_differ() {
        let ids: std::collections::HashSet<String> = (0..50).map(|_| bug_id()).collect();
        assert!(ids.len() > 40, "{}", ids.len());
    }
}
