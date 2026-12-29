//! What a mission may use and spend, from its bot's saved record.
//!
//! The rule itself is [`bots::may_use`], the same as in both apps. This module gathers what it needs (the mission, the ones
//! that started it, the bots' records) and holds the strict side of it (review 014-R2 to 014-R4): a record that isn't there
//! means the mission waits; one that doesn't say what the bot may do, or what it may spend, means no tools beyond the
//! mission's own bookkeeping, the smallest budget, and the user is told.

use crate::host::Host;
use crate::job::Job;
use crate::text;
use atlas_rules::bots;
use serde_json::{Value, json};
use std::sync::Arc;

/// The app can't say which bots there are.
pub(crate) const NO_ANSWER: &str = "Atlas couldn't read your bots.";
/// The bot's record isn't there, or the mission it belonged to is gone (the apps' own words, `NO_RECORD`).
pub(crate) const NO_RECORD: &str = "Atlas doesn't have this bot's settings (what it may do), so it's doing nothing. It carries on by itself once they're back, or once you choose on the bot's page what it may do; otherwise stop it.";

/// The smallest budget there is: one minute, one AI call, no money.
pub(crate) fn smallest() -> Value {
    json!({ "minutesPerDay": 1, "callsPerDay": 1, "moneyPerDay": 0 })
}

/// Whether `bot` doesn't say what it may do: [`bots::access_of`] answers such a record with "everything off".
fn unreadable(bot: &Value) -> bool {
    bots::access_of(bot).is_object() && !bot.get("access").is_some_and(Value::is_object)
}

/// The daily budget in `bot`'s record, and whether it's damaged. Every bot Atlas saves has all three numbers in range, so
/// anything else isn't the user's choice, and that part gets the smallest value. Only a record from before budgets (no
/// version 2) may leave them out: it has the usual ones, as in both apps.
pub(crate) fn budget_in(bot: &Value) -> (Value, bool) {
    if unreadable(bot) {
        return (smallest(), true);
    }
    let old = bot.get("v").is_none_or(|v| v.is_null() || v.as_f64() == Some(1.0));
    let saved = match bot.get("budget") {
        None | Some(Value::Null) if old => return (Value::Null, false),
        Some(Value::Object(o)) => o,
        _ => return (smallest(), true),
    };
    let mut out = smallest();
    let mut damaged = false;
    for (k, lo, hi, usual) in [
        ("minutesPerDay", 1.0, 1440.0, bots::DEFAULT_BUDGET.0),
        ("callsPerDay", 1.0, 100_000.0, bots::DEFAULT_BUDGET.1),
        ("moneyPerDay", 0.0, 1_000_000.0, bots::DEFAULT_BUDGET.2),
    ] {
        let n = match saved.get(k) {
            None if old => {
                out[k] = json!(usual);
                continue;
            }
            Some(Value::Number(n)) => n.as_f64(),
            Some(Value::String(s)) => text::trim(s).parse().ok(),
            _ => None,
        };
        match n.filter(|n| (lo..=hi).contains(n)) {
            Some(n) => out[k] = json!(n),
            None => damaged = true,
        }
    }
    (out, damaged)
}

/// What one mission may use now.
pub(crate) struct Access {
    host: Arc<dyn Host>,
    /// The mission, the one that started it, and so on up.
    chain: Vec<Value>,
    /// The bots' records; `None`: the app can't say.
    team: Option<Vec<Value>>,
}

impl Access {
    /// For `j`, whose journal is `jobs`.
    pub(crate) fn new(host: Arc<dyn Host>, team: Option<Vec<Value>>, jobs: &[Job], j: &Job) -> Self {
        // an agent always has someone who started it: without a name for them, it's as if they were gone
        let up = |k: &Job| k.parent.clone().filter(|p| !p.is_empty()).or_else(|| (k.depth > 0).then(|| "?".to_owned()));
        let link = |k: &Job| json!({ "parent": up(k), "bot": k.bot, "specialist": k.specialist, "access": k.access });
        let mut chain = vec![link(j)];
        let mut next = up(j);
        while chain.len() < 50 {
            let Some(k) = next.and_then(|p| jobs.iter().find(|k| k.id == p)) else { break };
            chain.push(link(k));
            next = up(k);
        }
        Access { host, chain, team }
    }

