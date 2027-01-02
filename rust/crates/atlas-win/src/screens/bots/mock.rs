//! # A stand-in team
//!
//! Atlas and four bots, one working on a mission, one waiting for your OK, a group chat, triggers, skills and a
//! budget, as the screenshots show. It runs no model and sends nothing: approving, answering or posting changes
//! only what the stand-in shows. The rules it applies (a name is needed, a schedule must be readable, money never
//! gets a wider OK) are stand-ins for `atlas-agents`'.

use std::sync::Mutex;

use super::crew::{
    Access, Approval, Bot, Busy, Choice, Crew, Details, Draft, Entry, Group, Kind, Message, Mission, MissionRow,
    Preview, Status, Template, Thread, Trigger, TriggerDraft, Usage,
};
use super::guard::Refusal;

const CAPS: [(&str, &str); 12] = [
    ("web", "Search and read the web"),
    ("browser", "Use its browser"),
    ("accounts", "Sign in with your saved logins"),
    ("files", "Files and documents"),
    ("device", "Use this device (apps, screen, commands)"),
    ("log", "Your Log, reminders and memory"),
    ("email", "Your email"),
    ("trading", "Trading"),
    ("projects", "Projects on the laptop"),
    ("phone", "Calendar, contacts, location, alarms"),
    ("link", "Send work to your other device"),
    ("connections", "Your connections (MCP, APIs)"),
];

const PRESETS: [(&str, &str); 3] = [
    ("Light", "Light · 30 min, 80 calls"),
    ("Moderate", "Moderate · 2 h, 300 calls"),
    ("Generous", "Generous · 8 h, 1200 calls"),
];
const HOMES: [(&str, &str); 3] = [("any", "Wherever it’s started"), ("phone", "Phone"), ("pc", "This PC")];

/// Everything starts "write" except trading, which starts look-only (crew.js `defaultAccess`).
fn default_access() -> Vec<Access> {
    CAPS.iter()
        .map(|(c, l)| Access {
            cap: (*c).into(),
            label: (*l).into(),
            level: if *c == "trading" { "read" } else { "write" }.into(),
        })
        .collect()
}

#[derive(Clone)]
struct B {
    bot: Bot,
    instructions: String,
    paused: bool,
    home: String,
    budget: String,
    access: Vec<Access>,
    notes: Vec<String>,
    triggers: Vec<Trigger>,
    thread: String,
    extra_today: bool,
}

#[derive(Clone)]
struct T {
    id: String,
    title: String,
    members: Vec<String>,
    messages: Vec<Message>,
    unread: u32,
}

#[derive(Default)]
struct State {
    bots: Vec<B>,
    threads: Vec<T>,
    missions: Vec<Mission>,
    next: u32,
    calls: Vec<String>,
}

/// The stand-in.
#[derive(Default)]
pub struct MockCrew {
    s: Mutex<State>,
}

fn status(label: &str, tone: &str, dot: &str) -> Status {
    Status { label: label.into(), tone: tone.into(), dot: dot.into() }
}

fn bot(id: &str, name: &str, icon: &str, role: &str) -> B {
    B {
        bot: Bot {
            id: id.into(),
            name: name.into(),
            icon: icon.into(),
            role: role.into(),
            chief: id == "atlas",
            built_in: id == "atlas",
            status: status("Idle", "", "idle"),
        },
        instructions: String::new(),
        paused: false,
        home: "any".into(),
        budget: "Moderate".into(),
        access: default_access(),
        notes: vec![],
        triggers: vec![],
        thread: format!("t-{id}"),
        extra_today: false,
    }
}

fn msg(you: bool, b: &Bot, kind: Kind, text: &str, ago: &str) -> Message {
    Message {
        you,
        kind,
        name: if you { String::new() } else { b.name.clone() },
        icon: b.icon.clone(),
        orb: b.chief && !you,
        text: text.into(),
        ago: ago.into(),
        ..Message::default()
    }
}

