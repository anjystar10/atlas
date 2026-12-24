//! # What crosses between Atlas and an exchange
//!
//! Two kinds of request, kept apart on purpose:
//!
//! - A [`Read`] asks for something (a price, the balance, open orders). [`ReadOp`] lists every read endpoint the
//!   clients use, with its URL path. A transport ([`Reads`]) can only ever be handed a `Read`, so the only URLs this
//!   crate can produce are those paths.
//! - A [`Mutation`] is an order action (place, cancel, close) as an inert value: which action ([`MutOp`]) and the
//!   body Kotlin would send. It has no URL. **Nothing in this build turns a `Mutation` into a request**: there is no
//!   path for any order endpoint anywhere in the crate, and [`Reads::recorded_reply`] only ever answers from a
//!   recording of what Kotlin already did (the shadow's tape). That is how "Rust can't place an order in this wave" is
//!   true by construction rather than by a switch (`tests/no_order_path.rs` checks it, down to the shipped library).
//!
//! Op names (`"bybit.tickers"`, `"px.place"`…) are the shared vocabulary with the phone's recorder (`RustTrade.kt`),
//! which labels each request Kotlin makes.

use serde_json::Value;

/// Every read endpoint the Bybit V5 and ProjectX clients use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReadOp {
    /// Bybit's server clock (after a "timestamp out of window" refusal).
    BybitTime,
    /// A spot market's lot and price rules.
    BybitInstruments,
    /// A spot market's best bid, ask and last price.
    BybitTickers,
    /// The unified account's balances (signed).
    BybitWallet,
    /// Open spot orders (signed).
    BybitOrders,
    /// Recent fills (signed).
    BybitExecutions,
    /// The prop firm's active accounts.
    PxAccounts,
    /// A contract by name or root.
    PxContract,
    /// A contract by its id.
    PxContractById,
    /// Recent one-minute bars (the price).
    PxBars,
    /// Open positions.
    PxPositions,
    /// Open orders.
    PxOrders,
    /// Recent trades.
    PxTrades,
}

/// Which HTTP method a read uses (Bybit reads are GETs; ProjectX answers everything over POST with a JSON body).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// GET with a query string.
    Get,
    /// POST with a JSON body.
    Post,
}

impl ReadOp {
    /// Every read, for the checks that nothing else can be requested.
    pub const ALL: [ReadOp; 13] = [
        ReadOp::BybitTime,
        ReadOp::BybitInstruments,
        ReadOp::BybitTickers,
        ReadOp::BybitWallet,
        ReadOp::BybitOrders,
        ReadOp::BybitExecutions,
        ReadOp::PxAccounts,
        ReadOp::PxContract,
        ReadOp::PxContractById,
        ReadOp::PxBars,
        ReadOp::PxPositions,
        ReadOp::PxOrders,
        ReadOp::PxTrades,
    ];

    /// The name shared with the phone's recorder.
    pub fn name(self) -> &'static str {
        match self {
            ReadOp::BybitTime => "bybit.time",
            ReadOp::BybitInstruments => "bybit.instruments",
            ReadOp::BybitTickers => "bybit.tickers",
            ReadOp::BybitWallet => "bybit.wallet",
            ReadOp::BybitOrders => "bybit.orders",
            ReadOp::BybitExecutions => "bybit.executions",
            ReadOp::PxAccounts => "px.accounts",
            ReadOp::PxContract => "px.contract",
            ReadOp::PxContractById => "px.contractById",
            ReadOp::PxBars => "px.bars",
            ReadOp::PxPositions => "px.positions",
            ReadOp::PxOrders => "px.orders",
            ReadOp::PxTrades => "px.trades",
        }
    }

    /// The URL path. These are the only paths in the crate.
    pub fn path(self) -> &'static str {
        match self {
            ReadOp::BybitTime => "/v5/market/time",
            ReadOp::BybitInstruments => "/v5/market/instruments-info",
            ReadOp::BybitTickers => "/v5/market/tickers",
            ReadOp::BybitWallet => "/v5/account/wallet-balance",
            ReadOp::BybitOrders => "/v5/order/realtime",
            ReadOp::BybitExecutions => "/v5/execution/list",
            ReadOp::PxAccounts => "/api/Account/search",
            ReadOp::PxContract => "/api/Contract/search",
            ReadOp::PxContractById => "/api/Contract/searchById",
            ReadOp::PxBars => "/api/History/retrieveBars",
            ReadOp::PxPositions => "/api/Position/searchOpen",
            ReadOp::PxOrders => "/api/Order/searchOpen",
            ReadOp::PxTrades => "/api/Trade/search",
        }
    }

    /// GET for Bybit, POST for ProjectX.
    pub fn method(self) -> Method {
        if self.is_bybit() { Method::Get } else { Method::Post }
    }

    /// Whether Bybit wants this request signed with the account's key (`Trading.kt`'s `signed`).
    pub fn signed(self) -> bool {
        matches!(self, ReadOp::BybitWallet | ReadOp::BybitOrders | ReadOp::BybitExecutions)
    }

    /// A Bybit endpoint (else ProjectX).
    pub fn is_bybit(self) -> bool {
        self.name().starts_with("bybit.")
    }

    /// The op a recorder's name stands for.
    pub fn from_name(name: &str) -> Option<ReadOp> {
        ReadOp::ALL.into_iter().find(|op| op.name() == name)
    }
}

