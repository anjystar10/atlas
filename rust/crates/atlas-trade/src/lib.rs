//! # atlas-trade
//!
//! Trading. Phase 6, last of the core because it moves money.
//!
//! Bybit V5 and ProjectX clients under the shared trade rules (`tools/trade-fixtures.json`): demo by default, LIVE
//! only inside the user's limits, an unreadable balance is unknown (never $0), and the stop switch stops both
//! devices. Ships demo-only first and goes LIVE only after a period of side-by-side parity with Atlas 0.11.
