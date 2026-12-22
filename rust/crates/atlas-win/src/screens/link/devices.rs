//! # What the Link screen asks of sync and Device Link
//!
//! The Link screen (Me → Your Devices) is two cards from today's PC app: the sync link with your phone (app.js
//! "Your Devices": the link code, how syncing stands, Share My AI Keys, Sync Now, Unlink) and Device Link's control
//! across devices (linkui.js: which devices are online, Control Phone, who may control this PC, this PC's name).
//!
//! Wave 2 implements [`Devices`] on `atlas-sync` (sync and the link relay are one crate, ARCHITECTURE.md §1). The
//! screen decides nothing: whether a code is valid, when a device counts as "active now", what a sync problem means
//! and how to fix it are the service's answers, already in words. Screen-local until `services.rs`'s `Link` trait
//! grows these methods (docs/rewrite/ui-b.md, Requests).

use std::fmt;

/// The private link code (ATLS-XXXX-…). It is shown on this page on purpose (you read it to type it on the phone),
/// but never printed anywhere else: `Debug` shows `[redacted]` (ARCHITECTURE.md §2.5).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct LinkCode(pub String);

impl fmt::Debug for LinkCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LinkCode([redacted])")
    }
}

/// Something wrong with syncing, in words.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Problem {
    /// "Can't reach the sync service."
    pub text: String,
    /// What to do about it ("Check the internet connection; it retries by itself.").
    pub fix: String,
    /// It's only that this PC is offline (said quietly, not in the warning colour).
    pub offline: bool,
}

/// Another device on the same link, as sync sees it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Other {
    /// "Your phone", "Another PC", "Your other device".
    pub who: String,
    /// "active now", "last seen today 14:02", "not seen yet".
    pub seen: String,
    /// The Atlas version there, if known ("0.12.1").
    pub app: String,
    /// Its Atlas is too old to sync everything both ways.
    pub outdated: bool,
}

/// A device Device Link can reach (for control across devices).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Peer {
    /// Its device id.
    pub id: String,
    /// "Pixel 8".
    pub name: String,
    /// A phone (it can be controlled from here) rather than a computer.
    pub phone: bool,
    /// Online now.
    pub online: bool,
    /// "online", or "seen 5 min ago".
    pub seen: String,
    /// A note about what it can do now ("screen sharing needs Phone Control on"), if any.
    pub note: String,
    /// You let it control this PC.
    pub may_control: bool,
}

/// Everything the page shows, as the service knows it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LinkState {
    /// The link code, when linked.
    pub code: Option<LinkCode>,
    /// A saved code that couldn't be unlocked, or kept unencrypted, in words.
    pub code_note: String,
    /// A sync is running now.
    pub running: bool,
    /// When the last sync worked, in words ("today 14:02", "on Mon 21 Dec, 09:10"), if ever.
    pub synced: String,
    /// Changes waiting to go up.
    pub pending: u32,
    /// The last thing sync said, when there's nothing better ("Syncing…").
    pub last: String,
    /// What's wrong, if anything.
    pub problem: Option<Problem>,
    /// The other devices on this link.
    pub others: Vec<Other>,
    /// Items too big to sync (they stay on this PC).
    pub too_big: u32,
    /// Items from the phone that need a newer Atlas here.
    pub waiting: u32,
    /// Your AI keys go to the phone too, inside the encrypted sync.
    pub share_keys: bool,
    /// Devices Device Link can reach.
    pub peers: Vec<Peer>,
    /// Who is controlling this PC right now.
    pub controlled_by: Vec<String>,
    /// Things sent to the phone, in words ("Set an alarm for 7: waiting for your OK").
    pub outgoing: Vec<String>,
    /// This PC's name, as the phone shows it.
    pub pc_name: String,
    /// The link relay's last error, in words, if any (it keeps trying).
    pub relay_error: String,
}

/// Why a call that links a device or lets it in didn't happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Atlas's own screen control is at work, so nothing in this window counts as your click right now (the shell's
    /// lock). The screen says nothing and changes nothing: what you had typed and the open sheet stay as they were.
    Locked,
    /// Refused, and why, in words.
    Why(String),
}

impl From<&str> for Refusal {
    fn from(s: &str) -> Self {
        Self::Why(s.into())
    }
}

/// Sync and Device Link, as the Link screen sees them (wave 2: `atlas-sync`). Every method returns at once.
pub trait Devices: Send + Sync {
    /// How things stand.
    fn state(&self) -> LinkState;
    /// Link with the code from the phone. `Err` says what's wrong with it, in words.
    fn link(&self, code: &LinkCode) -> Result<(), Refusal>;
    /// Start a new link here (a new code, for the phone to type).
    fn new_link(&self) -> Result<(), Refusal>;
    /// Sync now; the result in words ("Synced.").
    fn sync_now(&self) -> String;
    /// Stop syncing. Everything stays on this PC; the phone keeps its copy.
    fn unlink(&self);
    /// Share My AI Keys on or off (off is never `Locked`).
    fn set_share_keys(&self, on: bool) -> Result<(), Refusal>;
    /// Let a device control this PC, or not ("not" is never `Locked`).
    fn allow_control(&self, device: &str, on: bool) -> Result<(), Refusal>;
    /// Open the phone's screen here to control it. `Err` in words when it can't.
    fn control_phone(&self, device: &str) -> Result<(), Refusal>;
    /// This PC's name.
    fn set_pc_name(&self, name: &str);
}
