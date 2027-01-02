//! # What the screens talk to
//!
//! Every screen gets its facts and sends what you do through these traits, never through a concrete type. In phase
//! 7 they are backed by mocks ([`crate::mock`]); wave 2 implements them on the real crates (`atlas-brain` for chat,
//! `atlas-agents` for bots, `atlas-sync` for the phone link, `atlas-voice` for listening and speaking, `atlas-core`
//! for the Log and settings) without touching the UI.
//!
//! How data flows:
//!
//! - **Reading** is a plain call that returns owned data (`chat()`, `jobs()`…): cheap snapshots the UI turns into
//!   rows.
//! - **Doing** is a call that returns at once (`send`, `listen`, `approve`…). The work happens elsewhere (a tokio
//!   task in wave 2), and its results come back as [`Event`]s through the [`EventSink`] each service was given.
//! - The window's controller receives every event on whatever thread sent it and moves it to the UI thread, where it
//!   re-reads the snapshot that changed. Nothing in the UI waits on a service, so a slow model or a dead network can
//!   never freeze the window.
//!
//! The rule from ARCHITECTURE.md §1 holds here: the UI decides nothing. A service answers questions such as "is this
//! card waiting for you?" or "what does the meta line say?"; the screens only draw the answer.

use std::sync::{Arc, OnceLock};

use atlas_rules::yes;

/// Something changed; the UI re-reads what it names. Sent from any thread.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Everything may have changed: re-read it all (sent once at start, and when the window is shown again).
    All,
    /// The conversation changed (a message, a streamed piece of a reply, a step).
    Chat,
    /// Atlas started or stopped thinking.
    Busy(bool),
    /// Bot jobs changed (a new step, an approval needed, done).
    Jobs,
    /// Listening state or levels: `listening`, microphone level 0..1, voice level 0..1, words heard so far.
    Voice {
        /// The microphone is open.
        listening: bool,
        /// Microphone loudness, 0..1.
        mic: f32,
        /// Atlas's own voice loudness, 0..1 (while it speaks).
        out: f32,
        /// What was heard so far.
        heard: String,
    },
    /// Atlas started or stopped speaking.
    Speaking(bool),
    /// The phone link or the network changed.
    Link,
    /// Trading changed (the stop switch, an account, a position).
    Trade,
    /// Projects changed.
    Projects,
    /// The inboxes or their mail changed.
    Mail,
    /// A setting changed somewhere other than the screen showing it.
    Settings,
    /// The Log changed.
    Log,
    /// A line for the terminal that isn't part of the conversation (command output).
    Terminal(TermOut),
    /// A short message for the user (shown in the HUD's heard line or a toast).
    Notice(String),
}

/// A line of terminal output: its kind picks the colour (hud.css `.tl-*`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermOut {
    /// sys, you, atlas, step, cmd or err.
    pub kind: TermKind,
    /// The text, already in words for the user.
    pub text: String,
}

/// The kinds of terminal line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermKind {
    /// A system note (status, help).
    Sys,
    /// Something you said.
    You,
    /// Atlas's reply.
    Atlas,
    /// A step Atlas took.
    Step,
    /// The command you typed, echoed.
    Cmd,
    /// Something went wrong, in words.
    Err,
}

impl TermKind {
    /// The class name the UI uses.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sys => "sys",
            Self::You => "you",
            Self::Atlas => "atlas",
            Self::Step => "step",
            Self::Cmd => "cmd",
            Self::Err => "err",
        }
    }
}

/// Where services send their events. Cloneable and callable from any thread.
pub type EventSink = Arc<dyn Fn(Event) + Send + Sync>;

/// The services' end of the event pipe. Services are built first and hold a `Hub`; the window connects its sink
/// once it exists. Events sent before that are dropped (there's no window to show them yet, and the window reads
/// every snapshot when it connects).
#[derive(Clone, Default)]
pub struct Hub(Arc<OnceLock<EventSink>>);

impl Hub {
    /// A hub with nothing connected yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Connects the window. Only the first connection counts.
    pub fn connect(&self, sink: EventSink) {
        let _ = self.0.set(sink);
    }

    /// Sends an event to the window, if one is connected.
    pub fn emit(&self, event: Event) {
        if let Some(sink) = self.0.get() {
            sink(event);
        }
    }
}

/// One message of the conversation (the shared chat: PC, phone and HUD terminal see the same one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// You wrote or said it.
    pub user: bool,
    /// The words.
    pub text: String,
    /// Which brain answered, for Atlas's messages.
    pub source: String,
    /// What Atlas did on the way.
    pub steps: Vec<String>,
}

