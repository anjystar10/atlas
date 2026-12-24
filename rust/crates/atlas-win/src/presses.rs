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

#![allow(unsafe_code)] // one look at the message winit is about to dispatch, one SendMessageW, the system's clock

use std::cell::Cell;
use std::time::{Duration, Instant};

use slint::winit_030::winit::event_loop::EventLoop;
use slint::winit_030::winit::platform::windows::EventLoopBuilderExtWindows;
use slint::winit_030::{EventLoopBuilder, SlintEvent};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, SendMessageW, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_POINTERDOWN, WM_SYSKEYDOWN, WM_TOUCH,
};

thread_local! {
    /// The time on the last press of a key, a button or a finger (milliseconds since Windows started, as `GetTickCount`
    /// counts). Not on whatever message is being handled: winit hands a key on with the `WM_CHAR` that follows it, and
    /// that one gets its time when Atlas gets round to the key.
    static TIME: Cell<Option<u32>> = const { Cell::new(None) };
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
        if matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONUP) {
            // SAFETY: a move for the same window on its own thread, with the press's own buttons and place
            unsafe { SendMessageW(msg.hwnd, WM_MOUSEMOVE, Some(msg.wParam), Some(msg.lParam)) };
        }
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
}
