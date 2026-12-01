//! # atlas-agents
//!
//! Work that runs without the user watching. Phase 4.
//!
//! Standing bots v2 (docs/BOTS_V2.md): missions, agents and sub-agents, triggers, group chats, templates, budgets and
//! approvals, plus the autonomy tiers. The *rules* (who may authorize, access, budgets, plans) are in `atlas-rules`;
//! this crate is the runtime that schedules and runs them on an async executor that sleeps when there's nothing to do.
//!
//! Hard rule carried over unchanged: only the user's own messages or taps grant approval. Money, LIVE trades outside
//! the user's limits, deleting, messaging new people, security changes and installs always ask.