impl MockCrew {
    /// The demo team.
    #[must_use]
    pub fn demo() -> Self {
        let mut atlas =
            bot("atlas", "Atlas", "", "Your chief of staff: takes on anything, hands parts to the right bot");
        atlas.bot.built_in = true;
        let mut research = bot("research", "Research Bot", "R", "Finds things out and backs them with sources");
        research.bot.status = status("Working", "accent", "live");
        research.instructions = "Find out what I ask about. Read several good sources, compare them, and say where they disagree. Always link the sources.".into();
        research.notes = vec![
            "Prefers short summaries with a table when comparing products.".into(),
            "Trusts uploadvr.com and roadtovr.com for VR news.".into(),
        ];
        research.triggers = vec![
            Trigger {
                id: "tr-1".into(),
                summary: "Every Monday at 9am".into(),
                then: "Then: the week's VR news, in five lines".into(),
                more: " · next Mon 09:00".into(),
                problem: String::new(),
                enabled: true,
            },
            Trigger {
                id: "tr-2".into(),
                summary: "When an email from the VR newsletter arrives".into(),
                then: "Then: does its job".into(),
                more: String::new(),
                problem: String::new(),
                enabled: false,
            },
        ];
        let mut inbox = bot("inbox", "Inbox Bot", "I", "Reads your email, drafts replies, never sends without you");
        inbox.bot.status = status("Waiting on you", "warn", "warn");
        let planner = bot("planner", "Planner Bot", "P", "Turns goals into schedules and step-by-step plans");
        let mut dev = bot("developer", "Developer Bot", "D", "Programming, debugging and technical work");
        dev.paused = true;
        dev.bot.status = status("Paused", "", "off");

        let (chief, res, inb) = (atlas.bot.clone(), research.bot.clone(), inbox.bot.clone());
        let mut question = msg(
            false,
            &res,
            Kind::Question,
            "Do you want Apple's Vision Pro in the comparison, or only headsets under $600?",
            "4m",
        );
        question.mission = "m-research".into();
        let mut rep = msg(
            false,
            &res,
            Kind::Report,
            "**Meta still dominates.** The Quest 3S at $299 is the cheapest way in, and the Quest line has sold about 20 million. I'm now comparing headsets.",
            "2m",
        );
        rep.mission = "m-research".into();
        rep.see_work = true;
        let mut ask = msg(false, &inb, Kind::Approval, "Send the reply to Ada about Thursday’s meeting", "1m");
        ask.mission = "m-mail".into();
        ask.approval = Some(Approval {
            id: "a-1".into(),
            open: true,
            answered: String::new(),
            wider: vec![
                ("today".into(), "For Today".into()),
                ("bot".into(), "For This Bot".into()),
                ("plan".into(), "Whole Plan".into()),
            ],
        });
        let threads = vec![
            T {
                id: "t-atlas".into(),
                title: String::new(),
                members: vec!["atlas".into()],
                messages: vec![],
                unread: 0,
            },
            T {
                id: "t-research".into(),
                title: String::new(),
                members: vec!["research".into()],
                messages: vec![
                    msg(true, &res, Kind::Text, "What's the state of VR right now? Compare the main headsets.", "6m"),
                    Message {
                        kind: Kind::Note,
                        text: "Research Bot started: Research the state of VR in 2026".into(),
                        ..Message::default()
                    },
                    question,
                    msg(true, &res, Kind::Text, "Include it, but say it's the premium outlier.", "3m"),
                    rep,
                ],
                unread: 1,
            },
            T {
                id: "t-inbox".into(),
                title: String::new(),
                members: vec!["inbox".into()],
                messages: vec![
                    msg(true, &inb, Kind::Text, "Check my inbox and draft replies.", "9m"),
                    msg(
                        false,
                        &inb,
                        Kind::Text,
                        "Three new emails need an answer. I drafted replies; one is ready to send.",
                        "2m",
                    ),
                    ask,
                ],
                unread: 0,
            },
            T {
                id: "t-launch".into(),
                title: "Launch week".into(),
                members: vec!["research".into(), "planner".into()],
                messages: vec![
                    msg(true, &chief, Kind::Text, "@Planner Bot draft the launch week schedule", "1h"),
                    msg(
                        false,
                        &planner.bot,
                        Kind::Text,
                        "Here's a first schedule: Monday prep, Wednesday launch, Friday follow-up.",
                        "58m",
                    ),
                ],
                unread: 2,
            },
        ];
        let missions = vec![
            Mission {
                id: "m-research".into(),
                bot: "research".into(),
                goal: "Research the state of VR in 2026".into(),
                details: "Compare the main headsets; Vision Pro as the premium outlier.".into(),
                now: "Working: Comparing headsets".into(),
                tone: "accent".into(),
                stats: "14 steps · 3 min · Gemini".into(),
                can_pause: true,
                checker: Some(("Checking its work…".into(), "accent".into(), vec![])),
                agents: vec![MissionRow {
                    id: "m-research-a".into(),
                    who: "Researcher".into(),
                    goal: "Sales numbers for 2025".into(),
                    line: "Done · 6 calls".into(),
                    tone: "ok".into(),
                    dot: "ok".into(),
                    ago: "1m".into(),
                    depth: 0,
                }],
                plan: vec![
                    ("Search news".into(), true),
                    ("Read reviews".into(), true),
                    ("Sales numbers".into(), true),
                    ("Compare headsets".into(), false),
                    ("Write it up".into(), false),
                ],
                steps: vec![
                    "Searched the web: Quest 3S sales 2026".into(),
                    "Read uploadvr.com: Quest sales estimates".into(),
                    "Read theverge.com: Vision Pro, a year on".into(),
                ],
                earlier: 11,
                cost: "Cost: 31 AI calls · 52k tokens in / 6k tokens out (with its agents) · 3 min".into(),
                ..Mission::default()
            },
            Mission {
                id: "m-mail".into(),
                bot: "inbox".into(),
                goal: "Check my inbox and draft replies".into(),
                now: "Needs your OK".into(),
                tone: "warn".into(),
                stats: "9 steps · 1 min · Gemini".into(),
                approval: Some((
                    "Send the reply to Ada about Thursday’s meeting".into(),
                    Approval {
                        id: "a-1".into(),
                        open: true,
                        answered: String::new(),
                        wider: vec![("today".into(), "For Today".into()), ("bot".into(), "For This Bot".into())],
                    },
                )),
                can_pause: true,
                plan: vec![("Read new mail".into(), true), ("Draft replies".into(), true), ("Send".into(), false)],
                steps: vec!["Read 3 new emails".into(), "Drafted 3 replies".into()],
                ..Mission::default()
            },
        ];
        let m = Self::default();
        if let Ok(mut s) = m.s.lock() {
            s.bots = vec![atlas, research, inbox, planner, dev];
            s.threads = threads;
            s.missions = missions;
        }
        m
    }

