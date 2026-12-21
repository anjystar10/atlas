//! # atlas-sync
//!
//! Keeps the phone and the PC the same, and carries Device Link messages between them. Phase 2 of the rewrite: the
//! phone's `Sync.kt` and `Link.kt` moved here, wire- and file-compatible with Atlas 0.12, so a 0.12 PC and a phone
//! running this core sync and link exactly as two 0.12 devices do (and the phone can roll back to its Kotlin path, or
//! to 0.12, at any moment without losing anything).
//!
//! - [`crypto`]: AES-256-GCM with a key made from the link code, the owner hash, code normalization: byte for byte
//!   what `Sync.kt` and `desktop/renderer/sync.js` write. Proven both ways by vectors (`tools/sync-fixtures.json`,
//!   `tools/link-fixtures.json`, and `tools/rust-crypto-vectors.json`, which this crate writes and the PC's and the
//!   phone's tests read).
//! - [`cloud`]: the Supabase RPCs (`sync_time`, `sync_pull`, `sync_push2`, `sync_claim`, `link_*`) behind a small
//!   [`cloud::Cloud`] trait: the real one over the core's one HTTP client, and a pretend one in memory for tests that
//!   follows the database functions' rules.
//! - [`engine`]: one sync, as `Sync.runOnce` does it: note what changed here, take in what the other device changed
//!   unless this device's own unsent edit is newer, send what changed here. The decisions are `atlas_rules::sync`
//!   (proven by `tools/sync-fixtures.json`); the state is the same `sync-state.json` the Kotlin path reads, so either
//!   path can take over from the other.
//! - [`link`]: the Device Link relay client (beat, pull, send, frames), end-to-end encrypted with the same key.
//!
//! The phone's Kotlin keeps what only Android can do: *when* to sync (JobScheduler, the network callback, the app
//! coming to the screen), gathering the records from the screens' own stores, and applying what came in to them. It
//! never decides what wins.
//!
//! Never changes the live database schema; a new RPC or table is the main session's decision.

pub mod cloud;
pub mod crypto;
pub mod engine;
pub mod link;

pub use crypto::{CryptoError, LinkKey, normalize, owner};
