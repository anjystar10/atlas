//! # The Link screen's logic, without a window
//!
//! Turns [`LinkState`] into the lines today's PC app writes ("Synced today 14:02 · 2 changes waiting to go up",
//! "Your phone · active now · Atlas 0.12.1"), keeps track of the two sheets (Unlink, This PC's Name) and passes your
//! clicks to the service. No Slint types; tested by `cargo test`.

use std::fmt::Write as _;
use std::sync::Arc;

use super::devices::{Devices, LinkCode, LinkState};
use crate::screens::bots::guard::Refusal;

/// Which sheet is over the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Sheet {
    /// None.
    #[default]
    None,
    /// "Unlink This PC?"
    Unlink,
    /// "This PC's Name".
    Name,
}

impl Sheet {
    /// The id the UI uses.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Unlink => "unlink",
            Self::Name => "name",
        }
    }
}

/// A line of small text, and whether it's in the warning colour.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Note {
    /// The words.
    pub text: String,
    /// Warm (needs you) rather than muted.
    pub warn: bool,
}

/// A device in "Control Across Devices".
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PeerRow {
    /// Its device id.
    pub id: String,
    /// "Pixel 8".
    pub name: String,
    /// "● online" / "● seen 5 min ago".
    pub seen: String,
    /// Online (the dot is green).
    pub online: bool,
    /// "Phone · screen sharing needs Phone Control on".
    pub kind: String,
    /// Control Phone shows (a phone).
    pub phone: bool,
    /// "Let Pixel 8 Control This PC".
    pub allow_title: String,
    /// It may control this PC.
    pub may_control: bool,
}

/// What the window shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct View {
    /// Linked to a phone.
    pub linked: bool,
    /// The code (only when linked; it's shown on purpose).
    pub code: LinkCode,
    /// A note about a code that couldn't be unlocked.
    pub code_note: String,
    /// How syncing stands, in a line.
    pub headline: Note,
    /// The lines under it (the fix for a problem, the other devices, items too big or waiting).
    pub lines: Vec<Note>,
    /// Share My AI Keys.
    pub share_keys: bool,
    /// Control across devices.
    pub peers: Vec<PeerRow>,
    /// "Pixel 8 is controlling this PC right now…", if so.
    pub controlled: String,
    /// What was sent to the phone.
    pub outgoing: Vec<String>,
    /// This PC's name.
    pub pc_name: String,
    /// "Link: … (it keeps trying)".
    pub relay_error: String,
    /// The open sheet.
    pub sheet: Sheet,
}

/// What the window should do after a click.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Effect {
    /// A short message at the bottom.
    pub toast: Option<String>,
    /// Empty the code you typed.
    pub clear_code: bool,
    /// Put this in the name field (the sheet just opened).
    pub fill_name: Option<String>,
}

fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The headline under "Linked", as app.js writes it.
#[must_use]
pub fn headline(s: &LinkState) -> Note {
    if let Some(p) = &s.problem {
        return Note { text: p.text.clone(), warn: !p.offline };
    }
    let text = if s.running {
        "Syncing…".to_string()
    } else if !s.synced.is_empty() {
        let mut t = format!("Synced {}", s.synced);
        if s.pending > 0 {
            let _ = write!(t, " · {} waiting to go up", plural(s.pending, "change", "changes"));
        }
        t
    } else if s.last.is_empty() {
        "Syncing…".into()
    } else {
        s.last.clone()
    };
    Note { text, warn: false }
}

