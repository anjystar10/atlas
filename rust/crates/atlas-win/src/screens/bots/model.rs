//! # The Bots page's logic, without a window
//!
//! Where you are on the Bots page (the list, a conversation, a bot's Details, New Bot, New Group, a mission's work
//! page), where Back goes from each, what you were typing in each conversation, the forms (a new bot, a group, a
//! trigger), the sheets, and the words crewui.js puts around the runtime's answers ("You: …", "asks you", "99+").
//! No Slint types; tested by `cargo test`. Approvals reach the runtime only from [`BotsModel::approve`], which the
//! window calls from your click on an open approval card.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::crew::{Access, Bot, Choice, Crew, Details, Draft, Kind, Mission, Template, TriggerDraft};
use super::guard::Refusal;

/// Where you are on the page.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Place {
    /// The list of conversations.
    #[default]
    Home,
    /// A conversation (its id).
    Thread(String),
    /// A bot's Details.
    Info(String),
    /// New Bot, or Edit Job of a bot (its id).
    NewBot(Option<String>),
    /// New Group.
    NewGroup,
    /// A mission's work page.
    Mission(String),
}

impl Place {
    /// The id the UI uses.
    #[must_use]
    pub fn id(&self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Thread(_) => "thread",
            Self::Info(_) => "info",
            Self::NewBot(_) => "newbot",
            Self::NewGroup => "newgroup",
            Self::Mission(_) => "mission",
        }
    }
}

/// Which sheet is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Sheet {
    /// None.
    #[default]
    None,
    /// A group chat's settings.
    Group,
    /// "Delete This Group Chat?"
    DeleteGroup,
    /// "Start … When…" (add a trigger).
    Trigger,
    /// "Give It More Today?"
    GiveMore,
    /// "Delete …?" (a bot).
    DeleteBot,
}

impl Sheet {
    /// The id the UI uses.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Group => "group",
            Self::DeleteGroup => "delete-group",
            Self::Trigger => "trigger",
            Self::GiveMore => "give-more",
            Self::DeleteBot => "delete-bot",
        }
    }
}

/// A row of the list: a bot (its own conversation) or a group chat.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Row {
    /// The bot's id, or the group's conversation id.
    pub id: String,
    /// A group chat (otherwise a bot).
    pub group: bool,
    /// The name or title.
    pub name: String,
    /// The bot's icon.
    pub icon: String,
    /// Atlas: the orb avatar and the star.
    pub orb: bool,
    /// The status dot (live / warn / idle / off; for a group, live while one of its bots works).
    pub dot: String,
    /// "Your chief of staff: … " / "Research Bot, Planner Bot + Atlas".
    pub about: String,
    /// "Working" (after the role), and its colour.
    pub status: String,
    /// accent / warn / "".
    pub tone: String,
    /// "You: what's the state of VR…" / "No messages yet. Say what you need."
    pub last: String,
    /// "5m".
    pub ago: String,
    /// The badge: approvals waiting (warm) or unread; empty: none.
    pub badge: String,
    /// The badge is approvals.
    pub badge_warn: bool,
    /// A group's first three icons.
    pub icons: Vec<String>,
}

/// A message as the conversation draws it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)] // plain facts for the window to draw, not a state machine
pub struct Msg {
    /// You wrote it (a bubble on the right).
    pub you: bool,
    /// A quiet note in the middle.
    pub note: bool,
    /// Who wrote it.
    pub name: String,
    /// Their icon.
    pub icon: String,
    /// Atlas.
    pub orb: bool,
    /// "asks you" / "needs your OK" / "reported".
    pub label: String,
    /// "5m".
    pub ago: String,
    /// The words.
    pub text: String,
    /// The warm rule down the left of a question.
    pub asks: bool,
    /// "Reply below to answer."
    pub awaiting: bool,
    /// An approval card.
    pub approval: bool,
    /// The request's id (your click names it).
    pub approval_id: String,
    /// Its buttons show.
    pub open: bool,
    /// What you answered ("You allowed it.").
    pub answered: String,
    /// Its wider OKs.
    pub wider: Vec<Choice>,
    /// "See its work ›".
    pub see_work: bool,
    /// The mission it belongs to.
    pub mission: String,
}

/// The conversation page.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)] // plain facts for the window to draw, not a state machine
pub struct Conversation {
    /// A bot's own (otherwise a group).
    pub direct: bool,
    /// The bot's name or the group's title.
    pub title: String,
    /// The bot's icon.
    pub icon: String,
    /// Atlas.
    pub orb: bool,
    /// The bot's status dot.
    pub dot: String,
    /// "Working · Reading reviews" / "Research Bot, Planner Bot + Atlas".
    pub line: String,
    /// The line's colour.
    pub tone: String,
    /// The group's icons.
    pub icons: Vec<String>,
    /// Stop and Work show (the bot is on a mission).
    pub busy: bool,
    /// The messages.
    pub messages: Vec<Msg>,
    /// The empty conversation's words: the bot's role, or how a group works.
    pub empty: String,
    /// @mention chips (a group's bots, then Atlas).
    pub mentions: Vec<String>,
    /// "Message Research Bot" / "Message the group".
    pub placeholder: String,
    /// The question that waits for an answer here, by its id (empty: none).
    pub question: String,
    /// Its words.
    pub asked: String,
    /// "Start this as a separate task" shows (the bot is busy).
    pub show_fresh: bool,
    /// The conversation is gone ("This conversation was deleted.").
    pub gone: String,
}

/// Everything the window shows.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct View {
    /// Where you are.
    pub place: String,
    /// The open sheet.
    pub sheet: Sheet,
    /// The sheet's status line (what's wrong with a trigger).
    pub status: String,
    /// The list: your bots.
    pub bots: Vec<Row>,
    /// The list: group chats.
    pub groups: Vec<Row>,
    /// A conversation.
    pub conversation: Conversation,
    /// A bot's Details.
    pub details: Option<Details>,
    /// Breathing dots are on screen (the window runs the breath clock only then).
    pub breathing: bool,
    /// New Bot: the templates, the chosen one on.
    pub templates: Vec<(Template, bool)>,
    /// New Bot / Edit Job: the form's choices.
    pub draft: Draft,
    /// New Bot / Edit Job: budget presets and where it works.
    pub presets: Vec<Choice>,
    /// Where it works.
    pub homes: Vec<Choice>,
    /// Editing (Edit Job) rather than New Bot.
    pub editing: String,
    /// New Group / the group sheet: the bots to pick from.
    pub members: Vec<Choice>,
    /// A mission's work page.
    pub mission: Option<Mission>,
    /// The Add a Trigger sheet: its kind and the labels of its fields.
    pub trigger_kind: String,
    /// The fields' placeholders for this kind.
    pub trigger_fields: Vec<String>,
    /// The file trigger's source.
    pub trigger_source: String,
    /// The bot a sheet is about ("Research Bot").
    pub about: String,
}

