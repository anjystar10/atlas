//! # Events: how the core tells the apps something changed
//!
//! The core decides and stores; the UI layers (the phone's Kotlin screens, the PC's Slint app) only render. When
//! something they show changes — a record synced in, a bot moved on, an approval is waiting — the core publishes an
//! [`Event`] on the process's [`Bus`]. The FFI layer subscribes once and forwards events to one Kotlin callback, which
//! re-emits them as `Flow`s for the screens.
//!
//! An event says *what* changed (a dotted [`topic`], and the `subject`: which record, bot or chat), plus a small JSON
//! `body` when the receiver needs more than "go and look". It never carries a secret.
//!
//! The bus is a broadcast channel: every subscriber sees every event, and publishing never waits. A subscriber that
//! falls more than [`CAPACITY`] events behind is told it lagged (`RecvError::Lagged`) and should re-read what it shows
//! from the store; nothing is lost from the store, only the notification.
//!
//! Topics are strings, not one closed enum, so each phase's crate adds its own without editing this file (the swarm's
//! shared-file rule); the ones in [`topic`] are the shared vocabulary.

use std::borrow::Cow;
use std::sync::OnceLock;

use serde::Serialize;
use tokio::sync::broadcast;

/// How many events a slow subscriber may fall behind before it's told it lagged.
pub const CAPACITY: usize = 256;

/// The shared topics. A crate may publish others; name them `area.what` in the same style.
pub mod topic {
    /// Records of one kind changed in the store (`subject` = the kind, `body` = `{"ids": [...]}`).
    pub const RECORDS_CHANGED: &str = "records.changed";
    /// Sync's state changed (`body` = `{"state": "idle" | "pushing" | "pulling" | "offline" | "failed", ...}`).
    pub const SYNC_STATE: &str = "sync.state";
    /// A Device Link message arrived for this device (`subject` = its id).
    pub const LINK_MESSAGE: &str = "link.message";
    /// A bot's record changed (`subject` = the bot's id).
    pub const BOT_UPDATED: &str = "bot.updated";
    /// A mission moved on (`subject` = the mission's id).
    pub const MISSION_UPDATED: &str = "mission.updated";
    /// Something waits for the user's own yes (`subject` = the approval's id).
    pub const APPROVAL_NEEDED: &str = "approval.needed";
    /// A Rust path failed and the old implementation answered (`subject` = the call, e.g. "sync.push"); Health
    /// counts these.
    pub const FALLBACK_USED: &str = "fallback.used";
}

/// Something changed. See the module docs.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Event {
    /// What kind of change, from [`topic`] or a crate's own `area.what`.
    pub topic: Cow<'static, str>,
    /// Which thing changed (a record kind, a bot id, a chat id); empty when it's about the whole area.
    pub subject: String,
    /// More detail when the receiver needs it; `null` otherwise.
    pub body: serde_json::Value,
}

impl Event {
    /// An event with no body.
    pub fn new(topic: impl Into<Cow<'static, str>>, subject: impl Into<String>) -> Self {
        Event { topic: topic.into(), subject: subject.into(), body: serde_json::Value::Null }
    }

    /// Adds a body.
    #[must_use]
    pub fn with_body(mut self, body: serde_json::Value) -> Self {
        self.body = body;
        self
    }

    /// The event as one JSON object, as it crosses to Kotlin.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| String::from("{}"))
    }
}

/// A broadcast bus. Most code uses the process's one, [`bus`]; tests may make their own.
#[derive(Clone, Debug)]
pub struct Bus {
    tx: broadcast::Sender<Event>,
}

impl Default for Bus {
    fn default() -> Self {
        Bus::new()
    }
}

impl Bus {
    /// A bus holding up to [`CAPACITY`] events per slow subscriber.
    pub fn new() -> Self {
        Bus { tx: broadcast::channel(CAPACITY).0 }
    }

    /// Publishes `event` to every current subscriber, without waiting. Returns how many will see it (0 is fine: no
    /// screen is listening).
    pub fn publish(&self, event: Event) -> usize {
        self.tx.send(event).unwrap_or(0)
    }

    /// A new subscription: it sees every event published from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.tx.subscribe()
    }
}

/// The process's bus.
pub fn bus() -> &'static Bus {
    static BUS: OnceLock<Bus> = OnceLock::new();
    BUS.get_or_init(Bus::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscribers_see_events_and_lag_is_reported() {
        let bus = Bus::new();
        assert_eq!(bus.publish(Event::new(topic::SYNC_STATE, "")), 0, "no subscriber yet: fine");
        let mut rx = bus.subscribe();
        let e = Event::new(topic::RECORDS_CHANGED, "tasks").with_body(serde_json::json!({"ids": ["t1"]}));
        assert_eq!(bus.publish(e.clone()), 1);
        assert_eq!(rx.try_recv().unwrap(), e);
        assert_eq!(e.to_json(), r#"{"topic":"records.changed","subject":"tasks","body":{"ids":["t1"]}}"#);
        for i in 0..=CAPACITY {
            bus.publish(Event::new("test.flood", i.to_string()));
        }
        assert!(matches!(rx.try_recv(), Err(broadcast::error::TryRecvError::Lagged(_))));
        assert!(std::ptr::eq(bus_ptr(), bus_ptr()));
    }

    fn bus_ptr() -> *const Bus {
        bus()
    }
}
