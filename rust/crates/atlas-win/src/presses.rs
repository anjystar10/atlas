//! # Every press at its own place and time (Windows)
//!
//! Windows says with every press and release where the pointer was, and when. winit drops both, and Slint goes by the last
//! place it heard the pointer move to and by the moment it got round to the click.
//!
//! - **Place.** The two can differ when a program has just moved the pointer (remote desktop, a shared mouse, "snap to the
//!   default button"): then a click on DENY could count for ALLOW, where the pointer was a moment ago (REVIEW.md
//!   R10-R15). So before winit gets a press or a release, its window is told of a move to that press's own place. winit
//!   turns it into an ordinary move and Slint hands that over before the press. If the place was already right, winit
//!   drops the repeat.
//! - **Time.** If Atlas hangs for a moment, a click made in haste is read late and would look calm (R25-R1). [`made`]
//!   gives the time Windows wrote on the press.
//!
//! # And whose hand it was (R25-R7)
//!
//! Any program can put a message in Atlas's queue that looks like a click, or hand it to the window directly. Windows
//! marks what comes through `SendInput` as made up, but a posted or sent message isn't input at all, so it carries no
//! mark. So the question isn't "is it marked as made up?" but "**does Windows say it came from a device?**"
//! (`GetCurrentInputMessageSource`: `IMO_HARDWARE`), and anything else, unknown included, is no yes:
//!
//! - The answer is noted for each press and release as it leaves the queue, and it is good for that one event only.
//! - A message *sent* by another program never passes the queue; `InSendMessageEx` tells.
//! - A click needs both: the button (or finger) went down by hand, and came up by hand.
//! - For a second after a press that wasn't proven, nothing of his counts as a yes either ([`DOUBT`]): a program could have
//!   put the focus on ALLOW just before his own Enter.
//! - The keyboard's focus counts only where his own Tab brought it ([`tabbed`], ONE-R1): otherwise another program could
//!   choose what his next Enter answers. `src/steady.rs` asks when an answering button gets the focus.
//! - UI Automation's Invoke makes no input at all, so there is nothing to note, and it is no yes either.
//!
//! What this can't tell apart: Windows counts programs with the "UI access" right as hardware. That takes a signature
//! Windows trusts and an installation under Program Files; the on-screen keyboard is one.

#![allow(unsafe_code)] // a look at the message winit is about to dispatch, plain questions about it, one SendMessageW

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use slint::winit_030::winit::event::{ElementState, MouseButton, TouchPhase, WindowEvent};
use slint::winit_030::winit::event_loop::EventLoop;
use slint::winit_030::winit::keyboard::{Key, NamedKey};
use slint::winit_030::winit::platform::windows::EventLoopBuilderExtWindows;
use slint::winit_030::{EventLoopBuilder, SlintEvent};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_SPACE, VK_TAB};
use windows::Win32::UI::Input::{GetCurrentInputMessageSource, IMO_HARDWARE, INPUT_MESSAGE_SOURCE};
use windows::Win32::UI::WindowsAndMessaging::{
    InSendMessageEx, MSG, SendMessageW, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_POINTERDOWN,
    WM_POINTERUP, WM_SYSKEYDOWN, WM_TOUCH,
};

/// What was pressed, or let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    ButtonDown,
    ButtonUp,
    FingerDown,
    FingerUp,
    /// Enter.
    Enter,
    /// Space.
    Space,
    /// Tab, with Shift or without: it moves the focus.
    Tab,
    /// Any other key: it presses no button.
    OtherKey,
}

impl Press {
    /// The press this message is, if it is one. A `WM_TOUCH` may be either, so it is noted as both.
    fn of_message(message: u32, key: usize) -> &'static [Self] {
        match message {
            WM_LBUTTONDOWN => &[Self::ButtonDown],
            WM_LBUTTONUP => &[Self::ButtonUp],
            WM_POINTERDOWN => &[Self::FingerDown],
            WM_POINTERUP => &[Self::FingerUp],
            WM_TOUCH => &[Self::FingerDown, Self::FingerUp],
            WM_KEYDOWN | WM_SYSKEYDOWN if key == usize::from(VK_RETURN.0) => &[Self::Enter],
            WM_KEYDOWN | WM_SYSKEYDOWN if key == usize::from(VK_SPACE.0) => &[Self::Space],
            WM_KEYDOWN | WM_SYSKEYDOWN if key == usize::from(VK_TAB.0) => &[Self::Tab],
            WM_KEYDOWN | WM_SYSKEYDOWN => &[Self::OtherKey],
            _ => &[],
        }
    }

    /// The press this event of winit's is, if it is one.
    fn of_event(event: &WindowEvent) -> Option<Self> {
        match event {
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                Some(if state.is_pressed() { Self::ButtonDown } else { Self::ButtonUp })
            }
            WindowEvent::Touch(t) if t.phase == TouchPhase::Started => Some(Self::FingerDown),
            WindowEvent::Touch(t) if t.phase == TouchPhase::Ended => Some(Self::FingerUp),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                Some(match event.logical_key {
                    Key::Named(NamedKey::Enter) => Self::Enter,
                    Key::Named(NamedKey::Space) => Self::Space,
                    Key::Named(NamedKey::Tab) => Self::Tab,
                    _ => Self::OtherKey,
                })
            }
            _ => None,
        }
    }
}

