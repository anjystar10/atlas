//! # Stand-in services
//!
//! Phase 7 builds the shell, not the brain: these mocks answer every trait in [`crate::services`] with believable
//! data so each screen can be seen, clicked and screenshotted. Wave 2 replaces them, trait by trait, with the real
//! crates. Nothing here talks to the network, a model, the microphone or the phone.
//!
//! The mock reply says plainly that it's a stand-in, so a build with mocks can't be mistaken for the real Atlas.
//!
//! Simulated latency (a reply after ~0.7 s, a listen of ~2.4 s) runs on short-lived threads that sleep until a
//! deadline; nothing runs while you do nothing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::services::{
    Bot, Bots, Chat, Commands, Device, Event, Hub, Inbox, Job, Link, Log, LogEntry, Mail, Message, Position, Project,
    Projects, Services, TermKind, TermOut, Trade, Upcoming, Voice, Whose,
};

/// A bot job as the mock keeps it (the real one lives in `atlas-agents`).
#[derive(Clone, Debug)]
struct MockJob {
    id: String,
    bot: &'static str,
    who: &'static str,
    kind: &'static str,
    goal: String,
    step: String,
    plan_done: usize,
    plan_len: usize,
    sources: usize,
    started: Instant,
    /// The request waiting for an OK: its id, and what it asks for.
    approval: Option<String>,
    asks: &'static str,
    state: &'static str,
}

#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)]
struct State {
    messages: Vec<Message>,
    busy: bool,
    jobs: Vec<MockJob>,
    log: Vec<LogEntry>,
    muted: bool,
    speaking: bool,
    linked: bool,
    online: bool,
    brain: Option<String>,
}

/// What the mock world starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    /// A first start: no conversation, no jobs, no brain (what a fresh install shows).
    Fresh,
    /// The Electron HUD screenshot suite's data (desktop/test/hud.shots.js): two bot jobs, one waiting for an OK.
    Busy,
    /// `Busy` plus the conversation about VR that the suite shows under the core.
    Conversation,
}

/// Every service, backed by one shared in-memory state.
pub struct MockAtlas {
    // shared with the short-lived threads that finish a reply or a listen
    state: Arc<Mutex<State>>,
    hub: Hub,
    listening: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
}

impl MockAtlas {
    /// A mock world in the given scenario, sending its events through `hub`.
    #[must_use]
    pub fn new(scenario: Scenario, hub: Hub) -> Arc<Self> {
        let now = Instant::now();
        let ago = |s: u64| now.checked_sub(Duration::from_secs(s)).unwrap_or(now);
        let jobs = if scenario == Scenario::Fresh {
            Vec::new()
        } else {
            vec![
                MockJob {
                    id: "demo-mail".into(),
                    bot: "inbox",
                    who: "Inbox Bot",
                    kind: "INBOX",
                    goal: "Check my inbox and draft replies".into(),
                    step: "Wants to: Send the reply to Ada about Thursday’s meeting".into(),
                    plan_done: 2,
                    plan_len: 3,
                    sources: 0,
                    started: ago(102),
                    approval: Some("demo-mail-1".into()),
                    asks: "Send the reply to Ada about Thursday’s meeting",
                    state: "awaiting_approval",
                },
                MockJob {
                    id: "demo-research".into(),
                    bot: "research",
                    who: "Research Bot",
                    kind: "RESEARCH",
                    goal: "Research the state of VR in 2026".into(),
                    step: "Read uploadvr.com: Quest sales estimates".into(),
                    plan_done: 3,
                    plan_len: 5,
                    sources: 6,
                    started: ago(102),
                    approval: None,
                    asks: "",
                    state: "running",
                },
            ]
        };
        let messages = if scenario == Scenario::Conversation {
            vec![
                Message { user: true, text: "what is the state of VR right now".into(), source: String::new(), steps: vec![] },
                Message {
                    user: false,
                    text: "Meta still dominates: the Quest 3S at $299 is the cheapest way in, and the Quest line has sold \
                           about 20 million. Apple's Vision Pro is the premium outlier. I've put the details on the wall."
                        .into(),
                    source: "Gemini".into(),
                    steps: vec![
                        "Searched the web: state of VR 2026".into(),
                        "Read theverge.com".into(),
                        "Showed 9 panels".into(),
                    ],
                },
            ]
        } else {
            Vec::new()
        };
        let log = if scenario == Scenario::Fresh {
            Vec::new()
        } else {
            vec![
                LogEntry {
                    title: "Call mum".into(),
                    meta: "Tomorrow 18:00 · from your phone".into(),
                    tag: "alarm".into(),
                },
                LogEntry {
                    title: "Locker code is on the fridge".into(),
                    meta: "Memory · Saturday".into(),
                    tag: "memory".into(),
                },
                LogEntry { title: "Renew the domain".into(), meta: "Friday 09:00".into(), tag: "reminder".into() },
            ]
        };
        Arc::new(Self {
            state: Arc::new(Mutex::new(State {
                messages,
                busy: false,
                jobs,
                log,
                muted: false,
                speaking: false,
                linked: false,
                online: true,
                brain: None,
            })),
            hub,
            listening: Arc::new(AtomicBool::new(false)),
            cancel: Arc::new(AtomicBool::new(false)),
        })
    }

