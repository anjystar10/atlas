//! # The gate: while Atlas makes input, Atlas's own windows don't listen
//!
//! Only your own taps approve anything (ROADMAP §2 rule 1). Screen control checks whose window it is about to click
//! or type in and refuses Atlas's own ([`super::screen`]), but between that check and the input arriving, Atlas's
//! window can come up under it (REVIEW.md R10-R11). No check on the sending side can close that gap, so it is closed
//! on the receiving side:
//!
//! 1. **The gate.** An action [`Run::hold`]s the gate from before its check until its last event is sent. While it
//!    is closed, nothing in Atlas can be approved or widened, whatever way the press came (accessibility included):
//!    those controls ask [`locked`]. Atlas's hotkey does nothing, and keys that may be a bot's don't reach a text
//!    field ([`drop_key`]).
//! 2. **Draining.** Sent isn't received: events may still wait in the queue of Atlas's UI thread, however busy it
//!    is. So the gate opens only at the end of a pass of that thread's event loop which *began* after the last event
//!    had been delivered ([`round_began`], [`round_ended`]): such a pass has read everything there was. Posting a
//!    job to the UI thread wouldn't do: winit runs posted jobs, and jobs posted by those, in one pass, whose input
//!    was read before them.
//! 3. **The OS's own word** (Windows): where each press comes from is known per event ([`made_up_input`]). Made-up input is
//!    marked; a message that a program posts or sends isn't, so only what Windows says a device made counts
//!    (`crate::presses`). A press or an Enter made by another program can't approve, however late it comes: the Electron
//!    Atlas's bots included. (Except a program with Windows' "UI access" right, which counts as a device.)
//!
//! **Stop, Deny and Cancel always work.** They never ask the gate: a bot that stops itself does no harm, and you must
//! be able to stop one at any moment. [`stop`] also ends whatever screen control is doing, before its next event.
//! Between two holds the gate is always open for a moment ([`BREATH`]), however many bots act at once, and long text
//! is typed in short pieces, so you can answer Atlas meanwhile too.
//!
//! **Never stuck shut.** The hold is released when its guard is dropped: on success, on every error, and when an
//! action panics. A hold ends by itself after [`HOLD_LIMIT`], and with it the right to send anything more
//! ([`Held::check`] fails). Waiting for the UI thread ends after [`DRAIN_LIMIT`]. So a lost message or a hung action
//! locks approvals for a few seconds at most.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The longest one hold can last, whatever happens. Nothing renews it.
pub const HOLD_LIMIT: Duration = Duration::from_secs(3);
/// The longest wait for the UI thread's next pass. (If it has been stuck for longer with a bot's input still unread,
/// the OS's mark still tells that input apart on Windows; on X11 nothing would.)
pub const DRAIN_LIMIT: Duration = Duration::from_secs(5);
/// The time the system gets to deliver the last event, before the UI thread's next pass is waited for.
pub const SETTLE: Duration = Duration::from_millis(80);
/// The time the gate stays open before the next hold may close it.
pub const BREATH: Duration = Duration::from_millis(100);
/// What Atlas's own input carries on Windows (`dwExtraInfo`): "ATLS".
pub const MARK: usize = 0x4154_4C53;

type Wake = Arc<dyn Fn() -> bool + Send + Sync>;

struct State {
    next: u64,
    /// Actions under way: id, and when the hold lapses.
    active: Vec<(u64, Instant)>,
    /// When the gate was last known to be closed.
    last_closed: Option<Instant>,
    /// How often you have pressed Stop.
    stops: u64,
    /// Finished actions whose events the UI thread may not have read yet: when each finished.
    draining: Vec<Instant>,
    /// When the UI thread's current pass began. `None`: nobody reports passes (no window).
    round: Option<Instant>,
    /// Makes the UI thread do a pass.
    wake: Option<Wake>,
}

static STATE: Mutex<State> = Mutex::new(State {
    next: 0,
    active: Vec::new(),
    last_closed: None,
    stops: 0,
    draining: Vec::new(),
    round: None,
    wake: None,
});

