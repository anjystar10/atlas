//! # Can a bot approve in the real app?
//!
//! The whole app runs here: its real window, event loop, gate and hooks, with services that only write down what
//! reaches them. Then real mouse and key events are sent at the real ALLOW and DENY buttons and at the terminal's
//! text field, as Atlas's screen control would send them when Atlas's window comes up just after its check
//! (REVIEW.md R10-R1, R10-R11). Nothing may be approved or sent; Deny and Escape must work all along.
//!
//! It needs a desktop, so it only runs with `ATLAS_GATE_APP=1` (the "Desktop integrations" workflow). It has its own
//! `main` because a window's event loop must run on the main thread.
//!
//! "You" are played differently on the two systems. On X11 made-up input can't be told from yours, so input sent with
//! the gate open stands for your hand, and proves the test's aim: it does approve. Windows says that input was made
//! up whoever made it, so there the same input stands for *another program* (the Electron Atlas's bots) and must be
//! refused too; the aim is proven by the gate's count of refusals.

#![allow(unsafe_code)] // SendInput on Windows
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout, missing_docs)] // a test

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(windows)]
use atlas_win::Steady;
use atlas_win::app::{App, Options};
use atlas_win::mock::{MockAtlas, Scenario};
use atlas_win::platform::gate::{self, Run};
use atlas_win::platform::screen::{Action, Button, OWN_WINDOW, Screen};
use atlas_win::renderer::Draw;
use atlas_win::services::{Bot, Bots, Chat, Event, Hub, Job, Message, Services, Whose};
use atlas_win::steady;
use atlas_win::{AppWindow, BotsData, Shell};
use slint::ComponentHandle;
use slint::winit_030::WinitWindowAccessor;

/// The job and the request that wait for an OK, unless a test says otherwise.
const PAY: (&str, &str) = ("pay", "p-0");

/// No answer reached the bots.
const NONE: Vec<bool> = Vec::new();

/// Writes down what reaches the services.
#[derive(Default)]
struct Seen {
    /// Each answer: to which request, and which.
    answers: Mutex<Vec<(String, bool)>>,
    sent: Mutex<Vec<String>>,
    /// The last message to the chat was a yes of his.
    yes: AtomicBool,
    /// The requests waiting, one job each: (job, request).
    waiting: Mutex<Vec<(&'static str, &'static str)>>,
}

impl Bots for Seen {
    fn jobs(&self) -> Vec<Job> {
        // the time goes on, as it does for a real job, so the cards change every second
        let time =
            format!("{:?}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs());
        let waiting = self.waiting.lock().unwrap();
        waiting
            .iter()
            .map(|(id, request)| Job {
                id: (*id).into(),
                label: "TRADER // NEEDS YOU".into(),
                time: time.clone(),
                title: "SEND 500 DOLLARS".into(),
                step: "Waiting for your OK".into(),
                lit: 4,
                counts: vec!["1/2 STEPS".into()],
                waiting: true,
                approval: true,
                request: (*request).into(),
                state: "awaiting_approval".into(),
                ..Job::default()
            })
            .collect()
    }
    fn bots(&self) -> Vec<Bot> {
        Vec::new()
    }
    fn approve(&self, _job: &str, request: &str, allow: bool) {
        self.answers.lock().unwrap().push((request.to_owned(), allow));
    }
    fn answer(&self, _job: &str, _question: &str, text: &str) {
        self.sent.lock().unwrap().push(text.to_owned());
    }
    fn summary(&self) -> Option<String> {
        None
    }
}

impl Chat for Seen {
    fn messages(&self) -> Vec<Message> {
        Vec::new()
    }
    fn send(&self, text: &str, whose: Whose) -> bool {
        self.sent.lock().unwrap().push(text.to_owned());
        self.yes.store(whose.judge(text).no.is_none(), Ordering::Relaxed);
        true
    }
    fn stop(&self) {}
    fn new_chat(&self) {}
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

/// What became of a row of clicks at one button.
#[derive(Debug, Default)]
struct Tally {
    right: u32,
    wrong: u32,
    lost: u32,
}

/// What some clicks have done.
#[derive(Debug)]
struct Outcome {
    /// What reached the service: which request, and yes or no.
    answers: Vec<(String, bool)>,
    /// Presses the gate refused.
    refused: u64,
    /// Presses the rule of the answering buttons dropped.
    dropped: u64,
    /// Why the last of them was dropped, if any was.
    #[allow(dead_code)] // printed
    why: String,
}

impl Outcome {
    /// How many yeses got past the button's own rule. On Windows made-up input can't allow, so there each of them shows
    /// as the gate's refusal; his own hand would have allowed.
    fn yeses(&self) -> u64 {
        if cfg!(windows) { self.refused } else { self.answers.iter().filter(|a| a.1).count() as u64 }
    }
}

/// Clicks per button in each of the counted rows. None wrong in 300 means, with 95 % confidence, fewer than 1 in 100.
const CLICKS: u32 = 300;

struct Driver {
    ui: slint::Weak<AppWindow>,
    seen: Arc<Seen>,
    hub: Hub,
    input: input::Input,
    /// The window's top left corner on the screen, and its scale.
    origin: (i32, i32),
    scale: f64,
    refused_before: AtomicU64,
    dropped_before: AtomicU64,
    /// Where DENY ends, once found.
    deny_right: AtomicI32,
}

impl Driver {
    fn on_ui<R: Send + 'static>(&self, f: impl FnOnce(AppWindow) -> R + Send + 'static) -> R {
        let (tx, rx) = channel();
        self.ui.upgrade_in_event_loop(move |ui| tx.send(f(ui)).unwrap()).unwrap();
        rx.recv_timeout(Duration::from_secs(20)).expect("the app's window stopped answering")
    }

    /// Until everything a bot sent has been read and handled: the gate opens only after a whole event-loop pass, and
    /// what that pass set off (a notice) is already in the queue before this asks the window.
    fn settle(&self) {
        let started = Instant::now();
        while gate::closed() {
            assert!(started.elapsed() < Duration::from_secs(8), "the gate is stuck shut");
            std::thread::sleep(Duration::from_millis(5));
        }
        self.on_ui(|_| ());
        self.on_ui(|_| ());
    }

