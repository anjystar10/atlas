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
//! Each service has a [`guarded!`](crate::guarded) block that decides on every one of its methods; screens write one
//! for each service trait of their own and wrap it once with [`Gate::wrap`]. A tested check reads the source of every
//! service trait, the screens' included, and fails on a method nobody decided on (docs/rewrite/phase-7.md "The
//! gate").

use std::rc::Rc;
use std::sync::Arc;

use crate::services::{
    Bot, Bots, Chat, Commands, Device, Event, Hub, Inbox, Job, Link, Log, LogEntry, Mail, Message, Position, Project,
    Projects, Services, Trade, Upcoming, Voice,
};

/// Is a yes being given right now, and to this (an id)?
type Yes = Arc<dyn Fn(Option<&str>) -> bool + Send + Sync>;

/// Asks the platform whether a press may be a bot's, and tells you when one was refused.
#[derive(Clone)]
pub struct Gate {
    locked: Arc<dyn Fn() -> bool + Send + Sync>,
    stop: Arc<dyn Fn() + Send + Sync>,
    /// Is an accepted press on the one yes button being handled, and is it a yes to this?
    yes: Yes,
    hub: Hub,
}

impl Gate {
    /// The real gate: the platform's.
    #[must_use]
    pub fn new(hub: Hub) -> Self {
        Self {
            locked: Arc::new(crate::hooks::locked),
            stop: Arc::new(crate::hooks::stop_screen_control),
            yes: Arc::new(crate::steady::saying_yes),
            hub,
        }
    }

    /// A gate that is shut, or open, whatever the platform says (tests in the screens' own files).
    #[cfg(test)]
    pub(crate) fn fixed(shut: bool) -> Self {
        Self { locked: Arc::new(move || shut), stop: Arc::new(|| {}), yes: Arc::new(|_| true), hub: Hub::new() }
    }

    /// The same, but nobody has pressed the yes button.
    #[cfg(test)]
    pub(crate) fn without_a_yes(self) -> Self {
        Self { yes: Arc::new(|_| false), ..self }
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

    /// For what says yes to a request, a question or a power: the gate is open, and the call comes from an accepted press
    /// on the one yes button (`YesArea`, judged in [`crate::steady`]) whose key names `to`, the id of what is answered. A
    /// button that skips it, or names something else, gets nothing through.
    #[must_use]
    pub fn said_yes(&self, to: Option<&str>) -> bool {
        if !self.open() {
            return false;
        }
        let yes = (self.yes)(to);
        if !yes {
            self.hub.emit(Event::Notice("Nothing was allowed: that button isn't one that can say yes".into()));
        }
        yes
    }

    /// Puts a service behind the gate; [`guarded!`](crate::guarded) says what each of its methods does there.
    pub fn wrap<T: ?Sized>(&self, service: Arc<T>) -> Arc<Guarded<Arc<T>>> {
        Arc::new(Guarded { inner: service, gate: self.clone() })
    }

    /// [`Gate::wrap`] for a service that stays on the UI thread.
    pub fn wrap_rc<T: ?Sized>(&self, service: Rc<T>) -> Rc<Guarded<Rc<T>>> {
        Rc::new(Guarded { inner: service, gate: self.clone() })
    }

    /// Stop was pressed: also ends whatever Atlas is doing with the mouse and keyboard.
    pub fn stop_screen_control(&self) {
        (self.stop)();
    }
}

/// A service behind the gate: `P` is the pointer to the real one (`Arc<dyn Trade>`, `Rc<dyn LogBook>`). It implements
/// the service's trait through [`guarded!`](crate::guarded), so it can stand wherever the real one would.
pub struct Guarded<P> {
    inner: P,
    gate: Gate,
}

impl<P> Guarded<P> {
    /// For [`guarded!`](crate::guarded) only: the real service. Calling this elsewhere goes around the gate.
    #[doc(hidden)]
    pub fn unguarded(&self) -> &P {
        &self.inner
    }

