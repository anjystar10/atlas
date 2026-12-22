//! # A stand-in trading core
//!
//! Until wave 2 plugs in `atlas-trade`, the Trade screen talks to this. It behaves like today's PC app
//! (`desktop/trading.js`) where the screen can see it: new accounts need keys, making an account LIVE and turning
//! trading back on ask you first, limits are clamped to sane ranges, pre-approving needs its instruments. It sends
//! nothing anywhere and keeps everything in memory. The rules here are only a stand-in for the screen's tests and
//! screenshots; the real ones are p6's.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use super::desk::{
    Account, AccountForm, Broker, CheckResult, Confirm, Desk, Keys, Limits, LimitsForm, Mode, Outcome, RemoteAccount,
    Standing, StandingForm, TradeDesk,
};

/// What is waiting for your tap.
#[derive(Clone, Debug, PartialEq)]
enum Pending {
    Live(AccountForm, Option<Keys>),
    Resume,
    Standing(String, Standing),
}

#[derive(Default)]
struct State {
    desk: Desk,
    standing: Vec<(String, Standing)>,
    pending: Vec<(String, Pending)>,
    // which accounts have keys saved (the keys themselves are dropped: the stand-in never needs them)
    keyed: Vec<String>,
    next: u32,
    calls: Vec<String>,
}

/// The stand-in. `MockDesk::demo()` has two accounts, as the screenshots show.
#[derive(Default)]
pub struct MockDesk {
    locked: AtomicBool,
    s: Mutex<State>,
}

/// LIVE accounts start at these limits (traderules.js `DEFAULT_LIMITS`).
#[must_use]
pub fn live_limits() -> Limits {
    Limits {
        max_order_usd: 50.0,
        max_contracts: 1.0,
        max_daily_loss_usd: 25.0,
        max_orders_per_day: 2.0,
        max_open_positions: 2.0,
        symbols: vec![],
        hours: None,
        allow_derivatives: false,
    }
}

/// PAPER accounts start at practice-sized limits (traderules.js `PAPER_LIMITS`).
#[must_use]
pub fn paper_limits() -> Limits {
    Limits {
        max_order_usd: 1000.0,
        max_contracts: 2.0,
        max_daily_loss_usd: 1000.0,
        max_orders_per_day: 20.0,
        max_open_positions: 5.0,
        ..live_limits()
    }
}

impl MockDesk {
    /// Two accounts: a Bybit demo and a LIVE prop firm evaluation.
    #[must_use]
    pub fn demo() -> Self {
        let m = Self::default();
        if let Ok(mut s) = m.s.lock() {
            s.desk.accounts = vec![
                Account {
                    id: "acct-demo".into(),
                    name: "Bybit demo".into(),
                    broker: Broker::Bybit,
                    mode: Mode::Paper,
                    limits: paper_limits(),
                    ..Account::default()
                },
                Account {
                    id: "acct-topstep".into(),
                    name: "Topstep 50K".into(),
                    broker: Broker::ProjectX,
                    mode: Mode::Live,
                    base: "https://api.topstepx.com".into(),
                    remote_id: "8812".into(),
                    limits: Limits {
                        symbols: vec!["MNQ".into(), "MES".into()],
                        hours: Some(("14:30".into(), "20:00".into())),
                        ..live_limits()
                    },
                    can_preapprove: true,
                },
            ];
            s.keyed = vec!["acct-demo".into(), "acct-topstep".into()];
        }
        m
    }

    /// The shell's lock, for tests: while it's on, nothing here counts as your click.
    pub fn set_locked(&self, on: bool) {
        self.locked.store(on, Ordering::SeqCst);
    }

    fn locked(&self) -> bool {
        self.locked.load(Ordering::SeqCst)
    }

