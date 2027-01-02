//! # A yes counts only on a request you had time to see
//!
//! The rule of the shipped app (`desktop/renderer/steady.js`, REVIEW.md R20-R1 and P7-R9), and what it takes to keep it
//! in a real window (R25-R1 to R25-R3). When one request is answered, the next can slide into the same place, and the
//! second click of a double click would allow that one too. So every button that answers something carries a key naming
//! exactly what it answers, the request's own id included.
//!
//! **A yes counts only if**, at the moment the mouse went down (not when Atlas got round to it, and not when it came up):
//!
//! - that button, with that key, had been on the screen for [`WAIT`]: drawn, in the same place, in view, and neither it
//!   nor its card under another program's window;
//! - it wasn't the second click of two;
//!
//! and at the release the button still has the same key and the same place.
//!
//! **By key**, a yes also needs the keyboard to have come to the button by your own Tab (ONE-R1). Anything else that puts the
//! focus there, another program included, gives it straight back to the window, and until it has an Enter says nothing.
//!
//! **An answer in words** can be a yes too (ONE-R5). Enter in its box counts only if your own click or Tab brought the keyboard
//! to the box, and with Enter or with a click on Send the words have to be yours: `src/written.rs`.
//!
//! **A no** needs no waiting, but it too answers only what it was pressed on: if the request changed while the button
//! was held, nothing is answered.
//!
//! How it knows:
//!
//! - *When a press was made.* Windows says so with every message (`src/presses.rs`). X11 does too, but the toolkit drops
//!   it; there the earliest moment it can have been made is used ([`loop_began`]), so a freeze can only make a press
//!   count as too early, never as calm.
//! - *What was on the screen.* Ten times a second each yes button reports where it and its card are; [`crate::onscreen`]
//!   asks the system whether those points show Atlas. The time counts from the first frame drawn after the button came,
//!   not from the report. When the window moves, changes size or is hidden, everything starts again ([`clear`]).
//!
//! **Nothing can go round it.** While an accepted yes is being handled, [`saying_yes`] knows what it was given to, and only
//! then, and only for that, does the gate let a service's `yes` methods through (`src/gate.rs`). A button that calls one
//! without this rule does nothing, and neither does one whose key names something else than it answers.
//!
//! **Coming back.** When Atlas gets the keyboard back from another window everything starts again too, and an answering
//! button that had the focus has given it up: an Enter or a click meant for that window mustn't answer here (R25-R8).
//!
//! This protects you from yourself. That a press may be a bot's, or another program's, is the gate's other question; on
//! Windows a yes also has to come from a device (`src/presses.rs`).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::services::Whose;
use crate::written::{Area, Boxes, Brings};

/// How long a yes button has to have been in its place.
pub const WAIT: Duration = Duration::from_millis(700);
/// Two presses at one spot within this time are a double click (Windows' own default).
pub const TWICE: Duration = Duration::from_millis(500);
/// A button nobody has heard of for this long wasn't in view all the time. Longer than a slow frame.
const GAP: Duration = Duration::from_secs(1);
/// Logical pixels: a hover or a rounding isn't a move.
const NEAR: f32 = 3.0;
/// Logical pixels: how far apart the two presses of a double click may be.
const ONE_SPOT: f32 = 10.0;

/// A point in the window, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// From the left.
    pub x: f32,
    /// From the top.
    pub y: f32,
}

impl Place {
    fn within(self, other: Self, limit: f32) -> bool {
        (self.x - other.x).abs() <= limit && (self.y - other.y).abs() <= limit
    }
}

/// A button on the screen, as far as is known.
#[derive(Debug)]
struct Seen {
    at: Place,
    /// How many frames had been drawn when it was first reported here.
    before: u64,
    /// When a frame with it had been drawn. `None`: not yet.
    since: Option<Instant>,
    last: Instant,
}

/// The press under way on an answering button.
#[derive(Debug)]
struct Down {
    key: String,
    at: Option<Place>,
    /// Why a yes there didn't count, judged when the mouse went down. `None`: it had been seen long enough.
    hasty: Option<String>,
}

/// What became of a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// It counts.
    Counts,
    /// A yes to something you can't have read yet.
    TooSoon,
    /// The button answers something else now than when it was pressed.
    Changed,
    /// The keyboard wasn't brought there by you.
    NotBrought,
    /// The words it would send aren't all yours.
    NotYourWords,
}

