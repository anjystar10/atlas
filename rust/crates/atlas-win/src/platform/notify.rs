//! # Notifications ("toasts"): Atlas tells you something while you're elsewhere
//!
//! The Electron app's `notify(title, body, tag)`: a system notification; clicking it brings Atlas forward and tells
//! the page which notification it was (`notification-click` with the tag), so the page can open the right place.
//! Same contract here: [`Toaster::show`] and a callback with the tag.
//!
//! - **Windows**: a WinRT toast (`ToastNotificationManager`) under Atlas Native's own AppUserModelID
//!   ([`identity::AUMID`]), registered for this user in `HKCU\Software\Classes\AppUserModelId\…` (its name and icon
//!   in the Action Center) so toasts work without a Start-menu shortcut too (a portable run, a dev build). Windows
//!   delivers a click to the toast object only while something still holds it, which is why the Electron app keeps
//!   every notification in a set; here the last [`KEEP`] toasts are held.
//! - **Linux**: the desktop's notification service over D-Bus (`org.freedesktop.Notifications`, the same zbus
//!   connection library the tray uses), with a "default" action so clicking the bubble counts. One thread waits for
//!   the service's signals (asleep in the socket read: no polling); it starts with the first notification.
//!
//! **A click only opens Atlas.** The tag goes back to the shell, which may show a page; nothing about a click
//! approves or does anything (REVIEW.md R10: toast buttons must not reach an approval). There are no buttons.

use std::sync::Arc;

use super::identity;

/// How many shown notifications are held so their clicks still arrive (Windows) or can be matched (Linux).
pub const KEEP: usize = 24;

/// Whether notifications work here, in words for Me → This PC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Working; how.
    Active(String),
    /// Not available; why.
    Missing(String),
}

type OnClick = Arc<dyn Fn(String) + Send + Sync>;

/// Shows notifications. Lives on the UI thread with the app.
pub struct Toaster {
    inner: imp::Toaster,
}

impl Toaster {
    /// `on_click(tag)` runs on some thread when you click a notification Atlas showed; hand it to the UI thread
    /// (`slint::invoke_from_event_loop`) and bring the window forward there.
    pub fn new(on_click: impl Fn(String) + Send + Sync + 'static) -> Self {
        Self { inner: imp::Toaster::new(Arc::new(on_click)) }
    }

    /// Shows a notification. `tag` comes back to `on_click` if it is clicked (empty is fine).
    pub fn show(&self, title: &str, body: &str, tag: &str) -> Result<(), String> {
        let title = if title.trim().is_empty() { "Atlas" } else { title };
        self.inner.show(&clip(title, 120), &clip(body, 600), &clip(tag, 200))
    }

    /// Whether notifications can be shown here (checked without showing one).
    #[must_use]
    pub fn status(&self) -> Status {
        self.inner.status()
    }
}

/// At most `max` characters (a runaway model reply doesn't make a screen-high bubble).
fn clip(s: &str, max: usize) -> String {
    s.char_indices().nth(max).map_or_else(|| s.to_owned(), |(i, _)| format!("{}…", &s[..i]))
}

/// Text for an XML attribute or element: the five characters XML treats specially, written as entities.
#[cfg_attr(not(windows), allow(dead_code))]
fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // characters XML 1.0 can't carry at all (control codes) are dropped, not passed to Windows' parser
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

/// The toast's XML: title, body, and the tag as the launch argument that comes back on a click.
#[cfg_attr(not(windows), allow(dead_code))]
fn toast_xml(title: &str, body: &str, tag: &str) -> String {
    format!(
        "<toast launch=\"{}\" activationType=\"foreground\"><visual><binding template=\"ToastGeneric\">\
         <text hint-maxLines=\"1\">{}</text><text>{}</text></binding></visual></toast>",
        xml_escape(tag),
        xml_escape(title),
        xml_escape(body)
    )
}