    /// What the screen asked for, oldest first, in words (never a key).
    #[must_use]
    pub fn calls(&self) -> Vec<String> {
        self.s.lock().map(|s| s.calls.clone()).unwrap_or_default()
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> Option<T> {
        self.s.lock().ok().map(|mut s| f(&mut s))
    }
}

fn number(s: &str, lo: f64, hi: f64) -> Option<f64> {
    let x: f64 = s.trim().trim_start_matches('$').replace(',', "").parse().ok()?;
    x.is_finite().then_some(x.clamp(lo, hi))
}

fn clock(s: &str) -> bool {
    let s = s.trim();
    let Some((h, m)) = s.split_once(':') else { return false };
    (1..=2).contains(&h.len()) && m.len() == 2 && h.chars().chain(m.chars()).all(|c| c.is_ascii_digit())
}

fn symbols(s: &str) -> Vec<String> {
    s.split([',', ' ']).map(|x| x.trim().to_uppercase()).filter(|x| !x.is_empty()).take(30).collect()
}

fn ticket(s: &mut State, p: Pending) -> String {
    s.next += 1;
    let t = format!("t{}", s.next);
    s.pending.push((t.clone(), p));
    t
}

fn store(s: &mut State, form: &AccountForm, keys: Option<&Keys>) -> String {
    let id = form.id.clone().unwrap_or_else(|| {
        s.next += 1;
        format!("acct-{}", s.next)
    });
    let was = s.desk.accounts.iter().position(|a| a.id == id);
    let was_live = was.is_some_and(|i| s.desk.accounts[i].mode == Mode::Live);
    let name = form.name.trim();
    let a = Account {
        id: id.clone(),
        name: if name.is_empty() { "Trading account".into() } else { name.chars().take(60).collect() },
        broker: form.broker,
        mode: form.mode,
        base: if form.broker == Broker::ProjectX { form.base.trim().to_string() } else { String::new() },
        remote_id: form.remote_id.clone(),
        // becoming LIVE starts from the LIVE defaults; an edit keeps the limits it had
        limits: match (was, form.mode) {
            (Some(i), Mode::Live) if was_live => s.desk.accounts[i].limits.clone(),
            (_, Mode::Live) => live_limits(),
            (Some(i), Mode::Paper) => s.desk.accounts[i].limits.clone(),
            (None, Mode::Paper) => paper_limits(),
        },
        can_preapprove: form.mode == Mode::Live,
    };
    match was {
        Some(i) => s.desk.accounts[i] = a,
        None => s.desk.accounts.push(a),
    }
    if keys.is_some() && !s.keyed.contains(&id) {
        s.keyed.push(id.clone());
    }
    id
}

impl TradeDesk for MockDesk {
    fn desk(&self) -> Desk {
        self.with(|s| s.desk.clone()).unwrap_or_default()
    }

    fn check(&self, form: &AccountForm, keys: Option<Keys>) -> CheckResult {
        self.with(|s| {
            s.calls.push(format!("check {}", form.broker.id()));
            let saved = form.id.as_ref().is_some_and(|id| s.keyed.contains(id));
            if keys.is_none() && !saved {
                return CheckResult::Failed("The keys are needed.".into());
            }
            match form.broker {
                Broker::Bybit => CheckResult::Works("Works. Equity $1,000.00.".into()),
                Broker::ProjectX if !form.base.trim().starts_with("https://") => {
                    CheckResult::Failed("The prop firm address must look like https://api.topstepx.com".into())
                }
                Broker::ProjectX => CheckResult::Accounts(vec![
                    RemoteAccount { id: "8812".into(), label: "50K Combine · $50,000.00".into() },
                    RemoteAccount { id: "9031".into(), label: "Practice · $150,000.00".into() },
                ]),
            }
        })
        .unwrap_or_else(|| CheckResult::Failed("Something went wrong.".into()))
    }

