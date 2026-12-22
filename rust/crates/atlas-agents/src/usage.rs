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
//! ([`UsageBook::spend_money`]). Time can't be reserved (nobody knows how long a step takes), so every
//! worker's time counts as it passes, and a model call is cut off the moment its bot's day runs out (`work.rs`).

use crate::host::{Clock, Disk, keep_aside};
use atlas_rules::bots;
use serde_json::{Map, Value, json};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// The file name the apps use.
pub const FILE: &str = "crew-usage.json";

/// Today's use per standing bot on this device.
pub struct UsageBook {
    disk: Arc<dyn Disk>,
    clock: Arc<dyn Clock>,
    all: Mutex<Map<String, Value>>,
    /// The day whose use nobody knows, because the file couldn't be read: a bot not counted yet counts as having used
    /// its day up, so the user is asked instead of every budget starting again at nothing.
    unknown_day: Option<String>,
    /// The file is there but couldn't be read: never overwrite it.
    keep_file: bool,
    /// Workers at it now: (ticket, bot, working since). Their time counts before they've reported it.
    working: Mutex<Vec<(u64, String, i64)>>,
    tickets: AtomicU64,
    /// Woken when the time left changes other than by passing: a worker joins or leaves, or the user gives more.
    pub(crate) changed: tokio::sync::Notify,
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
    /// Reads `crew-usage.json`. An unreadable file doesn't start fresh (both 0.12 apps did): see `unknown_day`.
    pub fn load(disk: Arc<dyn Disk>, clock: Arc<dyn Clock>) -> Self {
        let now = clock.now();
        let today = || Some(bots::day_of(now, clock.offset_min(now)));
        let (all, unknown_day, keep_file) = match disk.read(FILE) {
            Ok(None) => (Map::new(), None, false),
            Ok(Some(t)) => match serde_json::from_str::<Value>(&t) {
                Ok(Value::Object(o)) => (o, None, false),
                _ => (Map::new(), today(), keep_aside(disk.as_ref(), FILE, &t, now).is_err()),
            },
            Err(e) => {
                tracing::warn!("bots: today's use is unknown: {e}");
                (Map::new(), today(), true)
            }
        };
        UsageBook {
            disk,
            clock,
            all: Mutex::new(all),
            unknown_day,
            keep_file,
            working: Mutex::new(Vec::new()),
            tickets: AtomicU64::new(0),
            changed: tokio::sync::Notify::new(),
        }
    }

    fn workers(&self) -> MutexGuard<'_, Vec<(u64, String, i64)>> {
        self.working.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A worker starts on a mission of `bot_id`: its time counts from now. Returns its ticket.
    pub(crate) fn begin(&self, bot_id: &str) -> u64 {
        let t = self.tickets.fetch_add(1, Ordering::SeqCst);
        let now = self.clock.now();
        self.workers().push((t, bot_id.to_owned(), now));
        self.changed.notify_waiters();
        t
    }

    /// Moves a worker's time since its last report into its bot's day. Returns how much that was.
    pub(crate) fn tick(&self, ticket: u64) -> i64 {
        let mut all = self.lock();
        let (bot, d) = {
            let mut w = self.workers();
            let Some(x) = w.iter_mut().find(|x| x.0 == ticket) else { return 0 };
            let now = self.clock.now();
            let d = (now - x.2).max(0);
            x.2 = now;
            (x.1.clone(), d)
        };
        if d > 0 {
            self.apply(&mut all, &bot, Spend { ms: d, ..Spend::default() });
            self.save(&all);
        }
        d
    }

    /// The worker is done.
    pub(crate) fn end(&self, ticket: u64) {
        self.tick(ticket);
        self.workers().retain(|x| x.0 != ticket);
        self.changed.notify_waiters();
    }

