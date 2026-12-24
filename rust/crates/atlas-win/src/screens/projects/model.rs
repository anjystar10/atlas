//! # The Projects screen's logic, without a window
//!
//! The list of projects and one project's page (which is open, its facts in words, what its buttons do), and the
//! delete question. No Slint types; tested by `cargo test`.

use std::sync::Arc;

use super::workshop::{Open, Project, Workshop};
use crate::screens::bots::guard::Refusal;

/// A project in the list.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Row {
    /// Its name.
    pub name: String,
    /// "checks pass".
    pub status: String,
    /// ok / bad / accent / "" (the tag's colour).
    pub tone: String,
    /// "HTML/CSS/JS site · 2h".
    pub meta: String,
    /// The goal, first line.
    pub goal: String,
}

/// A fact on a project's page.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Fact {
    /// "Stack".
    pub label: String,
    /// "Node.js CLI".
    pub value: String,
    /// ok / bad / "" (the value's colour).
    pub tone: String,
    /// Shown in the code face (a folder, a command).
    pub mono: bool,
}

/// What the window shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct View {
    /// The list.
    pub rows: Vec<Row>,
    /// "Node.js 22.11.0", "Python 3.13.1"…
    pub tools: Vec<String>,
    /// The open project's name (empty: the list).
    pub open: String,
    /// Its status tag and colour.
    pub status: String,
    /// ok / bad / accent.
    pub tone: String,
    /// Its goal.
    pub goal: String,
    /// Stack, folder, last check.
    pub facts: Vec<Fact>,
    /// Its app is running (the button says Stop App).
    pub running: bool,
    /// What happened, newest first: "today 14:02 · Checked with npm test → passed".
    pub history: Vec<(String, String)>,
    /// "Delete Expense Tracker?" is up.
    pub asking_delete: bool,
}

/// What the window should do after a click.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Effect {
    /// A short message at the bottom.
    pub toast: Option<String>,
}

/// The tag colour for a status (the words come from the workshop).
#[must_use]
pub fn tone(status: &str) -> &'static str {
    match status {
        "checks pass" => "ok",
        "checks fail" => "bad",
        "" => "",
        _ => "accent",
    }
}

/// What the page does with a refusal: says why, or, when the press may not have been yours, nothing.
fn refused(r: Refusal) -> Effect {
    match r {
        Refusal::Locked => Effect::default(),
        Refusal::Why(t) => Effect { toast: Some(t) },
    }
}

/// The Projects screen's state and logic.
pub struct ProjectsModel {
    shop: Arc<dyn Workshop>,
    open: Option<String>,
    asking_delete: bool,
}

impl ProjectsModel {
    /// A model over the workshop.
    #[must_use]
    pub fn new(shop: Arc<dyn Workshop>) -> Self {
        Self { shop, open: None, asking_delete: false }
    }

    fn project(&self) -> Option<Project> {
        let name = self.open.as_ref()?;
        self.shop.projects().into_iter().find(|p| &p.name == name)
    }

    /// Open a project's page.
    pub fn show(&mut self, name: &str) -> Effect {
        self.open = Some(name.to_string());
        self.asking_delete = false;
        Effect::default()
    }

    /// Back to the list.
    pub fn back(&mut self) -> Effect {
        self.open = None;
        self.asking_delete = false;
        Effect::default()
    }

    /// A button on the project's page: folder, editor, app (start or stop), check, zip.
    pub fn act(&mut self, what: &str) -> Effect {
        let Some(p) = self.project() else { return Effect::default() };
        let said = match what {
            "folder" => self.shop.open(&p.name, Open::Folder),
            "editor" => self.shop.open(&p.name, Open::Editor),
            "app" => self.shop.open(&p.name, if p.running { Open::Stop } else { Open::App }),
            "check" => self.shop.check(&p.name),
            "zip" => self.shop.zip(&p.name),
            _ => return Effect::default(),
        };
        said.map_or_else(refused, |t| Effect { toast: Some(t) })
    }

    /// "Delete Project": the question first.
    pub fn ask_delete(&mut self) -> Effect {
        self.asking_delete = self.open.is_some();
        Effect::default()
    }

    /// "Delete" in the question.
    pub fn delete(&mut self) -> Effect {
        if !self.asking_delete {
            return Effect::default();
        }
        let Some(name) = self.open.clone() else { return Effect::default() };
        match self.shop.delete(&name) {
            Ok(()) => {
                self.asking_delete = false;
                self.open = None;
                Effect { toast: Some(format!("Deleted {name}")) }
            }
            Err(r) => refused(r),
        }
    }

    /// Cancel, Esc or a click outside the question.
    pub fn dismiss(&mut self) -> Effect {
        self.asking_delete = false;
        Effect::default()
    }

