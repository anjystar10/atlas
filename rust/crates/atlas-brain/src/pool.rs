//! # Key pool and KeyRouter
//!
//! Direct port of `KeyRouter.kt` and the key pool rules from `Providers.kt`:
//! - Persistent first: transient errors (`408`, `429`, `500`, `502`, `503`, `504`, `529`, offline) retry on the same
//!   key up to [`RETRIES`] times before switching.
//! - Key problems (`401`, `402`, `403`, or `400` matching [`key_problem`]) switch immediately.
//! - When all keys on a service are exhausted, the router signals [`RouterError::SwitchService`] unless
//!   `dont_switch` is on (in which case it waits out [`WAIT_OUT_MS`] on 429s when no long daily wait was reported).
//! - Keys are stored in [`Secret`] so `Debug`/`Display` always print `[redacted]`.

use std::collections::HashSet;
use std::future::Future;
use std::sync::LazyLock;
use std::time::Duration;

use atlas_core::Secret;
use jiff::{Timestamp, tz::TimeZone};
use regex::Regex;

use crate::catalog::Provider;

/// Maximum retries on the same key for transient failures.
pub const RETRIES: usize = 3;
/// Default backoff waits (ms) for busy servers / network failures.
pub const RETRY_WAITS_MS: [u64; RETRIES] = [2_000, 5_000, 10_000];
/// Default backoff waits (ms) for 429 limits with no hint from the service.
pub const LIMIT_WAITS_MS: [u64; RETRIES] = [5_000, 15_000, 40_000];
/// Longest wait hint (ms) Atlas will honour before moving on to the next key.
pub const MAX_HINT_MS: u64 = 60_000;
/// Waits (ms) when a 429 has nowhere else to go (no other key/service, or `dont_switch` is on).
pub const WAIT_OUT_MS: [u64; 2] = [30_000, 60_000];

/// How a provider error should be handled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Transient error: retry may succeed.
    Passing,
    /// The key itself is invalid, revoked, or out of credit.
    Key,
    /// Non-retryable request or content error.
    Other,
}

/// One failure reported by a provider call inside the router.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallFailure {
    /// User-safe, already-scrubbed message.
    pub message: String,
    /// HTTP status code (0 if no HTTP response was received).
    pub code: u16,
    /// Whether the network call failed before getting an HTTP response.
    pub offline: bool,
    /// Server-requested wait in milliseconds (0 if none).
    pub retry_after_ms: u64,
    /// True when no connection was made, so not a byte of the request left this device: another way to connect may try it
    /// without anything happening twice (P3-R19). False whenever that isn't certain.
    pub not_sent: bool,
    /// What the service answered when it didn't accept the request (400, 422), with the keys out of it: the phone looks in it
    /// whether the wish for no thinking was the reason. Never shown.
    pub body: String,
    /// The answer came and was empty; `Some(true)`: all it held was the model's thinking.
    pub empty: Option<bool>,
}

impl CallFailure {
    /// Creates a new failure.
    pub fn new(message: impl Into<String>, code: u16, offline: bool, retry_after_ms: u64) -> Self {
        Self {
            message: atlas_core::scrub::scrub(&message.into()).into_owned(),
            code,
            offline,
            retry_after_ms,
            not_sent: false,
            body: String::new(),
            empty: None,
        }
    }

    /// The same failure, as an empty answer. `thought`: there was thinking in its text, and nothing else.
    #[must_use]
    pub fn empty_answer(self, thought: bool) -> Self {
        Self { empty: Some(thought), ..self }
    }

    /// The same failure, with what the service said when it didn't accept the request.
    #[must_use]
    pub fn refused_with(self, body: &str) -> Self {
        if matches!(self.code, 400 | 422) { Self { body: body.to_owned(), ..self } } else { self }
    }

    /// The same failure, marked as one where nothing was sent.
    #[must_use]
    pub fn nothing_sent(self) -> Self {
        Self { not_sent: true, ..self }
    }
}

/// Result of running a call through [`route`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RouterError {
    /// All ready keys for this service are exhausted; caller should switch to `to`.
    SwitchService {
        /// Next provider with a ready key (boxed to keep `Result` small).
        to: Box<Provider>,
        /// Plain explanation of why Atlas is switching.
        why: String,
    },
    /// Call failed with no further fallback available.
    Failed(CallFailure),
}