/// How long after an unproven press yours don't count either.
const DOUBT: Duration = Duration::from_secs(1);

/// Whose hand made the press being handled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    /// Windows says that it came from a device.
    Yours,
    /// Windows doesn't say so: made up, sent by a program, or unknown.
    Unproven,
}

/// Follows each press from the queue to the event it becomes.
#[derive(Debug, Default)]
struct Hands {
    /// The last press that left the queue: what it can be, and whether a device made it. Good for one event.
    noted: Option<(&'static [Press], bool)>,
    /// The button or finger that is down now, and whether a device put it there.
    down: Option<(Press, bool)>,
    /// The press being handled.
    now: Option<Hand>,
    /// It is a Tab.
    tab: bool,
    /// When the last unproven press came.
    unproven: Option<Instant>,
}

impl Hands {
    /// A message left the queue. `hardware`: Windows says that a device made it.
    fn left_the_queue(&mut self, presses: &'static [Press], hardware: bool) {
        self.now = None; // whatever was being handled is over
        if !presses.is_empty() {
            self.noted = Some((presses, hardware));
        }
    }

    /// winit's window reports an event. `sent`: while it is answering a message that another thread or program sent
    /// straight to it, so what left the queue last has nothing to do with it.
    fn event(&mut self, press: Option<Press>, sent: bool, at: Instant) {
        let Some(press) = press else {
            self.now = None;
            return;
        };
        let by_device = !sent && self.noted.take().is_some_and(|(what, hardware)| hardware && what.contains(&press));
        let yours = match press {
            Press::ButtonDown | Press::FingerDown => {
                self.down = Some((press, by_device));
                by_device
            }
            Press::ButtonUp => by_device && self.down.take() == Some((Press::ButtonDown, true)),
            Press::FingerUp => by_device && self.down.take() == Some((Press::FingerDown, true)),
            Press::Enter => true,
            Press::Space | Press::Tab | Press::OtherKey => by_device,
        };
        if matches!(press, Press::ButtonUp | Press::FingerUp) {
            self.down = None;
        }
        if !by_device && press != Press::Enter {
            self.unproven = Some(at);
        }
        let doubt = self.unproven.is_some_and(|t| at.saturating_duration_since(t) < DOUBT);
        self.now = Some(if yours && !doubt { Hand::Yours } else { Hand::Unproven });
        self.tab = press == Press::Tab;
    }

