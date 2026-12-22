//! # Is the window fully covered? (so a covered Atlas stops drawing)
//!
//! winit has no word for it on Windows or Wayland, so:
//!
//! - **Windows** (this file): the window counts as covered when it is *cloaked* (it's on another virtual desktop) or
//!   when a window above it, from another app, contains it entirely (a maximised browser, a full-screen video).
//!   Windows tells us when that can have changed through `SetWinEventHook`: another window came to the front, was
//!   minimised or restored, finished being moved, or was cloaked. The callback arrives through the app's own message
//!   loop: no thread, no polling. While covered, one more hook watches the covering window's thread, because that
//!   window can shrink without any of those events.
//! - **Wayland**: compositors stop asking a hidden window for frames; `app.rs` notices that frames stopped.
//!
//! - **X11 can't say.** Atlas's window has an alpha channel, and the X server draws such windows off-screen first
//!   (compositing), so it reports them as visible even under another window (tested: no event). There, a covered
//!   Atlas keeps animating; a minimised or hidden one stops.
//!
//! Known limit: two or more windows that only together cover Atlas aren't recognised; it keeps animating then.

/// A rectangle on the desktop, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    /// Left edge.
    pub left: i32,
    /// Top edge.
    pub top: i32,
    /// Right edge.
    pub right: i32,
    /// Bottom edge.
    pub bottom: i32,
}

impl Rect {
    /// The part of `self` inside `other` (empty rectangles collapse to zero size).
    #[must_use]
    pub fn clip(self, other: Self) -> Self {
        let (left, top) = (self.left.max(other.left), self.top.max(other.top));
        Self { left, top, right: self.right.min(other.right).max(left), bottom: self.bottom.min(other.bottom).max(top) }
    }

    /// `self` contains all of `other`.
    #[must_use]
    pub fn contains(self, other: Self) -> bool {
        self.left <= other.left && self.top <= other.top && self.right >= other.right && self.bottom >= other.bottom
    }
}

#[cfg(windows)]
pub use imp::{check, watch};

#[cfg(windows)]
#[allow(unsafe_code)] // Win32 calls that read window state and register event callbacks
mod imp {
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;

    use slint::winit_030::winit;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{
        DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWINDOWATTRIBUTE, DwmGetWindowAttribute,
    };
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
    use windows::Win32::UI::WindowsAndMessaging::{
        EVENT_OBJECT_CLOAKED, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND,
        EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND, GW_HWNDPREV, GWL_EXSTYLE,
        GetSystemMetrics, GetWindow, GetWindowLongW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
        SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, WINEVENT_OUTOFCONTEXT,
        WS_EX_LAYERED, WS_EX_TRANSPARENT,
    };

    use super::Rect;

    type OnChange = Box<dyn Fn(bool)>;

    thread_local! {
        static OURS: Cell<Option<HWND>> = const { Cell::new(None) };
        static COVERED: Cell<bool> = const { Cell::new(false) };
        /// The hook on the covering window's thread: (thread id, hook).
        static COVER_HOOK: Cell<Option<(u32, HWINEVENTHOOK)>> = const { Cell::new(None) };
        static ON_CHANGE: RefCell<Option<OnChange>> = const { RefCell::new(None) };
    }