/// Remembers how long each yes button has been where it is. Times are given, so it can be tested alone.
#[derive(Debug, Default)]
pub struct Tracker {
    seen: HashMap<String, Seen>,
    frames: u64,
    down: Option<Down>,
    /// The last press anywhere in the window: where the pointer was, and when it had been handled.
    last_press: Option<(Place, Instant)>,
    /// The press now being handed out: when it was made, and whether it is the second click of two. `None`: nobody saw
    /// it arrive.
    arriving: Option<(Instant, bool)>,
    /// Why the last button lost its time, and why the last press didn't count (for the click test's report).
    lost: String,
    why: String,
}

impl Tracker {
    /// The button for `key` is at `at` (its middle), or can't be seen (`None`).
    pub fn look(&mut self, key: &str, at: Option<Place>, now: Instant) {
        let lost = &mut self.lost;
        self.seen.retain(|k, s| {
            let gap = now.saturating_duration_since(s.last);
            if gap >= GAP {
                *lost = format!("{k} wasn't heard of for {} ms", gap.as_millis());
            }
            gap < GAP
        });
        let Some(at) = at else {
            if self.seen.remove(key).is_some() {
                self.lost = format!("{key} couldn't be seen");
            }
            return;
        };
        match self.seen.get_mut(key) {
            // `at` stays the first place, so a slow drift adds up to a move
            Some(s) if s.at.within(at, NEAR) => {
                s.last = now;
                if s.since.is_none() && self.frames > s.before {
                    s.since = Some(now);
                }
            }
            was => {
                if let Some(s) = was {
                    self.lost = format!("{key} moved from {:?} to {at:?}", s.at);
                }
                self.seen.insert(key.to_owned(), Seen { at, before: self.frames, since: None, last: now });
            }
        }
    }

    /// Is a frame still owed to this button before its time counts?
    #[must_use]
    pub fn waits_for_a_frame(&self, key: &str) -> bool {
        self.seen.get(key).is_some_and(|s| s.since.is_none())
    }

    /// The window is about to be drawn, with everything in it.
    pub fn frame(&mut self) {
        self.frames += 1;
    }

    /// Nothing has been seen yet: the window was put away, covered, moved, or changed size.
    pub fn clear(&mut self) {
        if !self.seen.is_empty() {
            self.lost = "the window moved, changed size, was put away or came back".into();
        }
        self.seen.clear();
        self.down = None;
    }

    /// Had the button for `key`, at `at`, been seen for long enough at `made`? `None`: yes. Otherwise why not.
    fn hasty(&self, key: &str, at: Option<Place>, made: Instant) -> Option<String> {
        let Some(at) = at else { return Some("it can't be seen now".into()) };
        let Some(s) = self.seen.get(key) else { return Some(format!("not seen before; last: {}", self.lost)) };
        let Some(t) = s.since else { return Some(format!("not drawn yet; last: {}", self.lost)) };
        let seen = made.saturating_duration_since(t);
        if seen < WAIT {
            return Some(format!("in view for {} ms; last: {}", seen.as_millis(), self.lost));
        }
        if !s.at.within(at, NEAR) {
            return Some(format!("it was at {:?} and is at {at:?}", s.at));
        }
        let gap = made.saturating_duration_since(s.last);
        (gap >= GAP).then(|| format!("not heard of for {} ms", gap.as_millis()))
    }

    /// Why the last press that didn't count didn't.
    #[must_use]
    pub fn why(&self) -> &str {
        &self.why
    }

    /// The mouse went down somewhere in the window, whatever is there: `made` then, handled `now`. Comes before the
    /// button hears of it.
    pub fn pointer_down(&mut self, pointer: Place, made: Instant, now: Instant) {
        // from the earliest this one can have been made to the latest the other was: a freeze can't pull two apart
        let second = self
            .last_press
            .is_some_and(|(p, t)| p.within(pointer, ONE_SPOT) && made.saturating_duration_since(t) < TWICE);
        self.arriving = Some((made, second));
        self.last_press = Some((pointer, now));
    }

    /// That press is on the button for `key`, now at `at`.
    pub fn down(&mut self, key: &str, at: Option<Place>) {
        // a press nobody saw arrive isn't calm
        let hasty = match self.arriving.take() {
            None => Some("nobody saw the press arrive".into()),
            Some((_, true)) => Some("the second click of two".into()),
            Some((made, false)) => self.hasty(key, at, made),
        };
        self.down = Some(Down { key: key.to_owned(), at, hasty });
    }

