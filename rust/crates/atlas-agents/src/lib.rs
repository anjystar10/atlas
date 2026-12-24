//! # atlas-agents
//!
//! Work that runs without the user watching: Atlas's standing bots (docs/BOTS_V2.md). Phase 4 of the Rust rewrite.
//!
//! - A **mission** is one job a standing bot runs; an **agent** is a short-lived worker inside a mission (a mission
//!   with a parent). They live in a journal ([`job::Job`], `bots.json`), saved after every step so they survive Atlas
//!   being closed or crashing.
//! - The [`engine::Engine`] runs them: at most a few at once (the device decides), each in a loop of "ask the model,
//!   run what it may run, ask the user what needs an OK" (`work.rs` is that loop).
//! - **Budgets** are the only brakes on a mission: AI calls and minutes per standing bot per day ([`usage`]). A model
//!   call is reserved before it starts, so the calls can never pass the day's allowance however many agents race.
//! - **Approvals** follow ROADMAP §2 exactly: only the user's own taps or words approve ([`engine::Engine::approve_seen`]
//!   is called by the apps' UI handlers, and by the chat only when [`atlas_rules::consent()`] reads a yes in
//!   the user's own latest message); money, deleting, messaging someone new, security changes and installs always ask
//!   ([`atlas_rules::autonomy`] makes those the high tier, which no level or grant covers).
//! - **Triggers** start missions without the user: schedules, new email, prices, files, notifications, app openings,
//!   the other device ([`trigrun`]). They wake on real deadlines and on events, never on a polling tick.
//! - The [`crew`] module is the API the rest of each app calls (start a mission, fire a trigger, give more budget…).
//!
//! The rules (who may authorize, access, budgets, plans, triggers, autonomy) are all in `atlas-rules` (phase 1) and are
//! only *used* here; this crate is the runtime around them. Where the phone's `Bots.kt` and the PC's `bots.js` differ,
//! [`host::Device`] picks which one to follow, so each device behaves exactly as it did in 0.12.
//!
//! What this crate never does: talk to the network or the screen itself. Everything outside the decision goes through
//! the [`host::Host`] trait, which the phone implements in Kotlin (through `atlas-ffi`) and the Windows app in Rust.

// Short names (j for a job, c for a call, p for a provider) follow the originals so the files read side by side with
// `Bots.kt` and `bots.js`; the journal record mirrors the JSON both apps save, booleans and all.
// JSON numbers are JavaScript doubles in both apps' files: reading one as whole milliseconds or counts is the
// conversion being ported (it saturates in Rust, where JavaScript would keep a float).
#![allow(clippy::many_single_char_names, clippy::struct_excessive_bools, clippy::cast_possible_truncation)]

mod access;
pub mod actions;
pub mod askid;
pub mod autonomy;
pub mod brain;
pub mod crew;
pub mod engine;
pub mod guard;
pub mod host;
pub mod job;
pub mod prompts;
pub mod states;
pub mod text;
pub mod trigrun;
pub mod usage;
mod work;

pub use engine::{Config, DeployOpts, Engine};
pub use host::{Alert, Clock, Device, Disk, Host, ModelError, ModelSession, Provider, ToolCall, ToolOut, Turn};
pub use job::Job;
