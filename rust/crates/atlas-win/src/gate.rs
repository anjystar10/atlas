//! # The lock on everything that approves, widens or speaks for you
//!
//! Atlas can control the screen (`src/platform/screen.rs`), so a bot could try to click Atlas's own ALLOW button or
//! type "yes" into Atlas's own chat. Only your own hand may do that (ROADMAP §2 rule 1). The platform knows when
//! input may be a bot's ([`crate::hooks::locked`]); this module is the one place that asks.
//!
//! **The check sits in the services, not in the buttons.** The app hands the window and every screen a [`Services`]
//! bundle wrapped by [`guard`]; the unwrapped one is not reachable from there. A new button can't forget the check,
//! and it makes no difference how a press arrived (mouse, key, or the accessibility tree).
//!
//! What asks and what doesn't:
//!
//! - **Asks:** ALLOW, answering a bot, sending a chat or terminal line (a typed "yes" is consent), remembering
//!   something, linking a device, adding a project or an inbox.
//! - **Never asks:** Stop, Deny, Cancel, Stop All Trading, `/stop`, muting, reading. You must always be able to stop
//!   things, and a bot that stops itself does no harm. Stop also ends the screen control itself.
//!
//! A test reads the traits in `services.rs` and fails when a method is in neither list, so a new one has to be
//! decided on. Screens with service traits of their own ask [`Gate::open`] in the same places
//! (docs/rewrite/phase-7.md "The gate").

use std::sync::Arc;

use crate::services::{
    Bot, Bots, Chat, Commands, Device, Event, Hub, Inbox, Job, Link, Log, LogEntry, Mail, Message, Position, Project,
    Projects, Services, Trade,
};

/// Asks the platform whether a press may be a bot's, and tells you when one was refused.
#[derive(Clone)]
pub struct Gate {
    locked: Arc<dyn Fn() -> bool + Send + Sync>,
    stop: Arc<dyn Fn() + Send + Sync>,
    hub: Hub,
}

impl Gate {
    /// The real gate: the platform's.
    #[must_use]
    pub fn new(hub: Hub) -> Self {
        Self { locked: Arc::new(crate::hooks::locked), stop: Arc::new(crate::hooks::stop_screen_control), hub }
    }

    /// Call first in anything that approves, turns something risky on, widens what Atlas may do, or sends words as
    /// yours. `false`: do nothing (you have been told why). Never call it for Stop, Deny or Cancel.
    #[must_use]
    pub fn open(&self) -> bool {
        let open = !(self.locked)();
        if !open {
            self.hub.emit(Event::Notice("Atlas is using the screen. Press Stop, or try again in a moment".into()));
        }
        open
    }

    /// Stop was pressed: also ends whatever Atlas is doing with the mouse and keyboard.
    pub fn stop_screen_control(&self) {
        (self.stop)();
    }
}

/// A service behind the gate. The service inside is private to this module on purpose.
struct Guarded<T: ?Sized> {
    inner: Arc<T>,
    gate: Gate,
}

/// Puts every service behind the gate. What the window and the screens get is this, never the originals.
#[must_use]
pub fn guard(s: Services, gate: &Gate) -> Services {
    fn wrap<T: ?Sized>(inner: Arc<T>, gate: &Gate) -> Arc<Guarded<T>> {
        Arc::new(Guarded { inner, gate: gate.clone() })
    }
    Services {
        chat: wrap(s.chat, gate),
        bots: wrap(s.bots, gate),
        voice: s.voice, // the microphone hears you, not the keyboard; nothing here approves
        link: wrap(s.link, gate),
        log: wrap(s.log, gate),
        commands: wrap(s.commands, gate),
        trade: wrap(s.trade, gate),
        projects: wrap(s.projects, gate),
        mail: wrap(s.mail, gate),
    }
}

impl Chat for Guarded<dyn Chat> {
    fn messages(&self) -> Vec<Message> {
        self.inner.messages()
    }
    fn send(&self, text: &str, spoken: bool) {
        if self.gate.open() {
            self.inner.send(text, spoken);
        }
    }
    fn stop(&self) {
        self.gate.stop_screen_control();
        self.inner.stop();
    }
    fn new_chat(&self) {
        self.inner.new_chat();
    }
    fn busy(&self) -> bool {
        self.inner.busy()
    }
    fn status(&self) -> Option<String> {
        self.inner.status()
    }
    fn brain(&self) -> Option<String> {
        self.inner.brain()
    }
}

impl Bots for Guarded<dyn Bots> {
    fn jobs(&self) -> Vec<Job> {
        self.inner.jobs()
    }
    fn bots(&self) -> Vec<Bot> {
        self.inner.bots()
    }
    fn approve(&self, job: &str, allow: bool) {
        // Deny always works
        if !allow || self.gate.open() {
            self.inner.approve(job, allow);
        }
    }
    fn answer(&self, job: &str, text: &str) {
        if self.gate.open() {
            self.inner.answer(job, text);
        }
    }
    fn summary(&self) -> Option<String> {
        self.inner.summary()
    }
}

