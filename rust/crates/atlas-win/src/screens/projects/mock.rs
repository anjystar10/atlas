//! # A stand-in project workshop
//!
//! Three projects in the states a manifest can be in (checks pass, checks fail, just started) and the tools a
//! typical PC has. It runs nothing and touches no folder.

use std::sync::Mutex;

use crate::screens::bots::guard::Refusal;

use super::workshop::{LastCheck, Open, Project, Tool, Workshop};

/// The stand-in.
#[derive(Default)]
pub struct MockWorkshop {
    s: Mutex<(Vec<Project>, Vec<String>)>,
}

impl MockWorkshop {
    /// Three projects.
    #[must_use]
    pub fn demo() -> Self {
        let p = |name: &str, goal: &str, stack: &str, status: &str, updated: &str| Project {
            name: name.into(),
            goal: goal.into(),
            stack: stack.into(),
            status: status.into(),
            updated: updated.into(),
            dir: format!("C:\\Users\\you\\Documents\\Atlas Projects\\{name}"),
            ..Project::default()
        };
        let mut a = p(
            "Expense Tracker",
            "A small web app to log what I spend each day, with a monthly total and a chart by category. Works offline.",
            "HTML/CSS/JS site",
            "checks pass",
            "2h",
        );
        a.last_check = Some(LastCheck { when: "today 14:02".into(), command: "npm test".into(), passed: true });
        a.history = vec![
            ("Mon 09:12".into(), "Started the project".into()),
            ("Mon 09:40".into(), "Wrote index.html, app.js, style.css".into()),
            ("today 13:55".into(), "Ran npm install".into()),
            ("today 14:02".into(), "Checked with npm test → passed".into()),
        ];
        let mut b = p(
            "Price Watcher",
            "Watch three shop pages and tell me when the price drops below what I set.",
            "Python + requests",
            "checks fail",
            "yesterday",
        );
        b.last_check = Some(LastCheck { when: "yesterday 18:30".into(), command: "pytest".into(), passed: false });
        b.history = vec![
            ("Sun 17:02".into(), "Started the project".into()),
            ("yesterday 18:30".into(), "Checked with pytest → failed".into()),
        ];
        let c = p("Study Timer", "A Pomodoro timer for the terminal.", "Node.js CLI", "started", "12 Dec");
        Self { s: Mutex::new((vec![a, b, c], vec![])) }
    }

    /// What the screen asked for, in words.
    #[must_use]
    pub fn calls(&self) -> Vec<String> {
        self.s.lock().map(|s| s.1.clone()).unwrap_or_default()
    }
}

impl Workshop for MockWorkshop {
    fn projects(&self) -> Vec<Project> {
        self.s.lock().map(|s| s.0.clone()).unwrap_or_default()
    }

    fn tools(&self) -> Vec<Tool> {
        [("Node.js", "22.11.0"), ("Python", "3.13.1"), ("Git", "2.47.1"), ("VS Code", "1.96.2")]
            .into_iter()
            .map(|(n, v)| Tool { name: n.into(), version: v.into() })
            .collect()
    }

    fn open(&self, project: &str, how: Open) -> Result<String, Refusal> {
        let Ok(mut s) = self.s.lock() else { return Err("Something went wrong.".into()) };
        s.1.push(format!("open {project} {how:?}"));
        let Some(p) = s.0.iter_mut().find(|p| p.name == project) else { return Err("That project is gone.".into()) };
        Ok(match how {
            Open::Folder => format!("Opened {}'s folder", p.name),
            Open::Editor => format!("Opened {} in VS Code", p.name),
            Open::App => {
                p.running = true;
                format!("Started {}", p.name)
            }
            Open::Stop => {
                p.running = false;
                format!("Stopped {}", p.name)
            }
        })
    }

    fn check(&self, project: &str) -> Result<String, Refusal> {
        if let Ok(mut s) = self.s.lock() {
            s.1.push(format!("check {project}"));
        }
        Ok(format!("Checking {project}…"))
    }

    fn zip(&self, project: &str) -> Result<String, Refusal> {
        let Ok(mut s) = self.s.lock() else { return Err("Something went wrong.".into()) };
        s.1.push(format!("zip {project}"));
        Ok(format!("{project}.zip is in the Library"))
    }

    fn delete(&self, project: &str) -> Result<(), Refusal> {
        let Ok(mut s) = self.s.lock() else { return Err("Something went wrong.".into()) };
        s.1.push(format!("delete {project}"));
        s.0.retain(|p| p.name != project);
        Ok(())
    }
}
