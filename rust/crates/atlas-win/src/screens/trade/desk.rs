//! # What the Trade screen asks of the trading core
//!
//! The Trade screen (Me → Trading) shows your trading accounts, their limits and the stop switch, and collects what
//! you type into its sheets. **It decides nothing about money.** Every check (is this key good, may this account go
//! LIVE, are these limits sane, may trading start again) is the trading core's (`atlas-trade`, built by p6): the
//! screen sends what you typed through [`TradeDesk`] and shows the answer it gets back.
//!
//! Three answers need you, so the core can ask for a tap instead of acting: making an account LIVE, turning trading
//! back on, and pre-approving LIVE trades. Those come back as [`Outcome::Confirm`] with a ticket; the screen shows
//! the question in a sheet and passes your tap back with [`TradeDesk::confirm`]. Nothing else can answer it (ROADMAP
//! §2 rule 1: only your own taps approve). Today's Electron app asks the same questions in a native dialog.
//!
//! This trait is screen-local until `services.rs` (the shell's) carries a `Trade` service; see docs/rewrite/ui-b.md
//! "Requests from R8". It mirrors what `desktop/trading.js` offers the page today (list, save, test, limits,
//! standing, resume, stop), so wave 2 can implement it on `atlas-trade` without touching the screen.

use std::fmt;

/// Which broker an account is with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Broker {
    /// Bybit, spot crypto.
    #[default]
    Bybit,
    /// A prop firm on ProjectX (TopstepX and others): futures.
    ProjectX,
}

impl Broker {
    /// The id the UI uses.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Bybit => "bybit",
            Self::ProjectX => "projectx",
        }
    }

    /// From the UI's id (anything unknown is Bybit, the default the form starts on).
    #[must_use]
    pub fn from_id(s: &str) -> Self {
        if s == "projectx" { Self::ProjectX } else { Self::Bybit }
    }
}

/// Practice or real money.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    /// Practice: Bybit Demo Trading, or a ProjectX practice account.
    #[default]
    Paper,
    /// Real money (or an evaluation you'd lose by breaking its rules).
    Live,
}

impl Mode {
    /// The id the UI uses.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Paper => "paper",
            Self::Live => "live",
        }
    }

    /// From the UI's id (anything unknown is PAPER: a slip of the form never means real money).
    #[must_use]
    pub fn from_id(s: &str) -> Self {
        if s == "live" { Self::Live } else { Self::Paper }
    }
}

/// An account's limits, as the core holds them (defaults filled in).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Limits {
    /// Spot: the most one order may cost, in dollars.
    pub max_order_usd: f64,
    /// Futures: the most contracts in one order.
    pub max_contracts: f64,
    /// Stop for the day after losing this much, in dollars.
    pub max_daily_loss_usd: f64,
    /// Trades a day.
    pub max_orders_per_day: f64,
    /// Open positions at once.
    pub max_open_positions: f64,
    /// Only these symbols (empty: any).
    pub symbols: Vec<String>,
    /// Trading hours in your time, as "09:00" and "17:00" (none: any time).
    pub hours: Option<(String, String)>,
    /// LIVE futures allowed on this account (each still needs a stop loss and your OK).
    pub allow_derivatives: bool,
}

/// What you typed into the Limits sheet, as text: the core reads and checks it (a number, in range).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LimitsForm {
    /// Per order: dollars (spot) or contracts (futures).
    pub per_order: String,
    /// Daily loss, dollars.
    pub daily_loss: String,
    /// Trades a day.
    pub per_day: String,
    /// Open positions at once.
    pub open: String,
    /// Comma separated symbols.
    pub symbols: String,
    /// "09:00".
    pub start: String,
    /// "17:00".
    pub end: String,
    /// LIVE futures on.
    pub allow_derivatives: bool,
}

/// Pre-approved LIVE trades: orders inside these go without a tap until `until`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Standing {
    /// The instruments covered.
    pub symbols: Vec<String>,
    /// Per order, as the account counts it ("$25" or "1 contract").
    pub per_order: String,
    /// Most loss in a day ("$20").
    pub daily_loss: String,
    /// "until 28 Dec".
    pub until: String,
}

/// What you typed into the Pre-Approve sheet.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct StandingForm {
    /// "BTCUSDT, MNQ".
    pub symbols: String,
    /// Per order: dollars (spot) or contracts (futures).
    pub per_order: String,
    /// Most loss in a day, dollars.
    pub daily_loss: String,
    /// For how many days (1–90).
    pub days: String,
}

/// One trading account, as the core describes it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Account {
    /// Stable id.
    pub id: String,
    /// Its name ("Bybit demo").
    pub name: String,
    /// Its broker.
    pub broker: Broker,
    /// PAPER or LIVE.
    pub mode: Mode,
    /// The prop firm's API address (ProjectX only).
    pub base: String,
    /// The broker's own account id, if one was picked.
    pub remote_id: String,
    /// Its limits.
    pub limits: Limits,
    /// LIVE trades can be pre-approved on it (LIVE, and the core supports standing limits).
    pub can_preapprove: bool,
}

/// The whole Trading card.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Desk {
    /// The stop switch is on: no orders anywhere until you turn trading back on.
    pub killed: bool,
    /// Your accounts.
    pub accounts: Vec<Account>,
}

