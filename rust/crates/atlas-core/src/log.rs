//! # Logging that never leaks secrets (ARCHITECTURE §2.5)
//!
//! Every crate logs with `tracing` (`tracing::info!(…)`, `warn!`, `error!`). This module is the one place those events
//! become text:
//!
//! 1. an event is formatted into one line: its message, then its fields as `name=value`;
//! 2. the line passes [`scrub`](crate::scrub::scrub()), so a key a service echoed back is masked;
//! 3. the line goes to the [`Sink`]: logcat on the phone (a Kotlin callback, so the core needs no `unsafe` Android
//!    call), a size-capped file on the PC, a [`MemorySink`] in tests.
//!
//! Rules for whoever logs (review enforces them): never a request or response body, never a prompt or a model's
//! reply, never a record body. Secrets are [`Secret`](crate::Secret)s and print `[redacted]`. Release builds log at
//! `info`.
//!
//! The global `tracing` subscriber can be installed once per process; [`init`] installs it the first time and only
//! swaps the sink and the level after that, so calling it twice (two FFI entry points, a test) is harmless.

use std::fmt::Write as _;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use tracing::field::{Field, Visit};
use tracing::subscriber::Interest;
use tracing::{Event, Level, Metadata, Subscriber};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};

use crate::scrub::scrub;

/// Where scrubbed log lines go. `target` is the module that logged (`atlas_sync::push`), `line` the scrubbed text.
pub trait Sink: Send + Sync + 'static {
    /// Writes one line. Must not block for long (it runs on whichever thread logged) and must not log itself.
    fn write(&self, level: Level, target: &str, line: &str);
}

static SINK: RwLock<Option<Arc<dyn Sink>>> = RwLock::new(None);
/// The most verbose level written: 1 = error … 5 = trace.
static MAX: AtomicU8 = AtomicU8::new(3);
static INSTALLED: OnceLock<bool> = OnceLock::new();

/// Sends every `tracing` event at `max` or above to `sink`, scrubbed. The first call installs the process's
/// subscriber; later calls replace the sink and the level. Returns the first install's result (false if another
/// subscriber was installed by someone else first, so nothing from this module is written — P2-R5).
pub fn init(sink: Arc<dyn Sink>, max: Level) -> bool {
    if let Ok(mut s) = SINK.write() {
        *s = Some(sink);
    }
    MAX.store(rank(max), Ordering::Relaxed);
    *INSTALLED.get_or_init(|| {
        let subscriber = tracing_subscriber::registry().with(Scrubbed);
        tracing::subscriber::set_global_default(subscriber).is_ok()
    })
}

/// Changes the most verbose level written (Settings' "detailed logs", a debug build).
pub fn set_level(max: Level) {
    MAX.store(rank(max), Ordering::Relaxed);
}

fn rank(l: Level) -> u8 {
    match l {
        Level::ERROR => 1,
        Level::WARN => 2,
        Level::INFO => 3,
        Level::DEBUG => 4,
        Level::TRACE => 5,
    }
}

/// The layer: formats, scrubs, hands to the sink.
struct Scrubbed;

impl<S: Subscriber> Layer<S> for Scrubbed {
    // "sometimes": the level can change at run time (set_level), so tracing must ask `enabled` each time instead of
    // caching a callsite's first answer forever
    fn register_callsite(&self, _: &'static Metadata<'static>) -> Interest {
        Interest::sometimes()
    }

    fn enabled(&self, meta: &Metadata<'_>, _: Context<'_, S>) -> bool {
        rank(*meta.level()) <= MAX.load(Ordering::Relaxed)
    }

    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let meta = event.metadata();
        if rank(*meta.level()) > MAX.load(Ordering::Relaxed) {
            return;
        }
        let mut line = Line::default();
        event.record(&mut line);
        let text = line.finish();
        let clean = scrub(&text);
        let sink = SINK.read().ok().and_then(|s| s.clone());
        if let Some(sink) = sink {
            sink.write(*meta.level(), meta.target(), &clean);
        }
    }
}

/// One event's message and fields, in the order they were given.
#[derive(Default)]
struct Line {
    message: String,
    fields: String,
}

impl Line {
    fn finish(self) -> String {
        match (self.message.is_empty(), self.fields.is_empty()) {
            (_, true) => self.message,
            (true, false) => self.fields,
            (false, false) => format!("{} {}", self.message, self.fields),
        }
    }

    fn field(&mut self, name: &str, value: std::fmt::Arguments<'_>) {
        if !self.fields.is_empty() {
            self.fields.push(' ');
        }
        let _ = write!(self.fields, "{name}={value}");
    }
}

impl Visit for Line {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message.push_str(value);
        } else {
            self.field(field.name(), format_args!("{value:?}"));
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.message, "{value:?}");
        } else {
            self.field(field.name(), format_args!("{value:?}"));
        }
    }
}

/// A sink that keeps lines in memory: tests, and the secret canary, read them back.
#[derive(Default)]
pub struct MemorySink {
    lines: Mutex<Vec<String>>,
}

impl MemorySink {
    /// Every line so far, as `LEVEL target: text`.
    pub fn lines(&self) -> Vec<String> {
        self.lines.lock().map(|l| l.clone()).unwrap_or_default()
    }

    /// Forgets the lines so far.
    pub fn clear(&self) {
        if let Ok(mut l) = self.lines.lock() {
            l.clear();
        }
    }
}

impl Sink for MemorySink {
    fn write(&self, level: Level, target: &str, line: &str) {
        if let Ok(mut l) = self.lines.lock() {
            l.push(format!("{level} {target}: {line}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Secret;

    #[test]
    fn lines_are_scrubbed_and_secrets_redacted() {
        let sink = Arc::new(MemorySink::default());
        init(sink.clone(), Level::DEBUG);
        let key = Secret::from("AIzaSyCANARY0000000000");
        tracing::warn!(target: "atlas::test", status = 401, key = ?key, "provider said: bad key AIzaSyECHOED999 for {}", "gemini");
        tracing::trace!(target: "atlas::test", "too verbose: not written");
        let lines = sink.lines();
        let mine: Vec<&String> = lines.iter().filter(|l| l.contains("atlas::test")).collect();
        assert_eq!(mine.len(), 1, "{lines:?}");
        assert_eq!(mine[0], "WARN atlas::test: provider said: bad key [key] for gemini status=401 key=[redacted]");
        assert!(!lines.iter().any(|l| l.contains("CANARY") || l.contains("ECHOED")));
        // P2-R5: repeated init calls always return the first install's result
        let first = init(sink.clone(), Level::DEBUG);
        let second = init(sink, Level::DEBUG);
        assert_eq!(first, second);
    }
}
