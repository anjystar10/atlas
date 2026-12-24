//! # What the Bots page asks of your team
//!
//! The Bots page is built like Grok Bot's (desktop/renderer/crewui.js): a list of conversations (Atlas, the chief
//! of staff, starred at the top, then your bots, then group chats); each bot's own conversation, where its progress,
//! questions, approval cards and reports arrive inline; its Details (its screen, routines and triggers, skills,
//! budget, memory, work, settings); New Bot (a ready-made one in a tap, or your own); New Group; and a mission's
//! work page (its plan, steps, agents, checker, report).
//!
//! [`Crew`] is everything the page needs from the bots runtime (wave 2: `atlas-agents`, R9). The shell's `Bots`
//! trait covers the HUD's cards; this one covers the page, and is screen-local until `services.rs` carries it
//! (docs/rewrite/ui-b.md, Requests). The screen decides nothing: a bot's status, whether an approval may be widened
//! ("For Today", "Whole Plan"; never for money), which budget preset is on, whether a trigger can be read, all come
//! from here, already in words. **Approvals are only ever answered from your own click** (ROADMAP §2 rule 1).

use super::guard::Refusal;

/// Where a bot stands: "Working" (accent, a live dot), "Waiting on you" (warm), "Idle", "Paused", "Budget used today".
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Status {
    /// The words.
    pub label: String,
    /// accent / warn / "" (the words' colour).
    pub tone: String,
    /// live / warn / idle / off (the dot).
    pub dot: String,
}

/// A bot of your team (Atlas included, first).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Bot {
    /// Stable id ("atlas" for Atlas).
    pub id: String,
    /// "Research Bot".
    pub name: String,
    /// Its icon (an emoji or a letter).
    pub icon: String,
    /// Its job, in a line.
    pub role: String,
    /// Atlas itself: the orb avatar and the star.
    pub chief: bool,
    /// Built in (its job, access and triggers can't be edited).
    pub built_in: bool,
    /// Where it stands.
    pub status: Status,
}

/// The last message of a conversation.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Preview {
    /// You wrote it.
    pub from_you: bool,
    /// Who wrote it, for a group ("Research Bot").
    pub from: String,
    /// The words (the page shortens them).
    pub text: String,
    /// "now", "5m", "3h", "12 Dec".
    pub ago: String,
}

/// A bot as the list shows it: the bot, its own conversation's last message and badges.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Entry {
    /// The bot.
    pub bot: Bot,
    /// The last message of its own conversation, if any.
    pub last: Option<Preview>,
    /// Approvals waiting for you (in its conversation or its missions).
    pub approvals: u32,
    /// Unread messages.
    pub unread: u32,
}

/// A group chat as the list shows it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Group {
    /// The conversation's id.
    pub id: String,
    /// "Launch week".
    pub title: String,
    /// Its bots' icons, first three shown.
    pub icons: Vec<String>,
    /// "Research Bot, Writer Bot + Atlas".
    pub members: String,
    /// One of its bots is working.
    pub working: bool,
    /// The last message.
    pub last: Option<Preview>,
    /// When it last changed, when there's no message.
    pub ago: String,
    /// Approvals waiting.
    pub approvals: u32,
    /// Unread.
    pub unread: u32,
}

/// What a message is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    /// Ordinary words.
    #[default]
    Text,
    /// A quiet note in the middle ("Research Bot joined").
    Note,
    /// The bot asks you something.
    Question,
    /// The bot needs your OK.
    Approval,
    /// The bot reports.
    Report,
}

/// An approval card's state.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Approval {
    /// This request's own id: your click answers this one, never whatever the mission asks next.
    pub id: String,
    /// Still waiting for you (the buttons show).
    pub open: bool,
    /// What you answered, in words, once answered ("You allowed it.").
    pub answered: String,
    /// The wider OKs it may get, as (scope, button) ("today", "For Today"); none for money or the always-ask kinds.
    pub wider: Vec<(String, String)>,
}

