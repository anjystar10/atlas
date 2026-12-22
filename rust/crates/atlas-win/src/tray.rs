//! # Is there a tray to go back to?
//!
//! Closing the window hides Atlas to the tray. Windows always has a tray. Linux desktops may not: GNOME shows tray
//! icons only with an extension, and Slint then logs a warning and carries on without one. Hiding would leave you
//! an Atlas you can neither see nor quit, so the close button asks here first, and quits when the answer is no.

/// Can a tray icon be seen on this desktop right now?
#[cfg(not(target_os = "linux"))]
#[must_use]
pub fn available() -> bool {
    true
}

/// Can a tray icon be seen on this desktop right now? Asks the session bus whether anything shows tray icons
/// (a "StatusNotifierWatcher"); one local round trip, made only when it matters.
#[cfg(target_os = "linux")]
#[must_use]
pub fn available() -> bool {
    let ask = || -> zbus::Result<bool> {
        let bus = zbus::blocking::Connection::session()?;
        let reply = bus.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "NameHasOwner",
            &"org.kde.StatusNotifierWatcher",
        )?;
        reply.body().deserialize()
    };
    ask().unwrap_or(false)
}
