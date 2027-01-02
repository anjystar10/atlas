//! # Is this part of Atlas's window really on the screen?
//!
//! Atlas knows where its buttons are inside its window. Whether another program's window lies over them, or they are off
//! the edge of the screen, only the system can say (REVIEW.md R25-R2). [`shows`] asks it: which window is at this point
//! of the desktop? The points are the button's middle and a net over the card it belongs to, so the words he is saying
//! yes to have to be visible too, not just the button.
//!
//! - **Windows**: `WindowFromPoint`, the very question the system asks itself to deliver a click. (So an overlay that lets
//!   clicks through, like a game bar's or a screen dimmer's, doesn't count as covering: otherwise one that is always there
//!   would lock him out.)
//! - **X11**: the same through the X server (`TranslateCoordinates`), a few small round trips each time.
//! - **Wayland** tells no program what lies over it. There the answer is always yes, and a window that covered Atlas isn't
//!   noticed (docs/rewrite/win-next.md says so).
//!
//! If the system can't answer, the answer is no: nothing is allowed that may not have been seen.

use slint::ComponentHandle;
use slint::winit_030::{WinitWindowAccessor, winit::window::Window};

use crate::{AppWindow, Sight};

/// How many points across and down the card are asked about.
const NET: u8 = 4;
/// Logical pixels: the net keeps this far from the card's edge, where a rounded corner may show what is behind.
const INSET: f32 = 6.0;

/// The points to ask about, in the window's logical pixels; `width` and `height`: the window's own size.
fn points(s: &Sight, width: f32, height: f32) -> Vec<(f32, f32)> {
    let mut all = vec![(s.x, s.y)];
    let step = |from: f32, size: f32, i: u8| from + INSET + (size - 2.0 * INSET) * f32::from(i) / f32::from(NET - 1);
    if s.card_w > 2.0 * INSET && s.card_h > 2.0 * INSET {
        for i in 0..NET {
            for j in 0..NET {
                all.push((step(s.card_x, s.card_w, i), step(s.card_y, s.card_h, j)));
            }
        }
    }
    // a card longer than its page is partly scrolled away: the page decides about that part (`in-view`)
    let inside = |(x, y): &(f32, f32)| (0.0..width).contains(x) && (0.0..height).contains(y);
    let (middle, card) = all.split_at(1);
    middle.iter().chain(card.iter().filter(|p| inside(p))).copied().collect()
}

/// Can he see the button and its card, as far as other windows are concerned?
pub fn shows(ui: &AppWindow, s: &Sight) -> bool {
    let window = ui.window();
    let scale = window.scale_factor();
    let size = window.size().to_logical(scale);
    let points = points(s, size.width, size.height);
    // no window of the system's at all: the tests' own backend
    window.with_winit_window(|w| ours_at(w, scale, &points)).unwrap_or(true)
}

/// Where the window is on the desktop, in the desktop's pixels. `None`: there is no such window (the tests' own backend),
/// or the system doesn't say (Wayland).
pub fn origin(ui: &AppWindow) -> Option<(i32, i32)> {
    ui.window().with_winit_window(|w| w.inner_position().ok()).flatten().map(|p| (p.x, p.y))
}

/// Is Atlas's window the topmost one at every one of these points?
fn ours_at(window: &Window, scale: f32, points: &[(f32, f32)]) -> bool {
    // only Wayland can't say where its window is
    let Ok(origin) = window.inner_position() else { return imp::cannot_know(window) };
    #[allow(clippy::cast_possible_truncation)] // a place on the desktop
    let on_desktop = |(x, y): &(f32, f32)| (origin.x + (x * scale) as i32, origin.y + (y * scale) as i32);
    let points: Vec<(i32, i32)> = points.iter().map(on_desktop).collect();
    imp::ours_at(window, &points)
}

#[cfg(windows)]
#[allow(unsafe_code)] // two read-only calls about what is on the desktop
mod imp {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::winit::window::Window;
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, WindowFromPoint};

    pub fn cannot_know(_: &Window) -> bool {
        false
    }

    pub fn ours_at(window: &Window, points: &[(i32, i32)]) -> bool {
        let Ok(handle) = window.window_handle() else { return false };
        let RawWindowHandle::Win32(h) = handle.as_raw() else { return false };
        let ours = HWND(h.hwnd.get() as *mut std::ffi::c_void);
        points.iter().all(|&(x, y)| {
            // SAFETY: plain calls; a handle that has gone meanwhile only gives an empty answer
            unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) == ours }
        })
    }
}

#[cfg(not(windows))]
mod imp {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::winit::window::Window;
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::ConnectionExt as _;
    use x11rb::rust_connection::RustConnection;

    thread_local! {
        /// Our own line to the X server, and its root window. `None`: there is none.
        static X: Option<(RustConnection, u32)> = x11rb::connect(None).ok().map(|(c, screen)| {
            let root = c.setup().roots[screen].root;
            (c, root)
        });
    }

    fn x_window(window: &Window) -> Option<u32> {
        match window.window_handle().ok()?.as_raw() {
            RawWindowHandle::Xlib(h) => u32::try_from(h.window).ok(),
            RawWindowHandle::Xcb(h) => Some(h.window.get()),
            _ => None,
        }
    }

    /// Wayland: nobody can. X11 always can, so there it is an error.
    pub fn cannot_know(window: &Window) -> bool {
        x_window(window).is_none()
    }

    pub fn ours_at(window: &Window, points: &[(i32, i32)]) -> bool {
        let Some(mut ours) = x_window(window) else { return true };
        X.with(|x| {
            let (c, root) = x.as_ref()?;
            // the window manager may have put ours inside a frame of its own: the outermost one counts
            loop {
                let parent = c.query_tree(ours).ok()?.reply().ok()?.parent;
                if parent == *root || parent == 0 {
                    break;
                }
                ours = parent;
            }
            let mut asked = Vec::with_capacity(points.len());
            for &(x, y) in points {
                asked.push(c.translate_coordinates(*root, *root, i16::try_from(x).ok()?, i16::try_from(y).ok()?).ok()?);
            }
            for a in asked {
                if a.reply().ok()?.child != ours {
                    return Some(false);
                }
            }
            Some(true)
        })
        .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_net_covers_the_button_and_the_whole_card() {
        let s = Sight { x: 300.0, y: 180.0, in_view: true, card_x: 24.0, card_y: 74.0, card_w: 340.0, card_h: 120.0 };
        let p = points(&s, 1180.0, 820.0);
        assert_eq!(p.len(), 17);
        assert_eq!(p[0], (300.0, 180.0));
        assert!(p.contains(&(30.0, 80.0)) && p.contains(&(358.0, 188.0)), "its corners: {p:?}");
        // what is scrolled off the window's edge isn't asked about, the button itself always is
        let p = points(&Sight { y: 900.0, card_y: 700.0, card_h: 400.0, ..s }, 1180.0, 820.0);
        assert!(p[0].1 > 820.0 && p[1..].iter().all(|q| q.1 < 820.0) && p.len() > 1);
    }
}