/// The small lines under the headline.
#[must_use]
pub fn lines(s: &LinkState) -> Vec<Note> {
    let mut out = vec![];
    if let Some(p) = s.problem.as_ref().filter(|p| !p.fix.is_empty()) {
        out.push(Note { text: p.fix.clone(), warn: false });
    }
    if s.others.is_empty() {
        out.push(Note {
            text: "Your phone hasn't synced yet. Enter the code below in Atlas there.".into(),
            warn: false,
        });
    }
    for o in &s.others {
        let mut t = format!("{} · {}", o.who, o.seen);
        if !o.app.is_empty() {
            let _ = write!(t, " · Atlas {}", o.app);
        }
        out.push(Note { text: t, warn: false });
        if o.outdated {
            out.push(Note { text: "Update Atlas there so everything syncs both ways.".into(), warn: true });
        }
    }
    if s.too_big > 0 {
        let (is, stays) = if s.too_big == 1 { ("item is", "stays") } else { ("items are", "stay") };
        out.push(Note {
            text: format!("{} {is} too big to sync and {stays} on this PC only.", s.too_big),
            warn: false,
        });
    }
    if s.waiting > 0 {
        let (item, needs, them) = if s.waiting == 1 { ("item", "needs", "it") } else { ("items", "need", "them") };
        out.push(Note {
            text: format!(
                "{} {item} from your phone {needs} a newer Atlas here. Update Atlas to bring {them} in.",
                s.waiting
            ),
            warn: true,
        });
    }
    out
}

/// What the page does with a refusal: says why, or, when Atlas's own screen control has the window locked, nothing.
fn refused(r: Refusal) -> Effect {
    match r {
        Refusal::Locked => Effect::default(),
        Refusal::Why(t) => Effect { toast: Some(t), ..Effect::default() },
    }
}

/// The Link screen's state and logic.
pub struct LinkModel {
    devices: Arc<dyn Devices>,
    sheet: Sheet,
}

impl LinkModel {
    /// A model over sync and Device Link.
    #[must_use]
    pub fn new(devices: Arc<dyn Devices>) -> Self {
        Self { devices, sheet: Sheet::None }
    }

    /// "Link" with the code you typed.
    pub fn link(&mut self, code: &str) -> Effect {
        match self.devices.link(&LinkCode(code.trim().to_string())) {
            Ok(()) => Effect { toast: Some("Linked. Syncing…".into()), clear_code: true, ..Effect::default() },
            Err(r) => refused(r),
        }
    }

    /// "Start a New Link Here Instead".
    pub fn new_link(&mut self) -> Effect {
        match self.devices.new_link() {
            Ok(()) => Effect { clear_code: true, ..Effect::default() },
            Err(r) => refused(r),
        }
    }

    /// "Sync Now".
    pub fn sync_now(&mut self) -> Effect {
        Effect { toast: Some(self.devices.sync_now()), ..Effect::default() }
    }

    /// "Unlink This PC": the question first.
    pub fn ask_unlink(&mut self) -> Effect {
        self.sheet = Sheet::Unlink;
        Effect::default()
    }

    /// "Change" this PC's name: the sheet, with the name it has.
    pub fn ask_name(&mut self) -> Effect {
        self.sheet = Sheet::Name;
        Effect { fill_name: Some(self.devices.state().pc_name), ..Effect::default() }
    }

    /// The sheet's primary button. `name`: what's in the name field.
    pub fn yes(&mut self, name: &str) -> Effect {
        let done = match self.sheet {
            Sheet::None => return Effect::default(),
            Sheet::Unlink => self.devices.unlink().map(|()| Some("Unlinked. Everything stays on this PC.".to_string())),
            Sheet::Name => self.devices.set_pc_name(name).map(|()| None),
        };
        match done {
            Ok(toast) => {
                self.sheet = Sheet::None;
                Effect { toast, ..Effect::default() }
            }
            Err(r) => refused(r),
        }
    }

    /// Cancel, Esc or a click outside.
    pub fn dismiss(&mut self) -> Effect {
        self.sheet = Sheet::None;
        Effect::default()
    }

    /// Share My AI Keys.
    pub fn share_keys(&mut self, on: bool) -> Effect {
        self.devices.set_share_keys(on).map_or_else(refused, |()| Effect::default())
    }