    /// The services bundle, every trait served by this one mock.
    #[must_use]
    pub fn services(self: &Arc<Self>) -> Services {
        Services {
            chat: self.clone(),
            bots: self.clone(),
            voice: self.clone(),
            link: self.clone(),
            log: self.clone(),
            commands: self.clone(),
            trade: self.clone(),
            projects: self.clone(),
            mail: self.clone(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    fn reply_to(text: &str) -> String {
        let t = text.trim();
        format!(
            "I'm the native app's stand-in brain for now (the real one plugs in with the next wave), so I can't act \
             on “{t}” yet. Everything around me is real: the window, the HUD, the terminal and the tray."
        )
    }

    fn term(&self, kind: TermKind, text: impl Into<String>) {
        self.hub.emit(Event::Terminal(TermOut { kind, text: text.into() }));
    }
}

// a panic elsewhere while holding the lock leaves plain data behind: keep using it
fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn elapsed(started: Instant) -> String {
    let s = started.elapsed().as_secs();
    format!("{:02}:{:02}", s / 60, s % 60)
}

impl Chat for MockAtlas {
    fn messages(&self) -> Vec<Message> {
        self.lock().messages.clone()
    }

    fn send(&self, text: &str, _whose: Whose) -> bool {
        let text = text.trim().to_owned();
        if text.is_empty() {
            return true;
        }
        {
            let mut st = self.lock();
            st.messages.push(Message { user: true, text: text.clone(), source: String::new(), steps: vec![] });
            st.busy = true;
        }
        self.hub.emit(Event::Chat);
        self.hub.emit(Event::Busy(true));
        let reply = Self::reply_to(&text);
        let (hub, state) = (self.hub.clone(), self.state.clone());
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(700));
            {
                let mut st = lock(&state);
                if !st.busy {
                    return; // you stopped it
                }
                st.messages.push(Message {
                    user: false,
                    text: reply,
                    source: "Stand-in brain".into(),
                    steps: vec!["Answered without a brain (mock)".into()],
                });
                st.busy = false;
            }
            hub.emit(Event::Chat);
            hub.emit(Event::Busy(false));
        });
        true
    }

    fn stop(&self) {
        let was = std::mem::replace(&mut self.lock().busy, false);
        if was {
            self.hub.emit(Event::Busy(false));
        }
    }

    fn new_chat(&self) {
        self.lock().messages.clear();
        self.hub.emit(Event::Chat);
    }

    fn busy(&self) -> bool {
        self.lock().busy
    }

    fn status(&self) -> Option<String> {
        self.lock().busy.then(|| "Thinking".to_owned())
    }

    fn brain(&self) -> Option<String> {
        self.lock().brain.clone()
    }
}

const SEGMENTS: usize = 16;

impl Bots for MockAtlas {
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn jobs(&self) -> Vec<Job> {
        self.lock()
            .jobs
            .iter()
            .map(|j| {
                let waiting = j.approval.is_some();
                let frac = if j.plan_len == 0 { 0.0 } else { j.plan_done as f32 / j.plan_len as f32 };
                let lit = (frac * SEGMENTS as f32).round() as u8;
                Job {
                    id: j.id.clone(),
                    bot: j.bot.into(),
                    who: j.who.into(),
                    goal: j.goal.clone(),
                    asks: j.asks.into(),
                    helper: false,
                    updated_at: now_ms() - j.started.elapsed().as_secs_f64() * 1000.0,
                    label: format!("{} // {}", j.kind, if waiting { "NEEDS YOU" } else { "ACTIVE" }),
                    time: elapsed(j.started),
                    title: j.goal.to_uppercase(),
                    step: j.step.clone(),
                    lit,
                    counts: vec![format!("{}/{} STEPS", j.plan_done, j.plan_len), format!("{} SOURCES", j.sources)],
                    waiting,
                    approval: waiting,
                    request: j.approval.clone().unwrap_or_default(),
                    question: String::new(),
                    state: j.state.to_owned(),
                }
            })
            .collect()
    }