/// One key in a service's pool. Stored secrets print `[redacted]` and cannot be serialized directly.
#[derive(Clone, Debug)]
pub struct KeyEntry {
    /// The API key (never logged or displayed).
    pub key: Secret<String>,
    /// Epoch milliseconds until which this key rests (0 = ready).
    pub rest_until: i64,
    /// True if the service rejected this key as invalid/revoked.
    pub bad: bool,
    /// Consecutive rate-limit/credit failure count for exponential rest backoff.
    pub fails: u32,
    /// Last scrubbed short problem description (max 160 chars).
    pub problem: String,
}

impl KeyEntry {
    /// Creates a fresh ready key entry.
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: Secret::new(key.into()), rest_until: 0, bad: false, fails: 0, problem: String::new() }
    }

    /// Whether this key can be used at `now_ms`.
    pub fn usable(&self, now_ms: i64) -> bool {
        !self.bad && self.rest_until <= now_ms
    }

    /// Exposes the raw key for request headers only.
    pub fn expose(&self) -> &str {
        self.key.expose_secret()
    }
}

/// A service's key pool operations (matches `KeyRouter.Pool` and `Providers.kt` rules).
pub trait Pool {
    /// Returns a ready key for `service_id` other than `except`, if one exists.
    fn ready_key(&mut self, service_id: &str, except: &str) -> Option<String>;
    /// Marks `key` as resting or bad after failing with `code`.
    fn rest(&mut self, service_id: &str, key: &str, code: u16, problem: &str, wait_ms: u64);
    /// Clears failure counters after `key` succeeds.
    fn worked(&mut self, service_id: &str, key: &str);
    /// Returns the next fallback provider with a ready key, if any.
    fn fallback(&self, except: &str) -> Option<Provider>;
    /// Whether "Don't Switch Services" is enabled.
    fn dont_switch(&self) -> bool;
}

/// Applies `Providers.rest` backoff rules to a single [`KeyEntry`].
pub fn apply_rest(entry: &mut KeyEntry, code: u16, problem: &str, wait_ms: u64, now_ms: i64) {
    const SIX_HOURS_MS: i64 = 6 * 3_600_000;
    const DAY_MS: i64 = 24 * 3_600_000;
    const BASE_REST_MS: i64 = 120_000;

    match code {
        401 | 403 | 400 => {
            entry.bad = true;
        }
        402 => {
            entry.rest_until = now_ms.saturating_add(SIX_HOURS_MS);
        }
        _ => {
            entry.fails = entry.fails.saturating_add(1);
            let shift = entry.fails.saturating_sub(1).min(10);
            let exp_ms = (BASE_REST_MS << shift).min(DAY_MS);
            let hint_ms = i64::try_from(wait_ms).unwrap_or(DAY_MS).clamp(0, DAY_MS);
            entry.rest_until = now_ms.saturating_add(exp_ms.max(hint_ms));
        }
    }
    let scrubbed = atlas_core::scrub::scrub(problem);
    entry.problem = scrubbed.chars().take(160).collect();
}

/// Clears failure count and last problem on a key that succeeded.
pub fn apply_worked(entry: &mut KeyEntry) {
    if entry.fails != 0 || !entry.problem.is_empty() {
        entry.fails = 0;
        entry.problem.clear();
    }
}

/// Whether a 400 error message actually blames the API key (matches `KeyRouter.keyProblem` and `brain.js`).
pub fn key_problem(message: &str) -> bool {
    static RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(r"(?i)key isn't valid|(?:^|[^A-Za-z0-9_])api[ _-]?(?:key|token)(?:$|[^A-Za-z0-9_])").ok()
    });
    RE.as_ref().is_some_and(|re| re.is_match(message))
}

/// Classifies a failure into [`Cause::Key`], [`Cause::Passing`], or [`Cause::Other`].
pub fn cause(code: u16, offline: bool, message: &str) -> Cause {
    if code == 401 || code == 403 || code == 402 || (code == 400 && key_problem(message)) {
        Cause::Key
    } else if matches!(code, 408 | 429 | 500 | 502 | 503 | 504 | 529) || offline {
        Cause::Passing
    } else {
        Cause::Other
    }
}