/// Whose words a message is (ONE-R7). Every message goes, but only one that is yours can say yes to anything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Whose {
    /// Nobody can say that you wrote it: another program may have, or it is sent again by a button (Ask Again).
    #[default]
    Unproven,
    /// Written and sent by your own hand, all of it. Only `steady::whose` may say so.
    Typed,
    /// You said it, and the words are as sure as this.
    Spoken(yes::Trust),
}

impl Whose {
    /// Is `text` a yes of yours? The one rule of the phone and the PC (`atlas_rules::yes`); what it is a yes to is asked there too
    /// (`yes::put`, `yes::answers`). Whoever answers for the chat has to ask this before anything a message allows.
    #[must_use]
    pub fn judge(self, text: &str) -> yes::Judged {
        match self {
            Self::Unproven => yes::judge(text, false, yes::Trust::Unsure),
            Self::Typed => yes::judge(text, true, yes::Trust::Typed),
            Self::Spoken(trust) => yes::judge(text, true, trust),
        }
    }
}

/// The conversation and the brain behind it (wave 2: `atlas-brain`).
pub trait Chat: Send + Sync {
    /// The conversation so far, oldest first.
    fn messages(&self) -> Vec<Message>;
    /// Send a message, and say whose words it is: unless they are yours it is sent all the same, but is never a yes
    /// ([`Whose::judge`]). Returns at once: whether it was taken (if not, keep the words so they can be sent again). The reply arrives as [`Event::Chat`] / [`Event::Busy`].
    fn send(&self, text: &str, whose: Whose) -> bool;
    /// Stop the reply being written.
    fn stop(&self);
    /// Start a new conversation. This one is deleted.
    fn new_chat(&self);
    /// Atlas is thinking.
    fn busy(&self) -> bool;
    /// What it's doing right now, in a few words ("Searching the web"), if anything.
    fn status(&self) -> Option<String>;
    /// The brain in use, as "Gemini · gemini-3.8-flash", or `None` when there is no key or local model.
    fn brain(&self) -> Option<String>;
}

/// A bot job as the HUD shows it (desktop/renderer/hudcore.js `cardFor`): already in words, with the facts Home's list
/// is made from.
#[derive(Clone, Debug, Default, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // plain facts, not a state machine
pub struct Job {
    /// Stable id.
    pub id: String,
    /// The id of the bot on it.
    pub bot: String,
    /// That bot's name.
    pub who: String,
    /// What the job is for, as you said it.
    pub goal: String,
    /// The whole of what it asks your OK for.
    pub asks: String,
    /// It helps another job, so it isn't one of its own.
    pub helper: bool,
    /// When it last changed, in milliseconds since 1970.
    pub updated_at: f64,
    /// "RESEARCH // ACTIVE", "INBOX // NEEDS YOU".
    pub label: String,
    /// "01:42".
    pub time: String,
    /// The goal, in capitals for the HUD.
    pub title: String,
    /// The current step or what it needs from you.
    pub step: String,
    /// Segments lit out of 16.
    pub lit: u8,
    /// "2/3 STEPS", "6 SOURCES".
    pub counts: Vec<String>,
    /// Waiting for you.
    pub waiting: bool,
    /// Waiting for an OK (DENY / ALLOW).
    pub approval: bool,
    /// The request that waits for that OK, by its own id: never the same for two requests, even of one job.
    pub request: String,
    /// Waiting for an answer to this question.
    pub question: String,
    /// running, completed, failed…
    pub state: String,
}

/// A bot of your team, for the Bots page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bot {
    /// Stable id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it's for, and whether it's working.
    pub about: String,
    /// Its last message, or a hint.
    pub last: String,
    /// live, idle, warn or off.
    pub status: String,
    /// Atlas itself (the star, the orb avatar).
    pub chief: bool,
}

/// Bots and their jobs (wave 2: `atlas-agents`).
pub trait Bots: Send + Sync {
    /// Jobs worth a card: running, waiting for you, or just finished.
    fn jobs(&self) -> Vec<Job>;
    /// Your team.
    fn bots(&self) -> Vec<Bot>;
    /// Your answer to the approval `request` of a job. Only ever called from your own click or key (ROADMAP §2 rule 1).
    /// It answers that request and no other: if the job is waiting on another one by now, or on none, nothing
    /// happens and an [`Event::Notice`] says so.
    fn approve(&self, job: &str, request: &str, allow: bool);
    /// Your answer to a bot's question, by the id of the question you read: it answers no other.
    fn answer(&self, job: &str, question: &str, text: &str);
    /// A line for the HUD's meta strip ("1 WORKING · 1 NEEDS YOU"), if any.
    fn summary(&self) -> Option<String>;
}