    /// "Let … Control This PC".
    pub fn allow(&mut self, device: &str, on: bool) -> Effect {
        match self.devices.allow_control(device, on) {
            Ok(()) => {
                Effect { toast: Some(if on { "Allowed" } else { "Not allowed any more" }.into()), ..Effect::default() }
            }
            Err(r) => refused(r),
        }
    }

    /// "Control Phone" (only an online phone's button does anything).
    pub fn control(&mut self, device: &str) -> Effect {
        let online = self.devices.state().peers.iter().any(|p| p.id == device && p.online && p.phone);
        if !online {
            return Effect::default();
        }
        match self.devices.control_phone(device) {
            Ok(()) => Effect::default(),
            Err(r) => refused(r),
        }
    }

    /// What the window shows now.
    #[must_use]
    pub fn view(&self) -> View {
        let s = self.devices.state();
        View {
            linked: s.code.is_some(),
            code: s.code.clone().unwrap_or_default(),
            code_note: s.code_note.clone(),
            headline: headline(&s),
            lines: lines(&s),
            share_keys: s.share_keys,
            peers: s
                .peers
                .iter()
                .map(|p| PeerRow {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    seen: format!("● {}", if p.online { "online".to_string() } else { p.seen.clone() }),
                    online: p.online,
                    kind: if p.note.is_empty() {
                        (if p.phone { "Phone" } else { "Computer" }).to_string()
                    } else {
                        format!("{} · {}", if p.phone { "Phone" } else { "Computer" }, p.note)
                    },
                    phone: p.phone,
                    allow_title: format!("Let {} Control This PC", p.name),
                    may_control: p.may_control,
                })
                .collect(),
            controlled: if s.controlled_by.is_empty() {
                String::new()
            } else {
                format!(
                    "{} is controlling this PC right now (Stop is in the bar at the top of the screen).",
                    s.controlled_by.join(", ")
                )
            },
            outgoing: s.outgoing.clone(),
            pc_name: s.pc_name.clone(),
            relay_error: if s.relay_error.is_empty() {
                String::new()
            } else {
                format!("Link: {} (it keeps trying)", s.relay_error)
            },
            sheet: self.sheet,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::devices::{Other, Problem};
    use super::super::mock::MockDevices;
    use super::*;
    use crate::screens::bots::guard::{Guarded, Hand};
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn linked_says_when_it_last_synced_and_who_else_is_there() {
        let m = LinkModel::new(Arc::new(MockDevices::linked()));
        let v = m.view();
        assert!(v.linked);
        assert_eq!(v.headline, Note { text: "Synced today 14:02 · 2 changes waiting to go up".into(), warn: false });
        assert_eq!(v.lines, vec![Note { text: "Your phone · active now · Atlas 0.12.1".into(), warn: false }]);
        assert_eq!(v.peers[0].seen, "● online");
        assert_eq!(v.peers[0].allow_title, "Let Pixel 8 Control This PC");
    }

    #[test]
    fn the_headline_and_lines_follow_the_pc_app_wording() {
        let mut s = LinkState { synced: "today 09:00".into(), pending: 1, ..LinkState::default() };
        assert_eq!(headline(&s).text, "Synced today 09:00 · 1 change waiting to go up");
        s.running = true;
        assert_eq!(headline(&s).text, "Syncing…");
        s.problem = Some(Problem { text: "You're offline.".into(), fix: String::new(), offline: true });
        assert_eq!(headline(&s), Note { text: "You're offline.".into(), warn: false });
        s.problem = Some(Problem {
            text: "The sync service refused the code.".into(),
            fix: "Link again with the code from your phone.".into(),
            offline: false,
        });
        assert!(headline(&s).warn);
        s.others = vec![Other {
            who: "Your phone".into(),
            seen: "last seen today 08:00".into(),
            app: String::new(),
            outdated: true,
        }];
        s.too_big = 1;
        s.waiting = 2;
        let l: Vec<String> = lines(&s).into_iter().map(|n| n.text).collect();
        assert_eq!(
            l,
            vec![
                "Link again with the code from your phone.".to_string(),
                "Your phone · last seen today 08:00".into(),
                "Update Atlas there so everything syncs both ways.".into(),
                "1 item is too big to sync and stays on this PC only.".into(),
                "2 items from your phone need a newer Atlas here. Update Atlas to bring them in.".into(),
            ]
        );
        assert!(lines(&LinkState::default())[0].text.starts_with("Your phone hasn't synced yet"));
    }

    #[test]
    fn a_wrong_code_says_so_and_a_right_one_links() {
        let d = Arc::new(MockDevices::unlinked());
        let mut m = LinkModel::new(d.clone());
        assert!(!m.view().linked);
        let fx = m.link("ATLS-1234");
        assert_eq!(fx.toast.as_deref(), Some("That code doesn't look right. Check it and try again."));
        assert!(!fx.clear_code, "a wrong code stays in the field to be corrected");
        let fx = m.link(" atls-aaaa-bbbb-cccc-dddd-eeee ");
        assert_eq!(fx.toast.as_deref(), Some("Linked. Syncing…"));
        assert!(fx.clear_code);
        assert_eq!(m.view().code.0, "ATLS-AAAA-BBBB-CCCC-DDDD-EEEE");
        assert!(d.calls().iter().all(|c| !c.contains("AAAA") && !c.contains("aaaa")));
    }

    #[test]
    fn while_locked_no_device_is_let_in_but_turning_off_works() {
        let d = Arc::new(MockDevices::linked());
        let locked = Arc::new(AtomicBool::new(true));
        let hand = Hand::test(&locked, &Arc::default());
        let mut m = LinkModel::new(Guarded::new(d.clone() as Arc<dyn Devices>, hand));
        assert_eq!(m.allow("phone-1", true), Effect::default(), "quiet");
        assert!(!m.view().peers[0].may_control, "the switch shows what is true");
        assert_eq!(m.new_link(), Effect::default());
        assert!(d.calls().is_empty(), "{:?}", d.calls());
        m.share_keys(false);
        assert!(!m.view().share_keys, "off always works");
        m.share_keys(true);
        assert!(!m.view().share_keys);
        locked.store(false, Ordering::SeqCst);
        m.allow("phone-1", true);
        locked.store(true, Ordering::SeqCst);
        m.allow("phone-1", false);
        assert!(!m.view().peers[0].may_control, "taking control back always works");
    }

    #[test]
    fn unlink_asks_first() {
        let d = Arc::new(MockDevices::linked());
        let mut m = LinkModel::new(d.clone());
        m.ask_unlink();
        assert_eq!(m.view().sheet, Sheet::Unlink);
        m.dismiss();
        assert!(m.view().linked);
        m.ask_unlink();
        m.yes("");
        assert!(!m.view().linked);
        assert_eq!(m.view().sheet, Sheet::None);
    }

    #[test]
    fn control_only_for_an_online_phone_and_allowing_says_so() {
        let d = Arc::new(MockDevices::linked());
        let mut m = LinkModel::new(d.clone());
        assert_eq!(m.control("nobody"), Effect::default());
        assert!(m.control("phone-1").toast.is_some());
        let fx = m.allow("phone-1", true);
        assert_eq!(fx.toast.as_deref(), Some("Allowed"));
        assert!(m.view().peers[0].may_control);
        assert_eq!(m.allow("phone-1", false).toast.as_deref(), Some("Not allowed any more"));
    }

    #[test]
    fn the_pc_name_sheet_starts_from_the_name_and_saves() {
        let mut m = LinkModel::new(Arc::new(MockDevices::linked()));
        assert_eq!(m.ask_name().fill_name.as_deref(), Some("Laptop"));
        m.yes("  Study PC  ");
        assert_eq!(m.view().pc_name, "Study PC");
        assert_eq!(format!("{:?}", LinkCode("ATLS-SECRET".into())), "LinkCode([redacted])");
    }
}
