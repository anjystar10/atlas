//! # A stand-in mail service
//!
//! Behaves like today's PC app where the screen can see it: Gmail-style providers connect with an app password,
//! Outlook.com and Proton are read in Atlas Bot's browser, an unknown provider needs its server settings. It talks
//! to no server and keeps the password only as "a password was given".

use std::sync::Mutex;

use crate::screens::bots::guard::Refusal;

use super::mail::{Inbox, Mail, Setup};

/// The stand-in.
#[derive(Default)]
pub struct MockMail {
    s: Mutex<(Option<Inbox>, Vec<String>)>,
}

impl MockMail {
    /// Connected to a Gmail inbox with 3 unread.
    #[must_use]
    pub fn connected() -> Self {
        let m = Self::default();
        if let Ok(mut s) = m.s.lock() {
            s.0 = Some(Inbox {
                email: "ada@gmail.com".into(),
                provider: "Gmail".into(),
                webmail: false,
                unread: Some(3),
            });
        }
        m
    }

    /// What the screen asked for (never the password).
    #[must_use]
    pub fn calls(&self) -> Vec<String> {
        self.s.lock().map(|s| s.1.clone()).unwrap_or_default()
    }
}

fn provider(domain: &str) -> Option<(&'static str, bool)> {
    Some(match domain {
        "gmail.com" | "googlemail.com" => ("Gmail", false),
        "yahoo.com" | "ymail.com" => ("Yahoo", false),
        "icloud.com" | "me.com" | "mac.com" => ("iCloud", false),
        "aol.com" => ("AOL", false),
        "zoho.com" => ("Zoho", false),
        "fastmail.com" => ("Fastmail", false),
        "outlook.com" | "hotmail.com" | "live.com" => ("Outlook.com", true),
        "proton.me" | "protonmail.com" => ("Proton", true),
        _ => return None,
    })
}

impl Mail for MockMail {
    fn inbox(&self) -> Option<Inbox> {
        self.s.lock().ok().and_then(|s| s.0.clone())
    }

    fn setup(&self, x: &Setup) -> Result<String, Refusal> {
        let Ok(mut s) = self.s.lock() else { return Err(Refusal::Why("Something went wrong.".into())) };
        s.1.push(format!("setup {}", x.email));
        let email = x.email.trim().to_lowercase();
        let Some((_, domain)) = email.split_once('@').filter(|(u, d)| !u.is_empty() && d.contains('.')) else {
            return Err(Refusal::Why("That doesn't look like an email address.".into()));
        };
        let known = provider(domain);
        if known.is_some_and(|(_, web)| web) {
            let (name, _) = known.unwrap_or(("Email", true));
            s.0 = Some(Inbox { email: email.clone(), provider: name.into(), webmail: true, unread: None });
            return Ok(format!("{name}: Atlas will read it in its own browser."));
        }
        if x.password.0.is_empty() {
            return Err(Refusal::Why("Add the app password.".into()));
        }
        if known.is_none() && x.imap_host.trim().is_empty() {
            return Err(Refusal::Why(format!(
                "I couldn't find the server for {domain}. Open Other provider and add it."
            )));
        }
        let name = known.map_or("Email", |(n, _)| n);
        s.0 = Some(Inbox { email, provider: name.into(), webmail: false, unread: Some(3) });
        Ok("Connected. 3 unread in the inbox.".into())
    }

    fn check(&self) {
        if let Ok(mut s) = self.s.lock() {
            s.1.push("check".into());
        }
    }

    fn forget(&self) -> Result<(), Refusal> {
        if let Ok(mut s) = self.s.lock() {
            s.1.push("forget".into());
            s.0 = None;
        }
        Ok(())
    }
}
