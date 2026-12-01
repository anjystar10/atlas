//! # atlas-brain
//!
//! Thinking. Phase 3.
//!
//! - **Providers**: Gemini (first), OpenAI, Anthropic, Groq, OpenRouter, and local servers (Ollama / LM Studio on the
//!   PC, the on-device model on the phone through `atlas-engines`), each a small adapter over one streaming HTTP client.
//! - **KeyRouter**: the key pool. A refused key, a 429 or a 5xx (529 included) moves to the next key or service with
//!   the same rule on both devices (today's `KeyRouter.kt` and `brain.js` drift on this: the rewrite ends that).
//! - **Streaming**: server-sent events parsed incrementally (fuzzed), cancellable at any point.
//! - **Tools**: one registry of tool definitions; which side runs a tool is a property of the tool, not a copy.
