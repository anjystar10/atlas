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
//! | [`autonomy`] | `autonomy.js` / `AutonomyRules.kt` | `tools/autonomy-fixtures.json` |
//! | [`approvals`] | `botx.js` / `BotExtras.Rules` (approval categories) | via autonomy (`planKindsOf`) |
//! | [`triggers`] | `trigrules.js` / `TriggerRules.kt` | `tools/trigger-fixtures.json` |
//! | [`schedule`] | `botx.js` / `BotExtras.Rules` (schedules, slot grid) | via triggers |
//! | [`threads`] | `threadcore.js` / `ThreadRules.kt` | `tools/threads-fixtures.json` |
//! | [`trade`] | `traderules.js` / `TradeRules.kt` | `tools/trade-fixtures.json` |
//! | [`when`] | `when.js` / `core/When.kt`, `nextOcc` (store.js / `core/Engine.kt`) | `tools/accuracy-fixtures.json` |
//! | [`plain`] | `plain.js` / `Plain.kt` | `tools/accuracy-fixtures.json` (`plain`) |
//! | [`bots`] | `crew.js` / `Crew.kt` (access, budgets, plans, missions, dry runs) | `tools/bots2-fixtures.json` |
//! | [`sync`] | `sync.js`, `keyshare.js` / `SyncPlan.kt`, `KeyShare.kt` | `tools/sync-fixtures.json` |
//! | [`uishape`] | `uishape.js` / `UiShape.kt` (rows) | inline cases of both apps' tests |
//! | [`attach`] | `attachrules.js` / `AttachRules.kt` | `tools/attach-fixtures.json` |
//! | [`link`] | `linkcore.js` / `LinkCore.kt` | `tools/link-fixtures.json` (`inputs`) |
//! | [`updates`] | `updates.js` / `core/Updates.kt` | `tools/updates-fixtures.json` |
//! | [`around`] | `around.js` / `core/Around.kt`, `aware.js` / `Situation` | `tools/around-fixtures.json` |
//! | [`kept`] | (new, in Rust only) the time in the name of a copy kept before something is replaced | its own tests |
//! | [`mail`] | `mailtext.js` / `MailText.kt` | `tools/mail-fixtures.json` |
//! | [`templates`] | `bottemplates.js` / `BotTemplates.kt` (instantiate, match, validation) | the phone's asset |
//! | [`browser`] | `BrowserRules.kt` (the phone's; the PC's browser asks on the same money signals) | `BrowserRulesTest.kt` |
//! | [`bot_files`] | `BotFileRules.kt` (the PC's: `botfiles.js`, `sheets.js`) | `BotFileRulesTest.kt` |
//! | [`mind`] | `minddata.js`, `build()` of `mind.js` (laptop only so far) | `tools/mind-fixtures.json` |
//! | [`home`] | `homelist.js` (laptop only so far) | `tools/mind-fixtures.json` (`home`) |
//! | [`settings`] | `desktop/test/settingsrules.js` / `SettingsRules.kt` (Atlas's own settings) | `tools/settings-fixtures.json` |
//! | [`projects`] | `projectrules.js` (laptop only) | `logic.test.mjs` |
//!
//! Where JavaScript, Kotlin and Rust disagree about a string operation (whitespace, lowercasing), the rules follow
//! JavaScript, the fixtures' source (see the `js` module).

// JavaScript has one number type (f64), and these rules are its arithmetic: the casts between f64 and integers are the
// semantics being ported (each one mirrors a JavaScript Number conversion), and exact float comparisons are what `===`
// does. Short names (y, mo, d, h, mi) follow the originals so the two read side by side.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::float_cmp,
    clippy::many_single_char_names,
    // `!(x > 0.0)` is how the originals refuse a missing number: NaN fails every comparison, so the negation is true
    clippy::neg_cmp_op_on_partial_ord
)]

pub mod approvals;
pub mod around;
pub mod attach;
pub mod autonomy;
pub mod bot_files;
pub mod bots;
pub mod browser;
pub mod consent;
pub mod dispatch;
pub mod futures;
pub mod home;
mod js;
pub mod kept;
pub mod link;
pub mod mail;
pub mod mind;
pub mod page;
pub mod plain;
pub mod projects;
pub mod schedule;
pub mod settings;
pub mod sync;
pub mod templates;
pub mod threads;
pub mod trade;
pub mod triggers;
pub mod uishape;
pub mod updates;
pub mod when;
pub mod yes;

pub use consent::{Consent, Said, consent, refused, user_said};