    /// What the window shows now.
    #[must_use]
    pub fn view(&self) -> View {
        let rows = self
            .shop
            .projects()
            .into_iter()
            .map(|p| Row {
                tone: tone(&p.status).into(),
                meta: [p.stack.as_str(), p.updated.as_str()]
                    .iter()
                    .filter(|s| !s.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" · "),
                goal: p.goal.lines().next().unwrap_or("").to_string(),
                status: p.status,
                name: p.name,
            })
            .collect();
        let tools = self
            .shop
            .tools()
            .into_iter()
            .map(|t| if t.version.is_empty() { t.name } else { format!("{} {}", t.name, t.version) })
            .collect();
        let Some(p) = self.project() else {
            return View { rows, tools, ..View::default() };
        };
        let mut facts = vec![];
        if !p.stack.is_empty() {
            facts.push(Fact { label: "Stack".into(), value: p.stack.clone(), tone: String::new(), mono: false });
        }
        facts.push(Fact { label: "Folder".into(), value: p.dir.clone(), tone: String::new(), mono: true });
        if let Some(c) = &p.last_check {
            facts.push(Fact {
                label: "Last check".into(),
                value: format!("{} · {} · {}", if c.passed { "Passed" } else { "Failed" }, c.command, c.when),
                tone: if c.passed { "ok" } else { "bad" }.into(),
                mono: false,
            });
        } else {
            facts.push(Fact {
                label: "Last check".into(),
                value: "Not checked yet".into(),
                tone: String::new(),
                mono: false,
            });
        }
        View {
            rows,
            tools,
            open: p.name.clone(),
            tone: tone(&p.status).into(),
            status: p.status.clone(),
            goal: p.goal.clone(),
            facts,
            running: p.running,
            history: p.history.iter().rev().cloned().collect(),
            asking_delete: self.asking_delete,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mock::MockWorkshop;
    use super::*;

    #[test]
    fn the_list_names_each_project_with_its_state() {
        let m = ProjectsModel::new(Arc::new(MockWorkshop::demo()));
        let v = m.view();
        assert_eq!(v.rows.len(), 3);
        assert_eq!((v.rows[0].status.as_str(), v.rows[0].tone.as_str()), ("checks pass", "ok"));
        assert_eq!(v.rows[0].meta, "HTML/CSS/JS site · 2h");
        assert_eq!(v.rows[1].tone, "bad");
        assert_eq!(v.rows[2].tone, "accent");
        assert_eq!(v.tools[0], "Node.js 22.11.0");
        assert_eq!(v.open, "");
    }

    #[test]
    fn a_projects_page_has_its_facts_and_newest_history_first() {
        let mut m = ProjectsModel::new(Arc::new(MockWorkshop::demo()));
        m.show("Expense Tracker");
        let v = m.view();
        assert_eq!(v.open, "Expense Tracker");
        assert_eq!(v.facts.iter().map(|f| f.label.as_str()).collect::<Vec<_>>(), ["Stack", "Folder", "Last check"]);
        assert_eq!(v.facts[2].value, "Passed · npm test · today 14:02");
        assert_eq!(v.facts[2].tone, "ok");
        assert!(v.facts[1].mono);
        assert_eq!(v.history[0].1, "Checked with npm test → passed");
        m.show("Study Timer");
        assert_eq!(m.view().facts.last().map(|f| f.value.as_str()), Some("Not checked yet"));
        m.back();
        assert_eq!(m.view().open, "");
    }

    #[test]
    fn the_app_button_starts_then_stops() {
        let shop = Arc::new(MockWorkshop::demo());
        let mut m = ProjectsModel::new(shop.clone());
        m.show("Expense Tracker");
        assert_eq!(m.act("app").toast.as_deref(), Some("Started Expense Tracker"));
        assert!(m.view().running);
        assert_eq!(m.act("app").toast.as_deref(), Some("Stopped Expense Tracker"));
        assert_eq!(m.act("zip").toast.as_deref(), Some("Expense Tracker.zip is in the Library"));
        assert_eq!(m.act("nonsense"), Effect::default());
        assert_eq!(shop.calls(), vec!["open Expense Tracker App", "open Expense Tracker Stop", "zip Expense Tracker"]);
    }

    #[test]
    fn delete_asks_first_and_returns_to_the_list() {
        let shop = Arc::new(MockWorkshop::demo());
        let mut m = ProjectsModel::new(shop.clone());
        m.show("Price Watcher");
        // without the question, nothing is deleted
        assert_eq!(m.delete(), Effect::default());
        m.ask_delete();
        assert!(m.view().asking_delete);
        m.dismiss();
        assert!(!m.view().asking_delete);
        assert!(shop.calls().is_empty());
        m.ask_delete();
        assert_eq!(m.delete().toast.as_deref(), Some("Deleted Price Watcher"));
        let v = m.view();
        assert_eq!(v.open, "");
        assert_eq!(v.rows.len(), 2);
    }

    #[test]
    fn a_project_that_vanished_shows_the_list() {
        let shop = Arc::new(MockWorkshop::demo());
        let mut m = ProjectsModel::new(shop.clone());
        m.show("Gone");
        assert_eq!(m.view().open, "");
        assert_eq!(m.act("folder"), Effect::default());
    }
}