    /// Starts watching `window`; `on_change` runs on this (the UI) thread whenever covered/uncovered flips.
    pub fn watch(window: &winit::window::Window, on_change: impl Fn(bool) + 'static) {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = window.window_handle() else { return };
        let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
        let first = OURS.replace(Some(HWND(h.hwnd.get() as *mut c_void))).is_none();
        ON_CHANGE.with(|f| *f.borrow_mut() = Some(Box::new(on_change)));
        if first {
            // hooks last as long as the process: Windows removes them when it ends
            for (from, to) in [
                (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
                (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
                (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
                (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
            ] {
                // SAFETY: `event` is a plain function for the life of the process; no module handle is needed
                // because the callback runs in this process (WINEVENT_OUTOFCONTEXT)
                unsafe { SetWinEventHook(from, to, None, Some(event), 0, 0, WINEVENT_OUTOFCONTEXT) };
            }
        }
        check();
    }

    unsafe extern "system" fn event(_: HWINEVENTHOOK, _: u32, _: HWND, object: i32, _: i32, _: u32, _: u32) {
        // 0 is OBJID_WINDOW: the window itself, not its cursor, caret or scroll bars
        if object == 0 {
            check();
        }
    }

    /// Looks now, and reports a change. Called by the hooks, and by the HUD's one-second clock while it runs anyway
    /// (a window that comes to the front first and is maximised a moment later sends no further event).
    pub fn check() {
        let Some(ours) = OURS.get() else { return };
        let by = cover(ours);
        watch_cover(if let Cover::Window(w) = by { Some(w) } else { None });
        let now = by != Cover::None;
        if COVERED.replace(now) != now {
            ON_CHANGE.with(|f| {
                if let Some(f) = f.borrow().as_ref() {
                    f(now);
                }
            });
        }
    }

    /// What hides our window.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Cover {
        /// Nothing: it can be seen.
        None,
        /// It's on another virtual desktop.
        Cloaked,
        /// This window, in front of all of it.
        Window(HWND),
    }

    fn cover(ours: HWND) -> Cover {
        if attribute::<u32>(ours, DWMWA_CLOAKED).unwrap_or(0) != 0 {
            return Cover::Cloaked;
        }
        covering_window(ours).map_or(Cover::None, Cover::Window)
    }

    /// The first window above ours, from another app, that hides all of it.
    fn covering_window(ours: HWND) -> Option<HWND> {
        let part = visible_part(ours)?;
        let mut above = ours;
        // the desktop holds a few hundred windows at most, nearly all invisible and dismissed at once; the bound is
        // for windows that change order while we walk
        for _ in 0..1000 {
            // SAFETY: read-only; an error means there is nothing above
            above = unsafe { GetWindow(above, GW_HWNDPREV) }.ok().filter(|w| !w.is_invalid())?;
            if hides(above) && bounds(above).is_some_and(|b| b.contains(part)) {
                return Some(above);
            }
        }
        None
    }

    /// Can this window hide what's under it: another app's, on screen, and not see-through.
    fn hides(w: HWND) -> bool {
        // SAFETY: read-only queries; a window that has gone away meanwhile makes them return "no"
        let (shown, style, pid) = unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(w, Some(&raw mut pid));
            let shown = IsWindowVisible(w).as_bool() && !IsIconic(w).as_bool();
            (shown, GetWindowLongW(w, GWL_EXSTYLE).cast_unsigned(), pid)
        };
        shown
            && style & (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) == 0
            && pid != std::process::id()
            && attribute::<u32>(w, DWMWA_CLOAKED) == Some(0)
    }

    /// Hooks the covering window's thread while it covers us, and lets go afterwards.
    fn watch_cover(by: Option<HWND>) {
        // SAFETY: read-only query
        let thread = by.map(|w| unsafe { GetWindowThreadProcessId(w, None) }).filter(|t| *t != 0);
        let current = COVER_HOOK.get();
        if current.map(|(t, _)| t) == thread {
            return;
        }
        if let Some((_, hook)) = current {
            // SAFETY: a hook this thread set and hasn't removed
            let _ = unsafe { UnhookWinEvent(hook) };
        }
        COVER_HOOK.set(thread.map(|t| {
            let (from, to) = (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE);
            // SAFETY: as in `watch`
            (t, unsafe { SetWinEventHook(from, to, None, Some(event), 0, t, WINEVENT_OUTOFCONTEXT) })
        }));
    }

    /// The part of our window that could be seen at all: on the desktop, and (when it's on one screen) not under
    /// the taskbar. A maximised window leaves the taskbar free, so a tall Atlas on a small screen would otherwise
    /// never count as covered.
    fn visible_part(ours: HWND) -> Option<Rect> {
        let mut info = MONITORINFO { cbSize: u32::try_from(size_of::<MONITORINFO>()).ok()?, ..Default::default() };
        // SAFETY: read-only queries; `info` is a MONITORINFO with its size filled in, as the call requires
        let (desktop, known) = unsafe {
            let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
            let (w, h) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            let known = GetMonitorInfoW(MonitorFromWindow(ours, MONITOR_DEFAULTTONEAREST), &raw mut info).as_bool();
            (Rect { left: x, top: y, right: x + w, bottom: y + h }, known)
        };
        let part = bounds(ours)?.clip(desktop);
        Some(if known && rect(info.rcMonitor).contains(part) { part.clip(rect(info.rcWork)) } else { part })
    }

    fn rect(r: RECT) -> Rect {
        Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
    }

    /// The window's visible rectangle, without the invisible resize border Windows adds around it.
    fn bounds(w: HWND) -> Option<Rect> {
        attribute::<RECT>(w, DWMWA_EXTENDED_FRAME_BOUNDS).map(rect)
    }

    fn attribute<T: Default>(w: HWND, which: DWMWINDOWATTRIBUTE) -> Option<T> {
        let mut out = T::default();
        let size = u32::try_from(size_of::<T>()).ok()?;
        // SAFETY: `out` is a plain Win32 value (u32 or RECT) of exactly `size` bytes
        unsafe { DwmGetWindowAttribute(w, which, (&raw mut out).cast::<c_void>(), size) }.ok()?;
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::Rect;

    #[test]
    fn only_a_window_over_all_of_ours_covers_it() {
        let ours = Rect { left: 100, top: 100, right: 900, bottom: 700 };
        assert!(Rect { left: 0, top: 0, right: 1920, bottom: 1040 }.contains(ours));
        assert!(ours.contains(ours));
        // taller than the screen's work area: only the part that shows has to be covered
        let work = Rect { left: 0, top: 0, right: 1366, bottom: 728 };
        let tall = Rect { left: 90, top: 0, right: 1270, bottom: 820 };
        assert!(!work.contains(tall) && work.contains(tall.clip(work)));
        assert!(!Rect { left: 0, top: 0, right: 899, bottom: 1040 }.contains(ours));
        // a maximised window on the other monitor
        assert!(!Rect { left: 1920, top: 0, right: 3840, bottom: 1040 }.contains(ours));
    }
}
