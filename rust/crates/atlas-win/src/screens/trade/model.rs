//! # The Trade screen's logic, without a window
//!
//! Everything the Trade screen does between your click and the trading core: which sheet is open, what it starts
//! with, turning what you typed into a request, and turning the core's answer into words on screen. It holds no
//! Slint types, so `cargo test` checks it on a machine with no display; `trade.rs` only copies [`View`] into the
//! window and reads [`Fields`] back.
//!
//! What it never does: decide whether an order, a limit, a key or a LIVE switch is acceptable. It forwards your input
//! and shows the answer ([`super::desk`] explains why).

use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::desk::{
    Account, AccountForm, Broker, CheckResult, Confirm, Keys, Limits, LimitsForm, Mode, Outcome, RemoteAccount,
    StandingForm, TradeDesk,
};

/// A question asked this recently was asked by the same click that opened the page, so it isn't a stale one.
const JUST_ASKED: Duration = Duration::from_millis(500);

/// Which sheet is over the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Sheet {
    /// None: the page.
    #[default]
    None,
    /// Connect or edit an account.
    Account,
    /// An account's limits.
    Limits,
    /// Pre-approve LIVE trades.
    Standing,
    /// "Stop All Trading?"
    Stop,
    /// A question from the core that only your tap answers.
    Confirm,
}

impl Sheet {
    /// The id the UI uses.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Account => "account",
            Self::Limits => "limits",
            Self::Standing => "standing",
            Self::Stop => "stop",
            Self::Confirm => "confirm",
        }
    }
}

/// A string that is never printed (an API key or secret while it's in a form).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Hidden(pub String);

impl fmt::Debug for Hidden {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_empty() { "\"\"" } else { "[redacted]" })
    }
}

/// Every field of every sheet, as the window holds them. The window keeps them while a sheet is open; the model
/// fills them when one opens ([`Effect::fill`]) and reads them on Check / Save.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Fields {
    /// bybit / projectx
    pub broker: String,
    /// paper / live
    pub mode: String,
    /// The account's name.
    pub name: String,
    /// The prop firm's address.
    pub base: String,
    /// The prop firm account picked.
    pub remote: String,
    /// Bybit API key.
    pub key: Hidden,
    /// Bybit API secret.
    pub secret: Hidden,
    /// ProjectX username.
    pub user: Hidden,
    /// ProjectX API key.
    pub api_key: Hidden,
    /// Limits: per order.
    pub per_order: String,
    /// Limits: daily loss.
    pub daily_loss: String,
    /// Limits: trades a day.
    pub per_day: String,
    /// Limits: open positions.
    pub open: String,
    /// Limits / standing: symbols.
    pub symbols: String,
    /// Limits: hours from.
    pub start: String,
    /// Limits: hours to.
    pub end: String,
    /// Limits: LIVE futures allowed.
    pub derivatives: bool,
    /// Standing: for how many days.
    pub days: String,
}

/// One account as the page shows it, already in words.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct AccountRow {
    /// Stable id.
    pub id: String,
    /// "Bybit demo".
    pub name: String,
    /// LIVE (real money).
    pub live: bool,
    /// "Bybit spot" / "ProjectX futures · https://… · account 8812".
    pub broker_line: String,
    /// "$50.00 per order · $25.00 daily loss · 2 trades a day · 2 open".
    pub limits_line: String,
    /// The Pre-Approve button shows.
    pub can_preapprove: bool,
}

/// Everything the window shows, worked out from the core's answers.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)] // plain facts for the window to draw, not a state machine
pub struct View {
    /// What a yes in the open sheet answers: the question's ticket, or the account that is pre-approved.
    pub answers: String,
    /// "2 accounts", "Trading is stopped", "No accounts yet".
    pub heading: String,
    /// The stop switch is on.
    pub killed: bool,
    /// The accounts.
    pub accounts: Vec<AccountRow>,
    /// Stop All Trading shows (there are accounts and trading isn't stopped).
    pub can_stop: bool,
    /// The open sheet.
    pub sheet: Sheet,
    /// The sheet's title.
    pub title: String,
    /// The line under the sheet's fields ("Checking…", an error).
    pub status: String,
    /// muted / ok / bad.
    pub status_tone: String,
    /// The account sheet edits an existing account (the broker is fixed).
    pub editing: bool,
    /// The limits / standing sheet is for a futures account (contracts, not dollars).
    pub futures: bool,
    /// The limits sheet shows "Allow LIVE futures".
    pub show_derivatives: bool,
    /// The prop firm accounts to pick from, after Check.
    pub remotes: Vec<RemoteAccount>,
    /// What the per-order field means on this sheet ("Most per order (dollars)").
    pub per_order_label: String,
    /// The standing sheet's note about what's on now.
    pub standing_note: String,
    /// The standing sheet's secondary button: "Turn Off" or "Cancel".
    pub secondary: String,
    /// The core's question, while the confirm sheet is up.
    pub confirm: Confirm,
}