/// Extracts how long the server asked us to wait (ms), or `0` if absent.
/// Checks `Retry-After` header (seconds), Gemini `"retryDelay": "37s"`, and phrases like `"try again in 1m30s"`.
pub fn retry_hint(body: Option<&str>, header: Option<&str>) -> u64 {
    static RETRY_DELAY: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r#""retryDelay"[ \t\r\n]*:[ \t\r\n]*"([0-9.]+)s""#).ok());
    static HINT: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)(?:try again|retry)(?: after| in)?[ \t\r\n]+",
            r"([0-9]+(?:\.[0-9]+)?)[ \t\r\n]*",
            r"(ms|milliseconds?|s|secs?|seconds?|minutes?|mins?|m)",
            r"(?:[ \t\r\n]*([0-9]+(?:\.[0-9]+)?)[ \t\r\n]*(ms|milliseconds?|s|secs?|seconds?)?)?",
            r"(?:$|[^A-Za-z0-9_])",
        ))
        .ok()
    });
    if let Some(h) = header
        && let Ok(secs) = h.trim().parse::<f64>()
        && secs.is_finite()
        && secs > 0.0
    {
        return secs_to_ms(secs);
    }
    let Some(b) = body else {
        return 0;
    };
    if let Some(caps) = RETRY_DELAY.as_ref().and_then(|re| re.captures(b))
        && let Some(secs) = caps.get(1).and_then(|m| m.as_str().parse::<f64>().ok())
        && secs.is_finite()
        && secs >= 0.0
    {
        return secs_to_ms(secs);
    }
    if let Some(re) = HINT.as_ref() {
        for caps in re.captures_iter(b) {
            let Some(n1) = caps.get(1).and_then(|m| m.as_str().parse::<f64>().ok()) else {
                continue;
            };
            let u1 = caps.get(2).map_or("", |m| m.as_str()).to_ascii_lowercase();
            let is_minutes = !u1.starts_with("ms") && !u1.starts_with("milli") && u1.starts_with('m');
            let first_ms = if u1.starts_with("ms") || u1.starts_with("milli") {
                secs_to_ms(n1 / 1000.0)
            } else if is_minutes {
                secs_to_ms(n1 * 60.0)
            } else {
                secs_to_ms(n1)
            };
            let second_ms = if is_minutes && let Some(n2) = caps.get(3).and_then(|m| m.as_str().parse::<f64>().ok()) {
                let u2 = caps.get(4).map_or("", |m| m.as_str()).to_ascii_lowercase();
                if u2.starts_with("ms") || u2.starts_with("milli") { secs_to_ms(n2 / 1000.0) } else { secs_to_ms(n2) }
            } else {
                0
            };
            let total = first_ms.saturating_add(second_ms);
            if total > 0 {
                return total;
            }
        }
    }
    0
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn secs_to_ms(secs: f64) -> u64 {
    let ms = (secs * 1000.0).min(86_400_000.0);
    if ms.is_finite() && ms > 0.0 { ms as u64 } else { 0 }
}

/// Computes milliseconds until midnight Pacific time when `body` contains a Gemini `PerDay` quota ID.
/// Returns `0` if this is not a daily quota limit.
pub fn daily_reset_ms(body: Option<&str>, now_ms: i64) -> u64 {
    static DAILY: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r#""quotaId"[ \t\r\n]*:[ \t\r\n]*"[A-Za-z]*PerDay"#).ok());
    let Some(b) = body else {
        return 0;
    };
    if !DAILY.as_ref().is_some_and(|re| re.is_match(b)) {
        return 0;
    }
    let Ok(tz) = TimeZone::get("America/Los_Angeles") else {
        return 60_000;
    };
    let Ok(ts) = Timestamp::from_millisecond(now_ms) else {
        return 60_000;
    };
    let dt = tz.to_datetime(ts);
    let Ok(tomorrow) = dt.date().tomorrow() else {
        return 60_000;
    };
    let Ok(next_midnight) = tz.to_ambiguous_zoned_datetime(tomorrow.at(0, 0, 0, 0)).compatible() else {
        return 60_000;
    };
    let diff = next_midnight.timestamp().as_millisecond().saturating_sub(now_ms);
    u64::try_from(diff.max(60_000)).unwrap_or(60_000)
}

/// Computes how long to wait before retry `attempt` (1-based), and whether the wait came from the server's hint.
pub fn wait_for(code: u16, retry_after_ms: u64, attempt: usize) -> (u64, bool) {
    if (1..=MAX_HINT_MS).contains(&retry_after_ms) && (code == 429 || code == 503) {
        return (retry_after_ms.max(500), true);
    }
    let idx = attempt.saturating_sub(1).min(RETRIES - 1);
    let table = if code == 429 { LIMIT_WAITS_MS } else { RETRY_WAITS_MS };
    (table[idx], false)
}

