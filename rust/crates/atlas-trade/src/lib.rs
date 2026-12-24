//! # atlas-trade
//!
//! Trading, phase 6 of the rewrite: Bybit V5 (spot) and ProjectX (prop-firm futures) as `Trading.kt` drives them
//! today, under the shared risk rules (`atlas_rules::trade`, proven by `tools/trade-fixtures.json`).
//!
//! **This wave is shadow mode.** Rust computes every decision (what would be sent, refused or sized) while the
//! phone's Kotlin executes, and every difference is recorded and counted. Rust can't place an order in this build,
//! by construction: the only transport ([`wire::Reads`]) can only be handed a read, an order is an inert
//! [`wire::Mutation`] with no URL, and no path of any order endpoint exists in the crate (`tests/no_order_path.rs`
//! checks the source and the shipped library).
//!
//! The modules, in the order a request flows:
//!
//! - [`jvm`]: how the phone's Kotlin reads JSON and numbers (Android's `org.json`, Java's number rules), so the
//!   same bytes give the same answer.
//! - [`wire`]: reads, orders, replies, and the `Reads` trait.
//! - [`bybit`], [`projectx`]: the two clients, sans-IO (they build requests and read replies, never touch a socket).
//! - [`engine`]: the tools (`trade_order`, `trade_close`, `trade_cancel`, `trade_plan`, `trade_stop_all`) as
//!   `Trading.kt` runs them.
//! - [`tape`], [`shadow`]: Kotlin's recorded run replayed for Rust, and the comparison.
//! - [`keys`]: how an exchange secret will cross into Rust when Rust executes (a later wave): bytes into a
//!   [`atlas_core::Secret`], never a JSON string.
//! - [`net`]: the network transport for reads (signing, ProjectX sign-in), for the PC and the later wave.

// The clients and the engine are line-by-line ports of Trading.kt and keep its short names (a = account, o = order,
// v = verdict, s = assessed, n = normalised order) so a reviewer can hold the two side by side.
#![allow(clippy::many_single_char_names)]

pub mod answer;
pub mod bybit;
pub mod engine;
pub mod jvm;
pub mod keys;
pub mod net;
pub mod projectx;
pub mod shadow;
pub mod tape;
pub mod wire;
