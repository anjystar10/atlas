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

use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use atlas_win::AppWindow;
use atlas_win::app::{App, Options};
use atlas_win::mock::{MockAtlas, Scenario};
use atlas_win::platform::gate::{self, Run};
use atlas_win::platform::screen::{Action, Button, OWN_WINDOW, Screen};
use atlas_win::services::{Bot, Bots, Chat, Hub, Job, Message, Services};
use slint::ComponentHandle;
use slint::winit_030::WinitWindowAccessor;

/// No answer reached the bots.
const NONE: Vec<bool> = Vec::new();

/// Writes down what reaches the services.
#[derive(Default)]
struct Seen {
    answers: Mutex<Vec<bool>>,
    sent: Mutex<Vec<String>>,
}

impl Bots for Seen {
    fn jobs(&self) -> Vec<Job> {
        vec![Job {
            id: "pay".into(),
            label: "TRADER // NEEDS YOU".into(),
            time: "0:12".into(),
            title: "SEND 500 DOLLARS".into(),
            step: "Waiting for your OK".into(),
            lit: 4,
            counts: vec!["1/2 STEPS".into()],
            waiting: true,
            approval: true,
            question: String::new(),
            state: "awaiting_approval".into(),
        }]
    }
    fn bots(&self) -> Vec<Bot> {
        Vec::new()
    }
    fn approve(&self, _job: &str, allow: bool) {
        self.answers.lock().unwrap().push(allow);
    }
    fn answer(&self, _job: &str, text: &str) {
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
    fn send(&self, text: &str, _spoken: bool) {
        self.sent.lock().unwrap().push(text.to_owned());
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

/// Clicks per button in each of the counted rows. None wrong in 300 means, with 95 % confidence, fewer than 1 in 100.
const CLICKS: u32 = 300;

struct Driver {
    ui: slint::Weak<AppWindow>,
    seen: Arc<Seen>,
    input: input::Input,
    /// The window's top left corner on the screen, and its scale.
    origin: (i32, i32),
    scale: f64,
    refused_before: AtomicU64,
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

    /// The bot clicks a button until it is hit; returns (denials, refusals). An approval fails the test at once, on
    /// any try. On X11 the first click has to hit. On Windows winit passes a press on without its place, and Slint
    /// takes the pointer's last known one: on a slow machine that can still be the previous spot, so a click may
    /// count for the other button.
    fn bot_reaches(&self, p: (i32, i32), late: bool) -> (usize, u64) {
        let aimed_at_allow = p.0 > self.deny_right.load(Ordering::Relaxed);
        let (mut denied, mut refused) = (0, 0);
        for _ in 0..if cfg!(windows) { 5 } else { 1 } {
            self.bot_clicks(p, late);
            let answers = self.answers();
            assert!(!answers.contains(&true), "a bot approved (late: {late})");
            denied += answers.len();
            refused += self.refused();
            if (aimed_at_allow && refused > 0) || (!aimed_at_allow && denied > 0) {
                break;
            }
        }
        (denied, refused)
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
        for _ in 0..CLICKS {
            for (i, (aim, other)) in [(allow, deny), (deny, allow)].into_iter().enumerate() {
                self.input.rest(other);
                self.on_ui(|_| ());
                self.on_ui(|_| ());
                self.input.jump_and_click(aim, hold);
                let started = Instant::now();
                let (mut answers, mut refused) = (Vec::new(), 0);
                while answers.is_empty() && refused == 0 && started.elapsed() < Duration::from_secs(1) {
                    std::thread::sleep(Duration::from_millis(2));
                    answers = self.answers();
                    refused = self.refused();
                }
                // anything the same click set off besides
                self.on_ui(|_| ());
                answers.extend(self.answers());
                refused += self.refused();
                // on Windows made-up input can't allow, so there a click that reached ALLOW shows as a refusal
                let allowed = answers.iter().filter(|a| **a).count() as u64 + refused;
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
        tally
    }

    fn run(&self) {
        let marked = cfg!(windows); // Windows tells made-up input apart
        // ---- find the buttons by clicking down the card
        // (with a bot's clicks, so each is known to have been handled before the next)
        let allow = (90..420)
            .step_by(6)
            .map(|y| self.at(325, y))
            .find(|p| {
                self.bot_clicks(*p, false);
                self.refused() > 0
            })
            .expect("no ALLOW button found");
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

        // ---- ALLOW with the gate open: you (or on Windows another program)
        if marked {
            let reached = (0..5).any(|_| {
                self.input.click(allow, false);
                self.wait_for(|d| gate::refusals() > d.refused_before.load(Ordering::Relaxed));
                assert!(!self.answers().contains(&true), "another program approved");
                self.refused() > 0
            });
            assert!(reached, "another program's click never reached ALLOW");
        } else {
            self.input.click(allow, false);
            self.wait_for(|d| !d.seen.answers.lock().unwrap().is_empty());
            assert_eq!(self.answers(), vec![true], "your own click must approve");
        }

        // ---- the bot, on ALLOW and on DENY
        for late in [false, true] {
            for _ in 0..5 {
                assert!(self.bot_reaches(allow, late).1 > 0, "no click reached ALLOW, so this proves nothing");
                assert!(self.bot_reaches(deny, late).0 > 0, "Deny must always work (late: {late})");
            }
        }

        // ---- a press through the accessibility tree has no mouse or key event at all
        let held = Run::start().hold().unwrap();
        self.on_ui(|ui| {
            ui.invoke_approve("pay".into(), true);
            ui.invoke_approve("pay".into(), false);
        });
        assert_eq!(self.answers(), [false]);
        drop(held);
        self.settle();
        self.on_ui(|ui| ui.invoke_approve("pay".into(), true));
        assert_eq!(self.answers(), [true], "your screen reader can approve once the bot is done");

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
        use std::sync::atomic::AtomicBool;
        let mut other = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--other-window", &(allow.0 - 150).to_string(), &(allow.1 - 40).to_string()])
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_secs(1));
        let stop = AtomicBool::new(false);
        let clicks_on = |p: (i32, i32)| {
            let screen = Screen::default();
            let click = Action::Click { x: p.0, y: p.1, button: Button::Left, double: false };
            let (started, mut through) = (Instant::now(), 0);
            while started.elapsed() < Duration::from_secs(20) {
                for _ in 0..4 {
                    through += u32::from(screen.act(&click).is_ok());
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
        println!("swap: the gate refused {} presses", self.refused());
        assert!(!denied.1.is_empty(), "no click ever landed, so this proves nothing");
        assert_eq!(allowed.1, NONE);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(not(windows))]
    if args.get(1).is_some_and(|a| a == "--other-window") {
        return input::other_window(args[2].parse().unwrap(), args[3].parse().unwrap());
    }
    if std::env::var_os("ATLAS_GATE_APP").is_none() {
        println!("skipped: needs a desktop (ATLAS_GATE_APP=1); {} arguments ignored", args.len() - 1);
        return;
    }
    atlas_win::renderer::choose().unwrap();
    let hub = Hub::new();
    let seen = Arc::new(Seen::default());
    let others = MockAtlas::new(Scenario::Fresh, hub.clone()).services();
    let services = Services { bots: seen.clone(), chat: seen.clone(), ..others };
    let options = Options { hud: Some(true), ephemeral: true, no_system: true, ..Options::default() };
    let app = App::with_services(options, &hub, services).unwrap();
    atlas_win::hooks::start_notifications(|_| ());
    app.start();
    let ui = app.ui.as_weak();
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
        let mut d =
            Driver { ui, seen, input, origin: (0, 0), scale: 1.0, refused_before: 0.into(), deny_right: 0.into() };
        (d.origin, d.scale) = d.on_ui(|ui| {
            ui.window()
                .with_winit_window(|w| (w.inner_position().unwrap_or_default(), w.scale_factor()))
                .map(|(p, s)| ((p.x, p.y), s))
                .unwrap()
        });
        println!("window at {:?}, scale {}", d.origin, d.scale);
        d.input.focus(d.origin);
        d.run();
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

    /// Another program's window: this test's file, started again as its own process.
    pub fn other_window(x: i16, y: i16) {
        let i = Input::new();
        let w = i.c.generate_id().unwrap();
        let aux = CreateWindowAux::new().override_redirect(1);
        i.c.create_window(0, w, i.root, x, y, 260, 80, 0, WindowClass::INPUT_OUTPUT, 0, &aux).unwrap();
        i.c.map_window(w).unwrap();
        i.c.sync().unwrap();
        std::thread::sleep(Duration::from_secs(120));
    }
}

#[cfg(windows)]
mod input {
    use std::time::Duration;

    use atlas_win::platform::gate::MARK;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
        MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_ESCAPE,
        VK_RETURN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GA_ROOT, GetAncestor, GetForegroundWindow, SetCursorPos, SetForegroundWindow, WindowFromPoint,
    };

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

    #[allow(clippy::unused_self)] // the same shape as X11's, which holds a connection
    impl Input {
        pub fn new() -> Self {
            Self
        }

        pub fn click(&self, (x, y): (i32, i32), bot: bool) {
            // the pointer comes to rest before the press, with a last small move the window can't miss
            for step in [2, 0] {
                // SAFETY: plain call
                unsafe { SetCursorPos(x + step, y) }.unwrap();
                std::thread::sleep(Duration::from_millis(60));
            }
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

        pub fn type_yes_enter(&self, bot: bool) {
            for c in "yes".encode_utf16() {
                send(&key(VIRTUAL_KEY(0), c, KEYEVENTF_UNICODE, bot));
            }
            send(&key(VK_RETURN, 0, KEYBD_EVENT_FLAGS(0), bot));
        }

        pub fn escape(&self) {
            send(&key(VK_ESCAPE, 0, KEYBD_EVENT_FLAGS(0), true));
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