/// Listening and speaking (wave 2: `atlas-voice`).
pub trait Voice: Send + Sync {
    /// Start listening (or stop, if already). Levels and words arrive as [`Event::Voice`].
    fn listen(&self);
    /// Stop listening without sending anything.
    fn cancel(&self);
    /// Stop speaking.
    fn hush(&self);
    /// Atlas is silenced: replies only appear.
    fn muted(&self) -> bool;
    /// Silence Atlas, or let it talk again.
    fn set_muted(&self, muted: bool);
    /// Atlas is speaking.
    fn speaking(&self) -> bool;
}

/// Another device of yours, as the link sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// "OPPO phone".
    pub name: String,
    /// "Phone · seen 2 min ago".
    pub note: String,
    /// Online now.
    pub online: bool,
}

/// The phone link and the network (wave 2: `atlas-sync`).
pub trait Link: Send + Sync {
    /// Linked to the phone.
    fn linked(&self) -> bool;
    /// The network is up.
    fn online(&self) -> bool;
    /// Your other devices.
    fn devices(&self) -> Vec<Device>;
    /// Start linking a device (shows a code or a QR in wave 2).
    fn start_link(&self);
}

/// An open position, already in words (the Trade screen only displays: `atlas-trade` decides everything).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    /// "BTCUSDT".
    pub symbol: String,
    /// "Long 0.5 BTC".
    pub side: String,
    /// "+$12.40".
    pub pnl: String,
    /// In profit.
    pub up: bool,
}

/// What the trading core says about your accounts (wave 2: `atlas-trade`). Display only, plus the stop switch.
pub trait Trade: Send + Sync {
    /// "DEMO" or "LIVE".
    fn mode(&self) -> String;
    /// The account, in words ("Bybit demo · $10,000").
    fn account(&self) -> String;
    /// What's open.
    fn positions(&self) -> Vec<Position>;
    /// The rules in force, in words.
    fn rules(&self) -> String;
    /// Stop every trade now (the stop switch; also in the tray menu).
    fn stop_all(&self);
}

/// A project your bots work in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// Its name.
    pub name: String,
    /// Where it lives and what's going on.
    pub note: String,
    /// "Active", "Idle".
    pub state: String,
}

/// Projects (wave 2: `atlas-agents`).
pub trait Projects: Send + Sync {
    /// Your projects.
    fn projects(&self) -> Vec<Project>;
    /// Add one (asks for a folder in wave 2).
    fn add(&self);
}

/// An inbox Atlas reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inbox {
    /// The address.
    pub address: String,
    /// "12 unread · checked 3 min ago".
    pub note: String,
    /// Connected and working.
    pub ok: bool,
}

/// Email (wave 2: the mail service).
pub trait Mail: Send + Sync {
    /// The inboxes.
    fn inboxes(&self) -> Vec<Inbox>;
    /// Add one.
    fn add(&self);
}

/// An entry in the Log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    /// What it is.
    pub title: String,
    /// When, and where it came from.
    pub meta: String,
    /// reminder, alarm, memory…
    pub tag: String,
}

/// A reminder or alarm still to come (or just missed).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Upcoming {
    /// Stable id.
    pub id: String,
    /// What it is.
    pub title: String,
    /// When, in milliseconds since 1970; `None`: no time.
    pub start_at: Option<f64>,
    /// When, in words ("Tomorrow 18:00").
    pub when: String,
}

/// What Atlas keeps for you (wave 2: `atlas-core`'s store).
pub trait Log: Send + Sync {
    /// Reminders and alarms that are still open.
    fn upcoming(&self) -> Vec<Upcoming>;
    /// Newest first.
    fn entries(&self) -> Vec<LogEntry>;
    /// Remember something you wrote.
    fn remember(&self, text: &str);
}

/// The terminal's slash commands (`/help`, `/status`, `/bots`…): the answer is lines of text, worked out by the
/// service, never by the UI. Anything else you type goes to [`Chat::send`].
pub trait Commands: Send + Sync {
    /// Runs `/word arg`: whether it was taken. Output arrives as [`Event::Terminal`].
    fn run(&self, line: &str) -> bool;
}

/// Everything the window talks to, in one bundle.
#[derive(Clone)]
pub struct Services {
    /// The conversation.
    pub chat: Arc<dyn Chat>,
    /// Bots and jobs.
    pub bots: Arc<dyn Bots>,
    /// Voice in and out.
    pub voice: Arc<dyn Voice>,
    /// Phone link and network.
    pub link: Arc<dyn Link>,
    /// The Log.
    pub log: Arc<dyn Log>,
    /// Terminal commands.
    pub commands: Arc<dyn Commands>,
    /// Trading (display and the stop switch).
    pub trade: Arc<dyn Trade>,
    /// Projects.
    pub projects: Arc<dyn Projects>,
    /// Email.
    pub mail: Arc<dyn Mail>,
}
