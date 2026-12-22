//! # Phase 6 exports: trading in shadow mode (`atlas-trade`)
//!
//! Two calls, both read-only with respect to money:
//!
//! - [`trade_shadow`]: the phone's `RustTrade.kt` hands over one recorded tool run (`trade_order`, `trade_close`,
//!   `trade_cancel`, `trade_plan`, `trade_stop_all`) after Kotlin has finished it; Rust replays it on the recorded
//!   replies, decides, and answers with the differences (`atlas_trade::shadow::compare`).
//! - [`trade_shadow_stats`]: the counts since the process started, for Health.
//!
//! What isn't here, on purpose: any way to send an order, and any way to hand Rust an exchange key. The record never
//! carries a key (the shadow needs none); when Rust executes, in a later wave, the key will cross as bytes through a
//! typed constructor (`atlas_trade::keys::Keys`), never as JSON. `tests/p6_no_order_path.rs` scans the built library
//! for any order endpoint.

/// Compares one recorded trading tool run with Rust's own decision. Takes the record as JSON (no key in it) and
/// returns the report as JSON: `{tool, compared, matched, rejected?, mismatches: [{field, kotlin, rust}], orders}`.
#[uniffi::export]
pub fn trade_shadow(record_json: &str) -> String {
    atlas_trade::shadow::compare(record_json).to_json().to_string()
}

/// `{records, compared, matched, mismatched, rejected}` since the process started.
#[uniffi::export]
pub fn trade_shadow_stats() -> String {
    atlas_trade::shadow::stats().to_string()
}