/// One read: the endpoint and what goes with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    /// Which endpoint.
    pub op: ReadOp,
    /// Bybit: the query string exactly as sent (and signed). Empty for ProjectX.
    pub query: String,
    /// ProjectX: the JSON body. `Null` for Bybit.
    pub body: Value,
}

/// The order actions, by name only (see the module docs: none of them has a URL in this crate).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MutOp {
    /// Place a Bybit spot order.
    BybitCreate,
    /// Cancel a Bybit order.
    BybitCancel,
    /// Place a ProjectX order (an entry, or a stop or target as its own order).
    PxPlace,
    /// Cancel a ProjectX order.
    PxCancel,
    /// Close a ProjectX position at market.
    PxCloseContract,
}

impl MutOp {
    /// Every order action.
    pub const ALL: [MutOp; 5] =
        [MutOp::BybitCreate, MutOp::BybitCancel, MutOp::PxPlace, MutOp::PxCancel, MutOp::PxCloseContract];

    /// The name shared with the phone's recorder.
    pub fn name(self) -> &'static str {
        match self {
            MutOp::BybitCreate => "bybit.create",
            MutOp::BybitCancel => "bybit.cancel",
            MutOp::PxPlace => "px.place",
            MutOp::PxCancel => "px.cancel",
            MutOp::PxCloseContract => "px.closeContract",
        }
    }

    /// The op a recorder's name stands for.
    pub fn from_name(name: &str) -> Option<MutOp> {
        MutOp::ALL.into_iter().find(|op| op.name() == name)
    }
}

/// An order action Atlas would send: which action and its JSON body. Inert: see the module docs.
#[derive(Clone, Debug, PartialEq)]
pub struct Mutation {
    /// Which action.
    pub op: MutOp,
    /// The body, as `Trading.kt` builds it.
    pub body: Value,
}

/// What came back for a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// An HTTP answer: the status and the body text.
    Http {
        /// The HTTP status.
        code: u16,
        /// The body, unread.
        body: String,
    },
    /// No answer: the connection failed. `class` is what kind of failure (on the phone, Java's exception class).
    Io {
        /// The host that couldn't be reached.
        host: String,
        /// What went wrong ("SocketTimeoutException").
        class: String,
    },
}

/// Why a tool run stopped before its normal end. Mirrors how `Trading.run` ends one.
#[derive(Clone, Debug, PartialEq)]
pub enum Stop {
    /// `Trading.TradeError`: words for the model and the user. `unsure`: a request went out and no readable answer
    /// came back, so it may have been carried out.
    Trade {
        /// The words.
        text: String,
        /// The request may have been carried out.
        unsure: bool,
        /// It went through all the same (it filled, and was closed again), so it counts as a trade.
        traded: bool,
    },
    /// Any other exception in Kotlin (a number that isn't one, a NaN put into a JSONObject): `Trading.run` answers
    /// "something went wrong (…)". The text is Rust's account of it; Java's own message isn't compared.
    Crash(String),
    /// The shadow's tape had no matching answer: Rust's run and Kotlin's run did different things. The detail says
    /// what; the shadow reports it.
    Diverged(String),
    /// The order Rust would send now. In this build nothing sends it: the run ends here and reports it.
    NotSent(Mutation),
}

impl Stop {
    /// A `TradeError` with `unsure = false`.
    pub fn trade(text: impl Into<String>) -> Stop {
        Stop::Trade { text: text.into(), unsure: false, traded: false }
    }

    /// A `TradeError` with `traded = true` (the entry filled, then Atlas closed it).
    pub fn traded(text: impl Into<String>) -> Stop {
        Stop::Trade { text: text.into(), unsure: false, traded: true }
    }

    /// A `TradeError` with `unsure = true` (no readable answer; it may have happened).
    pub fn unsure(text: impl Into<String>) -> Stop {
        Stop::Trade { text: text.into(), unsure: true, traded: false }
    }
}

impl From<crate::jvm::NotANumber> for Stop {
    fn from(e: crate::jvm::NotANumber) -> Stop {
        Stop::Crash(e.0)
    }
}

/// A source of answers for the clients: the shadow's tape (Kotlin's recorded replies), or the network (`net.rs`).
///
/// It can only be asked for a [`Read`]. An order can only be "answered" from a recording of what Kotlin already did.
pub trait Reads {
    /// Answers one read. `Err` for what stops the run before the request (a ProjectX sign-in that failed, a tape
    /// that diverged).
    fn read(&mut self, r: &Read) -> Result<Reply, Stop>;

    /// ProjectX said 401: drop the session so the retry signs in again.
    fn new_session(&mut self) {}

    /// Bybit's clock, after it refused a request's timestamp (`None`: its answer had no time, so no offset).
    fn clock(&mut self, _server_ms: Option<i64>) {}

    /// The reply Kotlin got for an order it sent, when this source is a recording of Kotlin's run. `None` everywhere
    /// else: nothing in this build sends an order.
    fn recorded_reply(&mut self, _m: &Mutation) -> Option<Result<Reply, Stop>> {
        None
    }
}

/// The answer to an order action: from the recording of what Kotlin sent (the shadow), and otherwise
/// [`Stop::NotSent`]: this build has no way to send it.
pub fn order_reply(io: &mut dyn Reads, m: Mutation) -> Result<Reply, Stop> {
    match io.recorded_reply(&m) {
        Some(answer) => answer,
        None => Err(Stop::NotSent(m)),
    }
}
