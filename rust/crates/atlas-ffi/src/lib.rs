//! # atlas-ffi
//!
//! The Rust core as the Android app sees it: one native library (`libatlas_ffi.so`) and Kotlin bindings generated
//! by UniFFI into package `com.anjy.atlas.rust`. Kotlin keeps the platform (activities, services, accessibility,
//! alarms, notifications, the microphone) and calls in here for everything else.
//!
//! Rules for this crate:
//! - Thin: convert types and call the real crates. No logic lives here.
//! - Never panic across the boundary: UniFFI turns a panic into a Kotlin exception (the workspace keeps
//!   `panic = "unwind"` for this), but a panic is still a bug and is reported as one.
//! - Strings and records in, records out. Record bodies whose shape belongs to the data (bots, missions, sync
//!   records) cross as JSON text so fields this version doesn't know survive the round trip.
//!
//! Phase 1 exports every shared rule: consent and userSaid as typed functions (they gate approvals and run on every
//! message), everything else through one JSON entry point, [`rules_call`], shaped as the PC's JavaScript takes and
//! returns it (`atlas_rules::dispatch`), so the phone's path is the one the differential test proves.

// UniFFI's scaffolding macros expand to the `extern "C"` functions JNA calls; that is this crate's whole purpose.
#![allow(unsafe_code)]

mod p5;
pub use p5::*;

uniffi::setup_scaffolding!();

mod p2;
pub use p2::*;
mod p3;
pub use p3::*;
mod p4;
pub use p4::*;
pub mod p6;

/// What the user's own message says about a pending approval.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Said {
    /// It says yes.
    Yes,
    /// It says no.
    No,
}

impl From<atlas_rules::Said> for Said {
    fn from(s: atlas_rules::Said) -> Self {
        match s {
            atlas_rules::Said::Yes => Said::Yes,
            atlas_rules::Said::No => Said::No,
        }
    }
}

/// Whether a message is the user's consent ([`atlas_rules::consent()`]).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct Consent {
    /// The user's own words give a yes and none of them says no.
    pub yes: bool,
    /// They also said "always", "every time" or "from now on".
    pub always: bool,
    /// Empty when `yes`; otherwise why not, in words the app can show.
    pub why: String,
}

/// Whether the user's own latest message gives a yes, and an "always" (crew.js / Crew.kt `consent`).
#[uniffi::export]
pub fn consent(text: &str) -> Consent {
    let c = atlas_rules::consent(text);
    Consent { yes: c.yes, always: c.always, why: c.why.to_owned() }
}

/// What the user's own message says about a pending approval, if anything (crew.js / Crew.kt `userSaid`).
#[uniffi::export]
pub fn user_said(text: &str) -> Option<Said> {
    atlas_rules::user_said(text).map(Said::from)
}

/// Why a rule call failed: an unknown rule, or arguments that aren't JSON. The app then uses its Kotlin copy.
#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
pub enum RuleError {
    /// The rule isn't in this version of the core, or its arguments couldn't be read.
    Failed(String),
}

impl std::fmt::Display for RuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RuleError::Failed(why) => f.write_str(why),
        }
    }
}

/// Runs one shared rule: `rule` names it ("trade.check", "triggers.clean", "when.resolveAny"…), `args_json` is a JSON
/// object of its arguments, and the answer is JSON (see `atlas_rules::dispatch`).
#[uniffi::export]
pub fn rules_call(rule: &str, args_json: &str) -> Result<String, RuleError> {
    atlas_rules::dispatch::call_json(rule, args_json).map_err(RuleError::Failed)
}

/// The core's version, for the app's "About" and bug reports.
#[uniffi::export]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}
