//! # atlas-rules
//!
//! Every rule Atlas's two apps share, implemented once. Pure functions: no I/O, no clock, no async, no globals but
//! compiled patterns, so they run the same on the phone, on Windows, in WebAssembly (for the Electron app during the
//! migration) and under the fuzzer.
//!
//! The oracle is `tools/*.json`: the cases both 0.11 apps already pass (generated from the PC's JavaScript). A rule
//! is ported when `cargo test -p atlas-rules` passes every case of its fixture, and the Kotlin parity test
//! (`app/src/test/.../RustCoreTest.kt`) shows the phone's copy and this one agree.
//!
//! | Module | From | Fixture |
//! |---|---|---|
//! | [`mod@consent`] | `crew.js` / `Crew.kt` (`consent`, `userSaid`) | `tools/bots2-fixtures.json` |
//!
//! Still to port (phase 1): the rest of Bots v2 (access, budgets, plans, missions), autonomy, triggers, threads,
//! sync plan, trade rules, when/date parsing, UI shape, templates, attachments, mail text, link, updates.
//!
//! Where JavaScript, Kotlin and Rust disagree about a string operation (whitespace, lowercasing), the rules follow
//! JavaScript, the fixtures' source (see the `js` module).

pub mod consent;
mod js;

pub use consent::{Consent, Said, consent, user_said};