impl State {
    fn closed(&mut self) -> bool {
        let now = Instant::now();
        let closed = self.draining.iter().any(|sent| now < *sent + DRAIN_LIMIT)
            || self.active.iter().any(|(_, until)| now < *until);
        if closed {
            self.last_closed = Some(now);
        }
        closed
    }
}

/// The lists stay consistent whatever a panicking thread was doing, so a poisoned lock is used all the same: the
/// gate must keep working after a crash.
fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Tells the gate how to make the UI thread do a pass (`slint::invoke_from_event_loop` with nothing to do). `wake`
/// returns whether it will.
pub fn set_ui(wake: impl Fn() -> bool + Send + Sync + 'static) {
    state().wake = Some(Arc::new(wake));
}

/// The UI thread's event loop starts a pass (winit's `new_events`): it will now read all waiting input.
pub fn round_began() {
    state().round = Some(Instant::now());
}

/// The pass is over (winit's `about_to_wait`): everything that was waiting when it began has been handled.
pub fn round_ended() {
    let wake = {
        let mut s = state();
        let began = s.round;
        let had = !s.draining.is_empty();
        s.draining.retain(|sent| began.is_none_or(|b| b <= *sent));
        if s.draining.is_empty() {
            s.last_closed = had.then(Instant::now).or(s.last_closed);
            return;
        }
        s.wake.clone()
    };
    // an action finished during this pass: one more. Without the lock, as the UI thread may act on it at once
    if wake.is_some_and(|w| !w()) {
        state().draining.clear();
    }
}

/// Ends every screen action under way before its next event. Safe to call from anywhere, never waits.
pub fn stop() {
    state().stops += 1;
}

/// One action, from its start: it may hold the gate several times, and ends when you press Stop.
pub struct Run {
    stops: u64,
}

const STOPPED: &str = "Stopped.";

impl Run {
    /// An action starts now.
    #[must_use]
    pub fn start() -> Self {
        Self { stops: state().stops }
    }