/// Runs a model call through the KeyRouter policy, matching `KeyRouter.run` in Kotlin.
///
/// `sleep` and `on_status` are injected so tests run instantaneously without real timers.
pub async fn route<T, P, Sleep, SleepFut, Call, CallFut, Status>(
    pool: &mut P,
    provider: &Provider,
    mut current_key: String,
    mut on_key_change: impl FnMut(&str),
    mut on_status: Status,
    mut sleep: Sleep,
    mut call: Call,
) -> Result<T, RouterError>
where
    P: Pool,
    Status: FnMut(Option<&str>),
    Sleep: FnMut(Duration) -> SleepFut,
    SleepFut: Future<Output = ()>,
    Call: FnMut(&str) -> CallFut,
    CallFut: Future<Output = Result<T, CallFailure>>,
{
    let mut retries = 0usize;
    let mut waited_out = 0usize;
    let mut rested: HashSet<String> = HashSet::new();

    loop {
        match call(&current_key).await {
            Ok(val) => {
                pool.worked(&provider.id, &current_key);
                return Ok(val);
            }
            Err(f) => {
                let c = cause(f.code, f.offline, &f.message);
                if c == Cause::Other {
                    return Err(RouterError::Failed(f));
                }
                let too_long = f.retry_after_ms > MAX_HINT_MS;
                if c == Cause::Passing && retries < RETRIES && !too_long {
                    retries += 1;
                    let (ms, asked) = wait_for(f.code, f.retry_after_ms, retries);
                    let secs = ms.div_ceil(1000);
                    let status = if asked {
                        format!("{} asked me to wait {secs} s ({retries} of {RETRIES})", provider.name)
                    } else if f.code == 429 {
                        format!("Waiting for {}'s limit, {secs} s ({retries} of {RETRIES})", provider.name)
                    } else if f.offline {
                        format!("Can't reach {}, trying again ({retries} of {RETRIES})", provider.name)
                    } else {
                        format!("{} is busy, trying again ({retries} of {RETRIES})", provider.name)
                    };
                    on_status(Some(&status));
                    sleep(Duration::from_millis(ms)).await;
                    on_status(None);
                    continue;
                }
                if f.offline {
                    return Err(RouterError::Failed(f));
                }
                if c == Cause::Key || f.code == 429 {
                    if rested.insert(current_key.clone()) {
                        pool.rest(&provider.id, &current_key, f.code, &f.message, f.retry_after_ms);
                    }
                    if let Some(next) = pool.ready_key(&provider.id, &current_key)
                        && !rested.contains(&next)
                    {
                        current_key = next;
                        on_key_change(&current_key);
                        retries = 0;
                        let status = format!("Switching to another {} key", provider.name);
                        on_status(Some(&status));
                        sleep(Duration::from_millis(300)).await;
                        on_status(None);
                        continue;
                    }
                }
                let other = pool.fallback(&provider.id);
                let stay = pool.dont_switch();
                if let Some(to) = other.as_ref()
                    && !stay
                {
                    let why = if c == Cause::Key || f.code == 429 {
                        format!("All your {} keys are used up for now.", provider.name)
                    } else {
                        format!("{} kept failing (tried {RETRIES} times).", provider.name)
                    };
                    return Err(RouterError::SwitchService { to: Box::new(to.clone()), why });
                }
                if f.code == 429 && waited_out < WAIT_OUT_MS.len() && !too_long {
                    let wait_ms = WAIT_OUT_MS[waited_out];
                    waited_out += 1;
                    let status = format!("Waiting for {}'s limit to reset", provider.name);
                    on_status(Some(&status));
                    sleep(Duration::from_millis(wait_ms)).await;
                    on_status(None);
                    continue;
                }
                let msg = give_up(provider, &f, c, stay && other.is_some(), too_long);
                return Err(RouterError::Failed(CallFailure::new(msg, f.code, false, 0)));
            }
        }
    }
}

