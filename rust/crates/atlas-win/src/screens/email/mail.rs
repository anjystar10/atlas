//! # What the Email screen asks of the mail service
//!
//! Me → Email connects one inbox with an app password (Gmail, Yahoo, iCloud, AOL, Zoho, Fastmail and most others),
//! shows that it works, and removes it. Outlook.com and Proton refuse app passwords, so the service answers that
//! they're read in Atlas Bot's own browser instead ("webmail"). This mirrors `desktop/renderer/mailui.js` and the
//! main process's `mail('setup' | 'forget')`.
//!
//! The screen decides nothing: which server a provider uses, whether a password works and what "unread" means are
//! the service's. Screen-local until `services.rs` carries a `Mail` service (docs/rewrite/ui-b.md, Requests).

use std::fmt;

/// The connected inbox.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Inbox {
    /// you@gmail.com
    pub email: String,
    /// "Gmail", "Outlook.com".
    pub provider: String,
    /// Read in Atlas Bot's browser (the provider refuses app passwords).
    pub webmail: bool,
    /// Unread in the inbox, once known.
    pub unread: Option<u32>,
}

/// The app password: never printed.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Password(pub String);

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Password([redacted])")
    }
}

/// What you typed into Connect Email.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Setup {
    /// The address.
    pub email: String,
    /// The app password.
    pub password: Password,
    /// Your name on sent emails (optional).
    pub name: String,
    /// Other provider: IMAP server and port.
    pub imap_host: String,
    /// "993".
    pub imap_port: String,
    /// SMTP server and port.
    pub smtp_host: String,
    /// "465".
    pub smtp_port: String,
    /// The username, if not the address.
    pub user: String,
}

/// What came of Connect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Connected {
    /// Connected; the words to say ("Connected. 3 unread in the inbox.").
    Yes(String),
    /// Not connected, in words (the sheet stays open).
    No(String),
}

/// The mail service, as the Email screen sees it (wave 2: the PC's mail module in Rust). Returns at once.
pub trait Mail: Send + Sync {
    /// The connected inbox, if any.
    fn inbox(&self) -> Option<Inbox>;
    /// Connect (or change) the inbox.
    fn setup(&self, s: &Setup) -> Connected;
    /// Look at the inbox again ("Check Again").
    fn check(&self);
    /// Remove the inbox: Atlas stops reading it and the password is deleted from this PC.
    fn forget(&self);
}
