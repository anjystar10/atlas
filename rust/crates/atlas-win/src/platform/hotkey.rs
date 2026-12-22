//! # The global hotkey: Ctrl+Shift+Space from anywhere
//!
//! Pressed in any app, it brings Atlas forward and starts listening, as in the Electron app.
//!
//! - **Windows**: `RegisterHotKey` through the `global-hotkey` crate. Windows posts `WM_HOTKEY` to a hidden window
//!   the crate creates on this thread, and the app's own message loop (winit's) delivers it: no extra thread, no
//!   polling.
//! - **Linux (X11)**: a key grab on the root window (`XGrabKey`), made with x11rb on its own connection, and a thread
//!   that sleeps inside `wait_for_event` until the X server sends the key press. It is grabbed four times, with and
//!   without Num Lock and Caps Lock, because X counts those as modifiers. (The `global-hotkey` crate's X11 backend
//!   wakes every 50 ms to check for events, which would break "0 % CPU when hidden".)
//! - **Linux (Wayland)**: a Wayland compositor doesn't let apps grab keys. Under XWayland the X11 grab only works
//!   while an X11 window has focus. This is said plainly in Me → This Computer; the fix is the desktop portal's
//!   GlobalShortcuts interface (wave 2).

/// What happened when the hotkey was set up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Working; the text says how.
    Active(String),
    /// Not available on this system; the text says why, in words for the user.
    Missing(String),
}

/// Keeps the hotkey registered for as long as it lives.
pub struct Guard {
    #[cfg(windows)]
    _manager: Option<global_hotkey::GlobalHotKeyManager>,
}

/// Registers Ctrl+Shift+Space. `on_press` runs on some thread for every press; it should only hand the work to
/// the UI thread (`slint::invoke_from_event_loop`).
pub fn register(on_press: impl Fn() + Send + Sync + 'static) -> (Guard, Status) {
    imp::register(move || {
        // a bot's keys must not call Atlas up: the hotkey does nothing while Atlas is making input
        if !super::gate::closed() {
            on_press();
        }
    })
}

#[cfg(windows)]
mod imp {
    use super::{Guard, Status};
    use global_hotkey::hotkey::{Code, HotKey, Modifiers};
    use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