/// What the window should do after a click besides showing the new [`View`].
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Effect {
    /// A short message at the bottom of the window.
    pub toast: Option<String>,
    /// Put these in the fields (a sheet just opened).
    pub fill: Option<Fields>,
    /// Empty the secret fields: they've been handed over or the sheet closed.
    pub clear_secrets: bool,
}

/// The Trade screen's state and logic.
pub struct TradeModel {
    desk: Arc<dyn TradeDesk>,
    sheet: Sheet,
    // the sheet a confirm came from, to go back to on "no"
    back: Sheet,
    account: Option<String>,
    status: (String, &'static str),
    remotes: Vec<RemoteAccount>,
    confirm: Confirm,
    // when that question appeared (see JUST_ASKED)
    asked: Option<Instant>,
}

/// $1,234.50, as Electron's `money()` writes it.
#[must_use]
pub fn money(x: f64) -> String {
    let neg = x < 0.0;
    let cents = (x.abs() * 100.0).round();
    // the rounded number of cents fits comfortably in u64 for any amount a trading limit can hold
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cents = cents as u64;
    let whole = (cents / 100).to_string();
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("{}${grouped}.{:02}", if neg { "-" } else { "" }, cents % 100)
}

/// A count as a person writes it: 2, not 2.0 (1.5 stays 1.5).
#[must_use]
pub fn count(x: f64) -> String {
    if (x.fract()).abs() < 1e-9 { format!("{x:.0}") } else { format!("{x}") }
}

fn broker_line(a: &Account) -> String {
    let mut s = match a.broker {
        Broker::Bybit => "Bybit spot".to_string(),
        Broker::ProjectX => format!("ProjectX futures · {}", a.base),
    };
    if !a.remote_id.is_empty() {
        s.push_str(" · account ");
        s.push_str(&a.remote_id);
    }
    s
}

fn limits_line(a: &Account) -> String {
    let l = &a.limits;
    let mut parts = vec![
        match a.broker {
            Broker::Bybit => format!("{} per order", money(l.max_order_usd)),
            Broker::ProjectX => format!("{} contract(s) per order", count(l.max_contracts)),
        },
        format!("{} daily loss", money(l.max_daily_loss_usd)),
        format!("{} trades a day", count(l.max_orders_per_day)),
        format!("{} open", count(l.max_open_positions)),
    ];
    if !l.symbols.is_empty() {
        parts.push(format!("only {}", l.symbols.join(", ")));
    }
    if let Some((s, e)) = &l.hours {
        parts.push(format!("{s}–{e}"));
    }
    if a.broker == Broker::ProjectX && a.mode == Mode::Live {
        parts.push(if l.allow_derivatives { "futures on" } else { "futures off" }.to_string());
    }
    parts.join(" · ")
}

/// The words the page heads its card with.
#[must_use]
pub fn heading(killed: bool, accounts: usize) -> String {
    match (killed, accounts) {
        (true, _) => "Trading is stopped".into(),
        (false, 0) => "No accounts yet".into(),
        (false, 1) => "1 account".into(),
        (false, n) => format!("{n} accounts"),
    }
}

impl TradeModel {
    /// A model over the trading core.
    #[must_use]
    pub fn new(desk: Arc<dyn TradeDesk>) -> Self {
        Self {
            desk,
            sheet: Sheet::None,
            back: Sheet::None,
            account: None,
            status: (String::new(), "muted"),
            remotes: vec![],
            confirm: Confirm::default(),
            asked: None,
        }
    }

    fn find(&self, id: &str) -> Option<Account> {
        self.desk.desk().accounts.into_iter().find(|a| a.id == id)
    }

    fn open(&mut self, sheet: Sheet, account: Option<String>) {
        self.sheet = sheet;
        self.back = Sheet::None;
        self.account = account;
        self.status = (String::new(), "muted");
        self.remotes.clear();
    }