/// One message of a conversation.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)] // plain facts for the window to draw, not a state machine
pub struct Message {
    /// You wrote it.
    pub you: bool,
    /// What it is.
    pub kind: Kind,
    /// Who wrote it (a bot's name), for theirs.
    pub name: String,
    /// Their icon.
    pub icon: String,
    /// It's Atlas (the orb avatar).
    pub orb: bool,
    /// The words.
    pub text: String,
    /// "5m".
    pub ago: String,
    /// The mission it belongs to, if any.
    pub mission: String,
    /// For an approval: its state.
    pub approval: Option<Approval>,
    /// For a question: still waiting for your answer ("Reply below to answer.").
    pub awaiting: bool,
    /// For a question: its own id, never the same for two questions. Your answer names it.
    pub question: String,
    /// "See its work ›" shows (a report, or a mission still running).
    pub see_work: bool,
}

/// The mission a conversation's bot is on now (what Stop stops).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Busy {
    /// The mission.
    pub mission: String,
    /// What it's doing ("Reading uploadvr.com"), while it runs.
    pub current: String,
}

/// A conversation, a bot's own or a group chat.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Thread {
    /// Its id.
    pub id: String,
    /// A bot's own conversation (otherwise a group).
    pub direct: bool,
    /// The bot, for a bot's own.
    pub bot: Option<Bot>,
    /// The group's title.
    pub title: String,
    /// The group's bots.
    pub members: Vec<Bot>,
    /// What its bot is on now.
    pub busy: Option<Busy>,
    /// The messages, oldest first.
    pub messages: Vec<Message>,
}

/// A trigger or routine of a bot.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Trigger {
    /// Its id.
    pub id: String,
    /// "Every weekday at 8am".
    pub summary: String,
    /// "Then: does its job" / "Then: check the news".
    pub then: String,
    /// " · next Tue 08:00 · watched on your phone".
    pub more: String,
    /// Something wrong with it, in words.
    pub problem: String,
    /// On.
    pub enabled: bool,
}

/// A mission, as a row (its bot's Work, a mission's agents).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct MissionRow {
    /// Its id.
    pub id: String,
    /// For an agent: its role or bot ("Researcher").
    pub who: String,
    /// The goal.
    pub goal: String,
    /// "Working · Reading reviews · plan 2/5 · 1 agent · 14 calls".
    pub line: String,
    /// accent / warn / ok / bad / "" (the line's colour).
    pub tone: String,
    /// live / warn / ok / bad / idle (the dot).
    pub dot: String,
    /// "3h".
    pub ago: String,
    /// How deep in the agent tree (0 for a bot's missions and a mission's own agents).
    pub depth: u32,
}

/// A bot's budget today.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Usage {
    /// "12 of 300 AI calls · 4 of 120 minutes today".
    pub line: String,
    /// 0..1 of today's budget used.
    pub pct: f32,
    /// There's budget left (otherwise "Give It More Today").
    pub ok: bool,
}

/// One of a few choices (a budget preset, where it works, a template, a member of a group).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Choice {
    /// Its id.
    pub id: String,
    /// Its words ("Moderate · 2 h, 300 calls").
    pub label: String,
    /// Chosen.
    pub on: bool,
}

/// What a bot may do with one kind of tool: off, look (read) or act (write).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Access {
    /// The kind ("web", "files").
    pub cap: String,
    /// Its words ("The web").
    pub label: String,
    /// off / read / write.
    pub level: String,
}

/// A bot's Details page.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Details {
    /// The bot.
    pub bot: Bot,
    /// The mission on its screen now (id, goal), if any.
    pub live: Option<(String, String)>,
    /// Its triggers.
    pub triggers: Vec<Trigger>,
    /// When it wakes by itself, in words ("Wakes on a schedule"), if it does.
    pub awake: String,
    /// The shared skills: (name, when to use it).
    pub skills: Vec<(String, String)>,
    /// Its budget today.
    pub usage: Usage,
    /// The budget presets (none for a built-in bot).
    pub presets: Vec<Choice>,
    /// What it remembers.
    pub notes: Vec<String>,
    /// Its missions, newest first.
    pub missions: Vec<MissionRow>,
    /// What it did lately: (ago, what, dry run).
    pub actions: Vec<(String, String, bool)>,
    /// Its job, as written.
    pub instructions: String,
    /// What it may do (none for a built-in bot).
    pub access: Vec<Access>,
    /// Where it works.
    pub homes: Vec<Choice>,
    /// Paused (its triggers won't start it).
    pub paused: bool,
}