    fn bots(&self) -> Vec<Bot> {
        let working = self.lock().jobs.iter().any(|j| j.state == "running");
        let bot = |id: &str, name: &str, about: &str, status: &str| Bot {
            id: id.into(),
            name: name.into(),
            about: about.into(),
            last: "No messages yet. Say what you need.".into(),
            status: status.into(),
            chief: id == "atlas",
        };
        vec![
            bot(
                "atlas",
                "Atlas",
                &format!(
                    "Your chief of staff: takes on anything, hands parts to the right bot · {}",
                    if working { "Working" } else { "Idle" }
                ),
                if working { "live" } else { "idle" },
            ),
            bot("research", "Research Bot", "Finds things out and backs them with sources · Idle", "idle"),
            bot("planner", "Planner Bot", "Turns goals into schedules and step-by-step plans · Idle", "idle"),
            bot("developer", "Developer Bot", "Programming, debugging and technical work · Idle", "idle"),
            bot("finance", "Finance Bot", "Numbers, budgets, prices and comparisons · Idle", "idle"),
        ]
    }

    fn approve(&self, job: &str, request: &str, allow: bool) {
        let mut st = self.lock();
        let Some(j) = st.jobs.iter_mut().find(|j| j.id == job && j.approval.as_deref() == Some(request)) else {
            drop(st);
            self.hub.emit(Event::Notice("That request isn't waiting any more, so nothing was answered".into()));
            return;
        };
        j.approval = None;
        if allow {
            j.plan_done = j.plan_len;
            j.step = "Sent (mock: nothing left this PC)".into();
            j.state = "completed";
        } else {
            j.step = "You said no; it won't send".into();
            j.state = "failed";
        }
        drop(st);
        self.hub.emit(Event::Jobs);
    }

    fn answer(&self, job: &str, question: &str, text: &str) {
        let _ = (job, question, text);
        self.hub.emit(Event::Jobs);
    }

