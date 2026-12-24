//! # Every press at its own place (Windows)
//!
//! Windows says with every press and release where the pointer was. winit drops that, and Slint goes by the last place it
//! heard the pointer move to. The two can differ when a program has just moved the pointer (remote desktop, a shared
//! mouse, "snap to the default button"): then a click on DENY could count for ALLOW, where the pointer was a moment ago
//! (REVIEW.md R10-R15).
//!
//! So before winit gets a press or a release, its window is told of a move to that press's own place. winit turns it into
//! an ordinary move and Slint hands that over before the press. If the place was already right, winit drops the repeat.

#![allow(unsafe_code)] // one look at the message winit is about to dispatch, one SendMessageW

use slint::winit_030::winit::event_loop::EventLoop;
use slint::winit_030::winit::platform::windows::EventLoopBuilderExtWindows;
use slint::winit_030::{EventLoopBuilder, SlintEvent};
use windows::Win32::UI::WindowsAndMessaging::{MSG, SendMessageW, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE};

/// winit's event loop, with every press and release of the left button brought to its own place.
#[must_use]
pub fn event_loop() -> EventLoopBuilder {
    let mut builder = EventLoop::<SlintEvent>::with_user_event();
    builder.with_msg_hook(|msg| {
        // SAFETY: winit passes the MSG it has just taken from the queue, alive for the length of this call
        let msg = unsafe { &*msg.cast::<MSG>() };
        if matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONUP) {
            // SAFETY: a move for the same window on its own thread, with the press's own buttons and place
            unsafe { SendMessageW(msg.hwnd, WM_MOUSEMOVE, Some(msg.wParam), Some(msg.lParam)) };
        }
        false // winit handles the press itself
    });
    builder
}