impl Link for Guarded<dyn Link> {
    fn linked(&self) -> bool {
        self.inner.linked()
    }
    fn online(&self) -> bool {
        self.inner.online()
    }
    fn devices(&self) -> Vec<Device> {
        self.inner.devices()
    }
    fn start_link(&self) {
        if self.gate.open() {
            self.inner.start_link();
        }
    }
}

impl Log for Guarded<dyn Log> {
    fn entries(&self) -> Vec<LogEntry> {
        self.inner.entries()
    }
    fn remember(&self, text: &str) {
        if self.gate.open() {
            self.inner.remember(text);
        }
    }
}

impl Commands for Guarded<dyn Commands> {
    fn run(&self, line: &str) {
        if line.trim().eq_ignore_ascii_case("/stop") {
            self.gate.stop_screen_control();
            self.inner.run(line);
        } else if self.gate.open() {
            self.inner.run(line);
        }
    }
}

impl Trade for Guarded<dyn Trade> {
    fn mode(&self) -> String {
        self.inner.mode()
    }
    fn account(&self) -> String {
        self.inner.account()
    }
    fn positions(&self) -> Vec<Position> {
        self.inner.positions()
    }
    fn rules(&self) -> String {
        self.inner.rules()
    }
    fn stop_all(&self) {
        self.gate.stop_screen_control();
        self.inner.stop_all();
    }
}

impl Projects for Guarded<dyn Projects> {
    fn projects(&self) -> Vec<Project> {
        self.inner.projects()
    }
    fn add(&self) {
        if self.gate.open() {
            self.inner.add();
        }
    }
}