#[cfg(windows)]
mod imp {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastActivatedEventArgs, ToastNotification, ToastNotificationManager};
    use windows::core::{HSTRING, IInspectable, Interface};
    use windows_registry::CURRENT_USER;

    use super::{OnClick, Status, identity};

    pub struct Toaster {
        on_click: OnClick,
        /// The last few toasts: a toast nobody holds loses its click.
        live: RefCell<VecDeque<ToastNotification>>,
        registered: RefCell<Option<Result<(), String>>>,
    }

    impl Toaster {
        pub fn new(on_click: OnClick) -> Self {
            Self { on_click, live: RefCell::new(VecDeque::new()), registered: RefCell::new(None) }
        }

        fn ensure_registered(&self) -> Result<(), String> {
            self.registered.borrow_mut().get_or_insert_with(register_aumid).clone()
        }

        pub fn status(&self) -> Status {
            match self.ensure_registered() {
                Ok(()) => Status::Active("Windows notifications, as \"Atlas Native\"".into()),
                Err(e) => Status::Missing(e),
            }
        }

        pub fn show(&self, title: &str, body: &str, tag: &str) -> Result<(), String> {
            self.ensure_registered()?;
            let doc = XmlDocument::new().map_err(|e| words(&e))?;
            doc.LoadXml(&HSTRING::from(super::toast_xml(title, body, tag))).map_err(|e| words(&e))?;
            let toast = ToastNotification::CreateToastNotification(&doc).map_err(|e| words(&e))?;
            let on_click = self.on_click.clone();
            toast
                .Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(move |_, args| {
                    let tag = args
                        .as_ref()
                        .and_then(|a| a.cast::<ToastActivatedEventArgs>().ok())
                        .and_then(|a| a.Arguments().ok())
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    on_click(tag);
                    Ok(())
                }))
                .map_err(|e| words(&e))?;
            let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(identity::AUMID))
                .map_err(|e| words(&e))?;
            notifier.Show(&toast).map_err(|e| words(&e))?;
            let mut live = self.live.borrow_mut();
            live.push_back(toast);
            while live.len() > super::KEEP {
                live.pop_front();
            }
            Ok(())
        }
    }

    fn words(e: &windows::core::Error) -> String {
        format!("Windows didn't show the notification ({})", e.message())
    }

    /// Registers the AppUserModelID for this user: the name and icon Windows shows on Atlas Native's toasts and in
    /// the Action Center. Idempotent (rewrites the same values). The icon is written next to the settings.
    pub fn register_aumid() -> Result<(), String> {
        let key = CURRENT_USER
            .create(format!(r"Software\Classes\AppUserModelId\{}", identity::AUMID))
            .map_err(|e| format!("Windows didn't let Atlas register its notifications ({e})"))?;
        key.set_string("DisplayName", identity::DISPLAY_NAME)
            .map_err(|e| format!("Couldn't register notifications ({e})"))?;
        if let Some(icon) = super::super::system::config_dir().map(|d| d.join("notification-icon.png")) {
            let written = icon.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok())
                && std::fs::write(&icon, super::super::ICON_PNG).is_ok();
            if written {
                let _ = key.set_string("IconUri", icon.display().to_string());
            }
        }
        Ok(())
    }

    /// The uninstaller's clean-up: the registration goes with the app (the icon file stays with your settings).
    pub fn unregister_aumid() {
        if let Ok(classes) = CURRENT_USER.create(r"Software\Classes\AppUserModelId") {
            let _ = classes.remove_tree(identity::AUMID);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::collections::{HashMap, VecDeque};
    use std::sync::{Arc, Mutex, OnceLock};

    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::Value;

    use super::{OnClick, Status, identity};

    const DEST: &str = "org.freedesktop.Notifications";
    const PATH: &str = "/org/freedesktop/Notifications";

    /// Notification ids the service gave us → their tags (the last KEEP).
    type Shown = Arc<Mutex<VecDeque<(u32, String)>>>;

    pub struct Toaster {
        on_click: OnClick,
        shown: Shown,
        bus: OnceLock<Result<Connection, String>>,
        listening: OnceLock<()>,
        markup: OnceLock<bool>,
    }

    /// The three characters Pango markup (the notification body's markup) treats specially.
    fn markup_escape(s: &str) -> String {
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    }

    impl Toaster {
        pub fn new(on_click: OnClick) -> Self {
            Self {
                on_click,
                shown: Shown::default(),
                bus: OnceLock::new(),
                listening: OnceLock::new(),
                markup: OnceLock::new(),
            }
        }

        fn bus(&self) -> Result<&Connection, String> {
            self.bus
                .get_or_init(|| Connection::session().map_err(|e| format!("No desktop session bus ({e})")))
                .as_ref()
                .map_err(Clone::clone)
        }

        fn proxy(&self) -> Result<Proxy<'_>, String> {
            Proxy::new(self.bus()?, DEST, PATH, DEST)
                .map_err(|e| format!("The notification service isn't reachable ({e})"))
        }

        /// Asks the bus itself (quick, always there), not the service: asking the service could start it and wait.
        pub fn status(&self) -> Status {
            let there = self.bus().and_then(|bus| {
                let no = |e: zbus::Error| format!("The session bus didn't answer ({e})");
                let bus = zbus::blocking::fdo::DBusProxy::new(bus).map_err(no)?;
                let names = [bus.list_names(), bus.list_activatable_names()];
                Ok(names.into_iter().flatten().flatten().any(|n| n.as_str() == DEST))
            });
            match there {
                Ok(true) => Status::Active("The desktop's own notifications; clicking one opens Atlas".into()),
                Ok(false) => Status::Missing("No notification service is running on this desktop".into()),
                Err(e) => Status::Missing(e),
            }
        }

        pub fn show(&self, title: &str, body: &str, tag: &str) -> Result<(), String> {
            let proxy = self.proxy()?;
            self.listen();
            let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
            hints.insert("desktop-entry", Value::from(identity::LINUX_DIR));
            hints.insert("urgency", Value::U8(1));
            // a service that reads the body as markup (most do) gets it escaped, so text stays text; one that
            // doesn't would show the escapes literally, so it gets the text as it is
            let markup = *self.markup.get_or_init(|| {
                proxy
                    .call::<_, _, Vec<String>>("GetCapabilities", &())
                    .is_ok_and(|c| c.iter().any(|x| x == "body-markup"))
            });
            let body = if markup { markup_escape(body) } else { body.to_owned() };
            let id: u32 = proxy
                .call(
                    "Notify",
                    &(identity::DISPLAY_NAME, 0u32, "", title, body.as_str(), vec!["default", "Open"], hints, -1i32),
                )
                .map_err(|e| format!("The desktop didn't show the notification ({e})"))?;
            if let Ok(mut shown) = self.shown.lock() {
                shown.push_back((id, tag.to_owned()));
                while shown.len() > super::KEEP {
                    shown.pop_front();
                }
            }
            Ok(())
        }

        /// One thread, asleep until the service sends a signal: a click ("ActionInvoked") or a close.
        fn listen(&self) {
            self.listening.get_or_init(|| {
                let Ok(conn) = self.bus().cloned() else { return };
                let (shown, on_click) = (self.shown.clone(), self.on_click.clone());
                let _ = std::thread::Builder::new().name("atlas-notify".into()).spawn(move || {
                    let Ok(proxy) = Proxy::new(&conn, DEST, PATH, DEST) else { return };
                    let Ok(signals) = proxy.receive_all_signals() else { return };
                    for msg in signals {
                        let header = msg.header();
                        let member = header.member().map(|m| m.as_str().to_owned()).unwrap_or_default();
                        let id = match member.as_str() {
                            "ActionInvoked" => {
                                msg.body().deserialize::<(u32, String)>().ok().map(|(id, _action)| (id, true))
                            }
                            "NotificationClosed" => {
                                msg.body().deserialize::<(u32, u32)>().ok().map(|(id, _)| (id, false))
                            }
                            _ => None,
                        };
                        let Some((id, clicked)) = id else { continue };
                        // only notifications this copy of Atlas showed; anything else on the bus is ignored
                        let tag = shown.lock().ok().and_then(|mut s| {
                            let at = s.iter().position(|(i, _)| *i == id)?;
                            s.remove(at).map(|(_, t)| t)
                        });
                        if let (Some(tag), true) = (tag, clicked) {
                            on_click(tag);
                        }
                    }
                });
            });
        }
    }
}