/// A ready-made bot for New Bot.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Template {
    /// Its id.
    pub id: String,
    /// Its icon.
    pub icon: String,
    /// "Trader".
    pub name: String,
    /// Its job, in a line.
    pub role: String,
}

/// New Bot's (or Edit Job's) form.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Draft {
    /// The template it started from, if any.
    pub template: String,
    /// Icon.
    pub icon: String,
    /// Name.
    pub name: String,
    /// Its job, in a line.
    pub role: String,
    /// How it should work.
    pub instructions: String,
    /// any / phone / pc.
    pub home: String,
    /// Light / Moderate / Generous.
    pub budget: String,
    /// What it may do.
    pub access: Vec<Access>,
    /// For a template: what it always asks you first.
    pub asks: Vec<String>,
    /// For a template: what you'll need.
    pub setup: Vec<String>,
}

/// A mission's work page.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)] // plain facts for the window to draw, not a state machine
pub struct Mission {
    /// Its id.
    pub id: String,
    /// The bot whose conversation it belongs to.
    pub bot: String,
    /// The mission it's an agent of, if any.
    pub parent: String,
    /// The goal.
    pub goal: String,
    /// More about it.
    pub details: String,
    /// "Working: Reading reviews", "Waiting for your OK", "Failed: …".
    pub now: String,
    /// The line's colour: accent / warn / ok / bad / "".
    pub tone: String,
    /// "14 steps · 3 min · Gemini".
    pub stats: String,
    /// Waiting for your OK on this.
    pub approval: Option<(String, Approval)>,
    /// Waiting for your answer to this.
    pub question: String,
    /// That question's own id: your answer names it.
    pub question_id: String,
    /// Atlas was closed mid-step: what it was doing (Stop / Carry On).
    pub review: String,
    /// That step's own id: Carry On names it, because it may do the step again.
    pub review_id: String,
    /// It can be paused / resumed / stopped now.
    pub can_pause: bool,
    /// Paused.
    pub paused: bool,
    /// Finished (Remove From List shows).
    pub done: bool,
    /// A dry run: nothing that sends, buys or posts really happens.
    pub dry_run: bool,
    /// The checker's verdict ("Checked: the result holds up"), its colour and notes.
    pub checker: Option<(String, String, Vec<String>)>,
    /// Its agents.
    pub agents: Vec<MissionRow>,
    /// The files it made.
    pub made: Vec<String>,
    /// Its report.
    pub report: String,
    /// The plan: (step, done).
    pub plan: Vec<(String, bool)>,
    /// What it did, the last 15.
    pub steps: Vec<String>,
    /// How many earlier steps aren't shown.
    pub earlier: u32,
    /// "Cost: 31 AI calls · 52k in / 6k out (with its agents) · 4 min".
    pub cost: String,
}

/// A trigger you're adding (the Add a Trigger sheet).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TriggerDraft {
    /// schedule, email, price, notification, app, file, manual.
    pub kind: String,
    /// The kind's fields, in order (schedule: when; email: from, subject; price: symbol, above, below, move %…).
    pub fields: Vec<String>,
    /// For a file trigger: downloads / screenshots / folder.
    pub source: String,
    /// What it should do then (empty: its usual job).
    pub goal: String,
}

