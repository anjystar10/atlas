//! Today's use per standing bot, and the budget brake (docs/BOTS_V2.md §4).
//!
//! The file is the apps' `crew-usage.json`: `{ "<botId>": {day, calls, ms, money, extraCalls, extraMs} }`, counted
//! per device, reset at local midnight. The rules (what's left, whether money may be spent) are
//! [`atlas_rules::bots::budget_check`] and [`atlas_rules::bots::money_allowed`]; this module makes them **hold under
//! concurrency**.
//!
//! The 0.12 apps check the budget and later count the call. With one mission that's exact; with several agents of the
//! same bot working at once, two could both see "1 call left" and both make it, ending one over. Here a model call is
//! **reserved** before it starts: the check and the count happen together under one lock ([`UsageBook::reserve_call`]),
//! so the count can never pass the allowance, however many agents race. A call that then doesn't answer is given
//! back ([`UsageBook::refund_call`]), because both apps only count answered calls. Money works the same way
//! ([`UsageBook::spend_money`]). Time can't be reserved (nobody knows how long a step takes), so the runtime cuts a
//! model call off when the day's time runs out instead (see `work.rs`).

use crate::host::{Clock, Disk};
use atlas_rules::bots;
use serde_json::{Map, Value, json};
use std::sync::{Arc, Mutex, MutexGuard};

/// The file name the apps use.
pub const FILE: &str = "crew-usage.json";

/// Today's use per standing bot on this device.
pub struct UsageBook {
    disk: Arc<dyn Disk>,
    clock: Arc<dyn Clock>,
    all: Mutex<Map<String, Value>>,
}

impl std::fmt::Debug for UsageBook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UsageBook").finish_non_exhaustive()
    }
}

/// A change to a bot's day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spend {
    /// Model calls.
    pub calls: i64,
    /// Working time.
    pub ms: i64,
    /// Money.
    pub money: i64,
    /// Extra calls the user gave for today.
    pub extra_calls: i64,
    /// Extra time the user gave for today.
    pub extra_ms: i64,
}

fn n(u: &Value, k: &str) -> i64 {
    crate::job::int_of(u.get(k))
}