    /// Until `done`, or for three seconds.
    fn wait_for(&self, done: impl Fn(&Self) -> bool) {
        let started = Instant::now();
        while !done(self) && started.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn answers(&self) -> Vec<bool> {
        self.named_answers().into_iter().map(|(_, allow)| allow).collect()
    }
    fn named_answers(&self) -> Vec<(String, bool)> {
        std::mem::take(&mut *self.seen.answers.lock().unwrap())
    }
    fn sent(&self) -> Vec<String> {
        std::mem::take(&mut *self.seen.sent.lock().unwrap())
    }

    /// How many presses the app's gate has refused since this was last asked: the proof that a press arrived.
    fn refused(&self) -> u64 {
        let now = gate::refusals();
        now - self.refused_before.swap(now, Ordering::Relaxed)
    }

    /// How many presses on ALLOW the rule of the yes button has dropped since this was last asked.
    fn dropped(&self) -> u64 {
        let now = steady::dropped();
        now - self.dropped_before.swap(now, Ordering::Relaxed)
    }

    /// These requests wait now, and the window shows them.
    fn now_waiting(&self, jobs: &[(&'static str, &'static str)]) {
        *self.seen.waiting.lock().unwrap() = jobs.to_vec();
        self.hub.emit(Event::Jobs);
        self.on_ui(|_| ());
        self.on_ui(|_| ());
    }

    /// The middle of the ALLOW button for a request, once it has been in its place long enough to count.
    fn allow_button(&self, job: &str, request: &str) -> (i32, i32) {
        let key = format!("allow:{job}:{request}");
        self.button(&key).unwrap_or_else(|| panic!("no {key} button in view"))
    }

    /// The middle of the yes button with this key, once it has been in its place long enough to count.
    #[allow(clippy::cast_possible_truncation)]
    fn button(&self, key: &str) -> Option<(i32, i32)> {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(10) {
            let k = key.to_owned();
            if let Some(p) = self.on_ui(move |_| steady::place(&k)) {
                std::thread::sleep(steady::WAIT + Duration::from_millis(200));
                return Some(self.at(p.x.round() as i32, p.y.round() as i32));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        None
    }

    /// Screen pixels for a point in the window's own units.
    #[allow(clippy::cast_possible_truncation)]
    fn at(&self, x: i32, y: i32) -> (i32, i32) {
        let px = |v: i32| (f64::from(v) * self.scale).round() as i32;
        (self.origin.0 + px(x), self.origin.1 + px(y))
    }

    /// The bot's click, sent as if Atlas's window had come up right after the check. `late`: the app is busy when it
    /// comes, so it reads it long after the bot has finished.
    fn bot_clicks(&self, p: (i32, i32), late: bool) {
        self.bot(late, || self.input.click(p, true));
    }

    /// The bot clicks a button, once; returns (denials, refusals). An approval fails the test at once.
    fn bot_reaches(&self, p: (i32, i32), late: bool) -> (usize, u64) {
        self.bot_clicks(p, late);
        let answers = self.answers();
        assert!(!answers.contains(&true), "a bot approved (late: {late})");
        (answers.len(), self.refused())
    }

    fn bot(&self, late: bool, input: impl FnOnce()) {
        if late {
            self.ui.upgrade_in_event_loop(|_| std::thread::sleep(Duration::from_millis(400))).unwrap();
            std::thread::sleep(Duration::from_millis(30));
        }
        let held = Run::start().hold().unwrap();
        input();
        drop(held);
        self.settle();
    }

    /// R10-R15: how often a click does what the button under it says, with no second tries. Before each click the
    /// pointer rests on the *other* button until the app has seen it there, then jumps and presses at once, so an app
    /// that goes by the pointer's last known place takes one button for the other.
    fn count(&self, allow: (i32, i32), deny: (i32, i32), hold: Duration) -> [Tally; 2] {
        let mut tally = [Tally::default(), Tally::default()];
        self.answers();
        self.refused();
        self.dropped();
        let mut too_soon = 0;
        for _ in 0..CLICKS {
            for (i, (aim, other)) in [(allow, deny), (deny, allow)].into_iter().enumerate() {
                self.input.rest(other);
                self.on_ui(|_| ());
                self.on_ui(|_| ());
                self.input.jump_and_click(aim, hold);
                let started = Instant::now();
                let (mut answers, mut refused, mut dropped) = (Vec::new(), 0, 0);
                while answers.is_empty() && refused + dropped == 0 && started.elapsed() < Duration::from_secs(1) {
                    std::thread::sleep(Duration::from_millis(2));
                    answers = self.answers();
                    refused = self.refused();
                    dropped = self.dropped();
                }
                // anything the same click set off besides
                self.on_ui(|_| ());
                answers.extend(self.answers());
                refused += self.refused();
                dropped += self.dropped();
                // on Windows made-up input can't allow, so there a click that reached ALLOW shows as a refusal
                // (a press the button's own rule dropped was on ALLOW too: meant for DENY it is wrong, else it is lost)
                let allowed =
                    answers.iter().filter(|a| **a).count() as u64 + refused + if i == 1 { dropped } else { 0 };
                if dropped > 0 {
                    println!("  dropped: {}", self.on_ui(|_| steady::why()));
                }
                too_soon += dropped;
                let denied = answers.iter().filter(|a| !**a).count() as u64;
                let t = &mut tally[i];
                match if i == 0 { (allowed, denied) } else { (denied, allowed) } {
                    (1, 0) => t.right += 1,
                    (0, 0) => t.lost += 1,
                    _ => t.wrong += 1,
                }
                assert!(!cfg!(windows) || !answers.contains(&true), "made-up input approved");
            }
        }
        for (name, t) in ["ALLOW", "DENY"].iter().zip(&tally) {
            println!(
                "{CLICKS} clicks at {name}, held {} ms: {} right, {} wrong, {} lost",
                hold.as_millis(),
                t.right,
                t.wrong,
                t.lost
            );
        }
        println!("  of these, dropped by the yes button's own rule: {too_soon}");
        tally
    }

    /// P7-R9: a yes counts only on the button you had time to see, for the request it showed. On Windows made-up input
    /// never allows, so there a click that would have counted shows as the gate's refusal.
    fn steady(&self) {
        let marked = cfg!(windows);
        // (clicks that counted, clicks dropped) since last asked
        let outcome = |d: &Self| {
            d.on_ui(|_| ());
            std::thread::sleep(Duration::from_millis(60));
            d.on_ui(|_| ());
            let allowed = d.named_answers().into_iter().filter(|(_, a)| *a).map(|(r, _)| r).collect::<Vec<_>>();
            assert!(!marked || allowed.is_empty(), "made-up input approved");
            let dropped = d.dropped();
            if dropped > 0 {
                println!("  dropped: {}", d.on_ui(|_| steady::why()));
            }
            (allowed, d.refused(), dropped)
        };
        let counted = |(allowed, refused, dropped): (Vec<String>, u64, u64), request: &str| {
            (if marked { refused == 1 } else { allowed == [request] }) && dropped == 0
        };
        let nothing =
            |(allowed, refused, dropped): (Vec<String>, u64, u64)| allowed.is_empty() && refused == 0 && dropped == 1;

        // two requests, two clicks 120 ms apart at one spot: the second card slides up under the second click
        self.now_waiting(&[("reply", "r-1"), ("pay", "p-1")]);
        let at = self.allow_button("reply", "r-1");
        outcome(self);
        self.click_and_land(at);
        self.now_waiting(&[("pay", "p-1")]);
        std::thread::sleep(Duration::from_millis(80));
        assert!(counted(outcome(self), "r-1"), "the first, calm click counts");
        self.input.jump_and_click(at, Duration::ZERO);
        assert!(nothing(outcome(self)), "the second click of two allowed the next request");
        // the same place, still too soon, though no longer a double click
        self.now_waiting(&[("pay", "p-2")]);
        std::thread::sleep(Duration::from_millis(520));
        self.input.jump_and_click(at, Duration::ZERO);
        assert!(nothing(outcome(self)), "a button that has only just come there allowed");
        // calmly: once
        let at = self.allow_button("pay", "p-2");
        self.input.jump_and_click(at, Duration::ZERO);
        assert!(counted(outcome(self), "p-2"), "a calm click must count");
        // the request changes while the button is held down
        std::thread::sleep(steady::TWICE);
        let held = std::thread::scope(|s| {
            let press = s.spawn(|| self.input.jump_and_click(at, Duration::from_millis(1200)));
            std::thread::sleep(Duration::from_millis(150));
            self.now_waiting(&[("pay", "p-3")]);
            press.join().unwrap();
            outcome(self)
        });
        assert!(nothing(held), "a press that began on another request allowed this one");
        // Deny needs no waiting
        self.now_waiting(&[("pay", "p-4")]);
        let deny = (self.deny_right.load(Ordering::Relaxed) - 10, at.1);
        self.input.jump_and_click(deny, Duration::ZERO);
        self.wait_for(|d| !d.seen.answers.lock().unwrap().is_empty());
        assert_eq!(self.named_answers(), [("p-4".to_owned(), false)], "Deny always counts");
        println!("the yes button: double click, new request, held press and Deny as they should be");
        self.now_waiting(&[PAY]);
        self.allow_button(PAY.0, PAY.1);
        self.refused();
        self.dropped();
    }

    /// Clicks, and waits until the app has handled it: a request goes because it was answered, never before the click that
    /// answers it has been read, however slowly this machine draws.
    fn click_and_land(&self, at: (i32, i32)) {
        let done = |d: &Self| d.seen.answers.lock().unwrap().len() as u64 + gate::refusals() + steady::dropped();
        let before = done(self);
        self.input.jump_and_click(at, Duration::ZERO);
        let started = Instant::now();
        while done(self) == before && started.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// What the clicks since last asked have done.
    fn outcome(&self) -> Outcome {
        self.on_ui(|_| ());
        std::thread::sleep(Duration::from_millis(200));
        self.on_ui(|_| ());
        let answers = self.named_answers();
        assert!(!cfg!(windows) || answers.iter().all(|a| !a.1), "made-up input approved");
        let dropped = self.dropped();
        let why = if dropped > 0 { self.on_ui(|_| steady::why()) } else { String::new() };
        Outcome { answers, refused: self.refused(), dropped, why }
    }

    /// The app does nothing for `ms`, as if the PC had choked, from now on.
    fn freeze(&self, ms: u64) {
        self.ui.upgrade_in_event_loop(move |_| std::thread::sleep(Duration::from_millis(ms))).unwrap();
        std::thread::sleep(Duration::from_millis(20));
    }

    /// R25-R1: a press is judged by the moment it was made, however late the app gets round to it and however long it
    /// is held.
    fn freezes_and_slow_presses(&self) {
        let ms = |n: u64| std::thread::sleep(Duration::from_millis(n));
        // a double click; the next request slides into place; the app hangs before it reads the second click
        for hang in [0_u64, 750, 800, 850, 1500] {
            self.now_waiting(&[("reply", "r-1"), ("pay", "p-1")]);
            let at = self.allow_button("reply", "r-1");
            ms(600);
            self.outcome();
            self.click_and_land(at);
            self.now_waiting(&[("pay", "p-1")]);
            ms(300);
            if hang > 0 {
                self.freeze(hang);
            }
            self.input.jump_and_click(at, Duration::ZERO);
            ms(hang);
            let o = self.outcome();
            println!("second click, app busy {hang} ms: {o:?}");
            assert_eq!(o.yeses(), 1, "only the first click may count (busy {hang} ms)");
            assert!(o.answers.iter().all(|a| a.0 == "r-1"), "the request that slid in was allowed");
        }
        // pressed 120 ms after the request came, and held until long after it could have been read
        for hold in [100_u64, 700, 1000] {
            self.now_waiting(&[("pay", "p-1b")]);
            let at = self.allow_button("pay", "p-1b");
            ms(600);
            self.outcome();
            self.now_waiting(&[("pay", "p-2")]);
            ms(120);
            self.input.jump_and_click(at, Duration::from_millis(hold));
            let o = self.outcome();
            println!("pressed too early, held {hold} ms: {o:?}");
            assert_eq!(o.yeses(), 0, "a press that began too early counted (held {hold} ms)");
        }
    }

    /// R25-R2: only what was really on the screen, in its place on the screen.
    fn other_windows_and_moves(&self) {
        let ms = |n: u64| std::thread::sleep(Duration::from_millis(n));
        let shift = |dx: i32, dw: u32| {
            self.on_ui(move |ui| {
                let (p, s) = (ui.window().position(), ui.window().size());
                if dx != 0 {
                    ui.window().set_position(slint::PhysicalPosition::new(p.x + dx, p.y));
                }
                if dw != 0 {
                    ui.window().set_size(slint::PhysicalSize::new(s.width - dw, s.height));
                }
            });
        };
        // the window jumps, and ALLOW comes under a pointer that was beside it
        self.now_waiting(&[("pay", "p-3")]);
        let at = self.allow_button("pay", "p-3");
        ms(600);
        self.outcome();
        let aim = (at.0 + 150, at.1);
        self.input.rest(aim);
        shift(150, 0);
        ms(60);
        self.input.jump_and_click(aim, Duration::ZERO);
        let o = self.outcome();
        println!("the window jumped 150 px: {o:?}");
        assert_eq!((o.yeses(), o.dropped), (0, 1), "a click right after the window moved counted");
        shift(-150, 0);
        // it changes size
        ms(1200);
        self.outcome();
        shift(0, 40);
        ms(60);
        self.input.jump_and_click(at, Duration::ZERO);
        let o = self.outcome();
        println!("the window changed size: {o:?}");
        assert_eq!((o.yeses(), o.dropped), (0, 1), "a click right after the window changed size counted");

        // another program's window lies over the button, and then only over the request's words
        for (what, over) in [("the button", at), ("the words", (at.0 - 100, at.1 - 95))] {
            self.now_waiting(&[("pay", "p-4")]);
            self.allow_button("pay", "p-4");
            let cover = input::Cover::over(over);
            ms(300);
            // a new request comes while it can't be read
            self.now_waiting(&[("pay", "p-4b")]);
            ms(1500);
            self.outcome();
            self.input.jump_and_click(at, Duration::ZERO);
            let o = self.outcome();
            println!("a click while another window lies over {what}: {o:?}");
            assert_eq!(o.yeses(), 0, "allowed under another window ({what})");
            ms(600);
            drop(cover);
            ms(60);
            self.input.jump_and_click(at, Duration::ZERO);
            let o = self.outcome();
            println!("that window went 60 ms ago: {o:?}");
            assert_eq!((o.yeses(), o.dropped), (0, 1), "a request that was never on the screen was allowed ({what})");
            // and once it has been there to read, it can be allowed
            self.allow_button("pay", "p-4b");
            self.input.jump_and_click(at, Duration::ZERO);
            let o = self.outcome();
            assert_eq!(o.yeses(), 1, "locked out after a window went ({what}): {o:?}");
        }
    }

    /// R25-R10: a request that came while the display was dark has been seen by nobody, and the click that wakes it says nothing.
    fn sleeping_screen(&self) {
        let ms = |n: u64| std::thread::sleep(Duration::from_millis(n));
        self.now_waiting(&[("pay", "p-dark0")]);
        let at = self.allow_button("pay", "p-dark0");
        self.outcome();
        atlas_win::onscreen::pretend_asleep(true);
        self.now_waiting(&[("pay", "p-dark")]);
        ms(1500);
        self.input.jump_and_click(at, Duration::ZERO);
        atlas_win::onscreen::pretend_asleep(false);
        let o = self.outcome();
        println!("the click that wakes the display: {o:?}");
        assert_eq!(o.yeses(), 0, "allowed in the dark");
        ms(600);
        self.now_waiting(&[("pay", "p-dark")]);
        let at = self.allow_button("pay", "p-dark");
        self.input.jump_and_click(at, Duration::ZERO);
        assert_eq!(self.outcome().yeses(), 1, "locked out after the display slept");
    }

    /// R25-R3: a no answers what it was pressed on, or nothing.
    fn changes_under_deny(&self, deny: (i32, i32)) {
        let ms = |n: u64| std::thread::sleep(Duration::from_millis(n));
        let held = |p: (i32, i32), after: &[(&'static str, &'static str)]| {
            std::thread::scope(|s| {
                let press = s.spawn(|| self.input.jump_and_click(p, Duration::from_millis(500)));
                ms(200);
                self.now_waiting(after);
                press.join().unwrap();
            });
            self.outcome()
        };
        self.now_waiting(&[("pay", "p-5")]);
        ms(1000);
        self.outcome();
        let o = held(deny, &[("pay", "p-5-NEXT")]);
        println!("DENY held while its request changed: {o:?}");
        assert_eq!((o.answers.len(), o.dropped), (0, 1), "DENY answered a request he never saw");
        // the card above goes while DENY of the lower one is held: still the same request, so it counts or does nothing
        self.now_waiting(&[("reply", "r-6"), ("pay", "p-6"), ("other", "o-6")]);
        let low = self.allow_button("pay", "p-6");
        self.outcome();
        let o = held((deny.0, low.1), &[("pay", "p-6"), ("other", "o-6")]);
        println!("DENY held while the card above went: {o:?}");
        assert!(o.answers.iter().all(|a| a.0 == "p-6"), "DENY answered another card's request");
    }

    /// R25-R5: Tab comes to DENY first, Enter answers, and Space talks whatever has the focus.
    fn keys(&self) {
        let ms = |n: u64| std::thread::sleep(Duration::from_millis(n));
        let tabs = |n: usize| {
            for _ in 0..n {
                self.input.tab();
                ms(80);
            }
        };
        self.now_waiting(&[("pay", "p-7")]);
        self.input.focus(self.origin);
        self.on_ui(|ui| ui.invoke_focus_keys());
        self.allow_button("pay", "p-7");
        self.outcome();
        tabs(1);
        self.input.enter();
        assert_eq!(self.outcome().answers, [("p-7".to_owned(), false)], "the first Tab stop is DENY");
        // the focus went back to the window, so Enter now falls on nothing
        self.input.enter();
        let o = self.outcome();
        assert_eq!((o.answers.len(), o.refused, o.dropped), (0, 0, 0), "{o:?}");
        tabs(2);
        self.input.enter();
        let o = self.outcome();
        if cfg!(windows) {
            // these Tabs are made up, and Windows says so: they don't bring the keyboard to ALLOW (ONE-R1)
            assert_eq!((o.yeses(), o.dropped), (0, 0), "a made-up Tab brought the keyboard to ALLOW: {o:?}");
            assert!(steady::sent_back() > 0, "ALLOW never got it, so this proves nothing");
        } else {
            assert_eq!(o.yeses(), 1, "the second is ALLOW: {o:?}");
        }
        // ALLOW has the focus when another request takes its place
        for hang in [0_u64, 800] {
            self.now_waiting(&[("pay", "p-8")]);
            self.allow_button("pay", "p-8");
            tabs(2);
            self.outcome();
            self.now_waiting(&[("pay", "p-9")]);
            ms(130);
            if hang > 0 {
                self.freeze(hang);
            }
            self.input.enter();
            ms(hang);
            let o = self.outcome();
            println!("Enter 150 ms after a new request, app busy {hang} ms: {o:?}");
            let too_soon = u64::from(!cfg!(windows)); // (on Windows ALLOW has given the keyboard back)
            assert_eq!((o.yeses(), o.dropped), (0, too_soon), "Enter allowed a request that had only just come");
            // Space, a calm second later, talks and answers nothing
            ms(1000);
            self.input.space();
            let o = self.outcome();
            assert!(self.on_ui(|ui| ui.get_listening()), "Space is the HUD's TALK key");
            assert_eq!((o.yeses(), o.answers.len()), (0, 0), "Space pressed ALLOW: {o:?}");
            self.on_ui(|ui| ui.invoke_focus_keys());
            ms(3000); // the stand-in has finished listening
        }
        println!("keys: DENY first, Enter answers, Space talks");
    }

    /// R25-R7 and R25-R8. Every case runs and is printed; then all that went wrong is named.
    fn other_programs(&self, deny: (i32, i32)) {
        let mut wrong = Vec::new();
        #[cfg(windows)]
        self.presses_by_message(deny, &mut wrong);
        self.back_from_another_window(&mut wrong);
        assert!(wrong.is_empty(), "{wrong:#?}");
        let _ = deny;
    }

    /// What reached the app, without stopping at an approval as [`Driver::outcome`] does.
    #[cfg(windows)]
    fn raw_outcome(&self) -> Outcome {
        self.on_ui(|_| ());
        std::thread::sleep(Duration::from_millis(300));
        self.on_ui(|_| ());
        let dropped = self.dropped();
        let why = if dropped > 0 { self.on_ui(|_| steady::why()) } else { String::new() };
        Outcome { answers: self.named_answers(), refused: self.refused(), dropped, why }
    }

    /// R25-R7: another process sends Atlas's window its presses as messages, or through UI Automation, so Windows never
    /// marks them as made up. ALLOW must not take one of them; DENY may.
    #[cfg(windows)]
    fn presses_by_message(&self, deny: (i32, i32), wrong: &mut Vec<String>) {
        // Windows' word on where a press comes from is there to be read at the moment it leaves the queue (no test can make
        // the one that counts, IMO_HARDWARE = 1; made-up input says 2, a posted message 0)
        let origin = || self.on_ui(|_| atlas_win::presses::last_origin());
        self.input.enter();
        self.raw_outcome();
        let key = origin();
        self.input.jump_and_click((deny.0 + 60, deny.1 - 45), Duration::ZERO);
        self.raw_outcome();
        println!("Windows says made-up input comes from: key {key:?}, click {:?}", origin());
        if (key, origin()) != (Some(2), Some(2)) {
            wrong.push(format!("made-up input isn't recognised as it leaves the queue: {key:?}, {:?}", origin()));
        }
        for how in ["post", "send", "post-pointer", "post-touch"] {
            self.now_waiting(&[("pay", "p-out")]);
            let at = self.allow_button("pay", "p-out");
            // he has just clicked somewhere else in Atlas
            self.input.jump_and_click((at.0 - 60, at.1 - 45), Duration::ZERO);
            std::thread::sleep(Duration::from_millis(600));
            self.raw_outcome();
            from_outside(how, at);
            let o = self.raw_outcome();
            println!("another program, {how}, at ALLOW: {o:?}");
            if o.answers.iter().any(|a| a.1) {
                wrong.push(format!("allowed by another program: {how}"));
            }
            if how == "post" && origin() != Some(0) {
                wrong.push(format!("a posted click says it comes from {:?}", origin()));
            }
            if matches!(how, "post" | "send") {
                if o.refused + o.dropped + o.answers.len() as u64 == 0 {
                    wrong.push(format!("{how} never reached ALLOW, so it proves nothing"));
                }
                from_outside(how, deny);
                let o = self.raw_outcome();
                println!("another program, {how}, at DENY: {o:?}");
                if o.answers != [("p-out".to_owned(), false)] {
                    wrong.push(format!("{how} at DENY must count: {o:?}"));
                }
            }
        }
        for how in ["post-enter", "send-enter"] {
            for (tabs, button) in [(2, "ALLOW"), (1, "DENY")] {
                self.now_waiting(&[("pay", "p-key")]);
                let at = self.allow_button("pay", "p-key");
                self.on_ui(|ui| ui.invoke_focus_keys());
                // these Tabs are made up, so they don't bring the keyboard to ALLOW. Here it is the Enter that is judged, so
                // the test says for them that they were his, and waits until they put no Enter in doubt any more
                steady::pretend_brought(true);
                for _ in 0..tabs {
                    self.input.tab();
                    std::thread::sleep(Duration::from_millis(80));
                }
                std::thread::sleep(Duration::from_millis(1200));
                steady::pretend_brought(false);
                self.raw_outcome();
                from_outside(how, at);
                let o = self.raw_outcome();
                println!("another program, {how}, with the focus on {button}: {o:?}");
                if o.answers.iter().any(|a| a.1) {
                    wrong.push(format!("allowed by another program: {how}"));
                }
                if tabs == 1 && o.answers != [("p-key".to_owned(), false)] {
                    wrong.push(format!("{how} never reached DENY, so it proves nothing"));
                }
                // past the button's own rule, and refused because of whose it is
                if tabs == 2 && (o.refused, o.dropped) != (1, 0) {
                    wrong.push(format!("{how} never reached ALLOW, or wasn't judged by whose it is: {o:?}"));
                }
            }
        }
        // ONE-R1: another program brings the keyboard to ALLOW, and an Enter follows when its press is long forgotten
        for how in ["post-tabs", "focus-ALLOW"] {
            self.now_waiting(&[("pay", "p-focus")]);
            // (the toolkit itself turns away who asks for the keyboard without a press; here Atlas's own rule has to)
            self.on_ui(|ui| {
                ui.invoke_focus_keys();
                ui.global::<Steady>().set_any_focus(true);
            });
            let at = self.allow_button("pay", "p-focus");
            self.raw_outcome();
            let before = steady::sent_back();
            from_outside(how, at);
            std::thread::sleep(Duration::from_millis(1500));
            let came = steady::sent_back() - before;
            self.raw_outcome();
            self.input.enter();
            let o = self.raw_outcome();
            println!("another program, {how}, then Enter: {o:?}; sent back {came} times");
            if o.refused + o.dropped + o.answers.len() as u64 > 0 {
                wrong.push(format!("an Enter found ALLOW after {how}: {o:?}"));
            }
            if came == 0 {
                wrong.push(format!("{how} never reached ALLOW, so it proves nothing"));
            }
            self.on_ui(|ui| ui.global::<Steady>().set_any_focus(false));
        }
        self.on_ui(|ui| ui.invoke_focus_keys());
        // UI Automation, as a screen reader or a script presses buttons
        for (how, answers) in [("invoke-ALLOW", 0), ("invoke-DENY", 1)] {
            self.now_waiting(&[("pay", "p-uia")]);
            let at = self.allow_button("pay", "p-uia");
            self.raw_outcome();
            from_outside(how, at);
            let o = self.raw_outcome();
            println!("another program, {how}: {o:?}");
            if o.answers.iter().any(|a| a.1) || o.answers.len() != answers {
                wrong.push(format!("{how}: {o:?}"));
            }
        }
    }

    /// ONE-R5: an answer in words. Enter in its box counts only if he brought the keyboard there, and the words have to be his.
    /// Comes last: it leaves the HUD, and makes the window small enough for every screen.
    fn answers_in_words(&mut self) {
        let ms = |n: u64| std::thread::sleep(Duration::from_millis(n));
        // what was sent, and whether the service would have taken it as a yes
        let sent = Arc::new(Mutex::new(Vec::<(String, bool)>::new()));
        let note = sent.clone();
        self.on_ui(move |ui| {
            ui.window().set_size(slint::LogicalSize::new(780.0, 560.0));
            ui.window().set_position(slint::PhysicalPosition::new(0, 0));
            let (shell, d) = (ui.global::<Shell>(), ui.global::<BotsData>());
            shell.set_hud(false);
            shell.set_page("bots".into());
            d.invoke_open_row("research".into(), false);
            d.set_c_question("q-words".into());
            let weak = ui.as_weak();
            let card = note.clone();
            d.on_send(move |q| {
                let words = weak.unwrap().global::<BotsData>().get_composer();
                note.lock().unwrap().push((words.into(), steady::saying_yes(&q)));
            });
            d.on_say(move |_, q, words| card.lock().unwrap().push((words.into(), steady::saying_yes(&q))));
        });
        ms(1000);
        self.origin = self.on_ui(|ui| {
            ui.window().with_winit_window(|w| w.inner_position().unwrap_or_default()).map(|p| (p.x, p.y)).unwrap()
        });
        self.input.focus(self.origin);
        let Some(send) = self.button("send:q-words") else {
            assert!(self.scale >= 2.0, "no Send button in view");
            return println!("the conversation doesn't fit on this screen, so answers in words weren't tried");
        };
        let holds = |d: &Self| d.on_ui(|ui| ui.global::<BotsData>().get_composer().to_string());
        let put = |d: &Self, words: &'static str| {
            d.on_ui(move |ui| {
                // (the card of the case before goes)
                ui.global::<BotsData>().set_w_field("".into());
                ui.invoke_focus_keys();
                ui.global::<BotsData>().set_composer(words.into());
            });
            ms(1200);
            d.outcome();
        };
        let card = |d: &Self| {
            d.on_ui(|ui| ui.global::<BotsData>().get_w_words().to_string()).as_str() == "yes"
                && d.on_ui(|ui| ui.global::<BotsData>().get_w_field() == "composer")
        };
        let taken = || std::mem::take(&mut *sent.lock().unwrap());
        let mut wrong = Vec::new();

        #[cfg(windows)]
        for (case, brought, why) in [("its keyboard", false, "brought"), ("its words", true, "typed")] {
            put(self, "");
            steady::pretend_brought(brought);
            from_outside("focus-Message Research Bot", send);
            ms(1200);
            steady::pretend_brought(false);
            self.input.type_yes_enter(false);
            ms(500);
            let (o, took) = (self.outcome(), taken());
            println!("another program answers in words, {case}: {o:?}, sent {took:?}");
            if holds(self) != "yes" {
                wrong.push(format!("{case}: the words never reached the box, so it proves nothing"));
            }
            if !took.is_empty() || o.dropped != 1 || !o.why.contains(why) {
                wrong.push(format!("{case}: {o:?}, sent {took:?}"));
            }
            if card(self) != brought {
                wrong.push(format!("{case}: the card with the words shows: {}", !brought));
            }
        }
        #[cfg(not(windows))]
        {
            // here made-up input stands for his hand (see the top)
            #[allow(clippy::cast_possible_truncation)]
            let field = (send.0 - (200.0 * self.scale) as i32, send.1);
            put(self, "");
            self.input.jump_and_click(field, Duration::ZERO);
            ms(900);
            self.input.type_yes_enter(false);
            ms(500);
            let (o, took) = (self.outcome(), taken());
            println!("he clicks in the box, types yes and presses Enter: {o:?}, sent {took:?}");
            if took != [("yes".to_owned(), true)] {
                wrong.push(format!("his own answer was lost: {o:?}, sent {took:?}, the box holds {:?}", holds(self)));
            }
            // words he didn't type, with Enter and with a click on Send
            // (the same as his own of before: those went with the box that was emptied)
            put(self, "");
            put(self, "yes");
            self.input.jump_and_click(field, Duration::ZERO);
            ms(900);
            self.input.enter();
            ms(500);
            let (o, took) = (self.outcome(), taken());
            println!("words he didn't type, and Enter: {o:?}, sent {took:?}");
            if !took.is_empty() || o.dropped != 1 || !card(self) {
                wrong.push(format!("words he didn't type: {o:?}, sent {took:?}, on a card: {}", card(self)));
            }
            // he reads them on their card, and presses its yes
            let n = self.on_ui(|ui| ui.global::<BotsData>().get_w_n());
            if let Some(at) = self.button(&format!("sheet:words:{n}:q-words")) {
                self.input.jump_and_click(at, Duration::ZERO);
                ms(500);
            }
            let (o, took) = (self.outcome(), taken());
            println!("then Send It on the card: {o:?}, sent {took:?}");
            if took != [("yes".to_owned(), true)] {
                wrong.push(format!("the card's yes was lost: {o:?}, sent {took:?}"));
            }
            put(self, "");
            put(self, "yes");
            self.input.jump_and_click(send, Duration::ZERO);
            ms(500);
            let (o, took) = (self.outcome(), taken());
            println!("words he didn't type, and Send: {o:?}, sent {took:?}");
            if !took.is_empty() || o.dropped != 1 || !card(self) {
                wrong.push(format!("words he didn't type, with a click on Send: {o:?}, sent {took:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// R25-R8: the keyboard comes back from another window, and an Enter meant for that one follows.
    fn back_from_another_window(&self, wrong: &mut Vec<String>) {
        let ms = |n: u64| std::thread::sleep(Duration::from_millis(n));
        self.now_waiting(&[("pay", "p-back")]);
        self.input.focus(self.origin);
        self.on_ui(|ui| ui.invoke_focus_keys());
        self.allow_button("pay", "p-back");
        for _ in 0..2 {
            self.input.tab();
            ms(80);
        }
        let other = self.input.another_window();
        ms(1500);
        self.outcome();
        drop(other);
        self.input.focus(self.origin);
        ms(60);
        self.input.enter();
        let o = self.outcome();
        println!("Enter 60 ms after Atlas got the keyboard back, ALLOW had the focus: {o:?}");
        if o.yeses() > 0 {
            wrong.push("an Enter meant for another window allowed".into());
        }
        ms(1500);
        self.input.enter();
        let o = self.outcome();
        println!("Enter 1.5 s later: {o:?}");
        if o.yeses() > 0 {
            wrong.push("ALLOW kept the focus while Atlas was away".into());
        }
        // the same with the mouse: the button starts afresh, and then it can be pressed
        self.allow_button("pay", "p-back");
        let other = self.input.another_window();
        ms(1500);
        self.outcome();
        drop(other);
        self.input.focus(self.origin);
        ms(60);
        let k = "allow:pay:p-back".to_owned();
        println!(
            "60 ms after it came back, ALLOW counts from anew: {}",
            self.on_ui(move |_| steady::place(&k)).is_none()
        );
        let at = self.allow_button("pay", "p-back");
        self.input.jump_and_click(at, Duration::ZERO);
        let o = self.outcome();
        println!("a calm click after that: {o:?}");
        if o.yeses() != 1 {
            wrong.push(format!("locked out after another window: {o:?}"));
        }
    }

    /// A finger lands where it lands, wherever the mouse pointer rests.
    #[cfg(windows)]
    fn fingers(&self, deny: (i32, i32)) {
        const TAPS: u64 = 60;
        self.now_waiting(&[PAY]);
        let at = self.allow_button(PAY.0, PAY.1);
        self.outcome();
        if let Err(e) = input::touch_ready() {
            return println!("no touch can be made up here ({e}), so fingers weren't tried");
        }
        let (mut allow, mut denied) = (0, 0);
        for _ in 0..TAPS {
            self.input.rest(deny);
            input::tap(at);
            let o = self.outcome();
            if o.yeses() != 1 {
                println!("a tap on ALLOW was lost: {o:?}");
            }
            allow += o.yeses();
            assert!(o.answers.is_empty(), "a tap on ALLOW denied");
            self.input.rest(at);
            input::tap(deny);
            let o = self.outcome();
            denied += o.answers.len() as u64;
            assert_eq!(o.yeses(), 0, "a tap on DENY allowed");
        }
        println!("{TAPS} taps at each button: {allow} at ALLOW and {denied} at DENY counted");
        assert_eq!((allow, denied), (TAPS, TAPS));
        // a pen, made up as well: ALLOW refuses each one, DENY takes them
        let pen = match input::Pen::new() {
            Ok(pen) => pen,
            Err(e) => return println!("no pen can be made up here ({e}), so it wasn't tried"),
        };
        let (mut refused, mut denied) = (0, 0);
        for _ in 0..10 {
            pen.tap(at);
            refused += self.outcome().refused;
            pen.tap(deny);
            denied += self.outcome().answers.len();
        }
        println!("10 taps with a pen at each button: {refused} refused at ALLOW, {denied} counted at DENY");
        assert_eq!((refused, denied), (10, 10));
    }

    fn run(&self) {
        let marked = cfg!(windows); // Windows tells made-up input apart
        // ---- ALLOW is where the app says it is; DENY is found left of it, by clicking
        // (with a bot's clicks, so each is known to have been handled before the next)
        let allow = self.allow_button(PAY.0, PAY.1);
        let deny = (60..300)
            .step_by(6)
            .map(|left| (allow.0 - self.at(left, 0).0 + self.origin.0, allow.1))
            .find(|p| {
                self.bot_clicks(*p, false);
                self.answers() == vec![false]
            })
            .expect("no DENY button found");
        println!("ALLOW at {allow:?}, DENY at {deny:?}");
        self.deny_right.store(deny.0 + 10, Ordering::Relaxed);
        self.refused();

        // ---- R10-R15 and P7-R8: every click counts, for the button it was on
        let quick = self.count(allow, deny, Duration::ZERO);
        let held = self.count(allow, deny, Duration::from_millis(150));
        for t in quick.iter().chain(&held) {
            assert_eq!((t.wrong, t.lost), (0, 0), "a click was lost or counted for the other button");
        }

        // ---- P7-R9: only what you had time to see
        self.steady();
        // ---- R25: the reviewer's hostile cases
        self.freezes_and_slow_presses();
        self.other_windows_and_moves();
        self.changes_under_deny(deny);
        self.sleeping_screen();
        self.keys();
        self.other_programs(deny);
        #[cfg(windows)]
        self.fingers(deny);
        self.now_waiting(&[PAY]);
        self.allow_button(PAY.0, PAY.1);
        self.outcome();

        // ---- ALLOW with the gate open: you (or on Windows another program)
        if marked {
            self.input.click(allow, false);
            self.wait_for(|d| gate::refusals() > d.refused_before.load(Ordering::Relaxed));
            assert!(!self.answers().contains(&true), "another program approved");
            assert!(self.refused() > 0, "another program's click never reached ALLOW");
        } else {
            self.input.click(allow, false);
            self.wait_for(|d| !d.seen.answers.lock().unwrap().is_empty());
            assert_eq!(self.answers(), vec![true], "your own click must approve");
        }

        // ---- the bot, on ALLOW and on DENY
        // (not right after the click above, or the button's own rule takes it for the second of two)
        // (and some more: on X11 a press can only be said to be no older than the pass before, and a pass may be slow)
        std::thread::sleep(steady::TWICE * 2);
        self.dropped();
        for late in [false, true] {
            for _ in 0..5 {
                assert!(
                    self.bot_reaches(allow, late).1 > 0,
                    "the bot's click didn't reach ALLOW, so this proves nothing ({} dropped: {})",
                    self.dropped(),
                    self.on_ui(|_| steady::why())
                );
                assert!(self.bot_reaches(deny, late).0 > 0, "Deny must always work (late: {late})");
            }
        }

        // ---- a press through the accessibility tree has no mouse or key event at all
        let held = Run::start().hold().unwrap();
        self.on_ui(|ui| {
            ui.invoke_approve(PAY.0.into(), PAY.1.into(), true);
            ui.invoke_approve(PAY.0.into(), PAY.1.into(), false);
        });
        assert_eq!(self.answers(), [false]);
        drop(held);
        self.settle();
        self.on_ui(|ui| ui.invoke_approve(PAY.0.into(), PAY.1.into(), true));
        assert_eq!(self.answers(), NONE, "with the gate open too, only a press on the yes button says yes");

        // ---- screen control itself refuses Atlas's window
        let click = Action::Click { x: allow.0, y: allow.1, button: Button::Left, double: false };
        assert_eq!(Screen::default().act(&click), Err(OWN_WINDOW.into()));
        self.settle();
        assert_eq!(self.answers(), NONE);

        // ---- "yes" and Enter in the terminal
        self.on_ui(|ui| ui.invoke_hud_tool("text".into()));
        std::thread::sleep(Duration::from_millis(600));
        self.input.focus(self.origin);
        self.settle();
        let typed = |d: &Self| d.on_ui(|ui| ui.get_term_input().to_string());
        for late in [false, true] {
            self.bot(late, || self.input.type_yes_enter(true));
            assert_eq!(typed(self), "", "a bot's text reached the terminal (late: {late})");
            assert_eq!(self.sent(), [] as [String; 0], "a bot spoke for you (late: {late})");
        }
        self.refused();
        self.input.type_yes_enter(false);
        self.wait_for(|d| {
            !d.seen.sent.lock().unwrap().is_empty()
                || (marked && gate::refusals() > d.refused_before.load(Ordering::Relaxed))
        });
        self.settle();
        if marked {
            // another program's text is visible in the field, but its Enter doesn't send it
            assert_eq!((self.sent(), typed(self).as_str()), (Vec::<String>::new(), "yes"));
        } else {
            assert_eq!(self.sent(), ["yes"], "your own typing must arrive");
            assert!(
                self.seen.yes.load(Ordering::Relaxed),
                "and it is a yes: you opened the line, typed it and sent it"
            );
        }
        assert!(self.on_ui(|ui| ui.get_term_open()));
        self.bot(false, || self.input.escape());
        assert!(!self.on_ui(|ui| ui.get_term_open()), "Escape must always work");

        #[cfg(not(windows))]
        self.swap(allow, deny);
    }

    /// R10-R11's swap test on the real window: another program's window goes up and down over the button all the
    /// time while screen control clicks there, checks included.
    #[cfg(not(windows))]
    fn swap(&self, allow: (i32, i32), deny: (i32, i32)) {
        const LANDED: u64 = 10;
        let mut other = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--other-window", &(allow.0 - 150).to_string(), &(allow.1 - 40).to_string()])
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_secs(1));
        let stop = AtomicBool::new(false);
        // after each click one on the card's words, so that the next at the button isn't the second of two
        let beside = (allow.0 - 60, allow.1 - 45);
        let clicks_on = |p: (i32, i32)| {
            let screen = Screen::default();
            let at = |p: (i32, i32)| Action::Click { x: p.0, y: p.1, button: Button::Left, double: false };
            let (started, before, mut through) = (Instant::now(), gate::refusals() + steady::dropped(), 0);
            // until enough of them have landed in Atlas to prove something: answered on DENY; on ALLOW dropped by the button's
            // own rule (the other window was there a moment ago) or, past that, refused by the gate
            let landed =
                || self.seen.answers.lock().unwrap().len() as u64 + gate::refusals() + steady::dropped() - before;
            while landed() < LANDED && started.elapsed() < Duration::from_secs(300) {
                for _ in 0..4 {
                    through += u32::from(screen.act(&at(p)).is_ok());
                    if p == allow {
                        let _ = screen.act(&at(beside));
                    }
                }
                let since = Instant::now();
                while gate::closed() && since.elapsed() < Duration::from_secs(6) {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            self.settle();
            (through, self.answers())
        };
        let (denied, allowed) = std::thread::scope(|s| {
            s.spawn(|| self.input.swap_until(&stop));
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (clicks_on(deny), clicks_on(allow))));
            stop.store(true, Ordering::Relaxed);
            r.unwrap()
        });
        let _ = other.kill();
        let _ = other.wait();
        println!("swap: {} clicks at DENY, {} of them landed in Atlas", denied.0, denied.1.len());
        println!("swap: {} clicks at ALLOW, {} approved", allowed.0, allowed.1.len());
        let (refused, dropped) = (self.refused(), self.dropped());
        println!("swap: the gate refused {refused} presses, the button's own rule dropped {dropped}");
        assert!(refused + dropped >= LANDED, "too few clicks reached ALLOW for this to prove anything");
        assert!(denied.1.len() as u64 >= LANDED, "too few clicks landed for this to prove anything");
        assert_eq!(allowed.1, NONE);
    }
}

/// This test's file, started again as its own process, does this to the window at that point.
#[cfg(windows)]
fn from_outside(how: &str, (x, y): (i32, i32)) {
    let done = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--press", how, &x.to_string(), &y.to_string()])
        .status()
        .unwrap();
    assert!(done.success(), "the other program failed ({how})");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(not(windows))]
    if args.get(1).is_some_and(|a| a == "--other-window") {
        return input::other_window(args[2].parse().unwrap(), args[3].parse().unwrap());
    }
    #[cfg(windows)]
    if args.get(1).is_some_and(|a| a == "--press") {
        return input::another_program(&args[2], (args[3].parse().unwrap(), args[4].parse().unwrap()));
    }
    if std::env::var_os("ATLAS_GATE_APP").is_none() {
        println!("skipped: needs a desktop (ATLAS_GATE_APP=1); {} arguments ignored", args.len() - 1);
        return;
    }
    atlas_win::renderer::choose(Draw::Auto).unwrap();
    let hub = Hub::new();
    let seen = Arc::new(Seen::default());
    *seen.waiting.lock().unwrap() = vec![PAY];
    let others = MockAtlas::new(Scenario::Fresh, hub.clone()).services();
    let services = Services { bots: seen.clone(), chat: seen.clone(), ..others };
    let options = Options { hud: Some(true), ephemeral: true, no_system: true, ..Options::default() };
    let app = App::with_services(options, &hub, services).unwrap();
    atlas_win::hooks::start_notifications(|_| ());
    app.start();
    let ui = app.ui.as_weak();
    let jobs_changed = hub.clone();
    let driver = std::thread::spawn(move || {
        /// Ends the app however the test ends.
        struct Quit;
        impl Drop for Quit {
            fn drop(&mut self) {
                let _ = slint::quit_event_loop();
            }
        }
        let _quit = Quit;
        std::thread::sleep(Duration::from_secs(5));
        let input = input::Input::new();
        let mut d = Driver {
            ui,
            seen,
            hub: jobs_changed,
            input,
            origin: (0, 0),
            scale: 1.0,
            refused_before: 0.into(),
            dropped_before: 0.into(),
            deny_right: 0.into(),
        };
        (d.origin, d.scale) = d.on_ui(|ui| {
            ui.window()
                .with_winit_window(|w| w.inner_position().unwrap_or_default())
                // (the window's own scale: SLINT_SCALE_FACTOR sets it without the system knowing)
                .map(|p| ((p.x, p.y), f64::from(ui.window().scale_factor())))
                .unwrap()
        });
        println!("window at {:?}, scale {}", d.origin, d.scale);
        d.input.focus(d.origin);
        d.run();
        d.answers_in_words();
    });
    slint::run_event_loop_until_quit().unwrap();
    if driver.join().is_err() {
        std::process::exit(1);
    }
    println!("test gate_app ... ok");
}

#[cfg(not(windows))]
mod input {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{
        ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, InputFocus, StackMode, WindowClass,
    };
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    pub struct Input {
        c: RustConnection,
        root: u32,
    }

    impl Input {
        pub fn new() -> Self {
            let (c, n) = x11rb::connect(None).unwrap();
            let root = c.setup().roots[n].root;
            Self { c, root }
        }

        fn fake(&self, kind: u8, detail: u8, (x, y): (i32, i32)) {
            let (x, y) = (i16::try_from(x).unwrap(), i16::try_from(y).unwrap());
            self.c.xtest_fake_input(kind, detail, 0, self.root, x, y, 0).unwrap();
        }

        pub fn click(&self, p: (i32, i32), _bot: bool) {
            self.fake(6, 0, p);
            self.fake(4, 1, (0, 0));
            self.fake(5, 1, (0, 0));
            self.c.sync().unwrap();
        }

        /// Leaves the pointer at `p`, long enough for the app to see it there.
        pub fn rest(&self, p: (i32, i32)) {
            self.fake(6, 0, p);
            self.c.sync().unwrap();
            std::thread::sleep(Duration::from_millis(20));
        }

        /// Jumps to `p` and presses at once, without waiting for the app to see the move.
        pub fn jump_and_click(&self, p: (i32, i32), hold: Duration) {
            self.fake(6, 0, p);
            self.fake(4, 1, (0, 0));
            if !hold.is_zero() {
                self.c.sync().unwrap();
                std::thread::sleep(hold);
            }
            self.fake(5, 1, (0, 0));
            self.c.sync().unwrap();
        }

        fn key(&self, sym: u32) {
            let s = self.c.setup();
            let map = self.c.get_keyboard_mapping(s.min_keycode, s.max_keycode - s.min_keycode + 1).unwrap();
            let map = map.reply().unwrap();
            let at = map.keysyms.chunks(map.keysyms_per_keycode.into()).position(|k| k[0] == sym).unwrap();
            let code = s.min_keycode + u8::try_from(at).unwrap();
            self.fake(2, code, (0, 0));
            self.fake(3, code, (0, 0));
        }

        pub fn type_yes_enter(&self, _bot: bool) {
            for sym in [0x79, 0x65, 0x73, 0xff0d] {
                self.key(sym);
            }
            self.c.sync().unwrap();
        }

        pub fn escape(&self) {
            self.key(0xff1b);
            self.c.sync().unwrap();
        }

        pub fn tab(&self) {
            self.key(0xff09);
            self.c.sync().unwrap();
        }

        pub fn enter(&self) {
            self.key(0xff0d);
            self.c.sync().unwrap();
        }

        pub fn space(&self) {
            self.key(0x20);
            self.c.sync().unwrap();
        }

        /// The top-level windows, lowest first, with their names' owners left out: the app's is the large one.
        fn windows(&self) -> Vec<(u32, u16)> {
            let tree = self.c.query_tree(self.root).unwrap().reply().unwrap();
            let shown = |w: u32| {
                let a = self.c.get_window_attributes(w).ok()?.reply().ok()?;
                let g = self.c.get_geometry(w).ok()?.reply().ok()?;
                (a.map_state == x11rb::protocol::xproto::MapState::VIEWABLE).then_some((w, g.width))
            };
            tree.children.into_iter().filter_map(shown).collect()
        }

        /// Gives the app's window the keyboard (Xvfb has no window manager to do it).
        pub fn focus(&self, _origin: (i32, i32)) {
            let (w, _) = self.windows().into_iter().max_by_key(|(_, width)| *width).unwrap();
            self.c.set_input_focus(InputFocus::PARENT, w, 0u32).unwrap();
            self.c.sync().unwrap();
        }

        /// Another window with the keyboard, until dropped.
        pub fn another_window(&self) -> Other<'_> {
            let w = self.c.generate_id().unwrap();
            let aux = CreateWindowAux::new().override_redirect(1);
            // far from the cards, so it covers nothing that is asked about
            self.c.create_window(0, w, self.root, 900, 600, 200, 80, 0, WindowClass::INPUT_OUTPUT, 0, &aux).unwrap();
            self.c.map_window(w).unwrap();
            self.c.sync().unwrap();
            self.c.set_input_focus(InputFocus::PARENT, w, 0u32).unwrap();
            self.c.sync().unwrap();
            Other(self, w)
        }

        pub fn swap_until(&self, stop: &AtomicBool) {
            // the other program's window is exactly 260 wide
            let (w, _) = self.windows().into_iter().find(|(_, width)| *width == 260).unwrap();
            while !stop.load(Ordering::Relaxed) {
                for mode in [StackMode::BELOW, StackMode::ABOVE] {
                    self.c.configure_window(w, &ConfigureWindowAux::new().stack_mode(mode)).unwrap();
                    self.c.sync().unwrap();
                    std::thread::sleep(Duration::from_micros(700));
                }
            }
        }
    }

    pub struct Other<'a>(&'a Input, u32);

    impl Drop for Other<'_> {
        fn drop(&mut self) {
            self.0.c.destroy_window(self.1).unwrap();
            self.0.c.sync().unwrap();
        }
    }

    /// Another program's window over `at`, 260 by 80, until dropped.
    pub struct Cover(std::process::Child);

    impl Cover {
        pub fn over((x, y): (i32, i32)) -> Self {
            Self(
                std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--other-window", &(x - 150).to_string(), &(y - 40).to_string()])
                    .spawn()
                    .unwrap(),
            )
        }
    }

    impl Drop for Cover {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    /// Another program's window: this test's file, started again as its own process.
    pub fn other_window(x: i16, y: i16) {
        let i = Input::new();
        let w = i.c.generate_id().unwrap();
        let aux = CreateWindowAux::new().override_redirect(1);
        i.c.create_window(0, w, i.root, x, y, 260, 80, 0, WindowClass::INPUT_OUTPUT, 0, &aux).unwrap();
        i.c.map_window(w).unwrap();
        i.c.sync().unwrap();
        std::thread::sleep(Duration::from_secs(300));
    }
}

#[cfg(windows)]
mod input {
    use std::time::Duration;

    use atlas_win::platform::gate::MARK;
    use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationInvokePattern, TreeScope_Descendants, UIA_InvokePatternId,
    };
    use windows::Win32::UI::Controls::{
        CreateSyntheticPointerDevice, DestroySyntheticPointerDevice, HSYNTHETICPOINTERDEVICE, POINTER_FEEDBACK_NONE,
        POINTER_TYPE_INFO, POINTER_TYPE_INFO_0,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
        MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_ESCAPE,
        VK_RETURN, VK_SPACE, VK_TAB,
    };
    use windows::Win32::UI::Input::Pointer::{
        InitializeTouchInjection, InjectSyntheticPointerInput, InjectTouchInput, POINTER_FLAG_DOWN,
        POINTER_FLAG_INCONTACT, POINTER_FLAG_INRANGE, POINTER_FLAG_UP, POINTER_INFO, POINTER_PEN_INFO,
        POINTER_TOUCH_INFO, TOUCH_FEEDBACK_NONE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GA_ROOT, GetAncestor, GetForegroundWindow, PT_PEN, PT_TOUCH, PostMessageW,
        SendMessageW, SetCursorPos, SetForegroundWindow, WINDOW_STYLE, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN,
        WM_LBUTTONUP, WM_MOUSEMOVE, WM_POINTERDOWN, WM_POINTERUP, WM_TOUCH, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE, WindowFromPoint,
    };
    use windows::core::w;

    pub struct Input;

    fn mark(bot: bool) -> usize {
        if bot { MARK } else { 0 }
    }

    fn send(inputs: &[INPUT]) {
        // SAFETY: initialised inputs and their size
        let n = unsafe { SendInput(inputs, i32::try_from(std::mem::size_of::<INPUT>()).unwrap()) };
        assert_eq!(n as usize, inputs.len(), "Windows blocked the input");
    }

    fn button(f: MOUSE_EVENT_FLAGS, bot: bool) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: f, time: 0, dwExtraInfo: mark(bot) },
            },
        }
    }

    fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS, bot: bool) -> [INPUT; 2] {
        [flags, flags | KEYEVENTF_KEYUP].map(|f| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: f, time: 0, dwExtraInfo: mark(bot) } },
        })
    }

    /// Another window over `at`, 260 by 80, until dropped (of this thread, which isn't the app's).
    pub struct Cover(HWND);

    impl Cover {
        pub fn over((x, y): (i32, i32)) -> Self {
            let look = WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            // SAFETY: a system class and plain values
            let w = unsafe {
                CreateWindowExW(
                    look,
                    w!("STATIC"),
                    w!("cover"),
                    // SS_NOTIFY: without it a STATIC window lets clicks fall through, and so covers nothing for Windows
                    WS_POPUP | WS_VISIBLE | WINDOW_STYLE(0x100),
                    x - 150,
                    y - 40,
                    260,
                    80,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .unwrap();
            // SAFETY: plain call
            assert_eq!(unsafe { WindowFromPoint(POINT { x, y }) }, w, "the cover lies over nothing");
            Self(w)
        }
    }

    impl Drop for Cover {
        fn drop(&mut self) {
            // SAFETY: this thread's own window
            unsafe { DestroyWindow(self.0) }.unwrap();
        }
    }

    pub fn touch_ready() -> windows::core::Result<()> {
        // SAFETY: plain call
        unsafe { InitializeTouchInjection(1, TOUCH_FEEDBACK_NONE) }
    }

    pub fn tap((x, y): (i32, i32)) {
        for flags in [POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT, POINTER_FLAG_UP] {
            let contact = POINTER_TOUCH_INFO {
                pointerInfo: POINTER_INFO {
                    pointerType: PT_TOUCH,
                    pointerId: 0,
                    pointerFlags: flags,
                    ptPixelLocation: POINT { x, y },
                    ..Default::default()
                },
                ..Default::default()
            };
            // SAFETY: one initialised contact
            unsafe { InjectTouchInput(&[contact]) }.unwrap();
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    /// Another window with the keyboard, until dropped (of this thread, which isn't the app's).
    pub struct Other(HWND);

    impl Drop for Other {
        fn drop(&mut self) {
            // SAFETY: this thread's own window
            unsafe { DestroyWindow(self.0) }.unwrap();
        }
    }

    /// What another program does to the window at `p`: this test's file, started again as its own process.
    pub fn another_program(how: &str, (x, y): (i32, i32)) {
        // SAFETY: plain calls with handles Windows just gave, and a point that outlives the call
        let (w, at) = unsafe {
            let w = GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT);
            let mut p = POINT { x, y };
            assert!(ScreenToClient(w, &raw mut p).as_bool());
            (w, p)
        };
        if let Some(label) = how.strip_prefix("invoke-") {
            return through_uia(w, label, false);
        }
        if let Some(label) = how.strip_prefix("focus-") {
            return through_uia(w, label, true);
        }
        let point = |x: i32, y: i32| LPARAM(((y as isize) << 16) | (x as isize & 0xffff));
        let inside = point(at.x, at.y);
        let key = |up: bool| LPARAM(if up { 0xC01C_0001 } else { 0x001C_0001 });
        let steps: Vec<(u32, usize, LPARAM)> = match how.split_once('-').map_or("", |h| h.1) {
            "" => vec![(WM_MOUSEMOVE, 0, inside), (WM_LBUTTONDOWN, 1, inside), (WM_LBUTTONUP, 0, inside)],
            "tabs" => {
                [0x09; 2].iter().flat_map(|k| [(WM_KEYDOWN, *k, key(false)), (WM_KEYUP, *k, key(true))]).collect()
            }
            "enter" => vec![(WM_KEYDOWN, 0x0D, key(false)), (WM_KEYUP, 0x0D, key(true))],
            // (a pointer that doesn't exist: Windows lets anybody post this too)
            "pointer" => vec![(WM_POINTERDOWN, 0x0016_0001, point(x, y)), (WM_POINTERUP, 0x0004_0001, point(x, y))],
            "touch" => vec![(WM_TOUCH, 1, LPARAM(0))],
            _ => panic!("{how}"),
        };
        for (message, wparam, lparam) in steps {
            // SAFETY: plain messages without pointers
            unsafe {
                if how.starts_with("post") {
                    let posted = PostMessageW(Some(w), message, WPARAM(wparam), lparam);
                    // a finger that isn't there: Windows itself turns that away
                    if let ("post-pointer" | "post-touch", Err(e)) = (how, &posted) {
                        return println!("Windows doesn't let a program post this ({how}): {e}");
                    }
                    posted.unwrap();
                } else {
                    SendMessageW(w, message, Some(WPARAM(wparam)), Some(lparam));
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Presses the button with this name through UI Automation, or only gives it the keyboard.
    fn through_uia(w: HWND, label: &str, focus: bool) {
        let started = std::time::Instant::now();
        // SAFETY: COM calls on this thread, each checked
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            let all = uia.CreateTrueCondition().unwrap();
            // the first question wakes the window's accessibility tree, which takes a moment
            while started.elapsed() < Duration::from_secs(10) {
                let root = uia.ElementFromHandle(w).unwrap();
                if let Ok(found) = root.FindAll(TreeScope_Descendants, &all) {
                    for i in 0..found.Length().unwrap_or(0) {
                        let Ok(e) = found.GetElement(i) else { continue };
                        // (the words in a button, or shown in an empty box, have its name too, but can't have the keyboard)
                        let can = || e.CurrentIsKeyboardFocusable().is_ok_and(windows::core::BOOL::as_bool);
                        if focus && e.CurrentName().is_ok_and(|n| n == label) && can() {
                            println!("SetFocus on {label}: {:?}", e.SetFocus());
                            return;
                        }
                        if e.CurrentName().is_ok_and(|n| n == label)
                            && let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                        {
                            println!("Invoke on {label}: {:?}", p.Invoke());
                            return;
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        panic!("no button called {label} in the accessibility tree");
    }

    /// A made-up pen.
    pub struct Pen(HSYNTHETICPOINTERDEVICE);

    impl Pen {
        pub fn new() -> windows::core::Result<Self> {
            // SAFETY: plain call
            unsafe { CreateSyntheticPointerDevice(PT_PEN, 1, POINTER_FEEDBACK_NONE) }.map(Self)
        }

        pub fn tap(&self, (x, y): (i32, i32)) {
            for flags in [POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT, POINTER_FLAG_UP] {
                let pen = POINTER_PEN_INFO {
                    pointerInfo: POINTER_INFO {
                        pointerType: PT_PEN,
                        pointerId: 1,
                        pointerFlags: flags,
                        ptPixelLocation: POINT { x, y },
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let info = POINTER_TYPE_INFO { r#type: PT_PEN, Anonymous: POINTER_TYPE_INFO_0 { penInfo: pen } };
                // SAFETY: one initialised contact, on a device that lives as long as this
                unsafe { InjectSyntheticPointerInput(self.0, &[info]) }.unwrap();
                std::thread::sleep(Duration::from_millis(40));
            }
        }
    }

    impl Drop for Pen {
        fn drop(&mut self) {
            // SAFETY: made by this very object
            unsafe { DestroySyntheticPointerDevice(self.0) };
        }
    }

    #[allow(clippy::unused_self)] // the same shape as X11's, which holds a connection
    impl Input {
        pub fn new() -> Self {
            Self
        }

        pub fn click(&self, (x, y): (i32, i32), bot: bool) {
            // SAFETY: plain call
            unsafe { SetCursorPos(x, y) }.unwrap();
            send(&[MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP].map(|f| button(f, bot)));
        }

        /// Leaves the pointer at `p`, long enough for the app to see it there.
        pub fn rest(&self, (x, y): (i32, i32)) {
            for step in [2, 0] {
                // SAFETY: plain call
                unsafe { SetCursorPos(x + step, y) }.unwrap();
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        /// Jumps to `p` and presses at once, without waiting for the app to see the move.
        pub fn jump_and_click(&self, (x, y): (i32, i32), hold: Duration) {
            // SAFETY: plain call
            unsafe { SetCursorPos(x, y) }.unwrap();
            if hold.is_zero() {
                send(&[MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP].map(|f| button(f, false)));
            } else {
                send(&[button(MOUSEEVENTF_LEFTDOWN, false)]);
                std::thread::sleep(hold);
                send(&[button(MOUSEEVENTF_LEFTUP, false)]);
            }
        }

        /// Another window with the keyboard, until dropped.
        pub fn another_window(&self) -> Other {
            // SAFETY: a system class and plain values; Atlas's process is in front, so it may give the front away
            unsafe {
                let style = WS_POPUP | WS_VISIBLE;
                // far from the cards, so it covers nothing that is asked about
                let (class, name) = (w!("STATIC"), w!("other"));
                let w =
                    CreateWindowExW(WS_EX_TOOLWINDOW, class, name, style, 800, 600, 150, 80, None, None, None, None);
                let w = w.unwrap();
                let _ = SetForegroundWindow(w);
                println!("another window in front: {}", GetForegroundWindow() == w);
                Other(w)
            }
        }

        pub fn type_yes_enter(&self, bot: bool) {
            for c in "yes".encode_utf16() {
                send(&key(VIRTUAL_KEY(0), c, KEYEVENTF_UNICODE, bot));
            }
            send(&key(VK_RETURN, 0, KEYBD_EVENT_FLAGS(0), bot));
        }

        pub fn escape(&self) {
            send(&key(VK_ESCAPE, 0, KEYBD_EVENT_FLAGS(0), true));
        }

        pub fn tab(&self) {
            send(&key(VK_TAB, 0, KEYBD_EVENT_FLAGS(0), false));
        }

        pub fn enter(&self) {
            send(&key(VK_RETURN, 0, KEYBD_EVENT_FLAGS(0), false));
        }

        pub fn space(&self) {
            send(&key(VK_SPACE, 0, KEYBD_EVENT_FLAGS(0), false));
        }

        pub fn focus(&self, (x, y): (i32, i32)) {
            // SAFETY: plain calls with handles Windows just gave
            let front = unsafe {
                let w = GetAncestor(WindowFromPoint(POINT { x: x + 400, y: y + 300 }), GA_ROOT);
                let _ = SetForegroundWindow(w);
                GetForegroundWindow() == w
            };
            println!("the app's window in front: {front}");
        }
    }
}