/// The bots runtime, as the Bots page sees it (wave 2: `atlas-agents`). Every method returns at once; what a bot
/// does about it arrives later as `Event::Jobs`.
///
/// The screen never holds this itself, only [`crate::gate::Guarded`] around it: a call that returns [`Refusal`] and
/// gives something away answers `Locked` while Atlas's own hand may be on the mouse.
pub trait Crew: Send + Sync {
    /// Your team, Atlas first, then by last activity.
    fn roster(&self) -> Vec<Entry>;
    /// Group chats.
    fn groups(&self) -> Vec<Group>;
    /// A bot's own conversation's id (made on first use).
    fn direct(&self, bot: &str) -> Option<String>;
    /// A conversation.
    fn thread(&self, id: &str) -> Option<Thread>;
    /// You read it.
    fn seen(&self, thread: &str);
    /// Your message. `fresh`: start it as a separate task instead of redirecting what the bot is doing.
    /// `question`: the one waiting in this conversation that these words answer (empty: none). If another one waits by
    /// now, they answer nothing: they are an ordinary message.
    fn post(&self, thread: &str, text: &str, fresh: bool, question: &str) -> Result<(), Refusal>;
    /// Stop what a mission is doing now (what's done stays done).
    fn stop(&self, mission: &str);
    /// Your answer to an approval: allow or deny, and how wide ("today", "bot", "plan"; empty: once).
    /// `approval` is the request the card showed; if the mission has moved on to another, nothing happens. Only an OK can be `Locked`; a denial always goes through.
    fn approve(&self, mission: &str, approval: &str, allow: bool, scope: &str) -> Result<(), Refusal>;
    /// Your answer to a bot's question. `question` is the one you read; if the mission asks something else by now,
    /// nothing happens.
    fn answer(&self, mission: &str, question: &str, text: &str) -> Result<(), Refusal>;
    /// Atlas sums up a group chat.
    fn sum_up(&self, thread: &str) -> Result<(), Refusal>;
    /// Start a group chat. `Err` says what's missing.
    fn new_group(&self, title: &str, bots: &[String]) -> Result<String, Refusal>;
    /// Change a group chat's title and bots.
    fn edit_group(&self, thread: &str, title: &str, bots: &[String]) -> Result<(), Refusal>;
    /// Delete a group chat (on both devices).
    fn delete_group(&self, thread: &str) -> Result<(), Refusal>;
    /// A bot's Details.
    fn details(&self, bot: &str) -> Option<Details>;
    /// Turn a trigger on or off.
    fn set_trigger(&self, bot: &str, trigger: &str, on: bool) -> Result<(), Refusal>;
    /// Remove a trigger.
    fn remove_trigger(&self, bot: &str, trigger: &str);
    /// Add a trigger. `Ok` is its summary; `Err` says what's wrong ("I couldn't read that schedule").
    fn add_trigger(&self, bot: &str, t: &TriggerDraft) -> Result<String, Refusal>;
    /// Another half day's budget, for today only. Returns what was given, in words.
    fn give_more(&self, bot: &str) -> Result<String, Refusal>;
    /// A budget preset.
    fn set_budget(&self, bot: &str, preset: &str) -> Result<(), Refusal>;
    /// What a bot may do with one kind of tool.
    fn set_access(&self, bot: &str, cap: &str, level: &str) -> Result<(), Refusal>;
    /// Where it works.
    fn set_home(&self, bot: &str, home: &str) -> Result<(), Refusal>;
    /// Pause (its triggers won't start it) or resume.
    fn set_paused(&self, bot: &str, paused: bool) -> Result<(), Refusal>;
    /// A copy with the same job and routines, fresh memory. Its id.
    fn duplicate(&self, bot: &str) -> Result<String, Refusal>;
    /// Delete a bot (its memory, triggers and work log go too).
    fn delete_bot(&self, bot: &str) -> Result<(), Refusal>;
    /// The ready-made bots.
    fn templates(&self) -> Vec<Template>;
    /// A form to start from: empty, a template's, or an existing bot's (Edit Job).
    fn draft(&self, template: &str, editing: &str) -> Draft;
    /// The budget presets and where-it-works choices, with `budget` and `home` chosen.
    fn choices(&self, budget: &str, home: &str) -> (Vec<Choice>, Vec<Choice>);
    /// Create a bot, or save Edit Job. `Ok`: its id; `Err` in words ("Give it a name.").
    fn save_bot(&self, editing: &str, d: &Draft) -> Result<String, Refusal>;
    /// A mission's work page.
    fn mission(&self, id: &str) -> Option<Mission>;
    /// Pause a mission.
    fn pause(&self, mission: &str);
    /// Resume a paused mission.
    fn resume(&self, mission: &str) -> Result<(), Refusal>;
    /// Carry on after Atlas was closed mid-step. `step` is the one you were told about, which may be done again; if it
    /// is about another by now, nothing happens.
    fn carry_on(&self, mission: &str, step: &str) -> Result<(), Refusal>;
    /// Remove a finished mission from the list.
    fn remove(&self, mission: &str) -> Result<(), Refusal>;
}