    fn save(&self, form: &AccountForm, keys: Option<Keys>) -> Outcome {
        if self.locked() {
            return Outcome::Locked;
        }
        self.with(|s| {
            s.calls.push(format!("save {} {}", form.broker.id(), form.mode.id()));
            if form.broker == Broker::ProjectX && !form.base.trim().starts_with("https://") {
                return Outcome::Refused("The prop firm address must look like https://api.topstepx.com".into());
            }
            let known = form.id.as_ref().is_some_and(|id| s.keyed.contains(id));
            if keys.is_none() && !known {
                return Outcome::Refused("The keys are needed.".into());
            }
            let was_live = form.id.as_ref().is_some_and(|id| s.desk.accounts.iter().any(|a| &a.id == id && a.mode == Mode::Live));
            if form.mode == Mode::Live && !was_live {
                let name = if form.name.trim().is_empty() { "Trading account" } else { form.name.trim() };
                let t = ticket(s, Pending::Live(form.clone(), keys));
                return Outcome::Confirm(Confirm {
                    ticket: t,
                    title: "Real money".into(),
                    message: format!("Make “{name}” a LIVE account?"),
                    detail: "Orders will use real money. Each LIVE order shows you what it is and its worst case, and waits for your OK (or a plan you confirmed). Its limits start at the LIVE defaults ($50.00 or 1 contract an order, $25.00 loss a day, 2 trades a day); change them in Limits. Losses are possible.".into(),
                    yes: "Make It LIVE".into(),
                    no: "Keep It Paper".into(),
                });
            }
            store(s, form, keys.as_ref());
            Outcome::Done("Saved".into())
        })
        .unwrap_or_else(|| Outcome::Refused("Something went wrong.".into()))
    }

    fn set_limits(&self, account: &str, f: &LimitsForm) -> Outcome {
        if self.locked() {
            return Outcome::Locked;
        }
        self.with(|s| {
            s.calls.push(format!("limits {account}"));
            let Some(a) = s.desk.accounts.iter_mut().find(|a| a.id == account) else {
                return Outcome::Refused("No such account.".into());
            };
            let futures = a.broker == Broker::ProjectX;
            let read =
                |v: &str, lo, hi, what: &str| number(v, lo, hi).ok_or_else(|| format!("Write a number for {what}."));
            let parsed = (|| -> Result<Limits, String> {
                let mut l = a.limits.clone();
                if futures {
                    l.max_contracts = read(&f.per_order, 1.0, 100.0, "contracts per order")?;
                } else {
                    l.max_order_usd = read(&f.per_order, 1.0, 1e7, "the most per order")?;
                }
                l.max_daily_loss_usd = read(&f.daily_loss, 1.0, 1e7, "the daily loss")?;
                l.max_orders_per_day = read(&f.per_day, 1.0, 200.0, "trades a day")?;
                l.max_open_positions = read(&f.open, 1.0, 50.0, "open positions")?;
                l.symbols = symbols(&f.symbols);
                l.hours =
                    (clock(&f.start) && clock(&f.end)).then(|| (f.start.trim().to_string(), f.end.trim().to_string()));
                if futures && a.mode == Mode::Live {
                    l.allow_derivatives = f.allow_derivatives;
                }
                Ok(l)
            })();
            match parsed {
                Ok(l) => {
                    a.limits = l;
                    Outcome::Done("Limits saved".into())
                }
                Err(e) => Outcome::Refused(e),
            }
        })
        .unwrap_or_else(|| Outcome::Refused("Something went wrong.".into()))
    }

    fn standing(&self, account: &str) -> Option<Standing> {
        self.with(|s| s.standing.iter().find(|(a, _)| a == account).map(|(_, st)| st.clone())).flatten()
    }