    fn say(&mut self, text: impl Into<String>, tone: &'static str) {
        self.status = (text.into(), tone);
    }

    /// "Connect an Account": an empty account sheet (Bybit, PAPER).
    pub fn connect(&mut self) -> Effect {
        self.open(Sheet::Account, None);
        Effect {
            fill: Some(Fields {
                broker: "bybit".into(),
                mode: "paper".into(),
                base: "https://api.topstepx.com".into(),
                ..Fields::default()
            }),
            clear_secrets: true,
            ..Effect::default()
        }
    }

    /// "Edit" on an account: its sheet with what it has now (keys stay saved unless you type new ones).
    pub fn edit(&mut self, id: &str) -> Effect {
        let Some(a) = self.find(id) else { return Effect::default() };
        self.open(Sheet::Account, Some(a.id.clone()));
        if !a.remote_id.is_empty() {
            self.remotes = vec![RemoteAccount { id: a.remote_id.clone(), label: a.remote_id.clone() }];
        }
        Effect {
            fill: Some(Fields {
                broker: a.broker.id().into(),
                mode: a.mode.id().into(),
                name: a.name,
                base: if a.base.is_empty() { "https://api.topstepx.com".into() } else { a.base },
                remote: a.remote_id,
                ..Fields::default()
            }),
            clear_secrets: true,
            ..Effect::default()
        }
    }

    /// "Limits" on an account: the sheet with its limits now.
    pub fn limits(&mut self, id: &str) -> Effect {
        let Some(a) = self.find(id) else { return Effect::default() };
        self.open(Sheet::Limits, Some(a.id.clone()));
        let l: &Limits = &a.limits;
        Effect {
            fill: Some(Fields {
                per_order: if a.broker == Broker::ProjectX { count(l.max_contracts) } else { count(l.max_order_usd) },
                daily_loss: count(l.max_daily_loss_usd),
                per_day: count(l.max_orders_per_day),
                open: count(l.max_open_positions),
                symbols: l.symbols.join(", "),
                start: l.hours.as_ref().map(|h| h.0.clone()).unwrap_or_default(),
                end: l.hours.as_ref().map(|h| h.1.clone()).unwrap_or_default(),
                derivatives: l.allow_derivatives,
                ..Fields::default()
            }),
            ..Effect::default()
        }
    }

    /// "Pre-Approve" on a LIVE account: what's pre-approved now, or small starting values.
    pub fn preapprove(&mut self, id: &str) -> Effect {
        let Some(a) = self.find(id) else { return Effect::default() };
        let cur = self.desk.standing(id);
        self.open(Sheet::Standing, Some(a.id.clone()));
        let futures = a.broker == Broker::ProjectX;
        let fill = match &cur {
            Some(s) => Fields {
                symbols: s.symbols.join(", "),
                per_order: s.per_order.trim_start_matches('$').split(' ').next().unwrap_or("").to_string(),
                daily_loss: s.daily_loss.trim_start_matches('$').to_string(),
                days: "7".into(),
                ..Fields::default()
            },
            None => Fields {
                per_order: if futures { "1".into() } else { count(a.limits.max_order_usd.min(25.0)) },
                daily_loss: count(a.limits.max_daily_loss_usd.min(20.0)),
                days: "7".into(),
                ..Fields::default()
            },
        };
        Effect { fill: Some(fill), ..Effect::default() }
    }

    /// "Stop All Trading": the question first.
    pub fn ask_stop(&mut self) -> Effect {
        self.open(Sheet::Stop, None);
        Effect::default()
    }

    /// "Turn Trading Back On": the core asks you (a confirm sheet).
    pub fn resume(&mut self) -> Effect {
        self.open(Sheet::None, None);
        let out = self.desk.resume();
        self.outcome(out.into())
    }

    fn form(&self, f: &Fields) -> AccountForm {
        let existing = self.account.as_ref().and_then(|id| self.find(id));
        AccountForm {
            id: self.account.clone(),
            // the broker of an existing account can't change, whatever the form says
            broker: existing.as_ref().map_or_else(|| Broker::from_id(&f.broker), |a| a.broker),
            name: f.name.trim().to_string(),
            mode: Mode::from_id(&f.mode),
            base: f.base.trim().to_string(),
            remote_id: f.remote.trim().to_string(),
        }
    }