/// An account at the prop firm, after Check signed in (to pick which one Atlas trades).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RemoteAccount {
    /// The firm's id for it.
    pub id: String,
    /// "50K Combine · $50,000.00", already in words.
    pub label: String,
}

/// The answer to Check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckResult {
    /// It worked; the words to show ("Works. Equity $1,000.00.").
    Works(String),
    /// Signed in at the prop firm; pick one of these.
    Accounts(Vec<RemoteAccount>),
    /// It didn't work, in words.
    Failed(String),
    /// Not checked: the press may not have been yours (see [`Outcome::Locked`]).
    Locked,
}

/// The keys for an account. Never printed: `Debug` shows `[redacted]`, so a stray `{:?}` can't leak them
/// (ARCHITECTURE.md §2.5). The screen empties its fields as soon as it has built one of these.
#[derive(Clone, PartialEq, Eq)]
pub enum Keys {
    /// Bybit: an API key and its secret.
    Bybit {
        /// The API key.
        key: String,
        /// The API secret.
        secret: String,
    },
    /// ProjectX: the platform username and an API key.
    ProjectX {
        /// The platform username (not the email).
        user_name: String,
        /// The API key.
        api_key: String,
    },
}

impl fmt::Debug for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bybit { .. } => f.write_str("Keys::Bybit([redacted])"),
            Self::ProjectX { .. } => f.write_str("Keys::ProjectX([redacted])"),
        }
    }
}

/// What you typed into the Connect / Edit sheet (the keys travel separately, as [`Keys`]).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct AccountForm {
    /// The account being edited, or `None` for a new one.
    pub id: Option<String>,
    /// The broker (fixed once the account exists).
    pub broker: Broker,
    /// Its name.
    pub name: String,
    /// PAPER or LIVE.
    pub mode: Mode,
    /// The prop firm's API address.
    pub base: String,
    /// The prop firm account picked after Check.
    pub remote_id: String,
}

/// A question only you can answer, with a tap.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Confirm {
    /// The core's ticket for this question; your answer goes back with it.
    pub ticket: String,
    /// "Real money".
    pub title: String,
    /// The question.
    pub message: String,
    /// What it means, in full.
    pub detail: String,
    /// The yes button ("Make It LIVE").
    pub yes: String,
    /// The no button ("Keep It Paper").
    pub no: String,
}

/// What came of something you asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Done; a short line for a toast ("Saved", "Trading stopped").
    Done(String),
    /// Not done, and why, in words (shown in the sheet, which stays open).
    Refused(String),
    /// Atlas's own screen control is at work, so nothing in this window counts as your click right now (the shell's
    /// lock). The screen says nothing and keeps the sheet and what you typed.
    Locked,
    /// The core needs your tap first.
    Confirm(Confirm),
}

/// What comes back when you ask for trading to be turned on again. There is no "done" here on purpose: the button names no
/// account or order, so it may only bring up the question, and that has a ticket of its own (REVIEW.md R25-R9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// The question, with its own ticket.
    Question(Confirm),
    /// It can't be asked now, and why, in words.
    Refused(String),
    /// As [`Outcome::Locked`].
    Locked,
}

impl From<Asked> for Outcome {
    fn from(a: Asked) -> Self {
        match a {
            // an answer has to be able to say which question it answers
            Asked::Question(c) if c.ticket.is_empty() => {
                Self::Refused("Something went wrong. Trading is still stopped.".into())
            }
            Asked::Question(c) => Self::Confirm(c),
            Asked::Refused(why) => Self::Refused(why),
            Asked::Locked => Self::Locked,
        }
    }
}

/// The trading core, as the Trade screen sees it (wave 2: `atlas-trade`). Every method returns at once.
///
/// While the shell's lock is on, `save`, `set_limits`, `set_standing(Some)`, `resume` and `confirm(yes)` answer
/// [`Outcome::Locked`]. `stop_all`, `confirm(no)` and `set_standing(None)` never do: stopping and saying no always work.
pub trait TradeDesk: Send + Sync {
    /// The accounts, their limits and the stop switch.
    fn desk(&self) -> Desk;
    /// Does this connection work? For ProjectX, also the firm's accounts to pick from. `keys`: `None` uses the ones
    /// already saved for this account.
    fn check(&self, form: &AccountForm, keys: Option<Keys>) -> CheckResult;
    /// Adds or changes an account. Making it LIVE asks you first ([`Outcome::Confirm`]).
    fn save(&self, form: &AccountForm, keys: Option<Keys>) -> Outcome;
    /// Your new limits for an account (only you set limits; the model never does).
    fn set_limits(&self, account: &str, form: &LimitsForm) -> Outcome;
    /// The pre-approved LIVE trades on an account, if any.
    fn standing(&self, account: &str) -> Option<Standing>;
    /// Pre-approve LIVE trades (asks you first), or turn that off (`None`).
    fn set_standing(&self, account: &str, form: Option<&StandingForm>) -> Outcome;
    /// The stop switch: cancels open orders and refuses new ones on every account.
    fn stop_all(&self, reason: &str) -> Outcome;
    /// Turn trading back on (asks you first).
    fn resume(&self) -> Asked;
    /// Your answer to a [`Confirm`].
    fn confirm(&self, ticket: &str, yes: bool) -> Outcome;
}