    fn set_standing(&self, account: &str, form: Option<&StandingForm>) -> Outcome {
        if form.is_some() && self.locked() {
            return Outcome::Locked;
        }
        self.with(|s| {
            s.calls.push(format!("standing {account} {}", if form.is_some() { "on" } else { "off" }));
            let Some(f) = form else {
                s.standing.retain(|(a, _)| a != account);
                return Outcome::Done("LIVE trades ask every time again".into());
            };
            let Some(a) = s.desk.accounts.iter().find(|a| a.id == account) else {
                return Outcome::Refused("No such account.".into());
            };
            let syms = symbols(&f.symbols);
            if syms.is_empty() {
                return Outcome::Refused("List the instruments these limits cover.".into());
            }
            let futures = a.broker == Broker::ProjectX;
            let (Some(per), Some(loss)) = (number(&f.per_order, 1.0, 1e7), number(&f.daily_loss, 1.0, 1e7)) else {
                return Outcome::Refused("Write a number for each limit.".into());
            };
            let days = number(&f.days, 1.0, 90.0).unwrap_or(7.0);
            let per_order = if futures { format!("{per} contract(s)") } else { format!("${per}") };
            let st = Standing { symbols: syms.clone(), per_order: per_order.clone(), daily_loss: format!("${loss}"), until: format!("for {days} days") };
            let name = a.name.clone();
            let t = ticket(s, Pending::Standing(account.to_string(), st));
            Outcome::Confirm(Confirm {
                ticket: t,
                title: "LIVE trading without a tap".into(),
                message: format!("Let Atlas place LIVE orders on {name} without asking you each time?"),
                detail: format!("Only {}; at most {per_order} per order; at most ${loss} lost in a day; for {days} days. Every account limit still applies, and anything outside these still asks. This is real money: losses are possible.", syms.join(", ")),
                yes: "Pre-approve These Trades".into(),
                no: "Cancel".into(),
            })
        })
        .unwrap_or_else(|| Outcome::Refused("Something went wrong.".into()))
    }

    fn stop_all(&self, reason: &str) -> Outcome {
        self.with(|s| {
            s.calls.push(format!("stop_all {reason}"));
            s.desk.killed = true;
            Outcome::Done("Trading stopped".into())
        })
        .unwrap_or_else(|| Outcome::Refused("Something went wrong.".into()))
    }

    fn resume(&self) -> Outcome {
        if self.locked() {
            return Outcome::Locked;
        }
        self.with(|s| {
            s.calls.push("resume".into());
            let t = ticket(s, Pending::Resume);
            Outcome::Confirm(Confirm {
                ticket: t,
                title: "Trading".into(),
                message: "Turn trading back on?".into(),
                detail: "Atlas will be able to place orders again, inside each account's limits (LIVE orders still ask you).".into(),
                yes: "Turn Trading Back On".into(),
                no: "Keep It Stopped".into(),
            })
        })
        .unwrap_or_else(|| Outcome::Refused("Something went wrong.".into()))
    }

    fn confirm(&self, ticket: &str, yes: bool) -> Outcome {
        if yes && self.locked() {
            return Outcome::Locked;
        }
        self.with(|s| {
            s.calls.push(format!("confirm {ticket} {yes}"));
            let Some(i) = s.pending.iter().position(|(t, _)| t == ticket) else {
                return Outcome::Refused("That question has expired. Ask again.".into());
            };
            let (_, p) = s.pending.remove(i);
            match (p, yes) {
                (Pending::Live(..), false) => Outcome::Refused("Kept as paper.".into()),
                (Pending::Live(form, keys), true) => {
                    store(s, &form, keys.as_ref());
                    Outcome::Done("Saved".into())
                }
                (Pending::Resume, false) => Outcome::Refused("Trading stays stopped.".into()),
                (Pending::Resume, true) => {
                    s.desk.killed = false;
                    Outcome::Done("Trading is back on".into())
                }
                (Pending::Standing(..), false) => Outcome::Refused("Nothing changed.".into()),
                (Pending::Standing(a, st), true) => {
                    s.standing.retain(|(x, _)| x != &a);
                    s.standing.push((a, st));
                    Outcome::Done("LIVE trades inside your limits won't ask now".into())
                }
            }
        })
        .unwrap_or_else(|| Outcome::Refused("Something went wrong.".into()))
    }
}