    /// What the page asked for, in words.
    #[must_use]
    pub fn calls(&self) -> Vec<String> {
        self.s.lock().map(|s| s.calls.clone()).unwrap_or_default()
    }

    /// The bot moves on to another request (for tests: the card on screen is now out of date).
    pub fn ask_instead(&self, mission: &str, id: &str, what: &str) {
        self.with(|s| {
            for m in s.missions.iter_mut().filter(|m| m.id == mission) {
                m.approval = Some((what.into(), Approval { id: id.into(), open: true, ..Approval::default() }));
            }
        });
    }

    /// The mission asks this now, on its page and in its bot's conversation (for tests).
    pub fn ask_question(&self, mission: &str, id: &str, what: &str) {
        self.with(|s| {
            let mut bot = String::new();
            for m in s.missions.iter_mut().filter(|m| m.id == mission) {
                (m.question, m.question_id) = (what.into(), id.into());
                bot.clone_from(&m.bot);
            }
            let thread = s.bot(&bot).map(|b| b.thread.clone()).unwrap_or_default();
            if let Some(t) = s.threads.iter_mut().find(|t| t.id == thread) {
                for m in &mut t.messages {
                    m.awaiting = false;
                }
                t.messages.push(Message {
                    kind: Kind::Question,
                    text: what.into(),
                    mission: mission.into(),
                    question: id.into(),
                    awaiting: true,
                    ..Message::default()
                });
            }
        });
    }

    /// Planner Bot is on a mission and waits for an answer in words.
    pub fn planner_asks(&self) {
        self.with(|s| {
            s.missions.push(Mission {
                id: "m-launch".into(),
                bot: "planner".into(),
                goal: "Plan the launch week".into(),
                now: "Needs your answer".into(),
                tone: "warn".into(),
                stats: "4 steps · 1 min · Gemini".into(),
                can_pause: true,
                ..Mission::default()
            });
            let you = Message { you: true, text: "Plan the launch week.".into(), ago: "3m".into(), ..Message::default() };
            s.threads.push(T {
                id: "t-planner".into(),
                title: String::new(),
                members: vec!["planner".into()],
                messages: vec![you],
                unread: 1,
            });
        });
        self.ask_question("m-launch", "q-launch-day", "Which day should the launch be, and why that one?");
    }