fn give_up(provider: &Provider, f: &CallFailure, c: Cause, stayed: bool, long_wait: bool) -> String {
    let base = if f.message.is_empty() { format!("{} failed.", provider.name) } else { f.message.clone() };
    let name = &provider.name;
    if stayed && f.code == 429 && long_wait {
        format!(
            "{base} Don't Switch Services is on, so I stayed on {name}. Add another {name} key in Me → Brain to carry on sooner."
        )
    } else if stayed && f.code == 429 {
        format!(
            "{name}'s limit is used up for now. Don't Switch Services is on, so I stayed on {name}: try again in a few minutes, or add another {name} key in Me → Brain."
        )
    } else if stayed && c == Cause::Key {
        format!(
            "{base} Don't Switch Services is on, so I didn't move to another service. Add another {name} key in Me → Brain."
        )
    } else if stayed {
        format!("{base} I tried {RETRIES} times. Don't Switch Services is on, so I didn't move to another service.")
    } else if c == Cause::Key || f.code == 429 {
        format!("{base} (No other key is ready: add more in Me → Brain.)")
    } else {
        format!("{base} I tried {RETRIES} times.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::built_in;

    #[test]
    fn key_problem_and_cause_match_kotlin() {
        assert!(key_problem("API key not valid. Please pass a valid API key."));
        assert!(key_problem("That Gemini key isn't valid."));
        assert!(key_problem("Invalid api_token supplied"));
        assert!(!key_problem("unknown tool press_key"));
        assert!(!key_problem("missing keywords field"));

        assert_eq!(cause(401, false, ""), Cause::Key);
        assert_eq!(cause(402, false, ""), Cause::Key);
        assert_eq!(cause(403, false, ""), Cause::Key);
        assert_eq!(cause(400, false, "API key expired"), Cause::Key);
        assert_eq!(cause(400, false, "bad keywords"), Cause::Other);
        assert_eq!(cause(429, false, ""), Cause::Passing);
        assert_eq!(cause(529, false, ""), Cause::Passing);
        assert_eq!(cause(408, false, ""), Cause::Passing);
        assert_eq!(cause(0, true, ""), Cause::Passing);
    }

    #[test]
    fn retry_hints_parsed() {
        assert_eq!(retry_hint(None, Some("12")), 12_000);
        assert_eq!(retry_hint(Some(r#"{"retryDelay": "37s"}"#), None), 37_000);
        assert_eq!(retry_hint(Some("Please retry in 1.5 seconds."), None), 1_500);
        assert_eq!(retry_hint(Some("try again in 1m30s"), None), 90_000);
        assert_eq!(retry_hint(Some("retry after 500ms"), None), 500);
        assert_eq!(retry_hint(Some("retry 5"), None), 0);
    }

    #[test]
    fn daily_reset_detects_per_day_quota() {
        let body = r#"{"error":{"details":[{"violations":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}]}}"#;
        let ms = daily_reset_ms(Some(body), 1_700_000_000_000);
        assert!((60_000..=25 * 3_600_000).contains(&ms), "got {ms}");
        assert_eq!(daily_reset_ms(Some(r#"{"quotaId":"PerMinute"}"#), 1_700_000_000_000), 0);
    }

    #[test]
    fn key_router_kt_parity_cases() {
        // causes() from KeyRouterTest.kt
        assert_eq!(cause(429, false, ""), Cause::Passing);
        assert_eq!(cause(503, false, ""), Cause::Passing);
        assert_eq!(cause(0, true, "timed out"), Cause::Passing);
        assert_eq!(cause(401, false, ""), Cause::Key);
        assert_eq!(cause(402, false, ""), Cause::Key);
        assert_eq!(cause(400, false, "That Gemini key isn't valid."), Cause::Key);
        assert_eq!(cause(400, false, "bad request: model"), Cause::Other);
        assert_eq!(cause(404, false, ""), Cause::Other);
        assert_eq!(
            cause(400, false, "Gemini didn't accept the request: API key expired. Please renew the API key."),
            Cause::Key
        );
        assert_eq!(
            cause(
                400,
                false,
                "Groq didn't accept the request: tool call validation failed: parameters for tool press_key did not match schema"
            ),
            Cause::Other
        );
        assert_eq!(
            cause(
                400,
                false,
                "OpenAI didn't accept the request: Invalid schema for function 'search': 'keywords' is not valid"
            ),
            Cause::Other
        );
        assert_eq!(
            crate::types::explain_common(
                "Groq",
                400,
                r#"{"error":{"message":"tool call validation failed: parameters for tool press_key did not match schema: invalid"}}"#
            ),
            "Groq didn't accept the request: tool call validation failed: parameters for tool press_key did not match schema: invalid"
        );
        assert_eq!(
            crate::types::explain_common("Cohere", 400, r#"{"message":"invalid api token"}"#),
            "That Cohere key isn't valid. Check it in Me."
        );

        // hintsFromTheService() - all 12 assertions from KeyRouterTest.kt
        let gem = r#"{"error":{"code":429,"message":"Quota exceeded","details":[{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"37s"}]}}"#;
        assert_eq!(retry_hint(Some(gem), None), 37_000);
        assert_eq!(retry_hint(Some("Rate limit reached. Please try again in 20s."), None), 20_000);
        assert_eq!(retry_hint(Some("Please retry in 1.5 seconds"), None), 1_500);
        assert_eq!(retry_hint(Some("Please retry after 20 seconds."), None), 20_000);
        assert_eq!(retry_hint(Some("try again in 1m30s"), None), 90_000);
        assert_eq!(retry_hint(Some("try again in 1m30"), None), 90_000);
        assert_eq!(retry_hint(Some("Please try again in 500ms."), None), 500);
        assert_eq!(retry_hint(Some("retry in 500ms 12"), None), 500);
        assert_eq!(retry_hint(Some("Try again in 2 minutes."), None), 120_000);
        assert_eq!(retry_hint(Some("Please retry later. Or try again in 12s"), None), 12_000);
        assert_eq!(retry_hint(Some("{}"), Some("8")), 8_000);
        assert_eq!(retry_hint(Some("Please retry later."), None), 0);
        assert_eq!(retry_hint(Some("retry after 20"), Some("Wed, 21 Oct 2026 07:28:00 GMT")), 0);
        assert_eq!(retry_hint(None, None), 0);

        // geminisDailyLimitWaitsUntilMidnightPacific()
        let daily_body = r#"{"error":{"code":429,"message":"You exceeded your current quota, please check your plan and billing details.","status":"RESOURCE_EXHAUSTED","details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaMetric":"generativelanguage.googleapis.com/generate_content_free_tier_requests","quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier","quotaDimensions":{"location":"global","model":"gemini-3.8-flash"},"quotaValue":"250"}]},{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"1s"}]}}"#;
        let minute_body = r#"{"error":{"code":429,"status":"RESOURCE_EXHAUSTED","details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerMinutePerProjectPerModel-FreeTier"}]},{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"37s"}]}}"#;
        let now = "2026-11-25T10:00:00Z".parse::<Timestamp>().unwrap().as_millisecond();
        assert_eq!(daily_reset_ms(Some(daily_body), now), 22 * 3_600_000);
        assert_eq!(daily_reset_ms(Some(minute_body), now), 0);
        assert_eq!(daily_reset_ms(None, now), 0);
        let july = "2026-07-01T06:00:00Z".parse::<Timestamp>().unwrap().as_millisecond();
        assert_eq!(daily_reset_ms(Some(daily_body), july), 3_600_000);
        let said = crate::gemini::explain_in_zone(429, daily_body, now, Some("Africa/Lagos"));
        assert!(said.starts_with("Today's free Gemini limit") && said.contains("resets at 09:00 your time"), "{said}");
        assert!(crate::gemini::explain_in_zone(429, minute_body, now, Some("Africa/Lagos")).contains("Wait a minute"));
    }

    async fn run_seq(
        pool: &mut FakePool,
        fails: Vec<CallFailure>,
    ) -> (Result<&'static str, RouterError>, Vec<u64>, Vec<String>) {
        let provider = built_in().into_iter().next().unwrap();
        let mut active = pool.keys[0].expose().to_owned();
        let mut waits = Vec::new();
        let mut used = Vec::new();
        let mut idx = 0usize;
        let out = route(
            pool,
            &provider,
            active.clone(),
            |k| active = k.to_owned(),
            |_| {},
            |d| {
                waits.push(u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
                async {}
            },
            |k| {
                used.push(k.to_owned());
                let next_err = if idx < fails.len() {
                    let e = fails[idx].clone();
                    idx += 1;
                    Some(e)
                } else {
                    None
                };
                async move { if let Some(e) = next_err { Err(e) } else { Ok("ok") } }
            },
        )
        .await;
        (out, waits, used)
    }

    #[tokio::test]
    async fn router_behaviors_match_key_router_test_kt() {
        let list = built_in();
        let groq = list.iter().find(|p| p.id == "groq").unwrap().clone();
        let busy = || CallFailure::new("Gemini is having trouble right now (503).", 503, false, 0);
        let limit = || CallFailure::new("The Gemini limit is used up for now.", 429, false, 0);

        // busyServerIsRetriedThreeTimesOnTheSameKey
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1"), KeyEntry::new("k2")],
            fallback: Some(groq.clone()),
            dont_switch: false,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let (out, waits, used) = run_seq(&mut pool, vec![busy(), busy(), busy()]).await;
        assert_eq!(out.unwrap(), "ok");
        assert_eq!(used, vec!["k1", "k1", "k1", "k1"]);
        assert_eq!(waits, vec![2_000, 5_000, 10_000]);
        assert!(pool.rested.is_empty());

        // aFourthLimitMovesToTheNextKey
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1"), KeyEntry::new("k2")],
            fallback: Some(groq.clone()),
            dont_switch: false,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let (out, _waits, used) = run_seq(&mut pool, vec![limit(), limit(), limit(), limit()]).await;
        assert_eq!(out.unwrap(), "ok");
        assert_eq!(used, vec!["k1", "k1", "k1", "k1", "k2"]);
        assert_eq!(pool.rested, vec![("k1".into(), 429)]);

        // aTurnedDownKeySwitchesAtOnce
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1"), KeyEntry::new("k2")],
            fallback: Some(groq.clone()),
            dont_switch: false,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let (out, waits, used) = run_seq(&mut pool, vec![CallFailure::new("denied", 401, false, 0)]).await;
        assert_eq!(out.unwrap(), "ok");
        assert_eq!(used, vec!["k1", "k2"]);
        assert!(waits.iter().all(|&w| w < 2_000));

        // noKeysLeftSwitchesServiceAfterTheRetries
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1")],
            fallback: Some(groq.clone()),
            dont_switch: false,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let (out, _, _) = run_seq(&mut pool, (0..10).map(|_| limit()).collect()).await;
        assert!(matches!(out, Err(RouterError::SwitchService { to, .. }) if to.id == "groq"));
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1")],
            fallback: Some(groq.clone()),
            dont_switch: false,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let (out, _, _) = run_seq(&mut pool, (0..10).map(|_| busy()).collect()).await;
        assert!(matches!(out, Err(RouterError::SwitchService { to, .. }) if to.id == "groq"));

        // dontSwitchStaysAndSaysSo
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1")],
            fallback: Some(groq.clone()),
            dont_switch: true,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let (out, waits, _) = run_seq(&mut pool, (0..20).map(|_| limit()).collect()).await;
        let Err(RouterError::Failed(f)) = out else {
            panic!("expected failure");
        };
        assert!(f.message.contains("Don't Switch Services is on"));
        assert_eq!(f.code, 429);
        assert_eq!(waits, vec![5_000, 15_000, 40_000, 30_000, 60_000]);

        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1"), KeyEntry::new("k2")],
            fallback: Some(groq.clone()),
            dont_switch: true,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let (out, _, used) = run_seq(&mut pool, vec![limit(), limit(), limit(), limit()]).await;
        assert_eq!(out.unwrap(), "ok");
        assert_eq!(used.last().map(String::as_str), Some("k2"));

        // offlineGoesBackToTheCallerAfterRetries
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1"), KeyEntry::new("k2")],
            fallback: Some(groq.clone()),
            dont_switch: false,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let (out, _, used) =
            run_seq(&mut pool, (0..10).map(|_| CallFailure::new("No internet connection.", 0, true, 0)).collect())
                .await;
        assert!(matches!(out, Err(RouterError::Failed(f)) if f.offline));
        assert_eq!(used.len(), 4);

        // otherErrorsAreNotRetried
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1")],
            fallback: Some(groq.clone()),
            dont_switch: false,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let (out, _, used) =
            run_seq(&mut pool, vec![CallFailure::new("Gemini doesn't know that model", 404, false, 0)]).await;
        assert!(matches!(out, Err(RouterError::Failed(f)) if f.code == 404));
        assert_eq!(used.len(), 1);

        // theServicesOwnWaitIsUsed
        let asked = || CallFailure::new("limit", 429, false, 37_000);
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1"), KeyEntry::new("k2")],
            fallback: Some(groq.clone()),
            dont_switch: false,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let (out, waits, used) = run_seq(&mut pool, vec![asked(), asked(), asked()]).await;
        assert_eq!(out.unwrap(), "ok");
        assert_eq!(waits, vec![37_000, 37_000, 37_000]);
        assert_eq!(used, vec!["k1", "k1", "k1", "k1"]);

        // long wait (> 60 s) moves on at once
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1"), KeyEntry::new("k2")],
            fallback: Some(groq.clone()),
            dont_switch: false,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let (out, waits, used) = run_seq(&mut pool, vec![CallFailure::new("limit", 429, false, 3_600_000)]).await;
        assert_eq!(out.unwrap(), "ok");
        assert_eq!(used, vec!["k1", "k2"]);
        assert!(waits.iter().all(|&w| w < 2_000));

        // overloadedAndTimedOutAreRetried (529, 408)
        assert_eq!(cause(529, false, "Claude is having trouble right now (529). Try again shortly."), Cause::Passing);
        assert_eq!(cause(408, false, ""), Cause::Passing);
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1")],
            fallback: Some(groq.clone()),
            dont_switch: false,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let overload = || CallFailure::new("Claude is having trouble right now (529).", 529, false, 0);
        let (out, waits, used) = run_seq(&mut pool, vec![overload(), overload()]).await;
        assert_eq!(out.unwrap(), "ok");
        assert_eq!(used, vec!["k1", "k1", "k1"]);
        assert_eq!(waits, vec![2_000, 5_000]);

        // aLongWaitMovesOnAtOnceAndRestsTheKeyThatLong (including dontSwitch)
        let daily =
            || CallFailure::new("Today's free Gemini limit is used up for this key.", 429, false, 22 * 3_600_000);
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1")],
            fallback: Some(groq),
            dont_switch: true,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let (out, waits, _) = run_seq(&mut pool, (0..5).map(|_| daily()).collect()).await;
        let Err(RouterError::Failed(f)) = out else {
            panic!("expected failure");
        };
        assert_eq!(f.code, 429);
        assert!(f.message.contains("Today's free Gemini limit") && !f.message.contains("few minutes"));
        assert!(waits.iter().all(|&w| w < 1_000));
    }

    struct FakePool {
        keys: Vec<KeyEntry>,
        fallback: Option<Provider>,
        dont_switch: bool,
        rested: Vec<(String, u16)>,
        worked: Vec<String>,
    }

    impl Pool for FakePool {
        fn ready_key(&mut self, _service_id: &str, except: &str) -> Option<String> {
            self.keys.iter().find(|e| e.usable(0) && e.expose() != except).map(|e| e.expose().to_owned())
        }
        fn rest(&mut self, _service_id: &str, key: &str, code: u16, problem: &str, wait_ms: u64) {
            self.rested.push((key.to_owned(), code));
            if let Some(e) = self.keys.iter_mut().find(|e| e.expose() == key) {
                apply_rest(e, code, problem, wait_ms, 0);
            }
        }
        fn worked(&mut self, _service_id: &str, key: &str) {
            self.worked.push(key.to_owned());
        }
        fn fallback(&self, _except: &str) -> Option<Provider> {
            self.fallback.clone()
        }
        fn dont_switch(&self) -> bool {
            self.dont_switch
        }
    }

    #[tokio::test]
    async fn dead_key_never_surfaces_error_when_another_works() {
        let provider = built_in().into_iter().next().unwrap();
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("dead-key"), KeyEntry::new("good-key")],
            fallback: None,
            dont_switch: false,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let mut active = "dead-key".to_owned();
        let out = route(
            &mut pool,
            &provider,
            active.clone(),
            |k| active = k.to_owned(),
            |_| {},
            |_| async {},
            |k| {
                let is_dead = k == "dead-key";
                async move {
                    if is_dead {
                        Err(CallFailure::new("API key not valid", 400, false, 0))
                    } else {
                        Ok("hello from good key")
                    }
                }
            },
        )
        .await
        .unwrap();
        assert_eq!(out, "hello from good key");
        assert_eq!(active, "good-key");
        assert_eq!(pool.rested, vec![("dead-key".into(), 400)]);
        assert_eq!(pool.worked, vec!["good-key".to_owned()]);
    }

    #[tokio::test]
    async fn all_keys_exhausted_switches_service() {
        let list = built_in();
        let gemini = list[0].clone();
        let openai = list[1].clone();
        let mut pool = FakePool {
            keys: vec![KeyEntry::new("k1")],
            fallback: Some(openai.clone()),
            dont_switch: false,
            rested: Vec::new(),
            worked: Vec::new(),
        };
        let err = route(
            &mut pool,
            &gemini,
            "k1".into(),
            |_| {},
            |_| {},
            |_| async {},
            |_| async { Err::<(), _>(CallFailure::new("busy", 503, false, 0)) },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, RouterError::SwitchService { to, .. } if to.id == "openai"));
    }

    #[test]
    fn key_entry_debug_redacts_secret() {
        let e = KeyEntry::new("AIzaSySuperSecretCanaryKey");
        let dbg = format!("{e:?}");
        assert!(!dbg.contains("AIzaSySuperSecretCanaryKey"));
        assert!(dbg.contains("[redacted]"));
    }
}
