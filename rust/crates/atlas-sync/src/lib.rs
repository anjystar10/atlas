//! # atlas-sync
//!
//! Keeps the phone and the PC the same, and carries Device Link tasks between them. Phase 2.
//!
//! - **Sync**: the Supabase RPCs `sync_push2`, `sync_pull` and `sync_claim`, with the exact rules of today's
//!   `SyncPlan.kt` / `desktop/renderer/sync.js` (newest edit wins, a dead heat goes to the higher device id, implicit
//!   deletes for tasks and memories only), proven by `tools/sync-fixtures.json`.
//! - **Crypto**: AES-256-GCM, key = SHA-256(`"atlas-key:" + link code`), payload = base64(iv ‖ ciphertext ‖ tag),
//!   owner = hex SHA-256(`"atlas-owner:" + code`): byte-for-byte what Atlas 0.11 writes, so old and new versions
//!   read each other. Decrypt is fuzzed; it may fail, never panic.
//! - **Link** (`link_*` tables): the Device Link relay, end-to-end encrypted with the same key. It lives here, not in
//!   its own crate, because it shares the key, the transport and the failure modes with sync.
//!
//! Never changes the live database schema; a new RPC or table is the main session's decision.
