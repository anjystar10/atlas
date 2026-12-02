//! # atlas-core
//!
//! What every other crate stands on. Phase 0: empty; it fills in phase 2 (storage and sync).
//!
//! - **Types**: the records the user owns (tasks, memories, Log entries, chats, settings) as they travel between
//!   devices: JSON objects whose fields this version doesn't know are kept, never dropped (Atlas 0.11 and the
//!   rewrite read each other's records during the whole migration).
//! - **Store**: SQLite in WAL mode (rusqlite, bundled), one row per record instead of today's whole-file JSON rewrite
//!   (`atlas-state.json`, `chat.json`, `bots.json`, …). The first start imports those files in one transaction, checks
//!   every record's fingerprint, and keeps the JSON files untouched (see ARCHITECTURE.md, "Storage").
//! - **Events**: a small typed bus (`bot.updated`, `mission.updated`, …) the UI layers subscribe to.
//! - **Errors**: one user-truthful classification (offline, timed out, rate limited, key refused, needs approval, …)
//!   that the apps turn into words; never a raw error, JSON or stack trace in front of the user.
//! - **Logging**: `tracing`, with secrets in a wrapper type whose `Debug`/`Display` print `[redacted]`, and a final
//!   scrubber for key-shaped strings. Never a request or response body.
//!
//! Depends on no other Atlas crate.
