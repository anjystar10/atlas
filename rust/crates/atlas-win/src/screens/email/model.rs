//! # The Email screen's logic, without a window
//!
//! Which sheet is open, what the card says, and turning what you typed into a [`Setup`] for the mail service. The
//! words are today's PC app's (mailui.js). No Slint types: `cargo test` runs it without a display.

use std::sync::Arc;

use super::mail::{Mail, Password, Setup};
use crate::screens::bots::guard::Refusal;

/// Which sheet is over the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Sheet {
    /// None.
    #[default]
    None,
    /// Connect Email (also Change).
    Connect,
    /// "Remove this email account?"
    Remove,
}

impl Sheet {
    /// The id the UI uses.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Connect => "connect",
            Self::Remove => "remove",
        }
    }
}

/// What the window shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct View {
    /// An inbox is connected (or read in the browser).
    pub connected: bool,
    /// The card's headline: "Not connected" or the address.
    pub heading: String,
    /// The line under it.
    pub about: String,
    /// Check Again shows (connected with a password, not webmail).
    pub can_check: bool,
    /// The open sheet.
    pub sheet: Sheet,
    /// The sheet's status line.
    pub status: String,
}

/// The Connect sheet's fields (the password is never printed).
pub type Fields = Setup;

/// What the window should do after a click.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Effect {
    /// A short message at the bottom.
    pub toast: Option<String>,
    /// Put these in the fields (a sheet just opened).
    pub fill: Option<Fields>,
    /// Empty the password field.
    pub clear_password: bool,
}

/// The Email screen's state and logic.
pub struct EmailModel {
    mail: Arc<dyn Mail>,
    sheet: Sheet,
    status: String,
    // how this OS keeps the password, for the card's words
    windows: bool,
}

impl EmailModel {
    /// A model over the mail service. `windows`: the PC keeps secrets with Windows' own encryption (the words say so).
    #[must_use]
    pub fn new(mail: Arc<dyn Mail>, windows: bool) -> Self {
        Self { mail, sheet: Sheet::None, status: String::new(), windows }
    }

    /// "Connect Email" or "Change": the sheet, with the address and name you have now.
    pub fn connect(&mut self) -> Effect {
        self.sheet = Sheet::Connect;
        self.status.clear();
        let now = self.mail.inbox();
        Effect {
            fill: Some(Setup { email: now.map(|i| i.email).unwrap_or_default(), ..Setup::default() }),
            clear_password: true,
            ..Effect::default()
        }
    }

    /// "Remove": the question first.
    pub fn ask_remove(&mut self) -> Effect {
        self.sheet = Sheet::Remove;
        Effect::default()
    }

    /// "Check Again".
    pub fn check_again(&mut self) -> Effect {
        self.mail.check();
        Effect::default()
    }

    /// The sheet's primary button.
    pub fn yes(&mut self, f: &Fields) -> Effect {
        match self.sheet {
            Sheet::None => Effect::default(),
            Sheet::Remove => {
                if self.mail.forget().is_err() {
                    return Effect::default();
                }
                self.sheet = Sheet::None;
                Effect { toast: Some("Removed. The password is deleted from this PC.".into()), ..Effect::default() }
            }
            Sheet::Connect => {
                let s = Setup {
                    email: f.email.trim().to_string(),
                    password: Password(f.password.0.clone()),
                    name: f.name.trim().to_string(),
                    imap_host: f.imap_host.trim().to_string(),
                    imap_port: f.imap_port.trim().to_string(),
                    smtp_host: f.smtp_host.trim().to_string(),
                    smtp_port: f.smtp_port.trim().to_string(),
                    user: f.user.trim().to_string(),
                };
                match self.mail.setup(&s) {
                    Ok(t) => {
                        self.sheet = Sheet::None;
                        self.status.clear();
                        Effect { toast: Some(t), clear_password: true, ..Effect::default() }
                    }
                    Err(Refusal::Locked) => Effect::default(),
                    Err(Refusal::Why(t)) => {
                        self.status = t;
                        Effect::default()
                    }
                }
            }
        }
    }

    /// Cancel, Esc or a click outside.
    pub fn dismiss(&mut self) -> Effect {
        self.sheet = Sheet::None;
        self.status.clear();
        Effect { clear_password: true, ..Effect::default() }
    }