    /// Is a Tab of yours being handled?
    fn tabbed(&self) -> bool {
        self.tab && self.now == Some(Hand::Yours)
    }
}

thread_local! {
    /// The time on the last press of a key, a button or a finger (milliseconds since Windows started, as `GetTickCount`
    /// counts). Not on whatever message is being handled: winit hands a key on with the `WM_CHAR` that follows it, and
    /// that one gets its time when Atlas gets round to the key.
    static TIME: Cell<Option<u32>> = const { Cell::new(None) };
    static ORIGIN: Cell<Option<i32>> = const { Cell::new(None) };
    static HANDS: RefCell<Hands> = const { RefCell::new(Hands { noted: None, down: None, now: None, tab: false, unproven: None }) };
}

/// Whose hand made the press that is being handled right now; `None` if none is. UI thread only.
#[must_use]
pub fn hand() -> Option<Hand> {
    HANDS.with_borrow(|h| h.now)
}

/// Is the press being handled right now a Tab that a device made? UI thread only.
#[must_use]
pub fn tabbed() -> bool {
    HANDS.with_borrow(Hands::tabbed)
}

/// winit's window reports this event; call it before anything else looks at it. UI thread only.
pub fn event(event: &WindowEvent) {
    // SAFETY: a plain question about the message this thread is answering
    let sent = unsafe { InSendMessageEx(None) } != 0;
    HANDS.with_borrow_mut(|h| h.event(Press::of_event(event), sent, Instant::now()));
}

/// The event loop's pass is over, and with it every press. UI thread only.
pub fn over() {
    HANDS.with_borrow_mut(|h| h.now = None);
}

/// Where Windows says the message this thread has just taken from its queue comes from (`IMO_HARDWARE`, `IMO_INJECTED`,
/// ...). `None`: it can't say.
fn origin() -> Option<i32> {
    let mut from = INPUT_MESSAGE_SOURCE::default();
    // SAFETY: an out-parameter that outlives the call
    unsafe { GetCurrentInputMessageSource(&raw mut from) }.ok().map(|()| from.originId.0)
}

/// What Windows said about the last press or release that left the queue (for the click test). UI thread only.
#[must_use]
pub fn last_origin() -> Option<i32> {
    ORIGIN.get()
}

/// winit's event loop, with every press and release of the left button brought to its own place, and every press's time
/// noted.
#[must_use]
pub fn event_loop() -> EventLoopBuilder {
    let mut builder = EventLoop::<SlintEvent>::with_user_event();
    builder.with_msg_hook(|msg| {
        // SAFETY: winit passes the MSG it has just taken from the queue, alive for the length of this call
        let msg = unsafe { &*msg.cast::<MSG>() };
        if matches!(msg.message, WM_LBUTTONDOWN | WM_KEYDOWN | WM_SYSKEYDOWN | WM_POINTERDOWN | WM_TOUCH) {
            TIME.set(Some(msg.time));
        }
        let presses = Press::of_message(msg.message, msg.wParam.0);
        let origin = if presses.is_empty() { None } else { origin() };
        if !presses.is_empty() {
            ORIGIN.set(origin);
        }
        let hardware = origin == Some(IMO_HARDWARE.0);
        if matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONUP) {
            // SAFETY: a move for the same window on its own thread, with the press's own buttons and place
            unsafe { SendMessageW(msg.hwnd, WM_MOUSEMOVE, Some(msg.wParam), Some(msg.lParam)) };
        }
        // (after that move, which is an event of its own)
        HANDS.with_borrow_mut(|h| h.left_the_queue(presses, hardware));
        false // winit handles the press itself
    });
    builder
}

/// How long ago `time` was, by a clock that starts again from 0 every 49.7 days. A time a little ahead of the clock (it
/// moves in steps of up to 16 ms) is now.
fn age(time: u32, clock: u32) -> Duration {
    let ms = clock.wrapping_sub(time);
    Duration::from_millis(if ms > u32::MAX / 2 { 0 } else { ms.into() })
}

