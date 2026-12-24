//! # A yes counts only on a button you had time to see
//!
//! The rule of the shipped app (`desktop/renderer/steady.js`, REVIEW.md R20-R1 and P7-R9). When one request is
//! answered, the next can slide into the same place, and the second click of a double click would allow that one too.
//! So a button that says yes (`YesArea` in ui/shell/widgets.slint, the only one there is) carries a key naming what it
//! says yes to, and a press on it counts only if
//!
//! - that button, with that key, has been in the same place, really in view, for [`WAIT`];
//! - the press began on that same key (the request can change under a finger that is already down);
//! - it isn't the second click of two.
//!
//! It is all judged at the moment of the click, from the button's place at that moment, never from a state that may
//! still be on its way. The button reports its place ten times a second while the window can be seen. A button that
//! stops reporting (hidden, scrolled away, under a sheet) starts again from nothing.
//!
//! This protects you from yourself. That a press may be a bot's is [`crate::gate`]'s question, and it is asked too.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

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

#[derive(Debug)]
struct Seen {
    at: Place,
    since: Instant,
    last: Instant,
}

#[derive(Debug)]
struct Down {
    key: String,
    second: bool,
}

/// Remembers how long each yes button has been where it is. Times are given, so it can be tested alone.
#[derive(Debug, Default)]
pub struct Tracker {
    seen: HashMap<String, Seen>,
    /// The press under way on a yes button.
    down: Option<Down>,
    /// The last press anywhere in the window: where the pointer was, and when.
    last_press: Option<(Place, Instant)>,
    /// The press now being handed out: is it the second click of two? `None`: nobody saw it.
    second: Option<bool>,
}

impl Tracker {
    /// The button for `key` is at `at` (its middle), or can't be seen (`None`).
    pub fn look(&mut self, key: &str, at: Option<Place>, now: Instant) {
        self.seen.retain(|_, s| now.saturating_duration_since(s.last) < GAP);
        let Some(at) = at else {
            self.seen.remove(key);
            return;
        };
        match self.seen.get_mut(key) {
            // `at` stays the first place, so a slow drift adds up to a move
            Some(s) if s.at.within(at, NEAR) => s.last = now,
            _ => {
                self.seen.insert(key.to_owned(), Seen { at, since: now, last: now });
            }
        }
    }

    /// Nothing has been seen yet: the window was put away or covered.
    pub fn clear(&mut self) {
        self.seen.clear();
        self.down = None;
    }

    /// The mouse went down somewhere in the window, whatever is there. Comes before the button hears of it.
    pub fn pointer_down(&mut self, pointer: Place, now: Instant) {
        self.second = Some(
            self.last_press
                .is_some_and(|(p, t)| p.within(pointer, ONE_SPOT) && now.saturating_duration_since(t) < TWICE),
        );
        self.last_press = Some((pointer, now));
    }

    /// That press is on the button for `key`.
    pub fn down(&mut self, key: &str) {
        // a press nobody saw arrive doesn't count
        self.down = Some(Down { key: key.to_owned(), second: self.second.take().unwrap_or(true) });
    }

    /// The button for `key`, now at `at`, was pressed: with the mouse (`down` came before) or with a key. Does it
    /// count?
    pub fn press(&mut self, key: &str, at: Option<Place>, by_mouse: bool, now: Instant) -> bool {
        let down = self.down.take();
        self.look(key, at, now);
        let began_here = !by_mouse || down.is_some_and(|d| d.key == key && !d.second);
        began_here && self.seen.get(key).is_some_and(|s| now.saturating_duration_since(s.since) >= WAIT)
    }

    /// Where the button for `key` was last seen.
    #[must_use]
    pub fn place(&self, key: &str) -> Option<Place> {
        self.seen.get(key).map(|s| s.at)
    }
}

thread_local! {
    /// The window's tracker (one window, on the UI thread).
    static TRACKER: RefCell<Tracker> = RefCell::default();
}

static DROPPED: AtomicU64 = AtomicU64::new(0);

/// How many presses on a yes button didn't count since Atlas started (for the click test).
#[must_use]
pub fn dropped() -> u64 {
    DROPPED.load(Ordering::Relaxed)
}

/// Where the window's button for `key` is, once it has been seen (for the click test). UI thread only.
#[must_use]
pub fn place(key: &str) -> Option<Place> {
    TRACKER.with_borrow(|t| t.place(key))
}

/// Start afresh: the window was put away or covered, or has just come back. UI thread only.
pub fn clear() {
    TRACKER.with_borrow_mut(Tracker::clear);
}

/// The left button (or a finger) went down in the window, at `at`; from winit's events, before Slint hands the press out.
/// UI thread only.
pub fn pointer_down(at: Place) {
    TRACKER.with_borrow_mut(|t| t.pointer_down(at, Instant::now()));
}