    /// The mouse came up on the button for `key`, now at `at`. `waits`: it says yes.
    pub fn released(&mut self, key: &str, at: Option<Place>, waits: bool) -> Verdict {
        let Some(d) = self.down.take() else {
            self.why = format!("nobody saw it pressed; last: {}", self.lost);
            return Verdict::TooSoon;
        };
        if d.key != key {
            self.why = format!("pressed on {}, released on {key}", d.key);
            return Verdict::Changed;
        }
        if !waits {
            return Verdict::Counts;
        }
        let stayed = matches!((at, d.at), (Some(a), Some(b)) if a.within(b, NEAR));
        let why = d.hasty.or_else(|| (!stayed).then(|| format!("pressed at {:?}, released at {at:?}", d.at)));
        self.judged(why)
    }

    /// It was pressed with a key, but nobody knows who brought the keyboard there.
    pub fn uninvited(&mut self) -> Verdict {
        self.why = "the keyboard wasn't brought there by your own press".into();
        Verdict::NotBrought
    }

    /// It would send words that aren't all yours.
    pub fn unwritten(&mut self) -> Verdict {
        self.why = "the words weren't all typed by you".into();
        Verdict::NotYourWords
    }

    /// The button for `key`, now at `at`, was pressed with a key of the keyboard, at `made`.
    pub fn key(&mut self, key: &str, at: Option<Place>, waits: bool, made: Instant) -> Verdict {
        let why = if waits { self.hasty(key, at, made) } else { None };
        self.judged(why)
    }

    fn judged(&mut self, why: Option<String>) -> Verdict {
        let Some(why) = why else { return Verdict::Counts };
        self.why = why;
        Verdict::TooSoon
    }

    /// Where the button for `key` was last seen, once its time has begun.
    #[must_use]
    pub fn place(&self, key: &str) -> Option<Place> {
        self.seen.get(key).filter(|s| s.since.is_some()).map(|s| s.at)
    }
}

/// When the event loop's passes began and ended (see [`loop_began`]).
#[derive(Clone, Copy, Default)]
struct Passes {
    began: Option<Instant>,
    ended: Option<Instant>,
    /// The earliest that what is being read now can have been made.
    earliest: Option<Instant>,
}

/// A pause this long before a pass means that nothing was waiting: what the pass reads has only just come.
const IDLE: Duration = Duration::from_millis(2);

impl Passes {
    fn begin(&mut self, now: Instant) {
        let idle = self.ended.is_none_or(|t| now.saturating_duration_since(t) >= IDLE);
        // otherwise it may have come at any time since the last pass began, however long that one took
        self.earliest = if idle { Some(now) } else { self.began.or(Some(now)) };
        self.began = Some(now);
    }
}

thread_local! {
    /// The window's tracker (one window, on the UI thread).
    static TRACKER: RefCell<Tracker> = RefCell::default();
    /// Where the window was on the desktop when last asked.
    static ORIGIN: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    static PASSES: Cell<Passes> = const { Cell::new(Passes { began: None, ended: None, earliest: None }) };
    /// The accepted yes being handled: what its button answers.
    static YES: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Your own Tab brought the keyboard to the yes button that has it now (or its own text box is answering for it).
    static INVITED: Cell<bool> = const { Cell::new(false) };
    /// The text boxes that answer something.
    static BOXES: RefCell<Boxes> = RefCell::default();
}

/// The click test says that its made-up presses bring the keyboard as yours would.
static BROUGHT: AtomicBool = AtomicBool::new(false);

/// For the click test: as if you had brought the keyboard where it goes from now on, so that what comes after can be judged
/// by itself. It changes nothing about whose press an Enter is. **Without effect in a build that is given to anybody** (a
/// release build).
pub fn pretend_brought(on: bool) {
    BROUGHT.store(on, Ordering::Relaxed);
}

fn pretending() -> bool {
    cfg!(debug_assertions) && BROUGHT.load(Ordering::Relaxed)
}

static DROPPED: AtomicU64 = AtomicU64::new(0);
static SENT_BACK: AtomicU64 = AtomicU64::new(0);

/// How often the keyboard came to a yes button by something else than your Tab, and was sent back (for the click test).
#[must_use]
pub fn sent_back() -> u64 {
    SENT_BACK.load(Ordering::Relaxed)
}

