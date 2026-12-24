//! The bots API the rest of each app calls (docs/BOTS_V2.md §10): start a mission on a standing bot, fire a trigger,
//! give a bot more budget, see what the bots did.
//!
//! The PC's `crew` object (`botwire.js`) and the phone's `Crew`/`Bots` entry points, in one place. The standing bots
//! themselves (create, edit, delete) stay in the app's synced store for now; this reads them through
//! [`crate::host::Host::bots`].

use crate::engine::{DeployOpts, Engine};
use crate::host::Device;
use crate::job::Job;
use crate::text::{self, take};
use crate::trigrun::TrigRun;
use atlas_rules::triggers as rules;
use serde_json::{Value, json};
use std::sync::Arc;

/// The bots API. Cheap to clone.
#[derive(Clone, Debug)]
pub struct Crew {
    engine: Engine,
    triggers: Option<Arc<TrigRun>>,
}

impl Crew {
    /// The API over `engine`, with the trigger watcher when the app runs one.
    pub fn new(engine: Engine, triggers: Option<Arc<TrigRun>>) -> Self {
        Crew { engine, triggers }
    }

    /// The engine behind it.
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// The standing bots.
    pub fn bots(&self) -> Vec<Value> {
        self.bots_now().unwrap_or_default()
    }

    /// The same, or `None` when the app can't say right now.
    pub(crate) fn bots_now(&self) -> Option<Vec<Value>> {
        self.engine.inner.host.bots()
    }

    /// A standing bot by id or name.
    pub fn bot(&self, id_or_name: &str) -> Option<Value> {
        self.engine.inner.bot_by_name(id_or_name)
    }

    /// A mission for a standing bot (`atlas` or none: the general Atlas Bot). `source`: `{type, ref}`.
    pub fn start_mission(
        &self,
        bot_id: Option<&str>,
        goal: &str,
        details: &str,
        source: Option<Value>,
        dry_run: bool,
    ) -> Result<Job, String> {
        let named = bot_id.filter(|b| !b.is_empty() && *b != "atlas");
        let b = match named {
            Some(id) => Some(self.bot(id).ok_or_else(|| format!("There's no bot called {id}."))?),
            None => None,
        };
        Ok(self.engine.deploy(
            goal,
            details,
            DeployOpts {
                bot: b.map(|b| text::field(&b, "id")),
                source: Some(source.unwrap_or_else(|| json!({ "type": "user" }))),
                dry_run,
                ..DeployOpts::default()
            },
        ))
    }

    /// Something happened that a bot's trigger listens for: start its mission (a paused bot ignores it). `event`:
    /// `{trigger?, type?, title?, data?, goal?}`.
    pub fn fire_trigger(&self, bot_id: &str, event: &Value) -> Option<Job> {
        let b = self.bot(bot_id)?;
        if text::field(&b, "state") == "paused" {
            return None;
        }
        let want_trig = text::field(event, "trigger");
        let want_type = text::field(event, "type");
        let tr = b.get("triggers").and_then(Value::as_array).and_then(|ts| {
            ts.iter()
                .find(|t| {
                    t.get("enabled") != Some(&Value::Bool(false))
                        && (want_trig.is_empty() || text::field(t, "id") == want_trig)
                        && (want_type.is_empty() || text::field(t, "type") == want_type)
                })
                .cloned()
        });
        let inner = &self.engine.inner;
        let now = inner.now();
        let zone = inner.clock.zone();
        let raw = tr.clone().unwrap_or_else(|| {
            json!({
                "id": if want_trig.is_empty() { "manual".to_owned() } else { want_trig.clone() },
                "type": if want_type.is_empty() { "manual".to_owned() } else { want_type.clone() },
                "config": { "goal": text::field(event, "goal") },
            })
        });
        let t = rules::clean_trigger(&raw, 0, now, &zone);
        let config_goal = t.get("config").map(|c| text::field(c, "goal")).unwrap_or_default();
        let event_goal = text::field(event, "goal");
        let g = if !config_goal.is_empty() {
            config_goal
        } else if !event_goal.is_empty() {
            event_goal
        } else {
            rules::summary(&t)
        };
        // the goal is the trigger's own goal (a short title on the job list); everything that happened goes in the details
        let goal = take(text::first_line(&g), 300).to_owned();
        let title = text::field(event, "title");
        let ev = json!({
            "title": if title.is_empty() { rules::summary(&t) } else { title },
            "data": event.get("data").cloned().unwrap_or(Value::Null),
        });
        let details = rules::goal_for(&b, &t, &ev);
        let ty = if want_type == "schedule" || text::field(&t, "type") == "schedule" { "routine" } else { "trigger" };
        let r = tr
            .as_ref()
            .map(|t| text::field(t, "id"))
            .filter(|s| !s.is_empty())
            .or_else(|| (!want_type.is_empty()).then_some(want_type));
        Some(self.engine.deploy(
            &goal,
            &details,
            DeployOpts {
                bot: Some(text::field(&b, "id")),
                source: Some(json!({ "type": ty, "ref": r, "at": now })),
                ..DeployOpts::default()
            },
        ))
    }