/// Connects the markup's `Steady` global. `say` is told when a press didn't count.
pub fn wire(ui: &crate::AppWindow, say: impl Fn() + 'static) {
    use slint::ComponentHandle;
    let s = ui.global::<crate::Steady>();
    let at = |x, y, seen: bool| seen.then_some(Place { x, y });
    s.on_look(move |key, x, y, seen| TRACKER.with_borrow_mut(|t| t.look(&key, at(x, y, seen), Instant::now())));
    s.on_down(|key| TRACKER.with_borrow_mut(|t| t.down(&key)));
    s.on_press(move |key, x, y, seen, by_mouse| {
        let counts = TRACKER.with_borrow_mut(|t| t.press(&key, at(x, y, seen), by_mouse, Instant::now()));
        if !counts {
            DROPPED.fetch_add(1, Ordering::Relaxed);
            say();
        }
        counts
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Place = Place { x: 100.0, y: 200.0 };

    struct World {
        t: Tracker,
        now: Instant,
    }

    impl World {
        fn new() -> Self {
            Self { t: Tracker::default(), now: Instant::now() }
        }
        /// `ms` go by with these buttons in view, reporting every 100 ms as the real ones do.
        fn pass(&mut self, ms: u64, buttons: &[(&str, Place)]) {
            for (k, p) in buttons {
                self.t.look(k, Some(*p), self.now);
            }
            for _ in 0..ms / 100 {
                self.now += Duration::from_millis(100);
                for (k, p) in buttons {
                    self.t.look(k, Some(*p), self.now);
                }
            }
        }
        fn click(&mut self, key: &str, at: Place) -> bool {
            self.t.pointer_down(at, self.now);
            self.t.down(key);
            self.now += Duration::from_millis(80);
            self.t.press(key, Some(at), true, self.now)
        }
    }

    #[test]
    fn a_calm_click_counts_and_an_early_one_does_not() {
        let mut w = World::new();
        w.pass(500, &[("a", A)]);
        assert!(!w.click("a", A), "seen for 0.58 s");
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
        w.t.look("b", Some(A), w.now);
        w.now += Duration::from_millis(40);
        assert!(!w.click("b", A));
        // the same button, just before and just after it was ready
        let mut w = World::new();
        w.pass(600, &[("a", A)]);
        assert!(!w.click("a", A), "0.68 s: a moment too early");
        w.now += Duration::from_millis(100);
        assert!(!w.click("a", A), "ready by now, but the second click of two");
        w.pass(600, &[("a", A)]);
        assert!(w.click("a", A), "a calm one counts");
        // the first of the two was on something else at that spot; and a click elsewhere in between makes it a new one
        w.pass(600, &[("a", A)]);
        w.t.pointer_down(A, w.now);
        w.now += Duration::from_millis(100);
        assert!(!w.click("a", A));
        w.t.pointer_down(Place { x: 10.0, y: 10.0 }, w.now);
        assert!(w.click("a", A));
    }

    #[test]
    fn a_button_that_moved_or_changed_starts_again() {
        let b = Place { x: 100.0, y: 260.0 };
        let mut w = World::new();
        w.pass(2000, &[("a", A)]);
        // it slid under the pointer between two reports: judged by where it is at the click
        assert!(!w.click("a", b));
        w.pass(1000, &[("a", b)]);
        assert!(w.click("a", b));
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

    #[test]
    fn the_request_must_be_the_one_the_finger_went_down_on() {
        let mut w = World::new();
        w.pass(1000, &[("a", A)]);
        w.t.pointer_down(A, w.now);
        w.t.down("a");
        // while the button is held, the bot moves on and asks something else, and time goes by
        w.pass(2000, &[("b", A)]);
        assert!(!w.t.press("b", Some(A), true, w.now));
        // and a click nobody saw begin
        w.pass(1000, &[("b", A)]);
        assert!(!w.t.press("b", Some(A), true, w.now));
    }

    #[test]
    fn time_out_of_view_does_not_count() {
        let mut w = World::new();
        w.pass(1000, &[("a", A)]);
        w.t.clear(); // put away
        assert!(!w.click("a", A));
        let mut w = World::new();
        w.pass(1000, &[("a", A)]);
        w.t.look("a", None, w.now); // under a sheet
        assert!(!w.click("a", A));
        let mut w = World::new();
        w.pass(1000, &[("a", A)]);
        w.now += Duration::from_secs(5); // no word from it: it can't have been in view
        assert!(!w.click("a", A));
        let mut w = World::new();
        w.pass(1000, &[("a", A)]);
        w.t.pointer_down(A, w.now);
        w.t.down("a");
        assert!(!w.t.press("a", None, true, w.now), "a button that can't be seen");
    }

    #[test]
    fn keys_need_the_same_wait_but_no_mouse() {
        let mut w = World::new();
        w.pass(300, &[("a", A)]);
        assert!(!w.t.press("a", Some(A), false, w.now));
        w.pass(700, &[("a", A)]);
        assert!(w.t.press("a", Some(A), false, w.now));
    }
}