    /// What the window shows now.
    #[must_use]
    pub fn view(&self) -> View {
        let inbox = self.mail.inbox();
        let (heading, about) = match &inbox {
            None => (
                "Not connected".to_string(),
                format!(
                    "Connect your inbox so you can just ask: “what does my email say?”, “reply to Anna that Friday works”. Atlas reads freely; sending and deleting always ask you first. The password stays on this PC, {}, and never syncs.",
                    if self.windows { "encrypted by Windows" } else { "encrypted" }
                ),
            ),
            Some(i) if i.webmail => (
                i.email.clone(),
                format!(
                    "{} doesn't let apps sign in with a password any more, so Atlas reads it in Atlas Bot's own browser: ask “check my email” and sign in there the first time.",
                    i.provider
                ),
            ),
            Some(i) => (
                i.email.clone(),
                format!(
                    "{} · {}. Ask Atlas about it any time; sending and deleting ask you first.",
                    if i.provider.is_empty() { "Email" } else { &i.provider },
                    i.unread.map_or_else(|| "connected".to_string(), |n| format!("{n} unread in the inbox"))
                ),
            ),
        };
        View {
            connected: inbox.is_some(),
            can_check: inbox.as_ref().is_some_and(|i| !i.webmail),
            heading,
            about,
            sheet: self.sheet,
            status: self.status.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mock::MockMail;
    use super::*;

    #[test]
    fn not_connected_says_how_and_where_the_password_lives() {
        let m = EmailModel::new(Arc::new(MockMail::default()), true);
        let v = m.view();
        assert!(!v.connected && !v.can_check);
        assert_eq!(v.heading, "Not connected");
        assert!(v.about.contains("encrypted by Windows"));
        let linux = EmailModel::new(Arc::new(MockMail::default()), false).view();
        assert!(!linux.about.contains("Windows"), "{}", linux.about);
    }

    #[test]
    fn connected_shows_the_address_and_unread() {
        let m = EmailModel::new(Arc::new(MockMail::connected()), true);
        let v = m.view();
        assert_eq!(v.heading, "ada@gmail.com");
        assert_eq!(
            v.about,
            "Gmail · 3 unread in the inbox. Ask Atlas about it any time; sending and deleting ask you first."
        );
        assert!(v.can_check);
    }

    #[test]
    fn a_refused_connect_keeps_the_sheet_and_says_why() {
        let mut m = EmailModel::new(Arc::new(MockMail::default()), true);
        m.connect();
        let fx =
            m.yes(&Setup { email: "me@example.org".into(), password: Password("app-pass".into()), ..Setup::default() });
        assert_eq!(fx.toast, None);
        let v = m.view();
        assert_eq!(v.sheet, Sheet::Connect);
        assert!(v.status.contains("example.org"), "{}", v.status);
    }

    #[test]
    fn connecting_closes_the_sheet_and_empties_the_password() {
        let mail = Arc::new(MockMail::default());
        let mut m = EmailModel::new(mail.clone(), true);
        m.connect();
        let fx = m.yes(&Setup {
            email: " Me@Gmail.com ".into(),
            password: Password("abcd efgh".into()),
            ..Setup::default()
        });
        assert_eq!(fx.toast.as_deref(), Some("Connected. 3 unread in the inbox."));
        assert!(fx.clear_password);
        assert_eq!(m.view().sheet, Sheet::None);
        assert_eq!(m.view().heading, "me@gmail.com");
        assert!(mail.calls().iter().all(|c| !c.contains("abcd")));
    }

    #[test]
    fn webmail_providers_are_read_in_the_browser() {
        let mut m = EmailModel::new(Arc::new(MockMail::default()), true);
        m.connect();
        m.yes(&Setup { email: "me@outlook.com".into(), ..Setup::default() });
        let v = m.view();
        assert!(v.connected && !v.can_check);
        assert!(v.about.starts_with("Outlook.com doesn't let apps sign in"), "{}", v.about);
    }

    #[test]
    fn remove_asks_first() {
        let mail = Arc::new(MockMail::connected());
        let mut m = EmailModel::new(mail.clone(), true);
        m.ask_remove();
        assert_eq!(m.view().sheet, Sheet::Remove);
        m.dismiss();
        assert!(m.view().connected, "closing the question removes nothing");
        m.ask_remove();
        m.yes(&Setup::default());
        assert!(!m.view().connected);
        assert_eq!(mail.calls(), vec!["forget".to_string()]);
    }

    #[test]
    fn change_starts_from_the_address_you_have() {
        let mut m = EmailModel::new(Arc::new(MockMail::connected()), true);
        let fx = m.connect();
        assert_eq!(fx.fill.map(|f| f.email), Some("ada@gmail.com".into()));
        assert!(
            format!("{:?}", Setup { password: Password("secret!".into()), ..Setup::default() }).contains("redacted")
        );
    }
}