    /// A post in a group chat: a message from the user that @mentions bots starts their missions (until Group Chat
    /// lands, this only stores the message's shape). Returns the message.
    pub fn post_to_thread(&self, thread_id: &str, from: &str, text_in: &str, mentions: &[String]) -> Value {
        let inner = &self.engine.inner;
        let mut mission = Value::Null;
        if from == "user" {
            for m in mentions {
                if let Some(b) = self.bot(m) {
                    let j = self.engine.deploy(
                        take(text_in, 300),
                        "",
                        DeployOpts {
                            bot: Some(text::field(&b, "id")),
                            source: Some(json!({ "type": "thread", "ref": thread_id })),
                            ..DeployOpts::default()
                        },
                    );
                    mission = json!(j.id);
                }
            }
        }
        json!({
            "id": inner.host.new_id(), "at": inner.now(), "from": from, "text": take(text_in, 4000),
            "mentions": mentions, "mission": mission,
        })
    }

    /// A bot's missions (or every mission), without agents.
    pub fn missions(&self, bot_id: Option<&str>) -> Vec<Job> {
        self.engine
            .jobs()
            .into_iter()
            .filter(|j| j.parent.is_none() && bot_id.is_none_or(|b| j.own_bot_id() == b))
            .collect()
    }

    /// A mission and its agent tree.
    pub fn tree(&self, id: &str) -> Option<Value> {
        self.engine.tree(id)
    }

    /// A mission.
    pub fn mission(&self, id: &str) -> Option<Job> {
        self.engine.job(id)
    }

    /// Today's use and what's left for a bot.
    pub fn usage(&self, bot_id: &str) -> Value {
        self.engine.usage(bot_id)
    }

    /// More budget for a bot today (default: 100 calls, 30 minutes).
    pub fn give_more(&self, bot_id: &str, calls: Option<i64>, minutes: Option<i64>) {
        self.engine.give_more(bot_id, calls.unwrap_or(100), minutes.unwrap_or(30));
    }

    /// What a bot (or every bot) did, newest first (the PC's audit trail).
    pub fn actions(&self, bot_id: Option<&str>) -> Vec<Value> {
        if self.engine.inner.cfg.device == Device::Phone {
            return Vec::new();
        }
        crate::actions::of_bot(self.engine.inner.disk(), bot_id)
    }

    /// When a bot's schedule trigger fires next.
    pub fn next_trigger_at(&self, bot_id: &str, trig_id: &str) -> Option<i64> {
        self.triggers.as_ref().and_then(|t| t.next_at(bot_id, trig_id))
    }

    /// The latest problem watching a trigger.
    pub fn trigger_problem(&self, bot_id: &str, trig_id: &str) -> Option<String> {
        self.triggers.as_ref().and_then(|t| t.problem(bot_id, trig_id))
    }

    /// The capability labels for the access screen (`CAP_LABELS` in `crew.js` and `Crew.kt`).
    pub fn capabilities() -> Vec<(&'static str, &'static str)> {
        vec![
            ("web", "Search and read the web"),
            ("browser", "Use its browser"),
            ("accounts", "Sign in with your saved logins"),
            ("files", "Files and documents"),
            ("device", "Use this device (apps, screen, commands)"),
            ("log", "Your Log, reminders and memory"),
            ("email", "Your email"),
            ("trading", "Trading"),
            ("projects", "Projects on the laptop"),
            ("phone", "Calendar, contacts, location, alarms"),
            ("link", "Send work to your other device"),
            ("connections", "Your connections (MCP, APIs)"),
        ]
    }
}