/// How many presses on an answering button didn't count since Atlas started (for the click test).
#[must_use]
pub fn dropped() -> u64 {
    DROPPED.load(Ordering::Relaxed)
}

/// Why the last press on an answering button that didn't count didn't (for the click test). UI thread only.
#[must_use]
pub fn why() -> String {
    TRACKER.with_borrow(|t| t.why().to_owned())
}

/// Where the window's button for `key` is, once it has been drawn (for the click test). UI thread only.
#[must_use]
pub fn place(key: &str) -> Option<Place> {
    TRACKER.with_borrow(|t| t.place(key))
}

/// Start afresh: the window was put away, covered, moved or resized, or has just come back. UI thread only.
pub fn clear() {
    TRACKER.with_borrow_mut(Tracker::clear);
}

/// The window is about to be drawn. UI thread only.
pub fn frame() {
    TRACKER.with_borrow_mut(Tracker::frame);
}

/// The event loop starts a pass: it will now read what is waiting. Where the system's own time of an event is lost
/// (X11, Wayland), this says how early an event read in this pass can have been made: just now if the loop had been
/// idle, otherwise at any time since the pass before began. UI thread only.
pub fn loop_began() {
    let mut p = PASSES.get();
    p.begin(Instant::now());
    PASSES.set(p);
}

/// The pass is over. UI thread only.
pub fn loop_ended() {
    YES.set(None); // whatever happened, a yes never outlives its press
    #[cfg(windows)]
    crate::presses::over();
    // the toolkit tells a text box that it has the keyboard only when it is asked to catch up: now, while it is known which
    // press of this pass can have brought it there, and not at the start of the next, when that could be anybody's
    slint::platform::update_timers_and_animations();
    BOXES.with_borrow_mut(Boxes::over);
    let mut p = PASSES.get();
    p.ended = Some(Instant::now());
    PASSES.set(p);
}

/// When the input now being handled was made; at the latest now, and rather too early than too late.
fn made(now: Instant) -> Instant {
    #[cfg(windows)]
    let at = crate::presses::made(now);
    #[cfg(not(windows))]
    let at = PASSES.get().earliest;
    at.map_or(now, |t| t.min(now))
}

/// The left button (or a finger) went down in the window, at `at`; from winit's events, before Slint hands the press out.
/// UI thread only.
pub fn pointer_down(at: Place) {
    let now = Instant::now();
    TRACKER.with_borrow_mut(|t| t.pointer_down(at, made(now), now));
    BOXES.with_borrow_mut(|b| b.pressed(Brings::Click(at), his_press()));
}

/// Tab went down; from winit's events, before Slint hands it out. UI thread only.
pub fn tab_down() {
    BOXES.with_borrow_mut(|b| b.pressed(Brings::Tab, his_press()));
}