    fn summary(&self) -> Option<String> {
        let st = self.lock();
        let working = st.jobs.iter().filter(|j| j.state == "running").count();
        let waiting = st.jobs.iter().filter(|j| j.approval.is_some()).count();
        let mut parts = Vec::new();
        if working > 0 {
            parts.push(format!("{working} working"));
        }
        if waiting > 0 {
            parts.push(format!("{waiting} needs you"));
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

impl Voice for MockAtlas {
    #[allow(clippy::cast_precision_loss)]
    fn listen(&self) {
        if self.listening.swap(true, Ordering::SeqCst) {
            // already listening: stop and send what was heard
            self.cancel.store(true, Ordering::SeqCst);
            return;
        }
        self.cancel.store(false, Ordering::SeqCst);
        let (hub, state) = (self.hub.clone(), self.state.clone());
        let (listening, cancel) = (self.listening.clone(), self.cancel.clone());
        let heard = "what's on my calendar today";
        thread::spawn(move || {
            // a simulated voice: 40 short steps with a speech-like level, then the words
            for i in 0..40u32 {
                if cancel.load(Ordering::SeqCst) {
                    break;
                }
                let t = i as f32 * 0.06;
                let mic = 0.08 + 0.12 * (t * 9.0).sin().abs() * (t * 2.3).sin().abs();
                let words = heard.split(' ').take((i as usize) / 7).collect::<Vec<_>>().join(" ");
                hub.emit(Event::Voice { listening: true, mic, out: 0.0, heard: words });
                thread::sleep(Duration::from_millis(60));
            }
            listening.store(false, Ordering::SeqCst);
            hub.emit(Event::Voice { listening: false, mic: 0.0, out: 0.0, heard: format!("“{heard}”") });
            if !cancel.load(Ordering::SeqCst) {
                lock(&state).messages.push(Message {
                    user: true,
                    text: heard.into(),
                    source: String::new(),
                    steps: vec![],
                });
                hub.emit(Event::Chat);
            }
        });
    }

    fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    fn hush(&self) {
        self.lock().speaking = false;
        self.hub.emit(Event::Speaking(false));
    }

    fn muted(&self) -> bool {
        self.lock().muted
    }

    fn set_muted(&self, muted: bool) {
        self.lock().muted = muted;
    }

    fn speaking(&self) -> bool {
        self.lock().speaking
    }
}

impl Link for MockAtlas {
    fn linked(&self) -> bool {
        self.lock().linked
    }

    fn online(&self) -> bool {
        self.lock().online
    }

    fn devices(&self) -> Vec<Device> {
        vec![Device { name: "Your phone".into(), note: "Not linked yet".into(), online: false }]
    }

    fn start_link(&self) {
        self.hub.emit(Event::Notice("Linking comes with the next wave (mock)".into()));
    }
}

impl Trade for MockAtlas {
    fn mode(&self) -> String {
        "DEMO".into()
    }

    fn account(&self) -> String {
        "Bybit demo · $10,000 (stand-in)".into()
    }

    fn positions(&self) -> Vec<Position> {
        vec![
            Position { symbol: "BTCUSDT".into(), side: "Long 0.05 BTC".into(), pnl: "+$12.40".into(), up: true },
            Position { symbol: "ETHUSDT".into(), side: "Short 0.8 ETH".into(), pnl: "−$3.10".into(), up: false },
        ]
    }

    fn rules(&self) -> String {
        "Demo only. Max loss today $50 · 2 trades left · LIVE always asks you first.".into()
    }

    fn stop_all(&self) {
        self.hub.emit(Event::Notice("Trading is stopped (mock: no real trades exist here)".into()));
    }
}

impl Projects for MockAtlas {
    fn projects(&self) -> Vec<Project> {
        vec![Project { name: "atlas".into(), note: "~/code/atlas · Developer Bot".into(), state: "Idle".into() }]
    }

    fn add(&self) {
        self.hub.emit(Event::Notice("Adding projects comes with the next wave (mock)".into()));
    }
}

impl Mail for MockAtlas {
    fn inboxes(&self) -> Vec<Inbox> {
        Vec::new()
    }

    fn add(&self) {
        self.hub.emit(Event::Notice("Adding an inbox comes with the next wave (mock)".into()));
    }
}

/// Now, in milliseconds since 1970.
fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

impl Log for MockAtlas {
    fn upcoming(&self) -> Vec<Upcoming> {
        // the times are worked out once a day, so a line on Home stays the same line
        let midnight = (now_ms() / 86_400_000.0).floor() * 86_400_000.0;
        self.lock()
            .log
            .iter()
            .filter(|e| e.tag == "reminder" || e.tag == "alarm")
            .zip(1_u32..)
            .map(|(e, n)| Upcoming {
                id: format!("log-{n}"),
                title: e.title.clone(),
                start_at: Some(midnight + f64::from(n) * 86_400_000.0),
                when: e.meta.split(" · ").next().unwrap_or_default().to_owned(),
            })
            .collect()
    }

    fn entries(&self) -> Vec<LogEntry> {
        self.lock().log.clone()
    }

    fn remember(&self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        self.lock()
            .log
            .insert(0, LogEntry { title: text.into(), meta: "Memory · just now".into(), tag: "memory".into() });
        self.hub.emit(Event::Log);
    }
}

impl Commands for MockAtlas {
    fn run(&self, line: &str) -> bool {
        let line = line.trim();
        let word = line.trim_start_matches('/').split_whitespace().next().unwrap_or("").to_lowercase();
        self.term(TermKind::Cmd, format!("› {line}"));
        match word.as_str() {
            "help" => self.term(
                TermKind::Sys,
                "/status   what Atlas is running on\n/bots     the jobs, with their ids\n/stop     stop the reply\n\
                 /new      a new chat\n/clear    clear this screen\nAnything else goes to Atlas, as if you'd said it.",
            ),
            "status" => {
                let brain = self.brain().unwrap_or_else(|| "none (add a key in classic → Me)".into());
                let bots = self.summary().unwrap_or_else(|| "none working".into());
                let waiting = self.lock().jobs.iter().filter(|j| j.approval.is_some()).count();
                let phone = if self.linked() { "linked" } else { "not linked" };
                self.term(
                    TermKind::Sys,
                    format!(
                        "brain    {brain}\nvoice    stand-in · spoken when you speak\nbots     {bots}\n\
                         waiting  {waiting} for you\nphone    {phone}"
                    ),
                );
            }
            "bots" => {
                let jobs = self.jobs();
                if jobs.is_empty() {
                    self.term(TermKind::Sys, "No bot jobs.");
                } else {
                    let st = self.lock();
                    let rows = jobs
                        .iter()
                        .map(|j| {
                            let goal = st.jobs.iter().find(|m| m.id == j.id).map_or("", |m| m.goal.as_str());
                            let id: String = j.id.chars().take(6).collect();
                            format!("{id}  {:<26} {:>8}  {goal}", j.label, j.time)
                        })
                        .collect::<Vec<_>>();
                    drop(st);
                    self.term(TermKind::Sys, rows.join("\n"));
                }
            }
            "stop" => {
                if self.busy() {
                    self.stop();
                    self.term(TermKind::Sys, "Stopped.");
                } else {
                    self.term(TermKind::Sys, "Atlas isn't answering anything.");
                }
            }
            "new" => {
                self.new_chat();
                self.term(TermKind::Sys, "New chat.");
            }
            _ => self.term(TermKind::Err, format!("Unknown command /{word}. Try /help.")),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn world(s: Scenario) -> (Arc<MockAtlas>, mpsc::Receiver<Event>) {
        let hub = Hub::new();
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        hub.connect(Arc::new(move |e| {
            let _ = lock_tx(&tx).send(e);
        }));
        (MockAtlas::new(s, hub), rx)
    }

    fn lock_tx(m: &Mutex<mpsc::Sender<Event>>) -> MutexGuard<'_, mpsc::Sender<Event>> {
        m.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[test]
    fn a_fresh_start_has_nothing_and_no_brain() {
        let (m, _) = world(Scenario::Fresh);
        assert!(m.messages().is_empty());
        assert!(m.jobs().is_empty());
        assert!(m.brain().is_none());
        assert_eq!(m.bots().len(), 5);
    }

    #[test]
    fn the_hud_suite_data_matches_electrons() {
        let (m, _) = world(Scenario::Busy);
        let jobs = m.jobs();
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].label, "INBOX // NEEDS YOU");
        assert!(jobs[0].approval);
        assert_eq!(jobs[1].label, "RESEARCH // ACTIVE");
        assert_eq!(jobs[1].counts, vec!["3/5 STEPS".to_owned(), "6 SOURCES".to_owned()]);
        assert_eq!(jobs[1].lit, 10); // 3/5 of 16, rounded
        assert_eq!(m.summary().as_deref(), Some("1 working · 1 needs you"));
    }

    #[test]
    fn sending_replies_and_says_it_is_a_stand_in() {
        let (m, rx) = world(Scenario::Fresh);
        m.send("hello", Whose::default());
        assert!(m.busy());
        let deadline = Instant::now() + Duration::from_secs(5);
        while m.busy() && Instant::now() < deadline {
            let _ = rx.recv_timeout(Duration::from_millis(200));
        }
        let msgs = m.messages();
        assert_eq!(msgs.len(), 2);
        assert!(msgs[1].text.contains("stand-in"));
    }

    #[test]
    fn only_an_approval_call_changes_a_waiting_job() {
        let (m, _) = world(Scenario::Busy);
        // a request it isn't waiting on (P7-R9): nothing
        m.approve("demo-mail", "demo-mail-0", true);
        m.approve("demo-mail", "", true);
        assert!(m.jobs()[0].waiting);
        let request = m.jobs()[0].request.clone();
        m.approve("demo-mail", &request, false);
        let j = m.jobs().into_iter().find(|j| j.id == "demo-mail");
        assert!(j.is_some_and(|j| !j.waiting && j.state == "failed"));
    }

    #[test]
    fn commands_answer_in_lines() {
        let (m, rx) = world(Scenario::Busy);
        m.run("/status");
        let lines: Vec<_> = rx.try_iter().collect();
        assert!(matches!(&lines[0], Event::Terminal(t) if t.kind == TermKind::Cmd));
        assert!(matches!(&lines[1], Event::Terminal(t) if t.text.contains("1 working · 1 needs you")));
        m.run("/nope");
        assert!(rx.try_iter().any(|e| matches!(e, Event::Terminal(t) if t.kind == TermKind::Err)));
    }
}