impl Mail for Guarded<dyn Mail> {
    fn inboxes(&self) -> Vec<Inbox> {
        self.inner.inboxes()
    }
    fn add(&self) {
        if self.gate.open() {
            self.inner.add();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::Voice;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Mutex, PoisonError};

    /// Methods that must do nothing while the gate is closed, as `Trait::method`, with a call that must be refused.
    type Call = (&'static str, fn(&Services));
    const ASKS: &[Call] = &[
        ("Chat::send", |s| s.chat.send("yes", false)),
        ("Bots::approve", |s| s.bots.approve("j", true)),
        ("Bots::answer", |s| s.bots.answer("j", "yes")),
        ("Link::start_link", |s| s.link.start_link()),
        ("Log::remember", |s| s.log.remember("x")),
        ("Commands::run", |s| s.commands.run("yes")),
        ("Projects::add", |s| s.projects.add()),
        ("Mail::add", |s| s.mail.add()),
    ];
    /// Methods that stop or narrow: they must work while the gate is closed.
    const ALWAYS: &[Call] = &[
        ("Chat::stop", |s| s.chat.stop()),
        ("Chat::new_chat", |s| s.chat.new_chat()),
        ("Voice::cancel", |s| s.voice.cancel()),
        ("Voice::hush", |s| s.voice.hush()),
        ("Voice::set_muted", |s| s.voice.set_muted(true)),
        ("Voice::listen", |s| s.voice.listen()),
        ("Trade::stop_all", |s| s.trade.stop_all()),
    ];

    /// Records every call that reaches the real service.
    #[derive(Default)]
    struct Spy(Mutex<Vec<String>>);
    impl Spy {
        fn hit(&self, what: &str) {
            self.0.lock().unwrap_or_else(PoisonError::into_inner).push(what.to_owned());
        }
        fn take(&self) -> Vec<String> {
            std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
        }
    }
    impl Chat for Spy {
        fn messages(&self) -> Vec<Message> {
            vec![]
        }
        fn send(&self, _: &str, _: bool) {
            self.hit("Chat::send");
        }
        fn stop(&self) {
            self.hit("Chat::stop");
        }
        fn new_chat(&self) {
            self.hit("Chat::new_chat");
        }
        fn busy(&self) -> bool {
            false
        }
        fn status(&self) -> Option<String> {
            None
        }
        fn brain(&self) -> Option<String> {
            None
        }
    }
    impl Bots for Spy {
        fn jobs(&self) -> Vec<Job> {
            vec![]
        }
        fn bots(&self) -> Vec<Bot> {
            vec![]
        }
        fn approve(&self, _: &str, allow: bool) {
            self.hit(if allow { "Bots::approve" } else { "deny" });
        }
        fn answer(&self, _: &str, _: &str) {
            self.hit("Bots::answer");
        }
        fn summary(&self) -> Option<String> {
            None
        }
    }
    impl Voice for Spy {
        fn listen(&self) {
            self.hit("Voice::listen");
        }
        fn cancel(&self) {
            self.hit("Voice::cancel");
        }
        fn hush(&self) {
            self.hit("Voice::hush");
        }
        fn muted(&self) -> bool {
            false
        }
        fn set_muted(&self, _: bool) {
            self.hit("Voice::set_muted");
        }
        fn speaking(&self) -> bool {
            false
        }
    }
    impl Link for Spy {
        fn linked(&self) -> bool {
            false
        }
        fn online(&self) -> bool {
            false
        }
        fn devices(&self) -> Vec<Device> {
            vec![]
        }
        fn start_link(&self) {
            self.hit("Link::start_link");
        }
    }
    impl Log for Spy {
        fn entries(&self) -> Vec<LogEntry> {
            vec![]
        }
        fn remember(&self, _: &str) {
            self.hit("Log::remember");
        }
    }
    impl Commands for Spy {
        fn run(&self, line: &str) {
            self.hit(if line == "/stop" { "/stop" } else { "Commands::run" });
        }
    }
    impl Trade for Spy {
        fn mode(&self) -> String {
            String::new()
        }
        fn account(&self) -> String {
            String::new()
        }
        fn positions(&self) -> Vec<Position> {
            vec![]
        }
        fn rules(&self) -> String {
            String::new()
        }
        fn stop_all(&self) {
            self.hit("Trade::stop_all");
        }
    }
    impl Projects for Spy {
        fn projects(&self) -> Vec<Project> {
            vec![]
        }
        fn add(&self) {
            self.hit("Projects::add");
        }
    }
    impl Mail for Spy {
        fn inboxes(&self) -> Vec<Inbox> {
            vec![]
        }
        fn add(&self) {
            self.hit("Mail::add");
        }
    }

    struct World {
        spy: Arc<Spy>,
        services: Services,
        locked: Arc<AtomicBool>,
        stops: Arc<AtomicUsize>,
        notices: Arc<AtomicUsize>,
    }

    fn world() -> World {
        let spy = Arc::new(Spy::default());
        let (locked, stops, notices) = (Arc::new(AtomicBool::new(true)), Arc::default(), Arc::default());
        let hub = Hub::new();
        let (l, st, n) = (Arc::clone(&locked), Arc::clone(&stops), Arc::clone(&notices));
        hub.connect(Arc::new(move |e| {
            if matches!(e, Event::Notice(_)) {
                AtomicUsize::fetch_add(&n, 1, Ordering::SeqCst);
            }
        }));
        let gate = Gate {
            locked: Arc::new(move || l.load(Ordering::SeqCst)),
            stop: Arc::new(move || {
                AtomicUsize::fetch_add(&st, 1, Ordering::SeqCst);
            }),
            hub,
        };
        let raw = Services {
            chat: spy.clone(),
            bots: spy.clone(),
            voice: spy.clone(),
            link: spy.clone(),
            log: spy.clone(),
            commands: spy.clone(),
            trade: spy.clone(),
            projects: spy.clone(),
            mail: spy.clone(),
        };
        World { services: guard(raw, &gate), spy, locked, stops, notices }
    }

    #[test]
    fn nothing_that_approves_widens_or_speaks_for_you_gets_past_a_closed_gate() {
        let w = world();
        for (name, call) in ASKS {
            let told = w.notices.load(Ordering::SeqCst);
            call(&w.services);
            assert_eq!(w.spy.take(), Vec::<String>::new(), "{name} skipped the gate");
            assert_eq!(w.notices.load(Ordering::SeqCst), told + 1, "{name} was refused without a word");
        }
        w.locked.store(false, Ordering::SeqCst);
        for (name, call) in ASKS {
            call(&w.services);
            assert_eq!(w.spy.take(), vec![(*name).to_owned()], "{name} must work with the gate open");
        }
    }

    #[test]
    fn stop_deny_and_cancel_work_with_the_gate_closed() {
        let w = world();
        for (name, call) in ALWAYS {
            call(&w.services);
            assert_eq!(w.spy.take(), vec![(*name).to_owned()], "{name} must never ask the gate");
        }
        w.services.bots.approve("j", false);
        w.services.commands.run("/stop");
        assert_eq!(w.spy.take(), vec!["deny".to_owned(), "/stop".to_owned()]);
        assert_eq!(w.notices.load(Ordering::SeqCst), 0);
        // Stop, Stop All Trading and /stop also end the screen control
        assert_eq!(w.stops.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn every_service_method_has_been_decided_on() {
        // a method that returns something only reads; one that returns nothing does something, so it must be in
        // one of the two lists above
        let mut current = "";
        let mut doing = Vec::new();
        for line in include_str!("services.rs").lines() {
            if let Some(rest) = line.strip_prefix("pub trait ") {
                current = rest.split(':').next().unwrap_or_default();
            } else if line == "}" {
                current = "";
            } else if let Some(rest) = line.trim_start().strip_prefix("fn ")
                && !current.is_empty()
            {
                let name = rest.split('(').next().unwrap_or_default();
                let decided = ASKS.iter().chain(ALWAYS).any(|(n, _)| *n == format!("{current}::{name}"));
                assert!(line.ends_with(';'), "{current}::{name}: keep each signature on one line for this test");
                if !line.contains("->") {
                    doing.push(name);
                    assert!(decided, "{current}::{name} is new: does it ask the gate? Add it to ASKS or ALWAYS");
                }
            }
        }
        assert_eq!(doing.len(), ASKS.len() + ALWAYS.len(), "the test read every trait");
    }
}