impl UsageBook {
    /// Reads `crew-usage.json` (an unreadable file starts fresh, as both apps do).
    pub fn load(disk: Arc<dyn Disk>, clock: Arc<dyn Clock>) -> Self {
        let all = disk
            .read(FILE)
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| match v {
                Value::Object(o) => Some(o),
                _ => None,
            })
            .unwrap_or_default();
        UsageBook { disk, clock, all: Mutex::new(all) }
    }

    fn lock(&self) -> MutexGuard<'_, Map<String, Value>> {
        // a panic while holding this lock can only come from serde_json; the map is still whole, so carry on with it
        self.all.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Today, as the budget counts it (local midnight).
    pub fn day(&self) -> String {
        let now = self.clock.now();
        bots::day_of(now, self.clock.offset_min(now))
    }

    /// Today's use for a bot: `{day, calls, ms, money, extraCalls, extraMs}`.
    pub fn today(&self, bot_id: &str) -> Value {
        let day = self.day();
        let all = self.lock();
        bots::usage_today(all.get(bot_id).unwrap_or(&Value::Null), &day)
    }

    /// What's left: `{ok, reason, callsLeft, msLeft}` (`budget`: the bot's, or null for the defaults).
    pub fn check(&self, bot_id: &str, budget: &Value) -> Value {
        bots::budget_check(budget, &self.today(bot_id))
    }

    fn apply(&self, all: &mut Map<String, Value>, bot_id: &str, d: Spend) {
        let day = self.day();
        let mut u = bots::usage_today(all.get(bot_id).unwrap_or(&Value::Null), &day);
        if let Value::Object(o) = &mut u {
            for (k, add) in [
                ("calls", d.calls),
                ("ms", d.ms),
                ("money", d.money),
                ("extraCalls", d.extra_calls),
                ("extraMs", d.extra_ms),
            ] {
                let now = crate::job::int_of(o.get(k));
                o.insert(k.into(), json!(now.saturating_add(add)));
            }
        }
        all.insert(bot_id.into(), u);
    }

    fn save(&self, all: &Map<String, Value>) {
        let text = Value::Object(all.clone()).to_string();
        if let Err(e) = self.disk.write(FILE, &text) {
            tracing::warn!("bots: couldn't save today's use: {e}");
        }
    }

    /// Adds to a bot's day (time worked, the user's extra allowance).
    pub fn add(&self, bot_id: &str, d: Spend) {
        let mut all = self.lock();
        self.apply(&mut all, bot_id, d);
        self.save(&all);
    }

    /// Reserves one model call for `bot_id`, if its budget has room: `Ok(day)` (pass it to [`Self::refund_call`] if
    /// the call doesn't answer), or `Err(check)` with `budget_check`'s answer when the day's calls or time are used up.
    pub fn reserve_call(&self, bot_id: &str, budget: &Value) -> Result<String, Value> {
        let day = self.day();
        let mut all = self.lock();
        let u = bots::usage_today(all.get(bot_id).unwrap_or(&Value::Null), &day);
        let c = bots::budget_check(budget, &u);
        if c.get("ok") != Some(&Value::Bool(true)) {
            return Err(c);
        }
        self.apply(&mut all, bot_id, Spend { calls: 1, ..Spend::default() });
        self.save(&all);
        Ok(day)
    }

    /// Gives back a reserved call that didn't answer (only on the day it was reserved; a new day starts at 0 anyway).
    pub fn refund_call(&self, bot_id: &str, day: &str) {
        let mut all = self.lock();
        let Some(Value::Object(u)) = all.get_mut(bot_id) else { return };
        if u.get("day").and_then(Value::as_str) != Some(day) {
            return;
        }
        let calls = n(&Value::Object(u.clone()), "calls");
        u.insert("calls".into(), json!((calls - 1).max(0)));
        self.save(&all);
    }

    /// Spends `amount` for `bot_id` if today's money budget allows it (`moneyPerDay`; 0 means every spend goes to the
    /// user one by one). Checked and counted together, so two spends can't both squeeze under the limit.
    pub fn spend_money(&self, bot_id: &str, budget: &Value, amount: &Value) -> bool {
        let day = self.day();
        let mut all = self.lock();
        let u = bots::usage_today(all.get(bot_id).unwrap_or(&Value::Null), &day);
        if !bots::money_allowed(budget, &u, amount) {
            return false;
        }
        // money_allowed refused anything that isn't a finite number of 0 or more, so this reads it the same way
        let a = amount.as_f64().or_else(|| amount.as_str().and_then(|s| s.trim().parse().ok())).unwrap_or(0.0);
        let cents = a.ceil() as i64;
        self.apply(&mut all, bot_id, Spend { money: cents.max(0), ..Spend::default() });
        self.save(&all);
        true
    }

    /// The whole file (for the app's screens).
    pub fn snapshot(&self) -> Value {
        Value::Object(self.lock().clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::MemDisk;
    use std::sync::atomic::{AtomicI64, Ordering};

    struct Fixed(AtomicI64);
    impl Clock for Fixed {
        fn now(&self) -> i64 {
            self.0.load(Ordering::SeqCst)
        }
        fn offset_min(&self, _: i64) -> i64 {
            60
        }
    }

    fn book(now: i64) -> (UsageBook, Arc<MemDisk>, Arc<Fixed>) {
        let disk = Arc::new(MemDisk::new());
        let clock = Arc::new(Fixed(AtomicI64::new(now)));
        (UsageBook::load(disk.clone(), clock.clone()), disk, clock)
    }

    #[test]
    fn reservations_stop_exactly_at_the_limit() {
        let (b, disk, _) = book(1_000);
        let budget = json!({"callsPerDay": 3, "minutesPerDay": 60});
        for _ in 0..3 {
            assert!(b.reserve_call("atlas", &budget).is_ok());
        }
        let c = b.reserve_call("atlas", &budget).unwrap_err();
        assert_eq!(c["reason"], "calls");
        assert_eq!(b.today("atlas")["calls"], 3);
        let saved: Value = serde_json::from_str(&disk.read(FILE).unwrap()).unwrap();
        assert_eq!(saved["atlas"]["calls"], 3, "the apps' own file and shape");
        // a call that didn't answer is given back
        let (b2, _, _) = book(1_000);
        let day = b2.reserve_call("x", &budget).unwrap();
        b2.refund_call("x", &day);
        assert_eq!(b2.today("x")["calls"], 0);
    }

    #[test]
    fn extra_allowance_and_time_count() {
        let (b, _, _) = book(1_000);
        let budget = json!({"callsPerDay": 1, "minutesPerDay": 1});
        assert!(b.reserve_call("a", &budget).is_ok());
        assert!(b.reserve_call("a", &budget).is_err());
        b.add("a", Spend { extra_calls: 2, ..Spend::default() });
        assert!(b.reserve_call("a", &budget).is_ok());
        b.add("a", Spend { ms: 60_000, ..Spend::default() });
        assert_eq!(b.reserve_call("a", &budget).unwrap_err()["reason"], "time");
    }

    #[test]
    fn a_new_day_starts_fresh_at_local_midnight() {
        let (b, _, clock) = book(1_000);
        let budget = json!({"callsPerDay": 1});
        let day = b.reserve_call("a", &budget).unwrap();
        assert!(b.reserve_call("a", &budget).is_err());
        clock.0.store(1_000 + 24 * 3_600_000, Ordering::SeqCst);
        assert!(b.reserve_call("a", &budget).is_ok());
        b.refund_call("a", &day);
        assert_eq!(b.today("a")["calls"], 1, "yesterday's refund doesn't touch today");
    }

    #[test]
    fn money_never_passes_the_limit_and_fails_closed() {
        let (b, _, _) = book(1_000);
        let budget = json!({"moneyPerDay": 100});
        assert!(b.spend_money("t", &budget, &json!(60)));
        assert!(!b.spend_money("t", &budget, &json!(41)));
        assert!(b.spend_money("t", &budget, &json!("40")));
        assert!(!b.spend_money("t", &budget, &json!(1)));
        assert!(!b.spend_money("t", &budget, &json!("lots")));
        assert!(!b.spend_money("u", &json!({}), &json!(1)), "0 a day: every spend goes to the user");
        assert!(!b.spend_money("u", &budget, &json!(-5)));
        assert!(!b.spend_money("u", &budget, &Value::Null));
    }

    #[test]
    fn an_unreadable_file_starts_fresh() {
        let disk = Arc::new(MemDisk::with(FILE, "{not json"));
        let b = UsageBook::load(disk, Arc::new(Fixed(AtomicI64::new(5))));
        assert_eq!(b.today("atlas")["calls"], 0);
    }
}
