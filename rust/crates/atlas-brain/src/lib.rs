//! # atlas-brain
//!
//! Thinking. Phase 3 of the Atlas Rust rewrite.
//!
//! - [`catalog`]: the 15 built-in AI providers in exact fallback order, key-shape guessing, and custom services.
//! - [`pool`]: the key pool (`KeyEntry`, `Pool`), retry/cooldown/daily-quota rules, and `KeyRouter` (`route`).
//! - [`sse`]: incremental, bounded, fuzzed Server-Sent Events parser.
//! - [`tools`]: provider-neutral tool registry with `Read`/`Write` access marking.
//! - [`gemini`], [`openai`], [`anthropic`]: wire-format request builders, response parsers, and error explainers.
//! - [`http`]: pooled HTTP transport with per-read idle timeouts (`P2-R1`), bounded scrubbed error bodies (`P2-R2`),
//!   and abort-on-drop cancellation (`P2-R4`).
//! - [`session`]: unified multi-turn `Session`, stateless `call_turn`, and SSE stream accumulators.
//! - [`stream`]: an answer read while it's being written, for speaking its first sentence early; [`thinking`]: what of it is
//!   the model's thinking and never shown or said.
//! - [`types`]: shared `Turn`, `ToolCall`, `Media`, and per-provider Kotlin [`FallbackTracker`].
//!
//! The phone's local model (`llama.cpp`) stays in Kotlin/C++ for this wave; engines are a later phase.

pub mod anthropic;
pub mod catalog;
pub mod gemini;
pub mod http;
pub mod openai;
pub mod pool;
pub mod session;
pub mod sse;
pub mod stream;
pub mod thinking;
pub mod tools;
pub mod types;

pub use catalog::{Provider, Style};
pub use pool::{CallFailure, Cause, KeyEntry, Pool, RouterError};
pub use session::{Session, SessionConfig, StreamAccumulator, StreamChunk, TurnRequest};
pub use sse::{SseError, SseEvent, SseParser};
pub use stream::{Said, write_turn};
pub use tools::{ToolAccess, ToolDef, ToolRegistry};
pub use types::{FallbackTracker, Media, ToolCall, Turn};