    /// The bot's day as it is this moment: what's saved, plus the time its workers haven't reported yet.
    fn live(&self, all: &mut Map<String, Value>, bot_id: &str, budget: &Value) -> Value {
        let day = self.day();
        if self.unknown_day.as_deref() == Some(day.as_str()) && !all.contains_key(bot_id) {
            let b = bots::clean_budget(budget);
            let seeded = json!({ "day": day, "calls": n(&b, "callsPerDay"), "ms": n(&b, "minutesPerDay") * 60_000,
                "money": n(&b, "moneyPerDay"), "extraCalls": 0, "extraMs": 0 });
            all.insert(bot_id.to_owned(), seeded);
        }
        let mut u = bots::usage_today(all.get(bot_id).unwrap_or(&Value::Null), &day);
        let now = self.clock.now();
        let running: i64 = self.workers().iter().filter(|x| x.1 == bot_id).map(|x| (now - x.2).max(0)).sum();
        u["ms"] = json!(n(&u, "ms") + running);
        u
    }

    /// The time a bot has left today, and how many of its workers are using it up right now.
    pub(crate) fn time_left(&self, bot_id: &str, budget: &Value) -> (i64, i64) {
        let left = n(&self.check(bot_id, budget), "msLeft");
        let k = self.workers().iter().filter(|x| x.1 == bot_id).count();
        (left, i64::try_from(k).unwrap_or(1).max(1))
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
        let mut all = self.lock();
        let u = self.live(&mut all, bot_id, budget);
        bots::budget_check(budget, &u)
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
        if self.keep_file {
            return;
        }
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
        drop(all);
        self.changed.notify_waiters();
    }

    /// Reserves one model call for `bot_id`, if its budget has room: `Ok(day)` (pass it to [`Self::refund_call`] if
    /// the call doesn't answer), or `Err(check)` with `budget_check`'s answer when the day's calls or time are used up.
    pub fn reserve_call(&self, bot_id: &str, budget: &Value) -> Result<String, Value> {
        let day = self.day();
        let mut all = self.lock();
        let u = self.live(&mut all, bot_id, budget);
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
        let mut all = self.lock();
        let u = self.live(&mut all, bot_id, budget);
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
        let saved: Value = serde_json::from_str(&disk.read(FILE).unwrap().unwrap()).unwrap();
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
    fn an_unreadable_file_counts_as_a_day_used_up_until_the_user_gives_more() {
        let disk = Arc::new(MemDisk::with(FILE, "{not json"));
        let clock = Arc::new(Fixed(AtomicI64::new(5)));
        let b = UsageBook::load(disk.clone(), clock.clone());
        assert_eq!(disk.read("crew-usage.unreadable-5.json").unwrap().as_deref(), Some("{not json"), "kept aside");
        let budget = json!({"callsPerDay": 9});
        assert!(b.reserve_call("atlas", &budget).is_err(), "asks, rather than starting again at nothing");
        b.add("atlas", Spend { extra_calls: 1, extra_ms: 60_000, ..Spend::default() });
        assert!(b.reserve_call("atlas", &budget).is_ok());
        clock.0.store(5 + 24 * 3_600_000, Ordering::SeqCst);
        assert!(b.reserve_call("other", &budget).is_ok(), "a new day is known again");
        // there, but unreadable for now: never overwritten
        let disk = Arc::new(MemDisk::with(FILE, r#"{"a":{"day":"x"}}"#));
        disk.set_broken(true);
        let b = UsageBook::load(disk.clone(), Arc::new(Fixed(AtomicI64::new(5))));
        disk.set_broken(false);
        assert!(b.reserve_call("a", &budget).is_err());
        b.add("a", Spend { extra_calls: 1, ..Spend::default() });
        assert_eq!(disk.read(FILE).unwrap().as_deref(), Some(r#"{"a":{"day":"x"}}"#));
    }

    #[test]
    fn time_counts_while_it_passes_for_every_worker() {
        let (b, _, clock) = book(1_000);
        let budget = json!({"minutesPerDay": 1});
        let (x, _y) = (b.begin("a"), b.begin("a"));
        clock.0.store(21_000, Ordering::SeqCst);
        assert_eq!(b.time_left("a", &budget), (20_000, 2), "two workers, 20 s each");
        assert_eq!(b.tick(x), 20_000);
        assert_eq!(b.time_left("a", &budget).0, 20_000, "reporting it changes nothing");
        clock.0.store(31_000, Ordering::SeqCst);
        assert_eq!(b.reserve_call("a", &budget).unwrap_err()["reason"], "time");
    }
}
