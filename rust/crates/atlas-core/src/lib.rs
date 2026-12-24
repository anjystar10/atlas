//! # atlas-core
//!
//! What every other crate stands on. Two layers:
//!
//! **The foundation** (ARCHITECTURE.md §2.1–2.6), shared by every service crate so there is exactly one of each per
//! process:
//!
//! - [`rt`]: the one tokio runtime (2 workers on the phone, 4 on the PC), woken only by I/O, channels and real
//!   deadlines: no polling loops anywhere.
//! - [`http`]: the one pooled HTTP client (rustls with the ring provider, HTTP/2, the OS's own certificate store).
//! - [`failure`]: the one error type the apps show, [`Failure`], with its words in one table, so the phone and the PC
//!   say the same thing about the same failure and never show a raw error, JSON or a stack trace.
//! - [`secret`] and [`scrub`]: secrets are a type ([`Secret`]) whose `Debug`/`Display` print `[redacted]`, and every
//!   log line passes a last-line scrubber that masks key-shaped strings, in case a service echoes a key back.
//! - [`log`]: `tracing` events turned into scrubbed lines and handed to a sink (logcat through Kotlin on the phone, a
//!   file on the PC). Never a request body, a response body, a prompt or a reply.
//! - [`events`]: a small typed bus (`records.changed`, `sync.state`, `bot.updated`…) the UI layers subscribe to.
//!
//! **The store** (phase 2, `store`): SQLite in WAL mode, one row per record instead of today's whole-file JSON rewrite,
//! with a read-only import of the phone's JSON files and a JSON mirror for one release.
//!
//! Depends on `atlas-rules` only (the store's import is verified with sync's own fingerprint, `atlas_rules::sync`:
//! one implementation, as ARCHITECTURE D1 asks; `atlas-rules` depends on nothing, so there is no cycle).

pub mod disk;
pub mod echo;
pub mod events;
pub mod failure;
pub mod http;
pub mod log;
pub mod rt;
pub mod scrub;
pub mod secret;
pub mod store;

pub use events::{Bus, Event};
pub use failure::{Failure, Kind};
pub use secret::Secret;
pub use store::Store;