    /// The records of the bots it works for.
    fn records(&self) -> Vec<&Value> {
        let ids = bots::named_bots(&self.chain).unwrap_or_default();
        let team = self.team.as_deref().unwrap_or_default();
        ids.iter().filter_map(|id| team.iter().find(|b| b.get("id").and_then(Value::as_str) == Some(*id))).collect()
    }

    /// Whether it can work: everything about its bots is there. Else why it waits.
    pub(crate) fn ready(&self) -> Result<(), &'static str> {
        match &self.team {
            None => Err(NO_ANSWER),
            Some(team) if bots::record_missing(&self.chain, team) => Err(NO_RECORD),
            Some(_) => Ok(()),
        }
    }

    /// Whether it may use `tool`.
    pub(crate) fn allows(&self, tool: &str) -> bool {
        let Some(team) = &self.team else { return tool == "finish" };
        // a bot nobody knows the limits of can't get round that by handing the work to another one
        if bots::capability_of(tool).0 != "core" && self.records().into_iter().any(unreadable) {
            return false;
        }
        let host = self.host.clone();
        let legacy = move |b: &Value, t: &str| host.legacy_allows(b, t);
        if !bots::may_use(&self.chain, team, tool, Some(&legacy)) {
            return false;
        }
        if self.chain[0]["access"].is_null() {
            return true;
        }
        // an agent of an older bot (tool groups, no access map) can't get past them with an access list of its own
        let mut without = self.chain.clone();
        without[0]["access"] = Value::Null;
        bots::may_use(&without, team, tool, Some(&legacy)) || !without.is_empty()
    }

    /// What to tell the user about a record of its bots that is damaged.
    pub(crate) fn damaged(&self) -> Option<String> {
        let name = |b: &Value| {
            let n = text::field(b, "name");
            if n.is_empty() { "one of your bots".to_owned() } else { n }
        };
        let records = self.records();
        if let Some(b) = records.iter().find(|b| unreadable(b)) {
            return Some(format!(
                "Atlas can't read what {} may do, so it uses no tools and has the smallest budget. Choose on its page what it may do, and check its budget.",
                name(b)
            ));
        }
        let b = records.iter().find(|b| budget_in(b).1)?;
        Some(format!(
            "Atlas can't read the daily budget of {}, so it has the smallest one. Choose it again on its page.",
            name(b)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_budget_atlas_can_have_saved_is_one() {
        let of = |b: Value| budget_in(&json!({ "v": 2, "access": {}, "budget": b }));
        let good = json!({ "minutesPerDay": 60, "callsPerDay": 50, "moneyPerDay": 5 });
        let (b, damaged) = of(good.clone());
        assert_eq!((bots::clean_budget(&b), damaged), (bots::clean_budget(&good), false));
        for (k, v) in [
            ("minutesPerDay", json!(0)),
            ("minutesPerDay", json!(1441)),
            ("callsPerDay", json!("inf")),
            ("callsPerDay", json!("NaN")),
            ("callsPerDay", json!(true)),
            ("moneyPerDay", json!(-1)),
            ("moneyPerDay", json!("lots")),
            ("moneyPerDay", Value::Null),
        ] {
            let mut bad = good.clone();
            bad[k] = v.clone();
            let (b, damaged) = of(bad);
            assert!(damaged, "{k} {v}");
            assert_eq!(b[k], smallest()[k], "{k} {v}");
        }
        // from before budgets: the usual one
        assert_eq!(budget_in(&json!({ "groups": [] })), (Value::Null, false));
        assert_eq!(budget_in(&json!({ "groups": [], "budget": { "callsPerDay": 4 } })).0["minutesPerDay"], 120);
    }
}
