//! # What the Projects screen asks of the project workshop
//!
//! Atlas builds software for you in Documents › Atlas Projects (desktop/projects.js: the `project_*` tools, used
//! from the chat and by bots, usually the Developer bot). Today's PC app has no page for them; this screen shows
//! what those tools keep in each project's manifest (its goal, stack, status, last check and history) and gives you
//! the same handles the tools have: open its folder, open it in VS Code, start or stop the app, check it, zip it to
//! the Library, delete it.
//!
//! Your own click is your OK: opening, checking and zipping need no approval (the approval rules are for what a bot
//! does). Deleting asks you first on screen, as `project_delete` always does. The screen decides nothing else: what
//! counts as passing, how to run a project and what's installed are the workshop's answers.
//!
//! Screen-local until `services.rs` carries a `Projects` service (docs/rewrite/ui-b.md, Requests).

use crate::screens::bots::guard::Refusal;

/// The last check of a project.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LastCheck {
    /// When, in words ("today 14:02").
    pub when: String,
    /// The command it ran ("npm test").
    pub command: String,
    /// It passed.
    pub passed: bool,
}

/// One project, as its manifest says.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Project {
    /// Its name (also its folder's).
    pub name: String,
    /// What you asked for, in full.
    pub goal: String,
    /// The stack Atlas chose ("Node.js CLI").
    pub stack: String,
    /// "started", "checks pass", "checks fail" or empty.
    pub status: String,
    /// When it last changed, in words ("2h", "12 Dec").
    pub updated: String,
    /// Its folder on this PC.
    pub dir: String,
    /// Its last check, if any.
    pub last_check: Option<LastCheck>,
    /// What happened, oldest first: (when, what), in words.
    pub history: Vec<(String, String)>,
    /// Its app is running now (started with Open → App).
    pub running: bool,
}

/// A developer tool found on this PC.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Tool {
    /// "Node.js".
    pub name: String,
    /// "22.11.0".
    pub version: String,
}

/// How to open a project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// Its folder, in the file manager.
    Folder,
    /// In VS Code.
    Editor,
    /// Start the app itself in the background.
    App,
    /// Stop the running app.
    Stop,
}

/// The project workshop, as the Projects screen sees it (wave 2: the PC's projects module in Rust). Returns at
/// once; a long check reports back through the service's event.
pub trait Workshop: Send + Sync {
    /// Your projects, newest first.
    fn projects(&self) -> Vec<Project>;
    /// The developer tools installed on this PC.
    fn tools(&self) -> Vec<Tool>;
    /// Open a project. `Ok` and `Err` are both words to show.
    fn open(&self, project: &str, how: Open) -> Result<String, Refusal>;
    /// Run its check (tests or build). The words to show now ("Checking…").
    fn check(&self, project: &str) -> Result<String, Refusal>;
    /// Zip it into the Library. The words to show.
    fn zip(&self, project: &str) -> Result<String, Refusal>;
    /// Delete the whole project (the screen has already asked you).
    fn delete(&self, project: &str) -> Result<(), Refusal>;
}