/// Registers the notification identity (Windows: the AppUserModelID's name and icon). The installer calls this
/// after installing and updating, so toasts carry the right name from the first one.
pub fn register() {
    #[cfg(windows)]
    let _ = imp::register_aumid();
}

/// Removes the registration (the uninstaller).
pub fn unregister() {
    #[cfg(windows)]
    imp::unregister_aumid();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_is_escaped_so_text_cant_become_markup() {
        assert_eq!(xml_escape(r#"a<b>&"c"'"#), "a&lt;b&gt;&amp;&quot;c&quot;&apos;");
        assert_eq!(xml_escape("ok\u{1}\u{7}\tline\n"), "ok\tline\n");
        let x = toast_xml("Hi <there>", "</text></binding><actions>", "tag\" onclick=\"x");
        assert!(x.contains("launch=\"tag&quot; onclick=&quot;x\""));
        assert!(x.contains("&lt;/text&gt;&lt;/binding&gt;&lt;actions&gt;"));
        assert_eq!(x.matches("<text").count(), 2);
        assert!(!x.contains("<actions>"));
    }

    #[test]
    fn long_text_is_clipped_on_a_character_boundary() {
        assert_eq!(clip("héllo", 3), "hél…");
        assert_eq!(clip("hi", 3), "hi");
        assert_eq!(clip("👍🏾👍🏾", 1), "👍…");
    }

    /// Shows a real notification: needs a desktop session (Windows) or a notification service (Linux). CI runs it.
    #[test]
    #[ignore = "shows a real notification; CI runs it"]
    fn a_notification_is_shown() {
        let t = Toaster::new(|_| {});
        assert!(matches!(t.status(), Status::Active(_)), "{:?}", t.status());
        t.show("Atlas Native test", "From CI: notifications work (Ẹ ṣé 👍🏾 & <b>not bold</b>)", "ci-test").unwrap();
    }
}