    /// The keys you typed, if you typed all of them (none typed: keep the saved ones).
    fn keys(form: &AccountForm, f: &Fields) -> Option<Keys> {
        match form.broker {
            Broker::Bybit => {
                let (k, s) = (f.key.0.trim(), f.secret.0.trim());
                (!k.is_empty() && !s.is_empty()).then(|| Keys::Bybit { key: k.to_string(), secret: s.to_string() })
            }
            Broker::ProjectX => {
                let (u, k) = (f.user.0.trim(), f.api_key.0.trim());
                (!u.is_empty() && !k.is_empty())
                    .then(|| Keys::ProjectX { user_name: u.to_string(), api_key: k.to_string() })
            }
        }
    }

    /// "Check" in the account sheet.
    pub fn check(&mut self, f: &Fields) -> Effect {
        if self.sheet != Sheet::Account {
            return Effect::default();
        }
        let form = self.form(f);
        let keys = Self::keys(&form, f);
        let mut fill = None;
        match self.desk.check(&form, keys) {
            CheckResult::Works(t) => self.say(t, "ok"),
            CheckResult::Failed(t) => self.say(t, "bad"),
            CheckResult::Locked => {}
            CheckResult::Accounts(list) => {
                self.say(format!("Signed in. {} account(s).", list.len()), "ok");
                // the first one is picked unless you'd already picked one of them
                if !list.iter().any(|r| r.id == f.remote)
                    && let Some(first) = list.first()
                {
                    fill = Some(Fields { remote: first.id.clone(), ..f.clone() });
                }
                self.remotes = list;
            }
        }
        Effect { fill, ..Effect::default() }
    }

    /// The page was opened. A question left up when you went elsewhere is answered "no" first: it's stale.
    pub fn opened(&mut self) -> Effect {
        let fresh = self.asked.is_some_and(|t| t.elapsed() < JUST_ASKED);
        if self.sheet == Sheet::Confirm && !fresh { self.dismiss() } else { Effect::default() }
    }

    /// The sheet's primary button. `ticket`: the question the sheet was drawn with. A yes to a question that isn't the
    /// current one is ignored. (That you had time to read it is the button's own rule, for every yes: `src/steady.rs`.)
    pub fn yes(&mut self, f: &Fields, ticket: &str) -> Effect {
        if self.sheet == Sheet::Confirm && ticket != self.confirm.ticket {
            return Effect::default();
        }
        let id = self.account.clone().unwrap_or_default();
        let out = match self.sheet {
            Sheet::None => return Effect::default(),
            Sheet::Account => {
                let form = self.form(f);
                let keys = Self::keys(&form, f);
                self.desk.save(&form, keys)
            }
            Sheet::Limits => self.desk.set_limits(
                &id,
                &LimitsForm {
                    per_order: f.per_order.clone(),
                    daily_loss: f.daily_loss.clone(),
                    per_day: f.per_day.clone(),
                    open: f.open.clone(),
                    symbols: f.symbols.clone(),
                    start: f.start.clone(),
                    end: f.end.clone(),
                    allow_derivatives: f.derivatives,
                },
            ),
            Sheet::Standing => self.desk.set_standing(
                &id,
                Some(&StandingForm {
                    symbols: f.symbols.clone(),
                    per_order: f.per_order.clone(),
                    daily_loss: f.daily_loss.clone(),
                    days: f.days.clone(),
                }),
            ),
            Sheet::Stop => self.desk.stop_all("the user, in Me → Trading"),
            Sheet::Confirm => {
                let t = self.confirm.ticket.clone();
                self.desk.confirm(&t, true)
            }
        };
        self.outcome(out)
    }

    /// The sheet's secondary button ("Cancel"; Pre-Approve's "Turn Off" when something is pre-approved; a
    /// confirm's "no").
    pub fn no(&mut self) -> Effect {
        match self.sheet {
            Sheet::Standing if self.account.as_ref().is_some_and(|id| self.desk.standing(id).is_some()) => {
                let id = self.account.clone().unwrap_or_default();
                let out = self.desk.set_standing(&id, None);
                self.outcome(out)
            }
            Sheet::Confirm => {
                let t = self.confirm.ticket.clone();
                let out = self.desk.confirm(&t, false);
                self.outcome(out)
            }
            _ => self.dismiss(),
        }
    }

    /// Esc or a click outside: close, nothing done. (A confirm closed this way is answered "no": the core must
    /// not be left holding a question nobody will answer.)
    pub fn dismiss(&mut self) -> Effect {
        if self.sheet == Sheet::Confirm {
            let t = self.confirm.ticket.clone();
            let _ = self.desk.confirm(&t, false);
        }
        self.open(Sheet::None, None);
        Effect { clear_secrets: true, ..Effect::default() }
    }

