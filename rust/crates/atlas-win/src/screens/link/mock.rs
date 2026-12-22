//! # A stand-in for sync and Device Link
//!
//! Linked to a phone that is online, as the screenshots show; or not linked ([`MockDevices::unlinked`]). It reaches
//! no server: linking accepts any code shaped like ATLS-XXXX-XXXX-XXXX-XXXX-XXXX.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use super::devices::{Devices, LinkCode, LinkState, Other, Peer, Refusal};

/// The stand-in.
#[derive(Default)]
pub struct MockDevices {
    locked: AtomicBool,
    s: Mutex<(LinkState, Vec<String>)>,
}

fn linked_state() -> LinkState {
    LinkState {
        code: Some(LinkCode("ATLS-7KQ2-M9XD-4TPA-QV8C-2HNW".into())),
        synced: "today 14:02".into(),
        pending: 2,
        others: vec![Other {
            who: "Your phone".into(),
            seen: "active now".into(),
            app: "0.12.1".into(),
            outdated: false,
        }],
        share_keys: true,
        peers: vec![Peer {
            id: "phone-1".into(),
            name: "Pixel 8".into(),
            phone: true,
            online: true,
            seen: "online".into(),
            note: String::new(),
            may_control: false,
        }],
        outgoing: vec!["On your phone: Set an alarm for 6:30 — waiting for your OK".into()],
        pc_name: "Laptop".into(),
        ..LinkState::default()
    }
}

/// The shape of a link code: ATLS and five groups of four letters or digits.
#[must_use]
pub fn code_shaped(s: &str) -> bool {
    let parts: Vec<&str> = s.trim().split('-').collect();
    parts.len() == 6
        && parts[0].eq_ignore_ascii_case("ATLS")
        && parts[1..].iter().all(|p| p.len() == 4 && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

impl MockDevices {
    /// Linked to an online phone.
    #[must_use]
    pub fn linked() -> Self {
        Self { s: Mutex::new((linked_state(), vec![])), ..Self::default() }
    }

    /// Not linked.
    #[must_use]
    pub fn unlinked() -> Self {
        Self {
            s: Mutex::new((LinkState { pc_name: "Laptop".into(), ..LinkState::default() }, vec![])),
            ..Self::default()
        }
    }

    /// The shell's lock, for tests: while it's on, nothing here counts as your click.
    pub fn set_locked(&self, on: bool) {
        self.locked.store(on, Ordering::SeqCst);
    }

    fn yours(&self) -> Result<(), Refusal> {
        if self.locked.load(Ordering::SeqCst) { Err(Refusal::Locked) } else { Ok(()) }
    }

    /// What the screen asked for, in words (never the code).
    #[must_use]
    pub fn calls(&self) -> Vec<String> {
        self.s.lock().map(|s| s.1.clone()).unwrap_or_default()
    }

    fn attempt(&self, f: impl FnOnce(&mut LinkState, &mut Vec<String>) -> Result<(), Refusal>) -> Result<(), Refusal> {
        let mut g = self.s.lock().map_err(|_| Refusal::from("Something went wrong."))?;
        let (st, calls) = &mut *g;
        f(st, calls)
    }

    fn with<T: Default>(&self, f: impl FnOnce(&mut LinkState, &mut Vec<String>) -> T) -> T {
        self.s
            .lock()
            .map(|mut s| {
                let (st, calls) = &mut *s;
                f(st, calls)
            })
            .unwrap_or_default()
    }
}

impl Devices for MockDevices {
    fn state(&self) -> LinkState {
        self.with(|s, _| s.clone())
    }

    fn link(&self, code: &LinkCode) -> Result<(), Refusal> {
        self.yours()?;
        self.attempt(|s, calls| {
            calls.push("link".into());
            if !code_shaped(&code.0) {
                return Err("That code doesn't look right. Check it and try again.".into());
            }
            let name = s.pc_name.clone();
            *s = LinkState {
                code: Some(LinkCode(code.0.trim().to_uppercase())),
                others: vec![],
                peers: vec![],
                outgoing: vec![],
                synced: String::new(),
                pending: 0,
                last: "Syncing…".into(),
                pc_name: name,
                ..linked_state()
            };
            Ok(())
        })
    }

    fn new_link(&self) -> Result<(), Refusal> {
        self.yours()?;
        self.with(|s, calls| {
            calls.push("new_link".into());
            let name = s.pc_name.clone();
            *s = LinkState {
                code: Some(LinkCode("ATLS-N3W1-C0DE-H3R3-AB12-CD34".into())),
                others: vec![],
                peers: vec![],
                outgoing: vec![],
                synced: String::new(),
                pending: 0,
                pc_name: name,
                ..linked_state()
            };
        });
        Ok(())
    }

    fn sync_now(&self) -> String {
        self.with(|s, calls| {
            calls.push("sync_now".into());
            s.pending = 0;
            "Synced.".into()
        })
    }

    fn unlink(&self) {
        self.with(|s, calls| {
            calls.push("unlink".into());
            let name = s.pc_name.clone();
            *s = LinkState { pc_name: name, ..LinkState::default() };
        });
    }

    fn set_share_keys(&self, on: bool) -> Result<(), Refusal> {
        if on {
            self.yours()?;
        }
        self.with(|s, calls| {
            calls.push(format!("share_keys {on}"));
            s.share_keys = on;
        });
        Ok(())
    }

    fn allow_control(&self, device: &str, on: bool) -> Result<(), Refusal> {
        if on {
            self.yours()?;
        }
        self.with(|s, calls| {
            calls.push(format!("allow_control {device} {on}"));
            for p in s.peers.iter_mut().filter(|p| p.id == device) {
                p.may_control = on;
            }
        });
        Ok(())
    }

    fn control_phone(&self, device: &str) -> Result<(), Refusal> {
        self.yours()?;
        self.attempt(|s, calls| {
            calls.push(format!("control_phone {device}"));
            match s.peers.iter().find(|p| p.id == device) {
                Some(p) if p.online => {
                    Err("Viewing the phone's screen comes with the rest of Device Link in wave 2.".into())
                }
                _ => Err("Your phone isn't online.".into()),
            }
        })
    }

    fn set_pc_name(&self, name: &str) {
        self.with(|s, calls| {
            calls.push("set_pc_name".into());
            let n: String = name.trim().chars().take(40).collect();
            s.pc_name = if n.is_empty() { "Laptop".into() } else { n };
        });
    }
}