    /// For [`guarded!`](crate::guarded) only.
    #[doc(hidden)]
    pub fn gate(&self) -> &Gate {
        &self.gate
    }
}

/// Decides, method by method, what a service may do while Atlas's own screen control might be the one pressing.
///
/// ```ignore
/// guarded! {
///     impl TradeDesk for Arc {
///         reads fn desk(&self) -> Desk;
///         asks fn save(&self, form: &AccountForm, keys: Option<Keys>) -> Outcome => refused();
///         asks if (yes) fn confirm(&self, ticket: &str, yes: bool) -> Outcome => refused();
///         stops fn stop_all(&self, reason: &str) -> Outcome;
///     }
/// }
/// // where the screen gets its service, once:
/// let desk = ctx.gate.wrap(desk);
/// ```
///
/// - `reads`: only looks. It must return something.
/// - `asks`: approves, turns something risky on, widens what Atlas may do, spends, sends words as yours, deletes, or
///   changes a key or a setting that matters. Refused while locked, with a notice; `=> value` is what the caller
///   gets then. `asks if (condition)` asks only for the widening half (`allow`, `on`).
/// - `yes`: like `asks`, and it says yes to a request, answers a question or gives something away. It gets through only
///   while an accepted press on the one yes button is being handled ([`Gate::said_yes`]). `yes if (condition)` for the
///   half that does; `yes if (condition) else asks` when the other half asks too. `for (id)` names what is answered: the
///   button's key must name the same.
/// - `narrows`: does something, but only stops, denies, narrows, or changes how things look. Always works.
/// - `stops`: the same, and it also ends the screen control itself.
///
/// A method left out doesn't compile. One with a default body would compile, so a test in `gate.rs` reads every
/// service trait's source and compares it with these lists.
#[macro_export]
macro_rules! guarded {
    (impl $service:ident for $ptr:ident {
        $( $kind:ident $(if ($when:expr))? $(else $other:ident)? $(for ($to:expr))? fn $name:ident(&$me:ident $(, $arg:ident: $ty:ty)* $(,)?) $(-> $ret:ty)? $(=> $refused:expr)?; )*
    }) => {
        impl $service for $crate::gate::Guarded<$ptr<dyn $service>> {
            $( fn $name(&$me $(, $arg: $ty)*) $(-> $ret)? {
                $crate::guarded!(@$kind $($other)? [$($to)?] $me, [$($when)?], [$($refused)?], $name($($arg),*))
            } )*
        }
    };
    (@to) => { None };
    (@to $to:expr) => { Some($to) };
    (@yes [$($to:expr)?] $me:ident, [], [$($refused:expr)?], $name:ident($($arg:ident),*)) => {{
        if !$me.gate().said_yes($crate::guarded!(@to $($to)?)) {
            return $($refused)?;
        }
        $me.unguarded().$name($($arg),*)
    }};
    (@yes [$($to:expr)?] $me:ident, [$when:expr], [$($refused:expr)?], $name:ident($($arg:ident),*)) => {{
        if $when && !$me.gate().said_yes($crate::guarded!(@to $($to)?)) {
            return $($refused)?;
        }
        $me.unguarded().$name($($arg),*)
    }};
    (@yes asks [$($to:expr)?] $me:ident, [$when:expr], [$($refused:expr)?], $name:ident($($arg:ident),*)) => {{
        if !(if $when { $me.gate().said_yes($crate::guarded!(@to $($to)?)) } else { $me.gate().open() }) {
            return $($refused)?;
        }
        $me.unguarded().$name($($arg),*)
    }};
    (@reads [] $me:ident, [], [], $name:ident($($arg:ident),*)) => { $me.unguarded().$name($($arg),*) };
    (@narrows [] $me:ident, [], [], $name:ident($($arg:ident),*)) => { $me.unguarded().$name($($arg),*) };
    (@stops [] $me:ident, [], [], $name:ident($($arg:ident),*)) => {{
        $me.gate().stop_screen_control();
        $me.unguarded().$name($($arg),*)
    }};
    (@asks [] $me:ident, [], [$($refused:expr)?], $name:ident($($arg:ident),*)) => {{
        if !$me.gate().open() {
            return $($refused)?;
        }
        $me.unguarded().$name($($arg),*)
    }};
    (@asks [] $me:ident, [$when:expr], [$($refused:expr)?], $name:ident($($arg:ident),*)) => {{
        if $when && !$me.gate().open() {
            return $($refused)?;
        }
        $me.unguarded().$name($($arg),*)
    }};
}

/// Puts every service behind the gate. What the window and the screens get is this, never the originals.
#[must_use]
pub fn guard(s: Services, gate: &Gate) -> Services {
    Services {
        chat: gate.wrap(s.chat),
        bots: gate.wrap(s.bots),
        voice: gate.wrap(s.voice),
        link: gate.wrap(s.link),
        log: gate.wrap(s.log),
        commands: gate.wrap(s.commands),
        trade: gate.wrap(s.trade),
        projects: gate.wrap(s.projects),
        mail: gate.wrap(s.mail),
    }
}

guarded! {
    impl Chat for Arc {
        reads fn messages(&self) -> Vec<Message>;
        asks fn send(&self, text: &str, spoken: bool) -> bool => false;
        stops fn stop(&self);
        // it deletes the conversation
        asks fn new_chat(&self);
        reads fn busy(&self) -> bool;
        reads fn status(&self) -> Option<String>;
        reads fn brain(&self) -> Option<String>;
    }
}

guarded! {
    impl Bots for Arc {
        reads fn jobs(&self) -> Vec<Job>;
        reads fn bots(&self) -> Vec<Bot>;
        yes if (allow) for (request) fn approve(&self, job: &str, request: &str, allow: bool);
        yes for (question) fn answer(&self, job: &str, question: &str, text: &str);
        reads fn summary(&self) -> Option<String>;
    }
}

// the microphone hears you, not the keyboard: nothing here approves by itself
// gate: Voice::set_muted only decides whether Atlas talks out loud
guarded! {
    impl Voice for Arc {
        narrows fn listen(&self);
        narrows fn cancel(&self);
        narrows fn hush(&self);
        reads fn muted(&self) -> bool;
        narrows fn set_muted(&self, muted: bool);
        reads fn speaking(&self) -> bool;
    }
}

guarded! {
    impl Link for Arc {
        reads fn linked(&self) -> bool;
        reads fn online(&self) -> bool;
        reads fn devices(&self) -> Vec<Device>;
        asks fn start_link(&self);
    }
}

guarded! {
    impl Log for Arc {
        reads fn upcoming(&self) -> Vec<Upcoming>;
        reads fn entries(&self) -> Vec<LogEntry>;
        asks fn remember(&self, text: &str);
    }
}

guarded! {
    impl Trade for Arc {
        reads fn mode(&self) -> String;
        reads fn account(&self) -> String;
        reads fn positions(&self) -> Vec<Position>;
        reads fn rules(&self) -> String;
        stops fn stop_all(&self);
    }
}

guarded! {
    impl Projects for Arc {
        reads fn projects(&self) -> Vec<Project>;
        asks fn add(&self);
    }
}

guarded! {
    impl Mail for Arc {
        reads fn inboxes(&self) -> Vec<Inbox>;
        asks fn add(&self);
    }
}

guarded! {
    impl Commands for Arc {
        asks if (!harmless(line)) fn run(&self, line: &str) -> bool => false;
    }
}

/// Terminal commands that only stop or read. `/stop` also ends the screen control (the terminal itself does that).
fn harmless(line: &str) -> bool {
    ["/stop", "/help", "/status", "/bots"].iter().any(|c| line.trim().eq_ignore_ascii_case(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Mutex, PoisonError};

    /// Methods that must do nothing while the gate is closed, as `Trait::method`, with a call that must be refused.
    type Call = (&'static str, fn(&Services));
    const ASKS: &[Call] = &[
        ("Chat::send", |s| {
            s.chat.send("yes", false);
        }),
        ("Chat::new_chat", |s| s.chat.new_chat()),
        ("Bots::approve", |s| s.bots.approve("j", "r", true)),
        ("Bots::answer", |s| s.bots.answer("j", "q", "yes")),
        ("Link::start_link", |s| s.link.start_link()),
        ("Log::remember", |s| s.log.remember("x")),
        ("Commands::run", |s| {
            s.commands.run("yes");
        }),
        ("Projects::add", |s| s.projects.add()),
        ("Mail::add", |s| s.mail.add()),
    ];
    /// Methods that stop or narrow: they must work while the gate is closed.
    const ALWAYS: &[Call] = &[
        ("Chat::stop", |s| s.chat.stop()),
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
        fn send(&self, _: &str, _: bool) -> bool {
            self.hit("Chat::send");
            true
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
        fn approve(&self, _: &str, _: &str, allow: bool) {
            self.hit(if allow { "Bots::approve" } else { "deny" });
        }
        fn answer(&self, _: &str, _: &str, _: &str) {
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
        fn upcoming(&self) -> Vec<Upcoming> {
            vec![]
        }
        fn entries(&self) -> Vec<LogEntry> {
            vec![]
        }
        fn remember(&self, _: &str) {
            self.hit("Log::remember");
        }
    }
    impl Commands for Spy {
        fn run(&self, line: &str) -> bool {
            self.hit(if line == "/stop" { "/stop" } else { "Commands::run" });
            true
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
        gate: Gate,
        spy: Arc<Spy>,
        services: Services,
        locked: Arc<AtomicBool>,
        yes: Arc<AtomicBool>,
        stops: Arc<AtomicUsize>,
        notices: Arc<AtomicUsize>,
    }

    fn world() -> World {
        let spy = Arc::new(Spy::default());
        let (locked, stops, notices) = (Arc::new(AtomicBool::new(true)), Arc::default(), Arc::default());
        let hub = Hub::new();
        let yes = Arc::new(AtomicBool::new(true));
        let y = Arc::clone(&yes);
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
            yes: Arc::new(move |to| y.load(Ordering::SeqCst) && to != Some("another")),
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
        World { services: guard(raw, &gate), gate, spy, locked, yes, stops, notices }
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

    /// R25-R4: a new button that calls a yes without being the yes button reaches nothing, and says so.
    #[test]
    fn a_yes_needs_a_press_on_the_yes_button() {
        let w = world();
        w.locked.store(false, Ordering::SeqCst);
        w.yes.store(false, Ordering::SeqCst);
        w.services.bots.approve("j", "r", true);
        w.services.bots.answer("j", "q", "yes");
        assert_eq!(w.spy.take(), Vec::<String>::new());
        assert_eq!(w.notices.load(Ordering::SeqCst), 2);
        // pressed, but on a button for something else
        w.yes.store(true, Ordering::SeqCst);
        w.services.bots.approve("j", "another", true);
        assert_eq!(w.spy.take(), Vec::<String>::new());
        w.services.bots.approve("j", "r", false);
        assert_eq!(w.spy.take(), ["deny"], "a no needs nothing");
    }

    /// P7-R11: the terminal clears a line only when it was taken, and the gate that refused it is the one that says so.
    #[test]
    fn a_refused_line_is_not_taken() {
        let w = world();
        assert!(!w.services.chat.send("yes", false));
        assert!(!w.services.commands.run("/new"));
        w.locked.store(false, Ordering::SeqCst);
        assert!(w.services.chat.send("yes", false));
        assert!(w.services.commands.run("/new"));
    }

    #[test]
    fn stop_deny_and_cancel_work_with_the_gate_closed() {
        let w = world();
        for (name, call) in ALWAYS {
            call(&w.services);
            assert_eq!(w.spy.take(), vec![(*name).to_owned()], "{name} must never ask the gate");
        }
        w.services.bots.approve("j", "r", false);
        assert!(w.services.commands.run("/stop"));
        assert_eq!(w.spy.take(), vec!["deny".to_owned(), "/stop".to_owned()]);
        assert_eq!(w.notices.load(Ordering::SeqCst), 0);
        // Stop and Stop All Trading also end the screen control
        assert_eq!(w.stops.load(Ordering::SeqCst), 2);
    }

    /// A service whose methods answer, kept on the UI thread: what a screen's own trait looks like.
    trait Desk {
        fn save(&self, on: bool) -> Result<u32, String>;
    }
    struct RealDesk;
    impl Desk for RealDesk {
        fn save(&self, _: bool) -> Result<u32, String> {
            Ok(7)
        }
    }
    guarded! {
        impl Desk for Rc {
            asks if (on) fn save(&self, on: bool) -> Result<u32, String> => Err("busy".into());
        }
    }

    #[test]
    fn a_refused_call_that_answers_gives_the_refusal() {
        let w = world();
        let desk: Rc<dyn Desk> = w.gate.wrap_rc(Rc::new(RealDesk) as Rc<dyn Desk>);
        assert_eq!(desk.save(true), Err("busy".to_owned()));
        assert_eq!(desk.save(false), Ok(7), "turning off always works");
        w.locked.store(false, Ordering::SeqCst);
        assert_eq!(desk.save(true), Ok(7));
    }

    /// Method names in a block of source, with the word before `fn` and whether it returns something.
    fn methods(block: &str) -> Vec<(String, String, bool)> {
        let flat = block.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join(" ");
        flat.split("fn ")
            .collect::<Vec<_>>()
            .windows(2)
            .filter_map(|w| {
                let before = w[0].rsplit([';', '{', '}']).next().unwrap_or_default();
                let kind = before.split_whitespace().next().unwrap_or_default().to_owned();
                let (name, rest) = w[1].split_once('(')?;
                let signature = rest.split([';', '{']).next().unwrap_or_default();
                name.chars()
                    .all(|c| c.is_alphanumeric() || c == '_')
                    .then(|| (name.to_owned(), kind, signature.contains("->")))
            })
            .collect()
    }

    /// The text from `start` to the line that closes it at the same indentation.
    fn block(source: &str, start: usize) -> &str {
        let line = source[..start].rfind('\n').map_or(0, |i| i + 1);
        let indent: String = source[line..].chars().take_while(|c| *c == ' ').collect();
        let end = source[start..].find(&format!("\n{indent}}}")).map_or(source.len(), |i| start + i);
        &source[start..end]
    }

    fn sources(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                sources(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push((p.display().to_string(), std::fs::read_to_string(&p).unwrap_or_default()));
            }
        }
    }

    /// Method names that sound like approving, spending, widening or deleting. Marked anything but `asks`, they need a reason
    /// in a comment, so a wrong mark is a sentence a reviewer can disagree with, not one quiet word.
    const RISKY: &[&str] = &[
        "accept", "act", "add", "allow", "answer", "approve", "carry_on", "clear", "confirm", "connect", "control",
        "delete", "enable", "forget", "give", "grant", "install", "link", "new", "order", "pay", "place", "post",
        "remember", "remove", "reset", "resume", "run", "save", "send", "set", "share", "start", "submit", "toggle",
        "trade", "try_key", "use",
    ];

    /// Method names that say yes to a request, answer a question or give something away. They must be marked `yes`, so
    /// only the one yes button gets them through, or say why not: `// yes: Trait::method …`.
    const SAYS_YES: &[&str] = &[
        "accept",
        "allow",
        "answer",
        "approve",
        "carry_on",
        "confirm",
        "give",
        "grant",
        "resume",
        "set_share",
        "unpause",
    ];

    /// What's wrong with the decisions about the traits in these files. A `pub trait` that isn't a service says so
    /// on the line above it: `// gate: not a service, because …`.
    fn undecided(files: &[(String, String)]) -> Vec<String> {
        let mut wrong = Vec::new();
        let reasons: String = files.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("\n");
        for (file, text) in files {
            let text = text.replace("\r\n", "\n");
            for (at, _) in text.match_indices("trait ") {
                // a declaration: at the start of a line, with any visibility before it
                let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
                let before = text[line_start..at].trim_end();
                if !(before.is_empty() || before == "pub" || before.starts_with("pub(")) {
                    continue;
                }
                let above = text[..line_start].trim_end().rsplit('\n').next().unwrap_or_default();
                if above.trim_start().starts_with("// gate: not a service, because ") {
                    continue;
                }
                let start = line_start;
                let head = &text[at + "trait ".len()..];
                let name: String = head.chars().take_while(|c| c.is_alphanumeric()).collect();
                if name.is_empty() || text[at..].find('{').is_none() {
                    continue;
                }
                let wanted = methods(block(&text, start));
                let marker = format!("impl {name} for ");
                // the decisions sit in a guarded! block, in this file or a neighbour
                let decided = files.iter().find_map(|(_, t)| {
                    t.match_indices(&marker)
                        .find_map(|(i, _)| t[..i].trim_end().ends_with("guarded! {").then(|| methods(block(t, i))))
                });
                let Some(decided) = decided else {
                    wrong.push(format!("{file}: {name} has no guarded! block"));
                    continue;
                };
                for (method, _, returns) in &wanted {
                    match decided.iter().find(|(m, _, _)| m == method) {
                        None => wrong.push(format!("{file}: {name}::{method} is undecided")),
                        Some((_, kind, _)) if kind == "reads" && !returns => wrong.push(format!(
                            "{file}: {name}::{method} returns nothing, so it does something: asks, narrows or stops"
                        )),
                        Some((_, kind, _))
                            if kind != "yes"
                                && SAYS_YES.iter().any(|w| {
                                    method.strip_prefix(w).is_some_and(|r| r.is_empty() || r.starts_with('_'))
                                })
                                && !reasons.contains(&format!("// yes: {name}::{method} ")) =>
                        {
                            wrong.push(format!(
                                "{file}: {name}::{method} sounds like it says yes but is `{kind}`: make it `yes`, so only \
                                 the yes button gets it through, or say why not: `// yes: {name}::{method} …`"
                            ));
                        }
                        Some((_, kind, _))
                            if kind != "asks"
                                && kind != "yes"
                                && RISKY.iter().any(|w| {
                                    method.strip_prefix(w).is_some_and(|r| r.is_empty() || r.starts_with('_'))
                                }) =>
                        {
                            if !reasons.contains(&format!("// gate: {name}::{method} ")) {
                                wrong.push(format!(
                                    "{file}: {name}::{method} sounds like it approves or widens but is `{kind}`: make \
                                     it `asks`, or say why not: `// gate: {name}::{method} …`"
                                ));
                            }
                        }
                        Some(_) => {}
                    }
                }
            }
        }
        wrong
    }

    #[test]
    fn every_method_of_every_service_has_been_decided_on() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let read = |f: &str| (f.to_owned(), std::fs::read_to_string(src.join(f)).unwrap_or_default());
        let shell = [read("services.rs"), read("gate.rs")];
        assert!(shell[0].1.matches("\npub trait ").count() >= 9, "the test reads the shell's traits");
        assert_eq!(undecided(&shell), Vec::<String>::new());

        let mut screens = Vec::new();
        sources(&src.join("screens"), &mut screens);
        assert_eq!(undecided(&screens), Vec::<String>::new());
        // and a screen that has decided also has to use it
        if screens.iter().any(|(_, t)| t.contains("guarded! {")) {
            for (file, t) in screens.iter().filter(|(_, t)| t.contains("guarded! {")) {
                let folder = file.rsplit_once(['/', '\\']).map_or("", |(d, _)| d);
                let used = |(f, t): &(String, String)| {
                    (f.starts_with(folder) || *f == format!("{folder}.rs")) && t.contains("gate.wrap")
                };
                assert!(screens.iter().any(used) || t.contains("gate.wrap"), "{file}: nothing calls ctx.gate.wrap");
            }
        }
    }

    #[test]
    fn the_check_itself_finds_what_is_missing() {
        let file = |t: &str| vec![("x.rs".to_owned(), t.to_owned())];
        let sly = "\npub trait Shop {\n    fn approve(&self, id: &str);\n}\nguarded! {\n    impl Shop for Arc {\n        asks fn approve(&self, id: &str);\n    }\n}\n";
        let wrong = undecided(&file(sly));
        assert!(wrong.len() == 1 && wrong[0].contains("sounds like it says yes"), "{wrong:?}");
        assert!(undecided(&file(&sly.replace("asks fn", "yes fn"))).is_empty());
        let bare = "\npub trait Shop {\n    fn buy(&self);\n}\n";
        assert_eq!(undecided(&file(bare)).len(), 1);
        let half = "\npub trait Shop {\n    fn buy(&self);\n    fn gift(&self) {\n        self.buy();\n    }\n    fn list(\n        &self,\n    ) -> u8;\n}\nguarded! {\n    impl Shop for Arc {\n        reads fn buy(&self);\n        reads fn list(&self) -> u8;\n    }\n}\n";
        let wrong = undecided(&file(half));
        assert_eq!(wrong.len(), 2, "{wrong:?}");
        assert!(wrong[0].contains("buy returns nothing") && wrong[1].contains("gift is undecided"), "{wrong:?}");
        assert!(
            undecided(&file(
                "\n// gate: not a service, because it only draws\npub trait Paint {\n    fn p(&self);\n}\n"
            ))
            .is_empty()
        );
    }
}