    /// Atlas was closed while the mission was doing this (for tests).
    pub fn unsure(&self, mission: &str, step: &str, what: &str) {
        self.with(|s| {
            for m in s.missions.iter_mut().filter(|m| m.id == mission) {
                (m.review, m.review_id) = (what.into(), step.into());
            }
        });
    }

    /// The mission pauses by itself, or goes on (for tests).
    pub fn set_mission_paused(&self, mission: &str, paused: bool) {
        self.with(|s| {
            for m in s.missions.iter_mut().filter(|m| m.id == mission) {
                m.paused = paused;
            }
        });
    }

    fn with<R: Default>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        self.s.lock().map(|mut s| f(&mut s)).unwrap_or_default()
    }
}

fn preview(t: &T) -> Option<Preview> {
    t.messages.iter().rev().find(|m| m.kind != Kind::Note).map(|m| Preview {
        from_you: m.you,
        from: m.name.clone(),
        text: m.text.clone(),
        ago: m.ago.clone(),
    })
}

fn approvals(t: &T) -> u32 {
    let n = t.messages.iter().filter(|m| m.approval.as_ref().is_some_and(|a| a.open)).count();
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl State {
    fn bot(&self, id: &str) -> Option<&B> {
        self.bots.iter().find(|b| b.bot.id == id)
    }

    fn bot_mut(&mut self, id: &str) -> Option<&mut B> {
        self.bots.iter_mut().find(|b| b.bot.id == id)
    }

    fn busy(&self, bot: &str) -> Option<Busy> {
        self.missions
            .iter()
            .find(|m| m.bot == bot && !m.done && m.parent.is_empty())
            .map(|m| Busy { mission: m.id.clone(), current: m.now.strip_prefix("Working: ").unwrap_or("").to_string() })
    }

    fn answer_card(&mut self, mission: &str, words: &str) {
        for t in &mut self.threads {
            for m in t.messages.iter_mut().filter(|m| m.mission == mission) {
                if let Some(a) = m.approval.as_mut().filter(|a| a.open) {
                    a.open = false;
                    a.answered = words.into();
                }
            }
        }
    }
}

impl Crew for MockCrew {
    fn roster(&self) -> Vec<Entry> {
        self.with(|s| {
            s.bots
                .iter()
                .map(|b| {
                    let t = s.threads.iter().find(|t| t.id == b.thread);
                    Entry {
                        bot: b.bot.clone(),
                        last: t.and_then(preview),
                        approvals: t.map_or(0, approvals),
                        unread: t.map_or(0, |t| t.unread),
                    }
                })
                .collect()
        })
    }

    fn groups(&self) -> Vec<Group> {
        self.with(|s| {
            s.threads
                .iter()
                .filter(|t| !t.title.is_empty())
                .map(|t| {
                    let bots: Vec<&B> = t.members.iter().filter_map(|id| s.bot(id)).collect();
                    Group {
                        id: t.id.clone(),
                        title: t.title.clone(),
                        icons: bots.iter().map(|b| b.bot.icon.clone()).collect(),
                        members: format!(
                            "{} + Atlas",
                            bots.iter().map(|b| b.bot.name.as_str()).collect::<Vec<_>>().join(", ")
                        ),
                        working: bots.iter().any(|b| b.bot.status.dot == "live"),
                        last: preview(t),
                        ago: "1h".into(),
                        approvals: approvals(t),
                        unread: t.unread,
                    }
                })
                .collect()
        })
    }

    fn direct(&self, bot: &str) -> Option<String> {
        self.with(|s| s.bot(bot).map(|b| b.thread.clone()))
    }

    fn thread(&self, id: &str) -> Option<Thread> {
        self.with(|s| {
            let t = s.threads.iter().find(|t| t.id == id)?;
            let direct = t.title.is_empty();
            let members: Vec<Bot> = t.members.iter().filter_map(|m| s.bot(m)).map(|b| b.bot.clone()).collect();
            Some(Thread {
                id: t.id.clone(),
                direct,
                bot: if direct { members.first().cloned() } else { None },
                title: t.title.clone(),
                busy: if direct { members.first().and_then(|b| s.busy(&b.id)) } else { None },
                members,
                messages: t.messages.clone(),
            })
        })
    }

    fn seen(&self, thread: &str) {
        self.with(|s| {
            for t in s.threads.iter_mut().filter(|t| t.id == thread) {
                t.unread = 0;
            }
        });
    }

    fn post(&self, thread: &str, text: &str, fresh: bool, question: &str) -> Result<(), Refusal> {
        self.with(|s| {
            let waits = s
                .threads
                .iter()
                .find(|t| t.id == thread)
                .is_some_and(|t| t.messages.iter().any(|m| m.awaiting && m.question == question));
            let answers = if waits { format!(" answers {question}") } else { String::new() };
            s.calls.push(format!("post {thread} fresh={fresh}{answers}"));
            if let Some(t) = s.threads.iter_mut().find(|t| t.id == thread) {
                // answered: it doesn't ask that any more, here or on its page
                for m in t.messages.iter_mut().filter(|m| waits && m.question == question) {
                    m.awaiting = false;
                }
                t.messages.push(Message { you: true, text: text.into(), ago: "now".into(), ..Message::default() });
            }
            for m in s.missions.iter_mut().filter(|m| waits && m.question_id == question) {
                m.question.clear();
                m.now = "Working: Going on with your answer".into();
                m.tone = "accent".into();
            }
        });
        Ok(())
    }

    fn stop(&self, mission: &str) {
        self.with(|s| {
            s.calls.push(format!("stop {mission}"));
            for m in s.missions.iter_mut().filter(|m| m.id == mission) {
                m.done = true;
                m.can_pause = false;
                m.now = "Stopped".into();
                m.tone = String::new();
            }
        });
    }

    fn approve(&self, mission: &str, approval: &str, allow: bool, scope: &str) -> Result<(), Refusal> {
        self.with(|s| {
            let current = s.missions.iter().find(|m| m.id == mission).and_then(|m| m.approval.as_ref());
            if !current.is_some_and(|(_, a)| a.open && a.id == approval) {
                return;
            }
            s.calls.push(format!("approve {mission} {allow} {scope}"));
            let words = if allow { "You allowed it." } else { "You denied it." };
            s.answer_card(mission, words);
            for m in s.missions.iter_mut().filter(|m| m.id == mission) {
                if let Some((_, a)) = m.approval.as_mut() {
                    a.open = false;
                    a.answered = words.into();
                }
                m.now =
                    if allow { "Working: Sending the reply".into() } else { "Working: Carrying on without it".into() };
                m.tone = "accent".into();
            }
        });
        Ok(())
    }

    fn answer(&self, mission: &str, question: &str, text: &str) -> Result<(), Refusal> {
        self.with(|s| {
            if !s.missions.iter().any(|m| m.id == mission && !m.question.is_empty() && m.question_id == question) {
                return;
            }
            s.calls.push(format!("answer {mission} {question}"));
            let bot = s.missions.iter().find(|m| m.id == mission).map(|m| m.bot.clone()).unwrap_or_default();
            let thread = s.bot(&bot).map(|b| b.thread.clone()).unwrap_or_default();
            for m in s.missions.iter_mut().filter(|m| m.id == mission) {
                m.question.clear();
            }
            if let Some(t) = s.threads.iter_mut().find(|t| t.id == thread) {
                for m in t.messages.iter_mut().filter(|m| m.mission == mission) {
                    m.awaiting = false;
                }
                t.messages.push(Message { you: true, text: text.into(), ago: "now".into(), ..Message::default() });
            }
        });
        Ok(())
    }

    fn sum_up(&self, thread: &str) -> Result<(), Refusal> {
        self.with(|s| s.calls.push(format!("sum_up {thread}")));
        Ok(())
    }

    fn new_group(&self, title: &str, bots: &[String]) -> Result<String, Refusal> {
        if bots.is_empty() {
            return Err("Pick at least one bot.".into());
        }
        Ok(self.with(|s| {
            s.next += 1;
            let id = format!("t-group-{}", s.next);
            let title = if title.trim().is_empty() { "Group chat".to_string() } else { title.trim().to_string() };
            s.threads.push(T {
                id: id.clone(),
                title,
                members: bots.iter().take(6).cloned().collect(),
                messages: vec![],
                unread: 0,
            });
            id
        }))
    }

    fn edit_group(&self, thread: &str, title: &str, bots: &[String]) -> Result<(), Refusal> {
        self.with(|s| {
            if let Some(t) = s.threads.iter_mut().find(|t| t.id == thread) {
                if !title.trim().is_empty() {
                    t.title = title.trim().into();
                }
                t.members = bots.iter().take(6).cloned().collect();
            }
        });
        Ok(())
    }

    fn delete_group(&self, thread: &str) -> Result<(), Refusal> {
        self.with(|s| {
            s.calls.push(format!("delete_group {thread}"));
            s.threads.retain(|t| t.id != thread);
        });
        Ok(())
    }

    fn details(&self, bot: &str) -> Option<Details> {
        self.with(|s| {
            let b = s.bot(bot)?.clone();
            let live = s
                .busy(bot)
                .and_then(|x| s.missions.iter().find(|m| m.id == x.mission).map(|m| (m.id.clone(), m.goal.clone())));
            let (presets, homes) = choices(&b.budget, &b.home);
            let calls = if b.bot.id == "research" { 42 } else { 3 };
            let cap = if b.extra_today { 450 } else { 300 };
            Some(Details {
                live,
                awake: if b.triggers.iter().any(|t| t.enabled) {
                    "Wakes by itself on a schedule".into()
                } else {
                    String::new()
                },
                triggers: b.triggers.clone(),
                skills: vec![
                    ("Weekly VR digest".into(), "When asked for the week's VR news".into()),
                    ("Compare products".into(), "When comparing two or more products".into()),
                ],
                usage: Usage {
                    line: format!("{calls} of {cap} AI calls · {} of 120 minutes today", calls / 6),
                    pct: if b.bot.id == "research" { 0.14 } else { 0.01 },
                    ok: true,
                },
                presets: if b.bot.built_in { vec![] } else { presets },
                notes: b.notes.clone(),
                missions: s
                    .missions
                    .iter()
                    .filter(|m| m.bot == bot)
                    .map(|m| MissionRow {
                        id: m.id.clone(),
                        who: String::new(),
                        goal: m.goal.clone(),
                        line: m.now.clone(),
                        tone: m.tone.clone(),
                        dot: if m.tone == "accent" { "live".into() } else { m.tone.clone() },
                        ago: "2m".into(),
                        depth: 0,
                    })
                    .collect(),
                actions: if bot == "research" {
                    vec![
                        ("2m".into(), "Read theverge.com".into(), false),
                        ("3m".into(), "Searched the web: Quest 3S sales 2026".into(), false),
                    ]
                } else {
                    vec![]
                },
                instructions: b.instructions.clone(),
                access: if b.bot.built_in { vec![] } else { b.access.clone() },
                homes,
                paused: b.paused,
                bot: b.bot,
            })
        })
    }

    fn set_trigger(&self, bot: &str, trigger: &str, on: bool) -> Result<(), Refusal> {
        self.with(|s| {
            if let Some(b) = s.bot_mut(bot).filter(|b| !b.bot.built_in) {
                for t in b.triggers.iter_mut().filter(|t| t.id == trigger) {
                    t.enabled = on;
                }
            }
        });
        Ok(())
    }

    fn remove_trigger(&self, bot: &str, trigger: &str) {
        self.with(|s| {
            if let Some(b) = s.bot_mut(bot).filter(|b| !b.bot.built_in) {
                b.triggers.retain(|t| t.id != trigger);
            }
        });
    }

    fn add_trigger(&self, bot: &str, t: &TriggerDraft) -> Result<String, Refusal> {
        let first = t.fields.first().map(|f| f.trim().to_string()).unwrap_or_default();
        let summary = match t.kind.as_str() {
            "schedule" if !first.to_lowercase().starts_with("every") => {
                return Err("I couldn’t read that schedule. Try “every day at 7am”.".into());
            }
            "schedule" => first[..1].to_uppercase() + &first[1..],
            "price" if first.is_empty() => return Err("Which symbol?".into()),
            "price" => format!("When {} moves", first.to_uppercase()),
            "app" if first.is_empty() => return Err("Which app?".into()),
            "app" => format!("When you open {first}"),
            "email" => "When an email arrives".into(),
            "notification" => format!("When {} notifies you", if first.is_empty() { "an app" } else { &first }),
            "file" => "When a new file appears in Downloads".into(),
            _ => "Only when you start it".into(),
        };
        self.with(|s| {
            s.next += 1;
            let id = format!("tr-{}", s.next);
            if let Some(b) = s.bot_mut(bot) {
                let then = if t.goal.trim().is_empty() {
                    "Then: does its job".to_string()
                } else {
                    format!("Then: {}", t.goal.trim())
                };
                b.triggers.push(Trigger {
                    id,
                    summary: summary.clone(),
                    then,
                    more: String::new(),
                    problem: String::new(),
                    enabled: true,
                });
            }
        });
        Ok(summary)
    }

    fn give_more(&self, bot: &str) -> Result<String, Refusal> {
        self.with(|s| {
            if let Some(b) = s.bot_mut(bot) {
                b.extra_today = true;
            }
        });
        Ok("Another 150 AI calls and 60 minutes, for today only.".into())
    }

    fn set_budget(&self, bot: &str, preset: &str) -> Result<(), Refusal> {
        self.with(|s| {
            if let Some(b) = s.bot_mut(bot).filter(|b| !b.bot.built_in) {
                b.budget = preset.into();
            }
        });
        Ok(())
    }

    fn set_access(&self, bot: &str, cap: &str, level: &str) -> Result<(), Refusal> {
        self.with(|s| {
            if let Some(b) = s.bot_mut(bot).filter(|b| !b.bot.built_in) {
                for a in b.access.iter_mut().filter(|a| a.cap == cap) {
                    a.level = level.into();
                }
            }
        });
        Ok(())
    }

    fn set_home(&self, bot: &str, home: &str) -> Result<(), Refusal> {
        self.with(|s| {
            if let Some(b) = s.bot_mut(bot).filter(|b| !b.bot.built_in) {
                b.home = home.into();
            }
        });
        Ok(())
    }

    fn set_paused(&self, bot: &str, paused: bool) -> Result<(), Refusal> {
        self.with(|s| {
            if let Some(b) = s.bot_mut(bot).filter(|b| !b.bot.built_in) {
                b.paused = paused;
                b.bot.status = if paused { status("Paused", "", "off") } else { status("Idle", "", "idle") };
            }
        });
        Ok(())
    }

    fn duplicate(&self, bot: &str) -> Result<String, Refusal> {
        self.with(|s| {
            let mut copy = s.bot(bot).filter(|b| !b.bot.built_in)?.clone();
            s.next += 1;
            copy.bot.id = format!("{}-{}", copy.bot.id, s.next);
            copy.bot.name = format!("{} 2", copy.bot.name);
            copy.notes.clear();
            copy.thread = format!("t-{}", copy.bot.id);
            s.threads.push(T {
                id: copy.thread.clone(),
                title: String::new(),
                members: vec![copy.bot.id.clone()],
                messages: vec![],
                unread: 0,
            });
            let id = copy.bot.id.clone();
            s.bots.push(copy);
            Some(id)
        })
        .ok_or(Refusal::from("That bot can't be copied."))
    }

    fn delete_bot(&self, bot: &str) -> Result<(), Refusal> {
        self.with(|s| {
            s.calls.push(format!("delete_bot {bot}"));
            s.bots.retain(|b| b.bot.id != bot || b.bot.built_in);
        });
        Ok(())
    }

    fn templates(&self) -> Vec<Template> {
        [
            (
                "trader",
                "📈",
                "Trader",
                "Watches the markets you name and trades inside your limits (every LIVE trade asks you)",
            ),
            ("inbox", "✉️", "Inbox Checker", "Reads your inbox, flags what matters, drafts replies"),
            ("reels", "🎬", "Reel Poster", "Makes short videos from your clips and posts them when you say"),
            ("research", "🔎", "Researcher", "Finds things out and backs them with sources"),
        ]
        .into_iter()
        .map(|(id, icon, name, role)| Template {
            id: id.into(),
            icon: icon.into(),
            name: name.into(),
            role: role.into(),
        })
        .collect()
    }

    fn draft(&self, template: &str, editing: &str) -> Draft {
        if !editing.is_empty() {
            return self.with(|s| {
                s.bot(editing)
                    .map(|b| Draft {
                        icon: b.bot.icon.clone(),
                        name: b.bot.name.clone(),
                        role: b.bot.role.clone(),
                        instructions: b.instructions.clone(),
                        home: b.home.clone(),
                        budget: b.budget.clone(),
                        access: b.access.clone(),
                        ..Draft::default()
                    })
                    .unwrap_or_default()
            });
        }
        let base =
            Draft { home: "any".into(), budget: "Moderate".into(), access: default_access(), ..Draft::default() };
        match self.templates().into_iter().find(|t| t.id == template) {
            None => base,
            Some(t) => Draft {
                template: t.id.clone(),
                icon: t.icon,
                name: t.name,
                role: t.role,
                instructions: "Do this job carefully and report back in its conversation.".into(),
                asks: if t.id == "trader" {
                    vec!["Every LIVE trade".into(), "Changing a limit".into()]
                } else {
                    vec!["Anything it sends or posts".into()]
                },
                setup: if t.id == "trader" { vec!["A trading account (Me → Trading)".into()] } else { vec![] },
                ..base
            },
        }
    }

    fn choices(&self, budget: &str, home: &str) -> (Vec<Choice>, Vec<Choice>) {
        choices(budget, home)
    }

    fn save_bot(&self, editing: &str, d: &Draft) -> Result<String, Refusal> {
        if d.name.trim().is_empty() {
            return Err("Give it a name.".into());
        }
        Ok(self.with(|s| {
            s.calls.push(format!("save_bot {}", if editing.is_empty() { "new" } else { editing }));
            if let Some(b) = s.bot_mut(editing) {
                b.bot.name = d.name.trim().into();
                b.bot.icon = d.icon.trim().into();
                b.bot.role = d.role.trim().into();
                b.instructions = d.instructions.trim().into();
                b.home.clone_from(&d.home);
                b.budget.clone_from(&d.budget);
                b.access.clone_from(&d.access);
                return editing.to_string();
            }
            s.next += 1;
            let id = format!("bot-{}", s.next);
            let icon = if d.icon.trim().is_empty() {
                d.name.trim().chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()
            } else {
                d.icon.trim().to_string()
            };
            let mut b = bot(&id, d.name.trim(), &icon, d.role.trim());
            b.instructions = d.instructions.trim().into();
            b.home.clone_from(&d.home);
            b.budget.clone_from(&d.budget);
            b.access.clone_from(&d.access);
            s.threads.push(T {
                id: b.thread.clone(),
                title: String::new(),
                members: vec![id.clone()],
                messages: vec![],
                unread: 0,
            });
            s.bots.push(b);
            id
        }))
    }

    fn mission(&self, id: &str) -> Option<Mission> {
        self.with(|s| s.missions.iter().find(|m| m.id == id).cloned())
    }

    fn pause(&self, mission: &str) {
        self.with(|s| {
            for m in s.missions.iter_mut().filter(|m| m.id == mission) {
                m.paused = true;
                m.now = "Paused".into();
                m.tone = String::new();
            }
        });
    }

    fn resume(&self, mission: &str) -> Result<(), Refusal> {
        self.with(|s| {
            for m in s.missions.iter_mut().filter(|m| m.id == mission) {
                m.paused = false;
                m.now = "Working: Picking up where it left off".into();
                m.tone = "accent".into();
            }
        });
        Ok(())
    }

    fn carry_on(&self, mission: &str, step: &str) -> Result<(), Refusal> {
        self.with(|s| {
            for m in s.missions.iter_mut().filter(|m| m.id == mission && m.review_id == step) {
                m.review.clear();
            }
        });
        Ok(())
    }

    fn remove(&self, mission: &str) -> Result<(), Refusal> {
        self.with(|s| s.missions.retain(|m| m.id != mission || !m.done));
        Ok(())
    }
}

fn choices(budget: &str, home: &str) -> (Vec<Choice>, Vec<Choice>) {
    (
        PRESETS.iter().map(|(id, l)| Choice { id: (*id).into(), label: (*l).into(), on: *id == budget }).collect(),
        HOMES.iter().map(|(id, l)| Choice { id: (*id).into(), label: (*l).into(), on: *id == home }).collect(),
    )
}