/// When the press being handled was made. If it is one this file doesn't know of, that is the time of an earlier one, so it
/// counts as too early rather than calm. `None`: nothing was pressed yet, or longer ago than `Instant` can say.
#[must_use]
pub fn made(now: Instant) -> Option<Instant> {
    let time = TIME.get()?;
    // SAFETY: no arguments, no pointers
    let clock = unsafe { GetTickCount() };
    now.checked_sub(age(time, clock))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_messages_age_survives_the_clock_starting_again() {
        assert_eq!(age(1_000, 1_850), Duration::from_millis(850));
        assert_eq!(age(u32::MAX - 99, 100), Duration::from_millis(200));
        assert_eq!(age(1_010, 1_000), Duration::ZERO, "a step ahead of the clock");
    }

    const DOWN: &[Press] = &[Press::ButtonDown];
    const UP: &[Press] = &[Press::ButtonUp];

    /// A tracker with a clock that has moved past the doubt before every press, unless a test says otherwise.
    struct World(Hands, Instant);

    impl World {
        fn new() -> Self {
            Self(Hands::default(), Instant::now())
        }
        fn calm(&mut self) {
            self.1 += DOUBT;
        }
        fn left_the_queue(&mut self, presses: &'static [Press], hardware: bool) {
            self.0.left_the_queue(presses, hardware);
        }
        fn event(&mut self, press: Option<Press>, sent: bool) {
            self.0.event(press, sent, self.1);
        }
        fn now(&self) -> Option<Hand> {
            self.0.now
        }
    }

    /// One press by hand, then what it may be used for.
    fn click(h: &mut World, down: bool, up: bool) -> Option<Hand> {
        h.left_the_queue(DOWN, down);
        h.event(Some(Press::ButtonDown), false);
        h.event(None, false); // the pointer moves a little
        h.left_the_queue(UP, up);
        h.event(Some(Press::ButtonUp), false);
        h.now()
    }

    /// R25-R7: only what Windows says a device made, from the press to the release.
    #[test]
    fn a_click_is_yours_only_if_a_device_made_both_halves() {
        let mut h = World::new();
        assert_eq!(h.now(), None, "nobody has pressed anything");
        for (down, up, hand) in [
            (true, true, Hand::Yours),
            (false, false, Hand::Unproven),
            (false, true, Hand::Unproven),
            (true, false, Hand::Unproven),
            (true, true, Hand::Yours),
        ] {
            h.calm();
            assert_eq!(click(&mut h, down, up), Some(hand), "down {down}, up {up}");
        }
        // it is good for that one event
        h.left_the_queue(&[], false);
        assert_eq!(h.now(), None);
    }

    /// Another program hands the window its own click right after, or in the middle of, one of yours.
    #[test]
    fn a_sent_press_never_borrows_yours() {
        let mut h = World::new();
        assert_eq!(click(&mut h, true, true), Some(Hand::Yours));
        for press in [Press::ButtonDown, Press::ButtonUp, Press::Enter] {
            h.event(Some(press), true);
            assert_eq!(h.now(), Some(Hand::Unproven), "{press:?} after a click of yours");
        }
        // yours has left the queue, and before the window hears of it a sent one arrives
        h.left_the_queue(&[Press::Enter], true);
        h.event(Some(Press::Enter), true);
        assert_eq!(h.now(), Some(Hand::Unproven));
        h.calm();
        h.event(Some(Press::Enter), false);
        assert_eq!(h.now(), Some(Hand::Yours), "yours still counts, once");
        h.event(Some(Press::Enter), false);
        assert_eq!(h.now(), Some(Hand::Unproven), "an event without a message of its own");
        // your button is down, a sent one comes up
        h.left_the_queue(DOWN, true);
        h.event(Some(Press::ButtonDown), false);
        h.event(Some(Press::ButtonUp), true);
        assert_eq!(h.now(), Some(Hand::Unproven));
    }

    #[test]
    fn a_note_is_good_only_for_the_key_or_button_it_was_made_for() {
        let mut h = World::new();
        // you type an "a"; what comes out is an Enter
        h.left_the_queue(Press::of_message(WM_KEYDOWN, 0x41), true);
        h.event(Some(Press::Enter), false);
        assert_eq!(h.now(), Some(Hand::Unproven));
        h.calm();
        h.left_the_queue(Press::of_message(WM_KEYDOWN, 0x0D), true);
        h.left_the_queue(&[], false); // its WM_CHAR, with which winit hands the key on
        h.event(Some(Press::Enter), false);
        assert_eq!(h.now(), Some(Hand::Yours));
        // a finger, by either kind of message
        for (down, up) in [(WM_POINTERDOWN, WM_POINTERUP), (WM_TOUCH, WM_TOUCH)] {
            h.left_the_queue(Press::of_message(down, 0), true);
            h.event(Some(Press::FingerDown), false);
            h.left_the_queue(Press::of_message(up, 0), true);
            h.event(Some(Press::FingerUp), false);
            assert_eq!(h.now(), Some(Hand::Yours));
        }
        // a finger went down, a button comes up
        h.left_the_queue(Press::of_message(WM_POINTERDOWN, 0), true);
        h.event(Some(Press::FingerDown), false);
        h.left_the_queue(UP, true);
        h.event(Some(Press::ButtonUp), false);
        assert_eq!(h.now(), Some(Hand::Unproven));
    }

    /// ONE-R1: the focus is his only if his own Tab is being handled when it arrives.
    #[test]
    fn only_a_tab_of_yours_brings_the_keyboard() {
        let mut h = World::new();
        let tab = Press::of_message(WM_KEYDOWN, 0x09);
        assert!(!h.0.tabbed(), "nothing is pressed");
        for (hardware, sent, his) in [(true, false, true), (false, false, false), (true, true, false)] {
            h.calm();
            h.left_the_queue(tab, hardware);
            h.event(Some(Press::Tab), sent);
            assert_eq!(h.0.tabbed(), his, "hardware {hardware}, sent {sent}");
        }
        // another key of his moves nothing, and when the Tab is over so is its word
        h.calm();
        h.left_the_queue(Press::of_message(WM_KEYDOWN, 0x41), true);
        h.event(Some(Press::OtherKey), false);
        assert!(!h.0.tabbed());
        h.left_the_queue(tab, true);
        h.event(Some(Press::Tab), false);
        h.event(None, false);
        assert!(!h.0.tabbed());
    }

    /// A program moves the focus to ALLOW; his own Enter, meant for something else, follows.
    #[test]
    fn for_a_second_after_a_programs_press_yours_is_no_yes() {
        let mut h = World::new();
        h.left_the_queue(Press::of_message(WM_KEYDOWN, 0x09), false);
        h.event(Some(Press::Tab), false);
        for (after, hand) in [(300, Hand::Unproven), (600, Hand::Unproven), (200, Hand::Yours)] {
            h.1 += Duration::from_millis(after);
            h.left_the_queue(&[Press::Enter], true);
            h.event(Some(Press::Enter), false);
            assert_eq!(h.now(), Some(hand));
        }
    }
}