    fn outcome(&mut self, out: Outcome) -> Effect {
        match out {
            Outcome::Done(t) => {
                self.open(Sheet::None, None);
                Effect { toast: Some(t), clear_secrets: true, ..Effect::default() }
            }
            Outcome::Locked => Effect::default(),
            Outcome::Refused(t) => {
                if self.sheet == Sheet::Confirm {
                    // "no" to a question: back to the sheet it came from (if any), saying what happened
                    self.sheet = self.back;
                    self.back = Sheet::None;
                    if self.sheet == Sheet::None {
                        return Effect { toast: Some(t), clear_secrets: true, ..Effect::default() };
                    }
                }
                // no sheet to say it in ("Turn Trading Back On" has none): it still has to be said
                if self.sheet == Sheet::None {
                    return Effect { toast: Some(t), ..Effect::default() };
                }
                self.say(t, "bad");
                Effect::default()
            }
            Outcome::Confirm(c) => {
                if self.sheet != Sheet::Confirm {
                    self.back = self.sheet;
                }
                self.sheet = Sheet::Confirm;
                self.confirm = c;
                self.asked = Some(Instant::now());
                Effect::default()
            }
        }
    }

    /// What the window shows now.
    #[must_use]
    pub fn view(&self) -> View {
        let d = self.desk.desk();
        let account = self.account.as_ref().and_then(|id| d.accounts.iter().find(|a| &a.id == id));
        let futures = account.is_some_and(|a| a.broker == Broker::ProjectX);
        let standing = account.and_then(|a| self.desk.standing(&a.id));
        let title = match (self.sheet, account) {
            (Sheet::Account, Some(a)) => format!("Edit {}", a.name),
            (Sheet::Account, None) => "Connect a Trading Account".into(),
            (Sheet::Limits, Some(a)) => format!("Limits: {}", a.name),
            (Sheet::Standing, Some(a)) => format!("Pre-Approve LIVE Trades: {}", a.name),
            (Sheet::Stop, _) => "Stop All Trading?".into(),
            (Sheet::Confirm, _) => self.confirm.title.clone(),
            _ => String::new(),
        };
        View {
            heading: heading(d.killed, d.accounts.len()),
            killed: d.killed,
            can_stop: !d.killed && !d.accounts.is_empty(),
            accounts: d
                .accounts
                .iter()
                .map(|a| AccountRow {
                    id: a.id.clone(),
                    name: a.name.clone(),
                    live: a.mode == Mode::Live,
                    broker_line: broker_line(a),
                    limits_line: limits_line(a),
                    can_preapprove: a.mode == Mode::Live && a.can_preapprove,
                })
                .collect(),
            sheet: self.sheet,
            title,
            status: self.status.0.clone(),
            status_tone: self.status.1.to_string(),
            editing: self.sheet == Sheet::Account && account.is_some(),
            futures,
            show_derivatives: futures && account.is_some_and(|a| a.mode == Mode::Live),
            remotes: self.remotes.clone(),
            per_order_label: match (self.sheet, futures) {
                (Sheet::Standing, true) => format!(
                    "Most contracts per order (account allows {})",
                    account.map_or_else(String::new, |a| count(a.limits.max_contracts))
                ),
                (Sheet::Standing, false) => format!(
                    "Most per order, dollars (account allows {})",
                    account.map_or_else(String::new, |a| money(a.limits.max_order_usd))
                ),
                (_, true) => "Most contracts per order".into(),
                (_, false) => "Most per order (dollars)".into(),
            },
            standing_note: standing.as_ref().map_or_else(String::new, |s| {
                format!(
                    "On now: {}, {} per order, {} a day, {}.",
                    s.symbols.join(", "),
                    s.per_order,
                    s.daily_loss,
                    s.until
                )
            }),
            secondary: if self.sheet == Sheet::Standing && standing.is_some() {
                "Turn Off".into()
            } else if self.sheet == Sheet::Confirm {
                self.confirm.no.clone()
            } else {
                "Cancel".into()
            },
            answers: match self.sheet {
                Sheet::Confirm => self.confirm.ticket.clone(),
                Sheet::Standing => self.account.clone().unwrap_or_default(),
                _ => String::new(),
            },
            confirm: self.confirm.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::desk::Asked;
    use super::super::mock::MockDesk;
    use super::*;

    /// Your click on the question the sheet shows.
    fn yes(m: &mut TradeModel, f: &Fields) -> Effect {
        let ticket = m.view().confirm.ticket;
        m.yes(f, &ticket)
    }

    fn model() -> (Arc<MockDesk>, TradeModel) {
        let d = Arc::new(MockDesk::demo());
        let m = TradeModel::new(d.clone());
        (d, m)
    }

    /// R25-R9: "Turn Trading Back On" names no account or order, so all it can bring is a question, with a ticket.
    #[test]
    fn turning_trading_back_on_only_ever_asks() {
        let (d, mut m) = model();
        let _ = d.stop_all("a test");
        assert_eq!(m.resume().toast, None);
        let v = m.view();
        assert!(v.sheet == Sheet::Confirm && !v.confirm.ticket.is_empty() && v.answers == v.confirm.ticket);
        assert!(v.killed, "nothing is on before that question is answered");
        // a question that can't be named can't be answered, so it isn't shown
        let nameless = Asked::Question(Confirm::default());
        assert!(matches!(Outcome::from(nameless), Outcome::Refused(_)));
    }

    #[test]
    fn money_reads_like_the_pc_app() {
        assert_eq!(money(0.0), "$0.00");
        assert_eq!(money(50.0), "$50.00");
        assert_eq!(money(1234.5), "$1,234.50");
        assert_eq!(money(1_000_000.0), "$1,000,000.00");
        assert_eq!(money(-25.0), "-$25.00");
        assert_eq!(count(2.0), "2");
        assert_eq!(count(1.5), "1.5");
    }

    #[test]
    fn the_page_shows_the_accounts_in_words() {
        let (_, m) = model();
        let v = m.view();
        assert_eq!(v.heading, "2 accounts");
        assert!(v.can_stop);
        assert_eq!(v.accounts[0].broker_line, "Bybit spot");
        assert_eq!(v.accounts[0].limits_line, "$1,000.00 per order · $1,000.00 daily loss · 20 trades a day · 5 open");
        assert!(!v.accounts[0].live && !v.accounts[0].can_preapprove);
        assert_eq!(v.accounts[1].broker_line, "ProjectX futures · https://api.topstepx.com · account 8812");
        assert_eq!(
            v.accounts[1].limits_line,
            "1 contract(s) per order · $25.00 daily loss · 2 trades a day · 2 open · only MNQ, MES · 14:30–20:00 · futures off"
        );
        assert!(v.accounts[1].live && v.accounts[1].can_preapprove);
        assert_eq!(heading(false, 0), "No accounts yet");
        assert_eq!(heading(false, 1), "1 account");
        assert_eq!(heading(true, 3), "Trading is stopped");
    }

    #[test]
    fn a_new_account_needs_keys_and_says_so_in_the_sheet() {
        let (_, mut m) = model();
        let fx = m.connect();
        let f = fx.fill.unwrap_or_default();
        assert_eq!((f.broker.as_str(), f.mode.as_str()), ("bybit", "paper"));
        let fx = yes(&mut m, &Fields { name: "Mine".into(), ..f });
        assert_eq!(fx.toast, None);
        let v = m.view();
        assert_eq!(v.sheet, Sheet::Account);
        assert_eq!((v.status.as_str(), v.status_tone.as_str()), ("The keys are needed.", "bad"));
    }

    #[test]
    fn saving_a_paper_account_closes_the_sheet_and_empties_the_secret_fields() {
        let (d, mut m) = model();
        let f = m.connect().fill.unwrap_or_default();
        let fx = yes(
            &mut m,
            &Fields { name: "Spot".into(), key: Hidden("k-123".into()), secret: Hidden("s-456".into()), ..f },
        );
        assert_eq!(fx.toast.as_deref(), Some("Saved"));
        assert!(fx.clear_secrets);
        assert_eq!(m.view().sheet, Sheet::None);
        assert_eq!(m.view().heading, "3 accounts");
        // nothing the screen handed the core, or recorded, contains a key
        assert!(d.calls().iter().all(|c| !c.contains("k-123") && !c.contains("s-456")));
    }

    #[test]
    fn going_live_waits_for_your_tap_and_no_keeps_it_paper() {
        let (_, mut m) = model();
        let f = m.edit("acct-demo").fill.unwrap_or_default();
        assert!(m.view().editing);
        yes(&mut m, &Fields { mode: "live".into(), ..f.clone() });
        let v = m.view();
        assert_eq!(v.sheet, Sheet::Confirm);
        assert_eq!(v.confirm.yes, "Make It LIVE");
        assert_eq!(v.secondary, "Keep It Paper");
        // no: back to the account sheet, still PAPER
        m.no();
        let v = m.view();
        assert_eq!(v.sheet, Sheet::Account);
        assert_eq!(v.status, "Kept as paper.");
        assert!(!v.accounts[0].live);
        // yes this time
        yes(&mut m, &Fields { mode: "live".into(), ..f });
        let fx = yes(&mut m, &Fields::default());
        assert_eq!(fx.toast.as_deref(), Some("Saved"));
        assert!(m.view().accounts[0].live);
    }

    #[test]
    fn a_confirm_closed_by_a_stray_click_is_a_no() {
        let (d, mut m) = model();
        m.resume();
        assert_eq!(m.view().sheet, Sheet::Confirm);
        m.dismiss();
        assert_eq!(m.view().sheet, Sheet::None);
        assert!(d.calls().iter().any(|c| c.ends_with("false")), "{:?}", d.calls());
    }

    #[test]
    fn the_broker_of_an_existing_account_cannot_be_changed_from_the_form() {
        let (d, mut m) = model();
        let f = m.edit("acct-demo").fill.unwrap_or_default();
        yes(&mut m, &Fields { broker: "projectx".into(), ..f });
        assert!(d.calls().iter().any(|c| c == "save bybit paper"), "{:?}", d.calls());
    }

    #[test]
    fn check_lists_the_firms_accounts_and_picks_the_first() {
        let (_, mut m) = model();
        let f = m.connect().fill.unwrap_or_default();
        let f = Fields { broker: "projectx".into(), user: Hidden("me".into()), api_key: Hidden("key".into()), ..f };
        let fx = m.check(&f);
        let v = m.view();
        assert_eq!(v.remotes.len(), 2);
        assert_eq!(v.status, "Signed in. 2 account(s).");
        assert_eq!(fx.fill.map(|x| x.remote), Some("8812".into()));
        // check never closes the sheet or clears what you typed
        assert_eq!(v.sheet, Sheet::Account);
        assert!(!fx.clear_secrets);
    }

    #[test]
    fn limits_open_with_the_accounts_limits_and_a_bad_number_keeps_the_sheet_open() {
        let (_, mut m) = model();
        let f = m.limits("acct-topstep").fill.unwrap_or_default();
        assert_eq!((f.per_order.as_str(), f.daily_loss.as_str(), f.symbols.as_str()), ("1", "25", "MNQ, MES"));
        let v = m.view();
        assert!(v.futures && v.show_derivatives);
        assert_eq!(v.per_order_label, "Most contracts per order");
        yes(&mut m, &Fields { daily_loss: "lots".into(), ..f.clone() });
        assert_eq!(m.view().status, "Write a number for the daily loss.");
        let fx = yes(&mut m, &Fields { daily_loss: "40".into(), ..f });
        assert_eq!(fx.toast.as_deref(), Some("Limits saved"));
        assert!(m.view().accounts[1].limits_line.contains("$40.00 daily loss"));
    }

    #[test]
    fn stop_asks_first_then_the_page_offers_turning_it_back_on() {
        let (d, mut m) = model();
        m.ask_stop();
        assert_eq!(m.view().title, "Stop All Trading?");
        m.dismiss();
        assert!(!m.view().killed, "closing the question stops nothing");
        m.ask_stop();
        let fx = yes(&mut m, &Fields::default());
        assert_eq!(fx.toast.as_deref(), Some("Trading stopped"));
        let v = m.view();
        assert!(v.killed && !v.can_stop);
        assert_eq!(v.heading, "Trading is stopped");
        // turning it back on is the core's question, answered only by a tap
        m.resume();
        assert_eq!(m.view().sheet, Sheet::Confirm);
        let fx = yes(&mut m, &Fields::default());
        assert_eq!(fx.toast.as_deref(), Some("Trading is back on"));
        assert!(!m.view().killed);
        assert!(d.calls().iter().any(|c| c.starts_with("stop_all")));
    }

    #[test]
    fn preapproving_needs_instruments_a_tap_and_can_be_turned_off() {
        let (_, mut m) = model();
        let f = m.preapprove("acct-topstep").fill.unwrap_or_default();
        assert_eq!((f.per_order.as_str(), f.days.as_str()), ("1", "7"));
        assert_eq!(m.view().secondary, "Cancel");
        yes(&mut m, &f);
        assert_eq!(m.view().status, "List the instruments these limits cover.");
        yes(&mut m, &Fields { symbols: "mnq".into(), ..f });
        assert_eq!(m.view().sheet, Sheet::Confirm);
        let fx = yes(&mut m, &Fields::default());
        assert!(fx.toast.is_some());
        // open again: it says what's on, and the secondary button turns it off
        m.preapprove("acct-topstep");
        let v = m.view();
        assert!(v.standing_note.contains("MNQ"), "{}", v.standing_note);
        assert_eq!(v.secondary, "Turn Off");
        // a click outside doesn't turn it off
        m.dismiss();
        m.preapprove("acct-topstep");
        assert_eq!(m.view().secondary, "Turn Off");
        let fx = m.no();
        assert_eq!(fx.toast.as_deref(), Some("LIVE trades ask every time again"));
        m.preapprove("acct-topstep");
        assert_eq!(m.view().secondary, "Cancel");
    }

    #[test]
    fn while_locked_nothing_is_saved_or_confirmed_but_no_and_stop_work() {
        let d = Arc::new(MockDesk::demo());
        let guarded: Arc<dyn TradeDesk> = crate::gate::Gate::fixed(true).wrap(d.clone() as Arc<dyn TradeDesk>);
        let mut m = TradeModel::new(d.clone());
        let f = m.connect().fill.unwrap_or_default();
        let typed = Fields { key: Hidden("k".into()), secret: Hidden("s".into()), ..f };
        m.desk = guarded.clone();
        assert_eq!(yes(&mut m, &typed), Effect::default(), "quiet, and what you typed stays");
        assert_eq!(m.view().sheet, Sheet::Account);
        assert_eq!(m.view().accounts.len(), 2);
        // a question already up isn't answered, and is still there for you
        m.desk = d.clone(); // the lock lifts
        let live = m.edit("acct-demo").fill.unwrap_or_default();
        yes(&mut m, &Fields { mode: "live".into(), ..live });
        m.desk = guarded.clone();
        assert_eq!(yes(&mut m, &Fields::default()), Effect::default());
        assert_eq!(m.view().sheet, Sheet::Confirm);
        m.no();
        assert_eq!(m.view().status, "Kept as paper.");
        m.dismiss();
        m.ask_stop();
        yes(&mut m, &Fields::default());
        assert!(m.view().killed, "Stop All Trading always works");
        assert_eq!(m.resume(), Effect::default());
        assert!(m.view().killed);
    }

    #[test]
    fn an_old_ticket_never_answers_a_question() {
        let (d, mut m) = model();
        m.resume();
        let first = m.view().confirm.ticket;
        m.resume();
        let second = m.view().confirm.ticket;
        assert_ne!(first, second);
        // a yes meant for the earlier question: ignored, however late
        m.yes(&Fields::default(), &first);
        assert_eq!(m.view().sheet, Sheet::Confirm);
        assert!(!d.calls().iter().any(|c| c.starts_with("confirm") && c.ends_with("true")), "{:?}", d.calls());
    }

    /// R8-R9: the page has closed every sheet by the time the core answers, so the reason goes to a toast.
    #[test]
    fn turning_trading_back_on_says_why_when_it_is_refused() {
        let (_, mut m) = model();
        let fx = m.outcome(Outcome::Refused("Today's loss limit is used up.".into()));
        assert_eq!(fx.toast.as_deref(), Some("Today's loss limit is used up."));
    }

    #[test]
    fn a_question_left_up_is_answered_no_when_the_page_opens_again() {
        let (d, mut m) = model();
        m.resume();
        m.asked = Instant::now().checked_sub(Duration::from_secs(9));
        m.opened();
        assert_eq!(m.view().sheet, Sheet::None);
        assert!(d.calls().iter().any(|c| c.starts_with("confirm") && c.ends_with("false")));
    }

    #[test]
    fn fields_never_print_a_key() {
        let f = Fields { key: Hidden("sk-secret".into()), api_key: Hidden("abc".into()), ..Fields::default() };
        let s = format!("{f:?}");
        assert!(!s.contains("sk-secret") && !s.contains("abc"), "{s}");
        let k = Keys::Bybit { key: "sk-secret".into(), secret: "x".into() };
        assert!(!format!("{k:?}").contains("sk-secret"));
    }
}