    /// Closes the gate, after it has been open for [`BREATH`]: waits for other actions to finish if it must. Take it
    /// before checking the target, keep it until the last event is sent.
    pub fn hold(&self) -> Result<Held, String> {
        loop {
            {
                let mut s = state();
                if s.stops != self.stops {
                    return Err(STOPPED.into());
                }
                if !s.closed() && s.last_closed.is_none_or(|t| t.elapsed() >= BREATH) {
                    s.next += 1;
                    let id = s.next;
                    s.active.push((id, Instant::now() + HOLD_LIMIT));
                    return Ok(Held { id, stops: self.stops });
                }
            }
            // a bot's own thread, for a fraction of a second; every hold and every wait ends by itself
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// The right to make input. Dropping it lets the gate open once everything has drained.
#[must_use]
pub struct Held {
    id: u64,
    stops: u64,
}

impl Held {
    /// Call right before each event. Fails once you pressed Stop or the hold has run out: then nothing more may be
    /// sent.
    pub fn check(&self) -> Result<(), String> {
        let now = Instant::now();
        let s = state();
        if s.stops != self.stops {
            Err(STOPPED.into())
        } else if s.active.iter().any(|(id, until)| *id == self.id && now < *until) {
            Ok(())
        } else {
            Err("That took too long, so the rest wasn't done; look again.".into())
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        // still held meanwhile; this is a bot's own thread, which can wait
        std::thread::sleep(SETTLE);
        let wake = {
            let mut s = state();
            s.last_closed = Some(Instant::now());
            s.active.retain(|(id, _)| *id != self.id);
            if s.wake.is_none() && s.round.is_none() {
                return; // no window that could have received anything
            }
            s.draining.push(Instant::now());
            s.wake.clone()
        };
        // The event loop has ended, and its windows with it. (If it runs but reports no passes, or nobody said how to
        // wake it, the wiring is missing: then the gate stays closed for DRAIN_LIMIT rather than opening too early.)
        if wake.is_some_and(|w| !w()) {
            state().draining.clear();
        }
    }
}

/// Is Atlas making input, or may some still be on its way to Atlas's windows?
#[must_use]
pub fn closed() -> bool {
    state().closed()
}

/// Must the control you just used refuse, because a program may have pressed it, not you? For every control that
/// approves, turns something risky on or widens what bots may do, and for sending a chat message (a typed "yes" is
/// consent). Never for Stop, Deny, Cancel or anything that narrows. Ask on the UI thread, while handling the press.
#[must_use]
pub fn locked() -> bool {
    let locked = closed() || made_up_input();
    if locked {
        REFUSALS.fetch_add(1, Ordering::Relaxed);
    }
    locked
}

static REFUSALS: AtomicU64 = AtomicU64::new(0);

/// How many presses [`locked`] has refused since Atlas started.
#[must_use]
pub fn refusals() -> u64 {
    REFUSALS.load(Ordering::Relaxed)
}

/// Must the key now arriving at an Atlas window be dropped, because a bot may be typing it? `escape`: it is the
/// Escape key, which only ever stops or closes, so it always works. On Windows this is known for each key, so yours
/// are never dropped; on X11 keys are dropped while the gate is closed.
#[must_use]
pub fn drop_key(escape: bool) -> bool {
    !escape && if cfg!(windows) { atlas_made() } else { closed() }
}

/// Was the message this thread is handling made by a program rather than by a mouse or keyboard? Also yes when it is a
/// press on Atlas's window that Windows doesn't say a device made (`crate::presses`): posted, sent, or unknown.
#[cfg(windows)]
#[must_use]
#[allow(unsafe_code)] // one Win32 call about the current message
pub fn made_up_input() -> bool {
    use windows::Win32::UI::Input::{GetCurrentInputMessageSource, IMO_INJECTED, INPUT_MESSAGE_SOURCE};
    let mut from = INPUT_MESSAGE_SOURCE::default();
    // SAFETY: an out-parameter that outlives the call
    let known = unsafe { GetCurrentInputMessageSource(&raw mut from) }.is_ok();
    atlas_made()
        || (known && from.originId == IMO_INJECTED)
        || crate::presses::hand() == Some(crate::presses::Hand::Unproven)
}

/// Did Atlas's own screen control make it?
#[cfg(windows)]
#[allow(unsafe_code)] // one Win32 call without arguments
fn atlas_made() -> bool {
    // SAFETY: no arguments; about the message this thread took last
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetMessageExtraInfo() }.0.cast_unsigned() == MARK
}

/// X11 and Wayland don't tell windows this in a way the toolkit passes on, so there the gate stands alone.
#[cfg(not(windows))]
#[must_use]
pub fn made_up_input() -> bool {
    false
}

#[cfg(not(windows))]
fn atlas_made() -> bool {
    false
}

/// The gate is one per process, so tests that use it take turns.
#[cfg(test)]
pub fn test_turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut s = state();
    s.active.clear();
    s.draining.clear();
    s.last_closed = None;
    s.round = None;
    s.wake = None;
    turn
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicU32;
    use std::thread::sleep;

    use super::*;

    /// A UI thread whose passes the test makes by hand; counts how often it is asked for one.
    fn ui() -> Arc<AtomicU32> {
        let asked = Arc::new(AtomicU32::new(0));
        let n = asked.clone();
        set_ui(move || {
            n.fetch_add(1, Ordering::Relaxed);
            true
        });
        round_began();
        round_ended();
        asked
    }

    #[test]
    fn closed_until_a_whole_pass_of_the_ui_thread_has_followed() {
        let _turn = test_turn();
        let asked = ui();
        assert!(!closed());
        let h = Run::start().hold().unwrap();
        assert!(closed());
        // this pass begins, and reads its input, before the action's last event comes
        round_began();
        drop(h);
        assert_eq!(asked.load(Ordering::Relaxed), 1);
        round_ended();
        assert!(closed(), "that pass may have missed the last event");
        assert_eq!(asked.load(Ordering::Relaxed), 2, "asked for one more");
        // a busy UI thread: however long it takes, what was sent may still be in its queue
        sleep(SETTLE * 3);
        assert!(closed());
        round_began();
        assert!(closed(), "it is reading the last event just now");
        round_ended();
        assert!(!closed());
        round_began();
        round_ended();
        assert_eq!(asked.load(Ordering::Relaxed), 2, "nothing keeps waking the UI thread");
    }

    #[test]
    fn released_after_an_error_a_panic_and_without_a_ui_thread() {
        let _turn = test_turn();
        let failed = || -> Result<(), String> {
            let _h = Run::start().hold();
            Err("no".into())
        };
        assert!(failed().is_err());
        assert!(!closed());
        ui();
        let crashed = std::thread::spawn(|| {
            let _h = Run::start().hold();
            std::panic::resume_unwind(Box::new("crash"));
        });
        assert!(crashed.join().is_err());
        assert!(closed());
        round_began();
        round_ended();
        assert!(!closed());
        // the event loop has ended: nothing would ever do a pass
        set_ui(|| false);
        drop(Run::start().hold());
        assert!(!closed());
    }

    #[test]
    fn a_hung_action_loses_the_gate_and_may_send_nothing_more() {
        let _turn = test_turn();
        let h = Run::start().hold().unwrap();
        assert!(h.check().is_ok());
        assert!(locked());
        sleep(HOLD_LIMIT + Duration::from_millis(50));
        assert!(!locked(), "stuck shut");
        assert!(h.check().is_err());
    }

    #[test]
    fn a_ui_thread_that_never_answers_doesnt_lock_approvals_for_good() {
        let _turn = test_turn();
        ui();
        drop(Run::start().hold());
        assert!(locked());
        sleep(DRAIN_LIMIT + Duration::from_millis(50));
        assert!(!locked(), "stuck shut");
    }

    #[test]
    fn stop_ends_an_action_before_its_next_event_and_only_that_one() {
        let _turn = test_turn();
        let run = Run::start();
        let h = run.hold().unwrap();
        stop();
        assert_eq!(h.check(), Err(STOPPED.into()));
        assert!(run.hold().is_err(), "no further piece either");
        drop(h);
        assert!(Run::start().hold().unwrap().check().is_ok(), "a later action isn't stopped");
    }

    #[test]
    fn escape_always_reaches_atlas() {
        let _turn = test_turn();
        let _h = Run::start().hold();
        assert!(!drop_key(true));
        assert_eq!(drop_key(false), !cfg!(windows));
    }

    #[test]
    fn bots_acting_without_pause_still_leave_you_moments_to_answer() {
        let _turn = test_turn();
        let stop_at = Instant::now() + Duration::from_secs(3);
        let bots: Vec<_> = (0..4)
            .map(|_| {
                std::thread::spawn(move || {
                    let mut done = 0;
                    while Instant::now() < stop_at {
                        drop(Run::start().hold());
                        done += 1;
                    }
                    done
                })
            })
            .collect();
        let (mut open, mut looks) = (0, 0);
        while Instant::now() < stop_at {
            open += u32::from(!locked());
            looks += 1;
            sleep(Duration::from_millis(2));
        }
        let done: u32 = bots.into_iter().map(|b| b.join().unwrap()).sum();
        assert!(done >= 4, "the bots got nowhere");
        assert!(open * 4 > looks, "approvals were possible in only {open} of {looks} looks");
    }

    #[test]
    fn missing_wiring_fails_closed() {
        let _turn = test_turn();
        // a window that can be woken, but nobody reports its event loop's passes
        set_ui(|| true);
        drop(Run::start().hold());
        assert!(locked());
        // passes reported, but nobody said how to wake the window
        let _ = state().wake.take();
        round_began();
        round_ended();
        drop(Run::start().hold());
        assert!(locked());
        round_began();
        round_ended();
        assert!(!locked());
    }
}