/// Is the press that winit has just reported yours, as far as the system can say? (`None` is a window of the tests, which
/// has no winit: `app.rs` tells `presses` of every event first.)
fn his_press() -> bool {
    #[cfg(windows)]
    {
        crate::presses::hand() != Some(crate::presses::Hand::Unproven)
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Is a press on a yes button being handled right now that this rule has accepted, and was it a yes to this? `to`: the id
/// of the request, question, step, bot or device about to be answered, which has to be exactly what the button says it
/// `answers`. The gate asks before anything that says yes.
#[must_use]
pub fn saying_yes(to: &str) -> bool {
    !to.is_empty() && YES.with_borrow(|answers| answers.as_deref() == Some(to))
}

/// Is what a button answers one of the parts of its key ("allow:job:request")? The key is what is followed from the press
/// to the release, so a button whose key doesn't name it could change what it answers under a finger.
fn names(key: &str, answers: &str) -> bool {
    !answers.is_empty() && format!(":{key}:").contains(&format!(":{answers}:"))
}

/// Did a mouse, a key or a finger make the press being handled, as far as the system can say? On Windows it has to say so
/// (`src/presses.rs`). X11 and Wayland don't tell. A window that isn't the system's (the tests' own) gets no input from it.
fn by_a_device(ui: &crate::AppWindow) -> bool {
    #[cfg(windows)]
    {
        use slint::ComponentHandle;
        use slint::winit_030::WinitWindowAccessor;
        !ui.window().has_winit_window() || crate::presses::hand() == Some(crate::presses::Hand::Yours)
    }
    #[cfg(not(windows))]
    {
        let _ = ui;
        true
    }
}

/// Did your own Tab bring the keyboard to where it is arriving now? `by_tab`: the toolkit says that it went from one thing to
/// the next. On Windows a device must have made the Tab being handled; X11 and Wayland don't tell.
fn invited(ui: &crate::AppWindow, by_tab: bool) -> bool {
    #[cfg(windows)]
    {
        use slint::ComponentHandle;
        use slint::winit_030::WinitWindowAccessor;
        by_tab && (!ui.window().has_winit_window() || crate::presses::tabbed())
    }
    #[cfg(not(windows))]
    {
        let _ = ui;
        by_tab
    }
}

/// Whose words a message from the box `field` is, which holds `words` now (ONE-R7). `how` it is sent: "enter" in the box, "click" on
/// its button. They are yours only if all of them are, this very press is, and the Enter is in a box you brought the keyboard to.
/// X11 and Wayland don't tell whose a press is, so there a program's count as yours.
#[must_use]
pub fn whose(ui: &crate::AppWindow, field: &str, words: &str, how: &str) -> Whose {
    let sent = match how {
        "enter" => BOXES.with_borrow(|b| b.invited(field)),
        "click" => true,
        _ => false,
    };
    let yours = !how.is_empty() || sent && by_a_device(ui) && BOXES.with_borrow(|b| b.yours(field, words));
    if yours { Whose::Typed } else { Whose::Unproven }
}

/// The press being handled opens the box `field`: if it is yours, you bring the keyboard there.
pub fn opens(ui: &crate::AppWindow, field: &str) {
    if by_a_device(ui) {
        BOXES.with_borrow_mut(|b| b.opens(field));
    }
}

/// Connects the markup's `Steady` global. `say` is told why a press didn't count.
pub fn wire(ui: &crate::AppWindow, say: impl Fn(Verdict) + 'static) {
    use slint::ComponentHandle;
    let s = ui.global::<crate::Steady>();
    let weak = ui.as_weak();
    // where the button is, if it and its card can really be seen
    let see = move |s: &crate::Sight| {
        let ui = weak.upgrade()?;
        // it may have moved without a word from the toolkit: winit says so on X11 only if a window manager does
        let origin = crate::onscreen::origin(&ui);
        if ORIGIN.replace(origin) != origin {
            clear();
        }
        let shows = s.in_view && crate::onscreen::shows(&ui, s);
        shows.then_some(Place { x: s.x, y: s.y })
    };
    let weak = ui.as_weak();
    let sight = see.clone();
    s.on_look(move |key, s| {
        let at = sight(&s);
        let owed = TRACKER.with_borrow_mut(|t| {
            t.look(&key, at, Instant::now());
            t.waits_for_a_frame(&key)
        });
        // on a page where nothing moves there might never be another frame
        if owed && let Some(ui) = weak.upgrade() {
            ui.window().request_redraw();
        }
    });
    let sight = see.clone();
    s.on_down(move |key, s| {
        let at = sight(&s);
        TRACKER.with_borrow_mut(|t| t.down(&key, at));
    });
    let weak = ui.as_weak();
    s.on_press(move |key, answers, s, by_mouse, waits, written| {
        let at = see(&s);
        let verdict = TRACKER.with_borrow_mut(|t| {
            if by_mouse {
                t.released(&key, at, waits)
            } else if waits && !INVITED.get() {
                t.uninvited()
            } else {
                t.key(&key, at, waits, made(Instant::now()))
            }
        });
        let yours = || written.field.is_empty() || BOXES.with_borrow(|b| b.yours(&written.field, &written.words));
        let verdict = if waits && verdict == Verdict::Counts && !yours() {
            TRACKER.with_borrow_mut(Tracker::unwritten)
        } else {
            verdict
        };
        if let Some(ui) = weak.upgrade() {
            ui.global::<crate::Steady>().set_not_your_words(verdict == Verdict::NotYourWords);
        }
        if verdict != Verdict::Counts {
            DROPPED.fetch_add(1, Ordering::Relaxed);
            say(verdict);
        }
        let named = waits && verdict == Verdict::Counts && names(&key, &answers);
        let real = named && weak.upgrade().is_some_and(|ui| by_a_device(&ui));
        YES.set(real.then(|| answers.to_string()));
        verdict == Verdict::Counts
    });
    s.on_done(|| YES.set(None));
    let weak = ui.as_weak();
    s.on_keyboard_came(move |by_tab, says_yes| {
        let his = weak.upgrade().is_some_and(|ui| invited(&ui, by_tab)) || (by_tab && pretending());
        INVITED.set(his);
        if !his && says_yes {
            SENT_BACK.fetch_add(1, Ordering::Relaxed);
        }
        his
    });
    s.on_keyboard_went(|| INVITED.set(false));
    // the button has no keyboard then: its box has it
    s.on_box_answers(|field| INVITED.set(BOXES.with_borrow(|b| b.invited(&field))));
    s.on_box_came(|field, x, y, w, h| {
        BOXES.with_borrow_mut(|b| b.came(&field, Area { x, y, w, h }, pretending()));
    });
    s.on_box_at(|field, x, y, w, h| BOXES.with_borrow_mut(|b| b.at(&field, Area { x, y, w, h })));
    let weak = ui.as_weak();
    s.on_box_opens(move |field| {
        if let Some(ui) = weak.upgrade() {
            opens(&ui, &field);
        }
    });
    s.on_box_went(|field| BOXES.with_borrow_mut(|b| b.went(&field)));
    s.on_box_seen(|field, text| BOXES.with_borrow_mut(|b| b.seen(&field, &text)));
    s.on_box_key(|field, text, key, whole| BOXES.with_borrow_mut(|b| b.key(&field, &text, &key, whole)));
    let weak = ui.as_weak();
    s.on_box_changed(move |field, text| {
        let yours = weak.upgrade().is_some_and(|ui| by_a_device(&ui));
        BOXES.with_borrow_mut(|b| b.changed(&field, &text, yours));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Place = Place { x: 100.0, y: 200.0 };

    /// ONE-R7: only [`whose`] says that a message is yours. Anything else in the app that said so would go round it.
    #[test]
    fn nobody_else_marks_a_message_as_yours() {
        fn look(dir: &std::path::Path, found: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
                if e.path().is_dir() {
                    look(&e.path(), found);
                } else if std::fs::read_to_string(e.path()).is_ok_and(|s| s.contains(concat!("Whose::", "Typed"))) {
                    found.push(e.file_name().to_string_lossy().into_owned());
                }
            }
        }
        let mut found = Vec::new();
        look(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
        assert_eq!(found, ["steady.rs"]);
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    struct World {
        t: Tracker,
        now: Instant,
    }

    impl World {
        fn new() -> Self {
            // long enough after the clock's own start for times before it
            Self { t: Tracker::default(), now: Instant::now() + ms(60_000) }
        }
        /// These buttons are on the screen now; a frame is drawn, as after every change.
        fn show(&mut self, buttons: &[(&str, Place)]) {
            for (k, p) in buttons {
                self.t.look(k, Some(*p), self.now);
            }
            self.t.frame();
            for (k, p) in buttons {
                self.t.look(k, Some(*p), self.now);
            }
        }
        /// `n` ms go by with these buttons in view, reporting every 100 ms as the real ones do.
        fn pass(&mut self, n: u64, buttons: &[(&str, Place)]) {
            self.show(buttons);
            for _ in 0..n / 100 {
                self.now += ms(100);
                self.show(buttons);
            }
        }
        fn press(&mut self, key: &str, at: Place) {
            self.t.pointer_down(at, self.now, self.now);
            self.t.down(key, Some(at));
        }
        fn click(&mut self, key: &str, at: Place) -> bool {
            self.press(key, at);
            self.now += ms(80);
            self.t.released(key, Some(at), true) == Verdict::Counts
        }
    }

    #[test]
    fn a_calm_click_counts_and_an_early_one_does_not() {
        let mut w = World::new();
        w.pass(600, &[("a", A)]);
        assert!(!w.click("a", A), "seen for 0.6 s");
        w.pass(700, &[("a", A)]);
        assert!(w.click("a", A));
        assert!(!World::new().click("a", A), "never seen");
    }

    #[test]
    fn the_second_of_two_clicks_never_counts() {
        // two requests waiting; answering the first puts the second's button in its place
        let mut w = World::new();
        w.pass(2000, &[("a", A), ("b", Place { x: 100.0, y: 300.0 })]);
        assert!(w.click("a", A));
        w.show(&[("b", A)]);
        w.now += ms(40);
        assert!(!w.click("b", A));
        // the same button, just before and just after it was ready
        let mut w = World::new();
        w.pass(600, &[("a", A)]);
        assert!(!w.click("a", A), "a moment too early");
        w.now += ms(100);
        assert!(!w.click("a", A), "ready by now, but the second click of two");
        w.pass(600, &[("a", A)]);
        assert!(w.click("a", A), "a calm one counts");
        // the first of the two was on something else at that spot; and a click elsewhere in between makes it a new one
        w.pass(600, &[("a", A)]);
        w.t.pointer_down(A, w.now, w.now);
        w.now += ms(100);
        assert!(!w.click("a", A));
        w.t.pointer_down(Place { x: 10.0, y: 10.0 }, w.now, w.now);
        assert!(w.click("a", A));
    }

    /// R25-R1: the press is judged by when it was made, however late Atlas gets round to it.
    #[test]
    fn a_freeze_makes_no_press_calm() {
        for hang in [0, 750, 800, 850, 1500] {
            let mut w = World::new();
            w.pass(2000, &[("a", A)]);
            assert!(w.click("a", A));
            // the next request slides in; 130 ms later he clicks again, and Atlas hangs before it reads that
            w.show(&[("b", A)]);
            w.now += ms(130);
            let made = w.now;
            w.now += ms(hang);
            w.t.pointer_down(A, made, w.now);
            w.t.down("b", Some(A));
            assert_eq!(w.t.released("b", Some(A), true), Verdict::TooSoon, "after {hang} ms");
            // the same with a key
            assert_eq!(w.t.key("b", Some(A), true, made), Verdict::TooSoon, "Enter, after {hang} ms");
        }
        // two clicks 200 ms apart, both read after a freeze: still two clicks of one
        let mut w = World::new();
        w.pass(2000, &[("a", A)]);
        let first = w.now;
        w.now += ms(700);
        w.t.pointer_down(A, first, w.now);
        w.t.pointer_down(A, first + ms(200), w.now);
        w.t.down("a", Some(A));
        assert_eq!(w.t.released("a", Some(A), true), Verdict::TooSoon);
    }

    /// R25-R1: holding the button doesn't make up for having pressed too early.
    #[test]
    fn a_slow_press_that_began_too_early_never_counts() {
        for hold in [100, 700, 1000, 3000] {
            let mut w = World::new();
            w.show(&[("a", A)]);
            w.now += ms(120);
            w.press("a", A);
            w.pass(hold, &[("a", A)]);
            assert_eq!(w.t.released("a", Some(A), true), Verdict::TooSoon, "held {hold} ms");
        }
        // and a calm one may be held as long as he likes
        let mut w = World::new();
        w.pass(1000, &[("a", A)]);
        w.press("a", A);
        w.pass(3000, &[("a", A)]);
        assert_eq!(w.t.released("a", Some(A), true), Verdict::Counts);
    }

    #[test]
    fn time_counts_from_the_first_frame_drawn_not_from_the_report() {
        let mut w = World::new();
        for _ in 0..20 {
            w.t.look("a", Some(A), w.now);
            w.now += ms(100);
        }
        assert!(w.t.waits_for_a_frame("a") && w.t.place("a").is_none());
        assert!(!w.click("a", A), "two seconds, but never drawn");
        w.t.frame();
        w.pass(700, &[("a", A)]);
        assert!(w.click("a", A));
    }

    #[test]
    fn a_button_that_moved_or_changed_starts_again() {
        let b = Place { x: 100.0, y: 260.0 };
        let mut w = World::new();
        w.pass(2000, &[("a", A)]);
        // it slid under the pointer between two reports: judged by where it is at the press
        assert!(!w.click("a", b));
        w.pass(1000, &[("a", b)]);
        assert!(w.click("a", b));
        // it slid away under a finger that was already down
        w.pass(1000, &[("a", b)]);
        w.press("a", b);
        assert_eq!(w.t.released("a", Some(A), true), Verdict::TooSoon);
        // another request in the same place
        w.pass(1000, &[("a", b)]);
        assert!(!w.click("a2", b));
        // a hover or a rounding isn't a move, a slow drift is
        let mut w = World::new();
        w.pass(1000, &[("a", A)]);
        assert!(w.click("a", Place { x: 102.0, y: 199.0 }));
        let mut w = World::new();
        for i in 0..8_u8 {
            w.pass(100, &[("a", Place { x: 100.0, y: 200.0 + 2.0 * f32::from(i) })]);
        }
        assert!(!w.click("a", Place { x: 100.0, y: 214.0 }));
    }

    /// R25-R3: a no as well.
    #[test]
    fn the_request_must_be_the_one_the_finger_went_down_on() {
        for waits in [true, false] {
            let mut w = World::new();
            w.pass(1000, &[("a", A)]);
            w.press("a", A);
            // while the button is held, the bot moves on and asks something else, and time goes by
            w.pass(2000, &[("b", A)]);
            assert_eq!(w.t.released("b", Some(A), waits), Verdict::Changed);
            // and a click nobody saw begin
            assert_eq!(w.t.released("b", Some(A), waits), Verdict::TooSoon);
        }
        // a no needs no waiting, and may move while it is held
        let mut w = World::new();
        w.press("no", A);
        assert_eq!(w.t.released("no", Some(Place { x: 100.0, y: 20.0 }), false), Verdict::Counts);
        assert_eq!(w.t.key("no", Some(A), false, w.now), Verdict::Counts);
    }

    #[test]
    fn time_out_of_view_does_not_count() {
        let mut w = World::new();
        w.pass(1000, &[("a", A)]);
        w.t.clear(); // put away, covered, moved, resized
        assert!(!w.click("a", A));
        let mut w = World::new();
        w.pass(1000, &[("a", A)]);
        w.t.look("a", None, w.now); // under a sheet, or another program's window
        assert!(!w.click("a", A));
        let mut w = World::new();
        w.pass(1000, &[("a", A)]);
        w.now += Duration::from_secs(5); // no word from it: it can't have been in view
        assert!(!w.click("a", A));
        let mut w = World::new();
        w.pass(1000, &[("a", A)]);
        w.t.pointer_down(A, w.now, w.now);
        w.t.down("a", None);
        assert_eq!(w.t.released("a", Some(A), true), Verdict::TooSoon, "covered as it was pressed");
        w.press("a", A);
        assert_eq!(w.t.released("a", None, true), Verdict::TooSoon, "covered as it was let go");
        // the window moves between the press and the release
        let mut w = World::new();
        w.pass(1000, &[("a", A)]);
        w.press("a", A);
        w.t.clear();
        assert_eq!(w.t.released("a", Some(A), true), Verdict::TooSoon);
    }

    #[test]
    fn keys_need_the_same_wait_but_no_mouse() {
        let mut w = World::new();
        w.pass(300, &[("a", A)]);
        assert_eq!(w.t.key("a", Some(A), true, w.now), Verdict::TooSoon);
        w.pass(700, &[("a", A)]);
        assert_eq!(w.t.key("a", Some(A), true, w.now), Verdict::Counts);
    }

    #[test]
    fn a_yes_is_a_yes_to_what_its_button_names() {
        for key in ["allow:pay:p-1", "home:pay:p-1", "sheet:confirm:Really?:p-1", "allow:m:p-1:today"] {
            assert!(names(key, "p-1"), "{key}");
        }
        for key in ["allow:pay:p-10", "allow:pay:p-2", "allow:pay:", "allow"] {
            assert!(!names(key, "p-1"), "{key}");
        }
        assert!(!names("allow:pay:", ""), "a request without an id can't be allowed");
        assert!(!saying_yes("p-1"), "nobody has pressed anything");
        // a bot called like the tool it is given (R25-R9): only the exact answer counts
        YES.set(Some("trading/trading".into()));
        assert!(saying_yes("trading/trading"));
        assert!(!saying_yes("trading") && !saying_yes("mail/trading") && !saying_yes(""));
        YES.set(None);
    }

    /// Where the system's own times are lost: what is read after a busy pass may be as old as that pass.
    #[test]
    fn what_a_freeze_kept_waiting_counts_as_made_when_it_began() {
        let t = Instant::now();
        let mut p = Passes::default();
        p.begin(t);
        assert_eq!(p.earliest, Some(t));
        // an idle loop wakes for an event: it has only just come
        p.ended = Some(t + ms(1));
        p.begin(t + ms(400));
        assert_eq!(p.earliest, Some(t + ms(400)));
        // that pass takes 800 ms, and the next one begins at once
        p.ended = Some(t + ms(1200));
        p.begin(t + ms(1200));
        assert_eq!(p.earliest, Some(t + ms(400)));
    }
}