/// What you typed, as the window holds it (read on every click that needs it).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Input {
    /// The conversation's composer.
    pub composer: String,
    /// "Start this as a separate task".
    pub fresh: bool,
    /// An answer to a mission's question.
    pub answer: String,
    /// New Bot: icon, name, its job in a line, how it should work.
    pub icon: String,
    /// Name.
    pub name: String,
    /// Role.
    pub role: String,
    /// Instructions.
    pub instructions: String,
    /// New Group's / the group sheet's title.
    pub title: String,
    /// The trigger sheet's fields.
    pub fields: Vec<String>,
    /// The trigger sheet's "what it should do then".
    pub goal: String,
}

/// What the window should do besides showing the new view.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Effect {
    /// A short message at the bottom.
    pub toast: Option<String>,
    /// Put this in the composer (you switched conversations, or sent).
    pub composer: Option<String>,
    /// Put these in New Bot's text fields.
    pub form: Option<(String, String, String, String)>,
    /// Put this in the title field.
    pub title: Option<String>,
    /// Empty the trigger sheet's fields and the answer field.
    pub clear: bool,
    /// Scroll the conversation to its newest message.
    pub to_latest: bool,
}

/// The trigger kinds and the placeholders of their fields (crewui.js `fields`).
const TRIGGERS: [(&str, &str, &[&str]); 7] = [
    ("schedule", "On a schedule", &["When: every weekday at 8am, every 2 hours, every Monday at 9…"]),
    (
        "email",
        "An email arrives",
        &["From (optional: a name or address, commas for several)", "Subject mentions (optional)"],
    ),
    ("price", "A price moves", &["Symbol (e.g. BTCUSDT, NQ)", "Goes above", "Goes below", "Moves %"]),
    ("notification", "A notification", &["App (e.g. WhatsApp)", "Mentions (optional: words, commas for several)"]),
    ("app", "You open an app", &["App you open (e.g. Instagram)"]),
    ("file", "A new file", &["Folder (for “A folder”)", "Name pattern (e.g. *.pdf)"]),
    ("manual", "Only when started", &[]),
];

/// The trigger kinds, as chips.
#[must_use]
pub fn trigger_kinds(on: &str) -> Vec<Choice> {
    TRIGGERS.iter().map(|(id, l, _)| Choice { id: (*id).into(), label: (*l).into(), on: *id == on }).collect()
}