    pub fn register(on_press: impl Fn() + Send + Sync + 'static) -> (Guard, Status) {
        let manager = match GlobalHotKeyManager::new() {
            Ok(m) => m,
            Err(e) => return (Guard { _manager: None }, Status::Missing(format!("Windows refused the hotkey ({e})"))),
        };
        let key = HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Space);
        if let Err(e) = manager.register(key) {
            // usually another app already owns Ctrl+Shift+Space: while both are installed, the Electron Atlas
            // (whichever of the two starts first gets it; see identity.rs)
            return (
                Guard { _manager: None },
                Status::Missing(format!(
                    "Ctrl+Shift+Space is taken by another app (the Electron Atlas, if it's running) ({e})"
                )),
            );
        }
        let id = key.id();
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.id == id && e.state == HotKeyState::Pressed {
                on_press();
            }
        }));
        (Guard { _manager: Some(manager) }, Status::Active("Ctrl+Shift+Space, from any app".into()))
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    use super::{Guard, Status};
    use x11rb::connection::Connection;
    use x11rb::protocol::Event;
    use x11rb::protocol::xproto::{ConnectionExt, GrabMode, ModMask};

    /// The X keysym for the space bar.
    const XK_SPACE: u32 = 0x0020;

    pub fn register(on_press: impl Fn() + Send + Sync + 'static) -> (Guard, Status) {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        if std::env::var_os("DISPLAY").is_none() {
            return (
                Guard {},
                Status::Missing(if wayland {
                    "Wayland doesn't let apps listen for keys outside their window; set a shortcut in your desktop's \
                     settings instead"
                        .into()
                } else {
                    "No X11 display to listen on".into()
                }),
            );
        }
        let (conn, screen) = match x11rb::connect(None) {
            Ok(c) => c,
            Err(e) => return (Guard {}, Status::Missing(format!("Couldn't reach the X server ({e})"))),
        };
        let Some(root) = conn.setup().roots.get(screen).map(|s| s.root) else {
            return (Guard {}, Status::Missing("The X server has no screen".into()));
        };
        let Some(keycode) = space_keycode(&conn) else {
            return (Guard {}, Status::Missing("No key on this keyboard types a space".into()));
        };
        let base = ModMask::CONTROL | ModMask::SHIFT;
        // with and without Caps Lock (LOCK) and Num Lock (M2), which X treats as modifiers
        for extra in [ModMask::from(0u16), ModMask::LOCK, ModMask::M2, ModMask::LOCK | ModMask::M2] {
            let grabbed = conn
                .grab_key(false, root, base | extra, keycode, GrabMode::ASYNC, GrabMode::ASYNC)
                .map_err(|e| e.to_string())
                .and_then(|cookie| cookie.check().map_err(|e| e.to_string()));
            if let Err(e) = grabbed {
                return (Guard {}, Status::Missing(format!("Ctrl+Shift+Space is taken by another app ({e})")));
            }
        }
        let _ = conn.flush();
        let spawned = std::thread::Builder::new().name("atlas-hotkey".into()).spawn(move || {
            // Sleeps in the kernel until the X server writes to the socket: no wake-ups while nothing happens.
            while let Ok(event) = conn.wait_for_event() {
                if let Event::KeyPress(k) = event
                    && k.detail == keycode
                {
                    on_press();
                }
            }
            // the connection closed (the X server went away): nothing more to listen to
        });
        match spawned {
            Ok(_) => (
                Guard {},
                Status::Active(if wayland {
                    "Ctrl+Shift+Space, while an X11 app has focus (Wayland limits the rest)".into()
                } else {
                    "Ctrl+Shift+Space, from any app".into()
                }),
            ),
            Err(e) => (Guard {}, Status::Missing(format!("Couldn't start listening ({e})"))),
        }
    }

    /// The keycode whose first keysym is the space bar.
    fn space_keycode(conn: &impl Connection) -> Option<u8> {
        let setup = conn.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        let reply = conn.get_keyboard_mapping(min, max - min + 1).ok()?.reply().ok()?;
        let per = usize::from(reply.keysyms_per_keycode).max(1);
        reply
            .keysyms
            .chunks(per)
            .position(|syms| syms.first() == Some(&XK_SPACE))
            .and_then(|i| u8::try_from(i).ok())
            .map(|i| min + i)
    }
}

#[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
mod imp {
    use super::{Guard, Status};

    pub fn register(_on_press: impl Fn() + Send + Sync + 'static) -> (Guard, Status) {
        (Guard {}, Status::Missing("No global hotkey on this system yet".into()))
    }
}

#[cfg(test)]
mod tests {
    /// The X11 grab, pressed through XTEST (our own screen control): needs an X server with XTEST (CI: Xvfb).
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    #[ignore = "needs an X server; CI runs it under Xvfb"]
    fn the_x11_hotkey_fires_on_ctrl_shift_space_and_nothing_else() {
        use std::time::Duration;

        // (Atlas's own screen control refuses this combination, so the test presses it underneath)
        use super::super::screen::unchecked_keys;
        let _turn = super::super::gate::test_turn();
        let (tx, rx) = std::sync::mpsc::channel();
        let (_guard, status) = super::register(move || {
            let _ = tx.send(());
        });
        assert!(matches!(status, super::Status::Active(_)), "{status:?}");
        unchecked_keys("ctrl+space").unwrap();
        unchecked_keys("shift+space").unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(800)).is_err(), "fired without all of Ctrl+Shift+Space");
        unchecked_keys("ctrl+shift+space").unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(()));
        // the same keys while Atlas is making input: nothing
        {
            let _held = super::super::gate::Run::start().hold();
            unchecked_keys("ctrl+shift+space").unwrap();
        }
        assert!(rx.recv_timeout(Duration::from_secs(1)).is_err(), "a bot's keys fired Atlas's hotkey");
        unchecked_keys("ctrl+shift+space").unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(()), "the hotkey works again afterwards");
    }
}