/// Markdown marks a bot's words may carry (`**bold**`, `# heading`, `` `code` ``), taken out: the page draws plain
/// reading text until rich text lands (docs/rewrite/ui-b.md, Not done).
#[must_use]
pub fn plain(s: &str) -> String {
    s.lines()
        .map(|l| l.trim_start_matches('#').trim_start().replace("**", "").replace("__", "").replace('`', ""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// One line, at most `n` characters, newlines and runs of spaces folded (crewui.js `replace(/\s+/g, ' ').slice`).
#[must_use]
pub fn one_line(s: &str, n: usize) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect()
}

/// The badge: approvals waiting (warm) win over unread; more than 99 unread is "99+".
#[must_use]
pub fn badge(approvals: u32, unread: u32) -> (String, bool) {
    if approvals > 0 {
        (approvals.to_string(), true)
    } else if unread > 99 {
        ("99+".into(), false)
    } else if unread > 0 {
        (unread.to_string(), false)
    } else {
        (String::new(), false)
    }
}

/// What the page does with a refusal: says why, or, when Atlas's own screen control has the window locked, nothing.
fn refused(r: Refusal) -> Effect {
    match r {
        Refusal::Locked => Effect::default(),
        Refusal::Why(t) => Effect { toast: Some(t), ..Effect::default() },
    }
}

/// The page after a call that has nothing to say when it works.
fn settle(r: Result<(), Refusal>) -> Effect {
    r.map_or_else(refused, |()| Effect::default())
}

/// The Bots page's state and logic.
pub struct BotsModel {
    crew: Arc<dyn Crew>,
    place: Place,
    sheet: Sheet,
    status: String,
    drafts: HashMap<String, String>,
    draft: Draft,
    picked: Vec<String>,
    trigger_kind: String,
    trigger_source: String,
    // which question the words in the box were begun for (empty: none waited). `None`: the box is empty
    typed_for: Option<String>,
    // the open approvals the page has been given to show
    shown: RefCell<HashSet<String>>,
}

impl BotsModel {
    /// A model over the bots runtime.
    #[must_use]
    pub fn new(crew: Arc<dyn Crew>) -> Self {
        Self {
            crew,
            place: Place::Home,
            sheet: Sheet::None,
            status: String::new(),
            drafts: HashMap::new(),
            typed_for: None,
            draft: Draft::default(),
            picked: vec![],
            trigger_kind: "schedule".into(),
            trigger_source: "downloads".into(),
            shown: RefCell::default(),
        }
    }

    /// Where you are.
    #[must_use]
    pub fn place(&self) -> &Place {
        &self.place
    }

    /// Goes somewhere, keeping what you were typing in the conversation you leave.
    fn go(&mut self, to: Place, input: &Input) -> Effect {
        if let Place::Thread(t) = &self.place {
            self.drafts.insert(t.clone(), input.composer.clone());
        }
        self.sheet = Sheet::None;
        self.status.clear();
        let mut fx = Effect::default();
        let mut typed_for = None;
        if let Place::Thread(t) = &to {
            self.crew.seen(t);
            let draft = self.drafts.get(t).cloned().unwrap_or_default();
            // kept from before: not an answer to whatever waits there now
            typed_for = (!draft.trim().is_empty()).then(String::new);
            fx.composer = Some(draft);
            fx.to_latest = true;
        }
        self.place = to;
        self.typed_for = typed_for;
        fx
    }

    /// The question that waits for an answer where you are, by its id (empty: none).
    fn question_here(&self) -> String {
        self.asked_here().0
    }

    /// The same, and its words.
    fn asked_here(&self) -> (String, String) {
        match &self.place {
            Place::Thread(t) => {
                let waiting = |t: super::crew::Thread| t.messages.into_iter().rev().find(|m| m.awaiting);
                self.crew.thread(t).and_then(waiting).map(|m| (m.question, m.text)).unwrap_or_default()
            }
            Place::Mission(m) => {
                self.crew.mission(m).filter(|m| !m.question.is_empty()).map(|m| (m.question_id, m.question)).unwrap_or_default()
            }
            _ => <(String, String)>::default(),
        }
    }

    /// You are typing: what is in the box from here on is meant for the question on screen when you began.
    pub fn typing(&mut self, text: &str) {
        if text.trim().is_empty() {
            self.typed_for = None;
        } else if self.typed_for.is_none() {
            self.typed_for = Some(self.question_here());
        }
    }

    /// Are the words in the box meant for the question that waits now? `shown`: the one the page showed when you pressed
    /// Send. If not, that is said, they stay in the box, and pressing again after reading sends them.
    fn meant_for_another(&mut self, shown: &str) -> Option<Effect> {
        let now = self.question_here();
        if shown == now && self.typed_for.as_ref().is_none_or(|q| *q == now) {
            return None;
        }
        self.typed_for = Some(now);
        Some(Effect { toast: Some("What it asks has changed. Read it, then send.".into()), ..Effect::default() })
    }

    /// Back, from wherever you are (crewui.js's ‹ buttons).
    pub fn back(&mut self, input: &Input) -> Effect {
        let to = match &self.place {
            Place::Home | Place::Thread(_) | Place::NewGroup | Place::NewBot(None) => Place::Home,
            Place::Info(bot) => self.crew.direct(bot).map_or(Place::Home, Place::Thread),
            Place::NewBot(Some(bot)) => Place::Info(bot.clone()),
            Place::Mission(id) => match self.crew.mission(id) {
                Some(m) if !m.parent.is_empty() => Place::Mission(m.parent),
                Some(m) => self.crew.direct(&m.bot).map_or(Place::Home, Place::Thread),
                None => Place::Home,
            },
        };
        self.go(to, input)
    }

    /// A row of the list: a bot's own conversation, or a group chat.
    pub fn open_row(&mut self, id: &str, group: bool, input: &Input) -> Effect {
        let to = if group { Some(id.to_string()) } else { self.crew.direct(id) };
        to.map_or_else(Effect::default, |t| self.go(Place::Thread(t), input))
    }

    /// A bot's Details.
    pub fn open_info(&mut self, bot: &str, input: &Input) -> Effect {
        self.go(Place::Info(bot.to_string()), input)
    }

    /// The conversation's own bot's Details.
    pub fn info_here(&mut self, input: &Input) -> Effect {
        let bot = self.conversation_bot();
        bot.map_or_else(Effect::default, |b| self.open_info(&b, input))
    }

    fn conversation_bot(&self) -> Option<String> {
        let Place::Thread(t) = &self.place else { return None };
        self.crew.thread(t).filter(|t| t.direct).and_then(|t| t.bot.map(|b| b.id))
    }

    fn busy_here(&self) -> Option<String> {
        let Place::Thread(t) = &self.place else { return None };
        self.crew.thread(t).and_then(|t| t.busy).map(|b| b.mission)
    }

    /// A mission's work page.
    pub fn open_mission(&mut self, id: &str, input: &Input) -> Effect {
        if id.is_empty() || self.crew.mission(id).is_none() {
            return Effect::default();
        }
        self.go(Place::Mission(id.to_string()), input)
    }

    /// "Work" in a busy conversation's header.
    pub fn work_here(&mut self, input: &Input) -> Effect {
        self.busy_here().map_or_else(Effect::default, |m| self.open_mission(&m, input))
    }

    /// "Stop" in a busy conversation's header.
    pub fn stop_here(&mut self) -> Effect {
        match self.busy_here() {
            Some(m) => {
                self.crew.stop(&m);
                Effect { toast: Some("Stopped.".into()), ..Effect::default() }
            }
            None => Effect::default(),
        }
    }

    /// Send what's in the composer. `question`: the one it answers, if the page showed one waiting.
    pub fn send(&mut self, question: &str, input: &Input) -> Effect {
        let Place::Thread(t) = self.place.clone() else { return Effect::default() };
        let text = input.composer.trim();
        if text.is_empty() {
            return Effect::default();
        }
        if let Some(fx) = self.meant_for_another(question) {
            return fx;
        }
        let busy = self.busy_here().is_some();
        if let Err(r) = self.crew.post(&t, text, busy && input.fresh, question) {
            return refused(r);
        }
        self.typed_for = None;
        self.drafts.remove(&t);
        Effect { composer: Some(String::new()), to_latest: true, ..Effect::default() }
    }

    /// An @mention chip: adds "@Name " to what you're writing.
    #[must_use]
    pub fn mention(&self, name: &str, input: &Input) -> Effect {
        let now = input.composer.trim_end();
        let text = if now.is_empty() { format!("@{name} ") } else { format!("{now} @{name} ") };
        Effect { composer: Some(text), ..Effect::default() }
    }

    /// Your click on an approval card: Allow Once (`scope` empty), a wider OK, or Deny. It answers only the request
    /// the card showed (`approval`), and only while that is what the mission waits on. (That you had time to read it, in
    /// its place, is the button's own rule, for every yes: `src/steady.rs`.)
    pub fn approve(&mut self, mission: &str, approval: &str, allow: bool, scope: &str) -> Effect {
        let shown = self.shown.borrow().contains(approval);
        let open = self.crew.mission(mission).and_then(|m| m.approval).is_some_and(|(_, a)| {
            a.open && a.id == approval && (scope.is_empty() || !allow || a.wider.iter().any(|(s, _)| s == scope))
        });
        if (shown || !allow) && open {
            return settle(self.crew.approve(mission, approval, allow, if allow { scope } else { "" }));
        }
        Effect::default()
    }

    /// Your answer to a mission's question (its work page). `question`: the one the page showed.
    pub fn answer(&mut self, question: &str, input: &Input) -> Effect {
        let Place::Mission(m) = self.place.clone() else { return Effect::default() };
        let text = input.answer.trim();
        if text.is_empty() {
            return Effect::default();
        }
        if let Some(fx) = self.meant_for_another(question) {
            return fx;
        }
        match self.crew.answer(&m, question, text) {
            Ok(()) => {
                self.typed_for = None;
                Effect { clear: true, ..Effect::default() }
            }
            Err(r) => refused(r),
        }
    }

    /// Carry On after Atlas was closed in the middle of `step`, which may be done again.
    pub fn carry_on(&mut self, step: &str) -> Effect {
        let Place::Mission(m) = &self.place else { return Effect::default() };
        settle(self.crew.carry_on(m, step))
    }

    /// Pause, Resume, Stop or Remove From List on a mission's work page.
    pub fn mission_key(&mut self, key: &str, input: &Input) -> Effect {
        let Place::Mission(m) = self.place.clone() else { return Effect::default() };
        match key {
            "pause" => self.crew.pause(&m),
            "resume" => return settle(self.crew.resume(&m)),
            "stop" => self.crew.stop(&m),
            "remove" => {
                return match self.crew.remove(&m) {
                    Ok(()) => self.go(Place::Home, input),
                    Err(r) => refused(r),
                };
            }
            _ => {}
        }
        Effect::default()
    }

    /// "Sum Up" in a group chat.
    pub fn sum_up(&mut self) -> Effect {
        let Place::Thread(t) = &self.place else { return Effect::default() };
        match self.crew.sum_up(t) {
            Ok(()) => Effect { toast: Some("Atlas is summing it up.".into()), ..Effect::default() },
            Err(r) => refused(r),
        }
    }

    /// New Group.
    pub fn new_group(&mut self, input: &Input) -> Effect {
        self.picked.clear();
        let mut fx = self.go(Place::NewGroup, input);
        fx.title = Some(String::new());
        fx
    }

    /// A bot's chip in New Group or the group sheet (up to six).
    pub fn pick(&mut self, bot: &str) -> Effect {
        if let Some(i) = self.picked.iter().position(|b| b == bot) {
            self.picked.remove(i);
        } else if self.picked.len() < 6 {
            self.picked.push(bot.to_string());
        }
        Effect::default()
    }

    /// "Start" in New Group.
    pub fn start_group(&mut self, input: &Input) -> Effect {
        match self.crew.new_group(input.title.trim(), &self.picked) {
            Ok(id) => self.go(Place::Thread(id), input),
            Err(r) => refused(r),
        }
    }

    /// "⋯" in a group chat: its settings.
    pub fn group_settings(&mut self) -> Effect {
        let Place::Thread(t) = &self.place else { return Effect::default() };
        let Some(th) = self.crew.thread(t).filter(|t| !t.direct) else { return Effect::default() };
        self.picked = th.members.iter().map(|b| b.id.clone()).collect();
        self.sheet = Sheet::Group;
        Effect { title: Some(th.title), ..Effect::default() }
    }

    /// "Delete This Group Chat" in the group sheet: the question.
    pub fn ask_delete_group(&mut self) -> Effect {
        if self.sheet == Sheet::Group {
            self.sheet = Sheet::DeleteGroup;
        }
        Effect::default()
    }

    /// New Bot (from the list), or Edit Job (from Details).
    pub fn new_bot(&mut self, editing: Option<&str>, input: &Input) -> Effect {
        self.draft = self.crew.draft("", editing.unwrap_or(""));
        let mut fx = self.go(Place::NewBot(editing.map(str::to_string)), input);
        fx.form = Some((
            self.draft.icon.clone(),
            self.draft.name.clone(),
            self.draft.role.clone(),
            self.draft.instructions.clone(),
        ));
        fx
    }

    /// A ready-made bot in New Bot: the form takes its values.
    pub fn template(&mut self, id: &str) -> Effect {
        self.draft = self.crew.draft(id, "");
        Effect {
            form: Some((
                self.draft.icon.clone(),
                self.draft.name.clone(),
                self.draft.role.clone(),
                self.draft.instructions.clone(),
            )),
            ..Effect::default()
        }
    }

    /// New Bot's chips: where it works, the daily budget, what it may do.
    pub fn draft_choice(&mut self, what: &str, id: &str, level: &str) -> Effect {
        match what {
            "home" => self.draft.home = id.into(),
            "budget" => self.draft.budget = id.into(),
            "access" => {
                for a in self.draft.access.iter_mut().filter(|a| a.cap == id) {
                    a.level = level.into();
                }
            }
            _ => {}
        }
        Effect::default()
    }

    /// "Create Bot" / "Save".
    pub fn save_bot(&mut self, input: &Input) -> Effect {
        let Place::NewBot(editing) = self.place.clone() else { return Effect::default() };
        let d = Draft {
            icon: input.icon.clone(),
            name: input.name.clone(),
            role: input.role.clone(),
            instructions: input.instructions.clone(),
            ..self.draft.clone()
        };
        match self.crew.save_bot(editing.as_deref().unwrap_or(""), &d) {
            Err(r) => refused(r),
            Ok(id) => {
                let mut fx = match &editing {
                    Some(_) => self.go(Place::Info(id), input),
                    None => self.open_row(&id, false, input),
                };
                fx.toast = Some(if editing.is_some() {
                    "Saved.".into()
                } else {
                    format!("{} is ready. Tell it what you need.", d.name.trim())
                });
                fx
            }
        }
    }

    fn info_bot(&self) -> Option<String> {
        match &self.place {
            Place::Info(b) => Some(b.clone()),
            _ => None,
        }
    }

    /// A button on a bot's Details page.
    pub fn info_key(&mut self, key: &str, arg: &str, input: &Input) -> Effect {
        let Some(bot) = self.info_bot() else { return Effect::default() };
        match key {
            "watch" | "mission" => return self.open_mission(arg, input),
            "toggle-trigger" => {
                let on = self.crew.details(&bot).is_some_and(|d| d.triggers.iter().any(|t| t.id == arg && t.enabled));
                return settle(self.crew.set_trigger(&bot, arg, !on));
            }
            "remove-trigger" => self.crew.remove_trigger(&bot, arg),
            "add-trigger" => {
                self.sheet = Sheet::Trigger;
                self.status.clear();
                self.trigger_kind = "schedule".into();
                self.trigger_source = "downloads".into();
                return Effect { clear: true, ..Effect::default() };
            }
            "give-more" => self.sheet = Sheet::GiveMore,
            "budget" => return settle(self.crew.set_budget(&bot, arg)),
            "home" => return settle(self.crew.set_home(&bot, arg)),
            "edit" => return self.new_bot(Some(&bot), input),
            "pause" => {
                if let Err(r) = self.crew.set_paused(&bot, true) {
                    return refused(r);
                }
                let name = self.crew.details(&bot).map(|d| d.bot.name).unwrap_or_default();
                return Effect {
                    toast: Some(format!("{name} is paused: its triggers won't start it.")),
                    ..Effect::default()
                };
            }
            "resume" => return settle(self.crew.set_paused(&bot, false)),
            "duplicate" => {
                return match self.crew.duplicate(&bot) {
                    Ok(id) => {
                        let mut fx = self.go(Place::Info(id), input);
                        fx.toast = Some("Made a copy: same job and routines, fresh memory.".into());
                        fx
                    }
                    Err(r) => refused(r),
                };
            }
            "delete" => self.sheet = Sheet::DeleteBot,
            _ => {}
        }
        Effect::default()
    }

    /// Off / Look / Act for one kind of tool, on Details.
    pub fn set_access(&mut self, cap: &str, level: &str) -> Effect {
        self.info_bot().map_or_else(Effect::default, |bot| settle(self.crew.set_access(&bot, cap, level)))
    }

    /// The trigger sheet's kind and file-source chips.
    pub fn trigger_choice(&mut self, what: &str, id: &str) -> Effect {
        match what {
            "kind" if TRIGGERS.iter().any(|(k, _, _)| *k == id) => {
                self.trigger_kind = id.into();
                self.status.clear();
                return Effect { clear: true, ..Effect::default() };
            }
            "source" => self.trigger_source = id.into(),
            _ => {}
        }
        Effect::default()
    }

    /// The sheet's primary button.
    pub fn yes(&mut self, input: &Input) -> Effect {
        match self.sheet {
            Sheet::None => Effect::default(),
            Sheet::Group => {
                if let Place::Thread(t) = &self.place
                    && let Err(r) = self.crew.edit_group(t, input.title.trim(), &self.picked)
                {
                    return refused(r);
                }
                self.sheet = Sheet::None;
                Effect::default()
            }
            Sheet::DeleteGroup => {
                if let Place::Thread(t) = &self.place
                    && let Err(r) = self.crew.delete_group(t)
                {
                    return refused(r);
                }
                self.go(Place::Home, &Input::default())
            }
            Sheet::Trigger => {
                let Some(bot) = self.info_bot() else { return Effect::default() };
                let t = TriggerDraft {
                    kind: self.trigger_kind.clone(),
                    fields: input.fields.clone(),
                    source: self.trigger_source.clone(),
                    goal: input.goal.clone(),
                };
                match self.crew.add_trigger(&bot, &t) {
                    Ok(summary) => {
                        self.sheet = Sheet::None;
                        Effect { toast: Some(format!("Added: {summary}")), clear: true, ..Effect::default() }
                    }
                    Err(Refusal::Why(e)) => {
                        self.status = e;
                        Effect::default()
                    }
                    Err(Refusal::Locked) => Effect::default(),
                }
            }
            Sheet::GiveMore => {
                let Some(bot) = self.info_bot() else { return Effect::default() };
                match self.crew.give_more(&bot) {
                    Ok(said) => {
                        self.sheet = Sheet::None;
                        Effect { toast: Some(said), ..Effect::default() }
                    }
                    Err(r) => refused(r),
                }
            }
            Sheet::DeleteBot => {
                let Some(bot) = self.info_bot() else { return Effect::default() };
                match self.crew.delete_bot(&bot) {
                    Ok(()) => self.go(Place::Home, input),
                    Err(r) => refused(r),
                }
            }
        }
    }

    /// Cancel, Esc, a click outside.
    pub fn dismiss(&mut self) -> Effect {
        self.sheet = Sheet::None;
        self.status.clear();
        Effect::default()
    }

    fn row(e: &super::crew::Entry) -> Row {
        let (b, wb) = badge(e.approvals, e.unread);
        Row {
            id: e.bot.id.clone(),
            group: false,
            name: e.bot.name.clone(),
            icon: e.bot.icon.clone(),
            orb: e.bot.chief,
            dot: e.bot.status.dot.clone(),
            about: if e.bot.role.is_empty() { "A bot of yours".into() } else { e.bot.role.clone() },
            status: e.bot.status.label.clone(),
            tone: e.bot.status.tone.clone(),
            last: e.last.as_ref().map_or_else(
                || "No messages yet. Say what you need.".into(),
                |p| format!("{}{}", if p.from_you { "You: " } else { "" }, one_line(&plain(&p.text), 140)),
            ),
            ago: e.last.as_ref().map(|p| p.ago.clone()).unwrap_or_default(),
            badge: b,
            badge_warn: wb,
            icons: vec![],
        }
    }

    fn conversation(&self, id: &str) -> Conversation {
        let Some(t) = self.crew.thread(id) else {
            return Conversation { gone: "This conversation was deleted.".into(), ..Conversation::default() };
        };
        let msgs = t
            .messages
            .iter()
            .map(|m| {
                let a = m.approval.clone().unwrap_or_default();
                Msg {
                    you: m.you,
                    note: m.kind == Kind::Note,
                    name: if m.name.is_empty() { "A bot".into() } else { m.name.clone() },
                    icon: m.icon.clone(),
                    orb: m.orb,
                    label: match m.kind {
                        Kind::Question => "asks you",
                        Kind::Approval => "needs your OK",
                        Kind::Report => "reported",
                        _ => "",
                    }
                    .into(),
                    ago: m.ago.clone(),
                    text: m.text.clone(),
                    asks: m.kind == Kind::Question,
                    awaiting: m.awaiting,
                    approval: m.kind == Kind::Approval,
                    approval_id: a.id.clone(),
                    open: a.open,
                    answered: if a.answered.is_empty() { "Answered.".into() } else { a.answered.clone() },
                    wider: a.wider.iter().map(|(s, l)| Choice { id: s.clone(), label: l.clone(), on: false }).collect(),
                    see_work: m.see_work && !m.mission.is_empty(),
                    mission: m.mission.clone(),
                }
            })
            .collect();
        if t.direct {
            let b: Bot = t.bot.clone().unwrap_or_default();
            let current =
                t.busy.as_ref().map(|x| x.current.clone()).filter(|c| !c.is_empty() && b.status.dot == "live");
            Conversation {
                direct: true,
                title: b.name.clone(),
                icon: b.icon.clone(),
                orb: b.chief,
                dot: b.status.dot.clone(),
                line: current.map_or_else(|| b.status.label.clone(), |c| format!("{} · {c}", b.status.label)),
                tone: b.status.tone.clone(),
                icons: vec![],
                busy: t.busy.is_some(),
                messages: msgs,
                empty: b.role.clone(),
                mentions: vec![],
                placeholder: format!("Message {}", b.name),
                question: String::new(),
                asked: String::new(),
                show_fresh: t.busy.is_some(),
                gone: String::new(),
            }
        } else {
            let names: Vec<String> = t.members.iter().map(|b| b.name.clone()).collect();
            let example = names.first().map_or_else(String::new, |n| format!(", e.g. “@{n} …”"));
            Conversation {
                direct: false,
                title: t.title.clone(),
                line: format!("{} + Atlas", names.join(", ")),
                icons: t.members.iter().map(|b| b.icon.clone()).collect(),
                messages: msgs,
                empty: format!(
                    "Say what you need. @mention a bot to give it the job{example}. Without a mention, Atlas takes it and hands parts on."
                ),
                mentions: names.into_iter().chain(std::iter::once("Atlas".to_string())).collect(),
                placeholder: "Message the group".into(),
                ..Conversation::default()
            }
        }
    }

    /// What the window shows now.
    #[must_use]
    pub fn view(&self) -> View {
        let mut v =
            View { place: self.place.id().into(), sheet: self.sheet, status: self.status.clone(), ..View::default() };
        let picked = |id: &str| self.picked.iter().any(|p| p == id);
        let others = |crew: &dyn Crew| -> Vec<Choice> {
            crew.roster()
                .into_iter()
                .filter(|e| !e.bot.built_in)
                .map(|e| Choice {
                    on: picked(&e.bot.id),
                    id: e.bot.id,
                    label: format!("{} {}", e.bot.icon, e.bot.name).trim().to_string(),
                })
                .collect()
        };
        match &self.place {
            Place::Home => {
                v.bots = self.crew.roster().iter().map(Self::row).collect();
                v.groups = self
                    .crew
                    .groups()
                    .into_iter()
                    .map(|g| {
                        let (b, wb) = badge(g.approvals, g.unread);
                        Row {
                            id: g.id,
                            group: true,
                            name: g.title,
                            icons: g.icons.into_iter().take(3).collect(),
                            dot: if g.working { "live".into() } else { String::new() },
                            about: g.members,
                            last: g.last.as_ref().map_or_else(
                                || "No messages yet.".into(),
                                |p| {
                                    format!(
                                        "{}: {}",
                                        if p.from_you { "You" } else { p.from.as_str() },
                                        one_line(&plain(&p.text), 140)
                                    )
                                },
                            ),
                            ago: g.last.map_or(g.ago, |p| p.ago),
                            badge: b,
                            badge_warn: wb,
                            ..Row::default()
                        }
                    })
                    .collect();
                v.breathing = v.bots.iter().chain(&v.groups).any(|r| r.dot == "live");
            }
            Place::Thread(t) => {
                v.conversation = self.conversation(t);
                (v.conversation.question, v.conversation.asked) = self.asked_here();
                v.breathing = v.conversation.dot == "live";
                v.members = others(self.crew.as_ref());
            }
            Place::Info(b) => {
                v.details = self.crew.details(b);
                v.breathing = v
                    .details
                    .as_ref()
                    .is_some_and(|d| d.bot.status.dot == "live" || d.missions.iter().any(|m| m.dot == "live"));
                v.about = v.details.as_ref().map(|d| d.bot.name.clone()).unwrap_or_default();
                v.trigger_kind.clone_from(&self.trigger_kind);
                v.trigger_fields = TRIGGERS
                    .iter()
                    .find(|(k, _, _)| *k == self.trigger_kind)
                    .map(|(_, _, f)| f.iter().map(|s| (*s).to_string()).collect())
                    .unwrap_or_default();
                v.trigger_source.clone_from(&self.trigger_source);
            }
            Place::NewBot(editing) => {
                v.editing = editing.clone().unwrap_or_default();
                if editing.is_none() {
                    v.templates = self
                        .crew
                        .templates()
                        .into_iter()
                        .map(|t| {
                            let on = t.id == self.draft.template;
                            (t, on)
                        })
                        .collect();
                }
                let (p, h) = self.crew.choices(&self.draft.budget, &self.draft.home);
                v.presets = p;
                v.homes = h;
                v.draft.clone_from(&self.draft);
            }
            Place::NewGroup => v.members = others(self.crew.as_ref()),
            Place::Mission(m) => {
                v.mission = self.crew.mission(m);
                v.breathing =
                    v.mission.as_ref().is_some_and(|m| m.tone == "accent" || m.agents.iter().any(|a| a.dot == "live"));
            }
        }
        // what can be allowed from here: nothing the page wasn't given
        let cards = v.conversation.messages.iter().filter(|m| m.approval && m.open).map(|m| m.approval_id.clone());
        let page =
            v.mission.iter().filter_map(|m| m.approval.as_ref()).filter(|(_, a)| a.open).map(|(_, a)| a.id.clone());
        self.shown.replace(cards.chain(page).collect());
        v
    }

    /// New Bot's access rows (the draft's).
    #[must_use]
    pub fn draft_access(&self) -> Vec<Access> {
        self.draft.access.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::super::mock::MockCrew;
    use super::*;

    fn model() -> (Arc<MockCrew>, BotsModel) {
        let c = Arc::new(MockCrew::demo());
        let m = BotsModel::new(c.clone());
        (c, m)
    }

    #[test]
    fn while_locked_nothing_is_granted_or_lost_and_no_and_stop_still_work() {
        let c = Arc::new(MockCrew::demo());
        let mut m = BotsModel::new(crate::gate::Gate::fixed(true).wrap(c.clone() as Arc<dyn Crew>));
        let i = Input::default();
        m.open_row("inbox", false, &i);
        let _ = m.view();
        assert_eq!(m.approve("m-mail", "a-1", true, ""), Effect::default(), "quiet");
        assert!(m.view().conversation.messages.iter().any(|x| x.open), "the card still waits for you");
        m.open_info("research", &i);
        let before = m.view().details;
        for (key, arg) in [("budget", "Generous"), ("toggle-trigger", "tr-2"), ("duplicate", "")] {
            assert_eq!(m.info_key(key, arg, &i), Effect::default(), "{key}");
        }
        assert_eq!(m.set_access("trading", "write"), Effect::default());
        assert_eq!(m.view().details, before, "the page shows what is true, not what was clicked");
        m.info_key("give-more", "", &i);
        assert_eq!(m.yes(&i), Effect::default());
        assert_eq!(m.view().sheet, Sheet::GiveMore, "the sheet stays for you");
        m.dismiss();
        m.new_bot(None, &i);
        assert_eq!(m.save_bot(&Input { name: "Sneaky".into(), ..Input::default() }), Effect::default());
        assert_eq!(m.view().place, "newbot", "your form is kept");
        m.open_row("planner", false, &i);
        assert_eq!(m.send("", &typed("yes, do it")), Effect::default(), "what you typed stays in the box");
        assert!(c.calls().is_empty(), "{:?}", c.calls());
        // no and stop always work; so does turning a trigger off
        m.open_info("research", &i);
        m.info_key("toggle-trigger", "tr-1", &i);
        assert!(!m.view().details.unwrap_or_default().triggers[0].enabled);
        m.open_row("research", false, &i);
        m.stop_here();
        m.open_row("inbox", false, &i);
        m.approve("m-mail", "a-1", false, "");
        assert_eq!(c.calls(), vec!["stop m-research", "approve m-mail false "]);
    }

    #[test]
    fn a_click_answers_only_the_request_the_card_showed() {
        let (c, mut m) = model();
        m.open_row("inbox", false, &Input::default());
        let _ = m.view();
        // the bot moved on before the card was redrawn: the click on the old card answers nothing
        c.ask_instead("m-mail", "a-2", "Delete 40 emails");
        m.approve("m-mail", "a-1", true, "");
        // and the new request can't be answered before it has been shown
        m.approve("m-mail", "a-2", true, "");
        assert!(c.calls().is_empty(), "{:?}", c.calls());
    }

    fn typed(composer: &str) -> Input {
        Input { composer: composer.into(), ..Input::default() }
    }

    #[test]
    fn the_list_puts_atlas_first_with_last_lines_and_badges() {
        let (_, m) = model();
        let v = m.view();
        assert_eq!(v.place, "home");
        assert!(v.bots[0].orb, "Atlas leads, with the orb");
        assert_eq!(v.bots[0].last, "No messages yet. Say what you need.");
        let r = &v.bots[1];
        assert_eq!(
            (r.name.as_str(), r.status.as_str(), r.tone.as_str(), r.dot.as_str()),
            ("Research Bot", "Working", "accent", "live")
        );
        assert!(r.last.starts_with("Meta still dominates."), "{}", r.last);
        assert_eq!((r.badge.as_str(), r.badge_warn), ("1", false));
        let i = &v.bots[2];
        assert_eq!((i.badge.as_str(), i.badge_warn), ("1", true), "an approval wins over unread, in warm");
        assert_eq!(v.groups[0].about, "Research Bot, Planner Bot + Atlas");
        assert_eq!(
            v.groups[0].last,
            "Planner Bot: Here's a first schedule: Monday prep, Wednesday launch, Friday follow-up."
        );
        assert!(v.breathing, "a working bot breathes");
    }

    #[test]
    fn badges_and_one_line_previews() {
        assert_eq!(badge(0, 0), (String::new(), false));
        assert_eq!(badge(0, 7), ("7".into(), false));
        assert_eq!(badge(0, 120), ("99+".into(), false));
        assert_eq!(badge(2, 120), ("2".into(), true));
        assert_eq!(one_line("a\n\n b   c", 140), "a b c");
        assert_eq!(one_line(&"x".repeat(200), 140).len(), 140);
    }

    #[test]
    fn a_conversation_keeps_your_draft_when_you_leave_and_come_back() {
        let (c, mut m) = model();
        let fx = m.open_row("research", false, &Input::default());
        assert_eq!(fx.composer.as_deref(), Some(""));
        assert!(fx.to_latest);
        let v = m.view();
        assert_eq!(v.conversation.title, "Research Bot");
        assert_eq!(v.conversation.line, "Working · Comparing headsets");
        assert!(v.conversation.busy && v.conversation.show_fresh);
        assert_eq!(v.conversation.messages[2].label, "asks you");
        assert!(v.conversation.messages[1].note);
        // leave with a half-written message, come back to it
        m.back(&typed("half a thought"));
        assert_eq!(m.view().place, "home");
        let fx = m.open_row("research", false, &Input::default());
        assert_eq!(fx.composer.as_deref(), Some("half a thought"));
        // opening it marked it read
        assert_eq!(c.roster()[1].unread, 0);
    }

    #[test]
    fn sending_posts_and_redirects_unless_you_tick_separate_task() {
        let (c, mut m) = model();
        m.open_row("research", false, &Input::default());
        assert_eq!(m.send("", &typed("   ")), Effect::default(), "nothing to send");
        let fx = m.send("", &Input { composer: "Add PS VR2".into(), fresh: false, ..Input::default() });
        assert_eq!(fx.composer.as_deref(), Some(""));
        m.send("", &Input { composer: "And a new task".into(), fresh: true, ..Input::default() });
        assert_eq!(c.calls(), vec!["post t-research fresh=false", "post t-research fresh=true"]);
        // an idle bot's message is never "fresh": there's nothing to redirect
        m.back(&Input::default());
        m.open_row("planner", false, &Input::default());
        m.send("", &Input { composer: "Plan my week".into(), fresh: true, ..Input::default() });
        assert_eq!(c.calls().last().map(String::as_str), Some("post t-planner fresh=false"));
    }

    /// R25-R4: an answer goes to the question it was typed for, never to the next one.
    #[test]
    fn an_answer_names_its_question_and_follows_no_other() {
        let (c, mut m) = model();
        let i = Input::default();
        let yes = |a: &str| Input { answer: a.into(), composer: a.into(), ..Input::default() };
        c.ask_question("m-research", "q-1", "Include the Vision Pro?");
        m.open_mission("m-research", &i);
        m.typing("yes");
        // it asks something else before he sends
        c.ask_question("m-research", "q-2", "Buy one to test?");
        let fx = m.answer("q-1", &yes("yes"));
        assert!(fx.toast.is_some_and(|t| t.contains("changed")) && !fx.clear, "what he typed stays");
        assert!(c.calls().is_empty(), "{:?}", c.calls());
        // the page shows the new question, he reads it and sends
        assert!(m.answer("q-2", &yes("yes")).clear);
        assert_eq!(c.calls(), ["answer m-research q-2"]);
        // the same in its conversation: words begun before the question came aren't an answer to it
        m.open_row("research", false, &i);
        m.typing("yes");
        c.ask_question("m-research", "q-3", "Delete the old notes?");
        assert_eq!(m.view().conversation.question, "q-3");
        assert!(m.send("q-3", &yes("yes")).composer.is_none());
        assert_eq!(c.calls().len(), 1);
        assert!(m.send("q-3", &yes("yes")).composer.is_some());
        assert_eq!(c.calls()[1], "post t-research fresh=false answers q-3");
        // a draft kept from before is no answer either
        m.typing("ok");
        m.back(&yes("ok"));
        c.ask_question("m-research", "q-4", "Send it?");
        m.open_row("research", false, &i);
        assert!(m.send("q-4", &yes("ok")).composer.is_none());
    }

    /// R25-R4: Carry On is about the step he was told of.
    #[test]
    fn carry_on_names_the_step() {
        let (c, mut m) = model();
        c.unsure("m-mail", "s-1", "Paying the bill");
        m.open_mission("m-mail", &Input::default());
        c.unsure("m-mail", "s-2", "Sending it again");
        m.carry_on("s-1");
        assert_eq!(m.view().mission.unwrap_or_default().review_id, "s-2", "not the step he saw");
        m.carry_on("s-2");
        assert!(m.view().mission.unwrap_or_default().review.is_empty());
    }

    #[test]
    fn approvals_only_answer_an_open_card_and_never_widen_a_denial() {
        let (c, mut m) = model();
        m.open_row("inbox", false, &Input::default());
        let card = m.view().conversation.messages.into_iter().find(|x| x.approval).unwrap_or_default();
        assert!(card.open);
        assert_eq!(
            card.wider.iter().map(|w| w.label.as_str()).collect::<Vec<_>>(),
            ["For Today", "For This Bot", "Whole Plan"]
        );
        // a scope the card doesn't offer is refused
        m.approve("m-mail", "a-1", true, "forever");
        assert!(c.calls().is_empty(), "{:?}", c.calls());
        m.approve("m-mail", "a-1", false, "today");
        assert_eq!(c.calls(), vec!["approve m-mail false "]);
        // answered: the card is closed and says so; a second click does nothing
        let card = m.view().conversation.messages.into_iter().find(|x| x.approval).unwrap_or_default();
        assert!(!card.open);
        assert_eq!(card.answered, "You denied it.");
        m.approve("m-mail", "a-1", true, "");
        assert_eq!(c.calls().len(), 1);
    }

    #[test]
    fn stop_and_work_act_on_the_conversations_mission() {
        let (c, mut m) = model();
        m.open_row("research", false, &Input::default());
        assert_eq!(m.stop_here().toast.as_deref(), Some("Stopped."));
        assert_eq!(c.calls(), vec!["stop m-research"]);
        m.back(&Input::default());
        m.open_row("research", false, &Input::default());
        assert!(!m.view().conversation.busy, "Stop and Work go once it's stopped");
        m.work_here(&Input::default());
        assert_eq!(m.view().place, "thread", "a stopped mission has no Work page to open from the header");
    }

    #[test]
    fn back_goes_where_the_pc_app_goes() {
        let (_, mut m) = model();
        let i = Input::default();
        m.open_row("research", false, &i);
        m.info_here(&i);
        assert_eq!(m.place(), &Place::Info("research".into()));
        m.back(&i);
        assert_eq!(m.place(), &Place::Thread("t-research".into()), "Details → its conversation");
        m.work_here(&i);
        assert_eq!(m.place(), &Place::Mission("m-research".into()));
        m.back(&i);
        assert_eq!(m.place(), &Place::Thread("t-research".into()), "a mission → its bot's conversation");
        m.open_info("research", &i);
        m.info_key("edit", "", &i);
        assert_eq!(m.place(), &Place::NewBot(Some("research".into())));
        m.back(&i);
        assert_eq!(m.place(), &Place::Info("research".into()), "Edit Job → Details");
    }

    #[test]
    fn group_chats_start_with_bots_and_their_settings_ask_before_deleting() {
        let (c, mut m) = model();
        let i = Input::default();
        m.new_group(&i);
        assert!(m.view().members.iter().all(|x| !x.on));
        assert_eq!(m.start_group(&i).toast.as_deref(), Some("Pick at least one bot."));
        for b in ["research", "planner", "research"] {
            m.pick(b);
        }
        assert_eq!(m.view().members.iter().filter(|x| x.on).count(), 1, "a second tap takes it out again");
        m.start_group(&Input { title: "Trip".into(), ..Input::default() });
        let v = m.view();
        assert_eq!(v.place, "thread");
        assert_eq!(v.conversation.title, "Trip");
        assert_eq!(v.conversation.mentions, vec!["Planner Bot".to_string(), "Atlas".into()]);
        assert!(v.conversation.empty.contains("@Planner Bot"));
        // settings → delete asks → yes deletes and goes home
        m.group_settings();
        assert_eq!(m.view().sheet, Sheet::Group);
        m.ask_delete_group();
        assert_eq!(m.view().sheet, Sheet::DeleteGroup);
        m.yes(&i);
        assert_eq!(m.view().place, "home");
        assert!(c.calls().iter().any(|x| x.starts_with("delete_group")));
    }

    #[test]
    fn mentions_append_to_what_you_write() {
        let (_, m) = model();
        assert_eq!(m.mention("Atlas", &typed("")).composer.as_deref(), Some("@Atlas "));
        assert_eq!(m.mention("Atlas", &typed("hey  ")).composer.as_deref(), Some("hey @Atlas "));
    }

    #[test]
    fn new_bot_from_a_template_then_your_own_words() {
        let (_, mut m) = model();
        let i = Input::default();
        m.new_bot(None, &i);
        let v = m.view();
        assert_eq!(v.templates.len(), 4);
        assert!(v.templates.iter().all(|(_, on)| !on));
        let fx = m.template("trader");
        assert_eq!(fx.form.as_ref().map(|f| f.1.as_str()), Some("Trader"));
        let v = m.view();
        assert!(v.templates.iter().any(|(t, on)| *on && t.id == "trader"));
        assert_eq!(v.draft.asks, vec!["Every LIVE trade".to_string(), "Changing a limit".into()]);
        assert_eq!(
            v.draft.access.iter().find(|a| a.cap == "trading").map(|a| a.level.as_str()),
            Some("read"),
            "money starts look-only"
        );
        m.draft_choice("budget", "Light", "");
        m.draft_choice("home", "pc", "");
        m.draft_choice("access", "trading", "off");
        assert!(m.view().presets.iter().any(|p| p.on && p.id == "Light"));
        assert_eq!(m.save_bot(&Input::default()).toast.as_deref(), Some("Give it a name."));
        let fx = m.save_bot(&Input { name: "My Trader".into(), ..Input::default() });
        assert_eq!(fx.toast.as_deref(), Some("My Trader is ready. Tell it what you need."));
        assert_eq!(m.view().place, "thread");
        assert_eq!(m.view().conversation.title, "My Trader");
    }

    #[test]
    fn details_triggers_budget_and_delete() {
        let (c, mut m) = model();
        let i = Input::default();
        m.open_info("research", &i);
        let d = m.view().details.unwrap_or_default();
        assert_eq!(d.triggers.len(), 2);
        assert_eq!(d.live.map(|l| l.0), Some("m-research".into()));
        m.info_key("toggle-trigger", "tr-2", &i);
        assert!(m.view().details.unwrap_or_default().triggers[1].enabled);
        m.info_key("add-trigger", "", &i);
        assert_eq!(m.view().sheet, Sheet::Trigger);
        assert_eq!(m.view().trigger_fields.len(), 1);
        m.yes(&Input { fields: vec!["sometime soon".into()], ..Input::default() });
        assert!(m.view().status.starts_with("I couldn’t read that schedule"), "{}", m.view().status);
        m.trigger_choice("kind", "price");
        assert_eq!(m.view().trigger_fields.len(), 4);
        assert!(m.view().status.is_empty());
        let fx = m.yes(&Input { fields: vec!["btcusdt".into()], goal: "tell me".into(), ..Input::default() });
        assert_eq!(fx.toast.as_deref(), Some("Added: When BTCUSDT moves"));
        assert_eq!(m.view().details.unwrap_or_default().triggers.len(), 3);
        m.info_key("give-more", "", &i);
        assert_eq!(m.view().sheet, Sheet::GiveMore);
        assert!(m.yes(&i).toast.is_some());
        m.info_key("delete", "", &i);
        assert_eq!(m.view().sheet, Sheet::DeleteBot);
        m.dismiss();
        assert!(c.calls().iter().all(|x| !x.starts_with("delete_bot")), "dismissing deletes nothing");
        m.info_key("delete", "", &i);
        m.yes(&i);
        assert_eq!(m.view().place, "home");
        assert!(c.roster().iter().all(|e| e.bot.id != "research"));
    }

    #[test]
    fn a_missions_work_page_answers_and_controls_it() {
        let (c, mut m) = model();
        let i = Input::default();
        m.open_mission("m-mail", &i);
        let v = m.view();
        let mi = v.mission.unwrap_or_default();
        assert_eq!(mi.now, "Needs your OK");
        assert!(mi.approval.as_ref().is_some_and(|a| a.1.open));
        assert!(!v.breathing);
        m.approve("m-mail", "a-1", true, "today");
        assert_eq!(c.calls(), vec!["approve m-mail true today"]);
        m.mission_key("pause", &i);
        assert!(m.view().mission.unwrap_or_default().paused);
        m.mission_key("resume", &i);
        assert!(m.view().breathing);
        m.open_mission("nope", &i);
        assert_eq!(m.place(), &Place::Mission("m-mail".into()), "an unknown mission doesn't move you");
    }
}
