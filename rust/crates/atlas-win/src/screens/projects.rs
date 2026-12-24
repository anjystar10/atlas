//! # The Projects screen (Bots → Projects)
//!
//! The software Atlas builds for you in Documents › Atlas Projects: the list, each project's page (goal, stack,
//! folder, last check, what happened) and its handles (open the folder, VS Code, start or stop the app, check, zip
//! to the Library, delete). [`workshop`] is the service the screen talks to, [`mock`] its stand-in, [`model`] the
//! screen's logic (tested without a window); this file copies the model's view into `ProjectsData`
//! (ui/screens/projects.slint) and sends your clicks back.

#[path = "projects/mock.rs"]
pub mod mock;
#[path = "projects/model.rs"]
pub mod model;
#[path = "projects/workshop.rs"]
pub mod workshop;

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::services::Event;
use crate::shell::{Ctx, ExtraScene, Screen};
use crate::{AppWindow, ProjectFact, ProjectRow, ProjectStep, ProjectsData, Shell};

use self::model::{Effect, ProjectsModel};

/// The screen, for the shell's registry.
#[must_use]
pub fn screen() -> Box<dyn Screen> {
    Box::new(ProjectsScreen::new(Arc::new(mock::MockWorkshop::demo())))
}

/// The Projects screen over the project workshop.
pub struct ProjectsScreen {
    // the service itself; the model is only ever given it behind the gate (see `attach`)
    shop: Arc<dyn workshop::Workshop>,
    model: OnceCell<Rc<RefCell<ProjectsModel>>>,
}

impl ProjectsScreen {
    /// A screen over `shop` (wave 2: the PC's projects module; until then [`mock::MockWorkshop`]).
    #[must_use]
    pub fn new(shop: Arc<dyn workshop::Workshop>) -> Self {
        Self { shop, model: OnceCell::new() }
    }
}

fn show(ui: &AppWindow, m: &ProjectsModel) {
    let v = m.view();
    let d = ui.global::<ProjectsData>();
    let rows: Vec<ProjectRow> = v
        .rows
        .into_iter()
        .map(|r| ProjectRow {
            name: r.name.into(),
            status: r.status.into(),
            tone: r.tone.into(),
            meta: r.meta.into(),
            goal: r.goal.into(),
        })
        .collect();
    d.set_rows(ModelRc::new(VecModel::from(rows)));
    let tools: Vec<SharedString> = v.tools.into_iter().map(SharedString::from).collect();
    d.set_tools(ModelRc::new(VecModel::from(tools)));
    d.set_open(v.open.into());
    d.set_status(v.status.into());
    d.set_tone(v.tone.into());
    d.set_goal(v.goal.into());
    let facts: Vec<ProjectFact> = v
        .facts
        .into_iter()
        .map(|f| ProjectFact { label: f.label.into(), value: f.value.into(), tone: f.tone.into(), mono: f.mono })
        .collect();
    d.set_facts(ModelRc::new(VecModel::from(facts)));
    d.set_running(v.running);
    let steps: Vec<ProjectStep> =
        v.history.into_iter().map(|(when, what)| ProjectStep { when: when.into(), what: what.into() }).collect();
    d.set_history(ModelRc::new(VecModel::from(steps)));
    d.set_asking_delete(v.asking_delete);
}

fn apply(ui: &AppWindow, m: &ProjectsModel, fx: Effect) {
    show(ui, m);
    if let Some(t) = fx.toast {
        ui.global::<Shell>().invoke_toast(t.into());
    }
}

fn act(
    ui: &slint::Weak<AppWindow>,
    model: &Rc<RefCell<ProjectsModel>>,
    step: impl FnOnce(&mut ProjectsModel) -> Effect,
) {
    let Some(ui) = ui.upgrade() else { return };
    let fx = step(&mut model.borrow_mut());
    apply(&ui, &model.borrow(), fx);
}

impl Screen for ProjectsScreen {
    fn id(&self) -> &'static str {
        "projects"
    }

    fn attach(&self, ui: &AppWindow, ctx: &Ctx) {
        let d = ui.global::<ProjectsData>();
        // everything the page does goes through the gate: only your own hand approves (bots/guard.rs)
        let model =
            self.model.get_or_init(|| Rc::new(RefCell::new(ProjectsModel::new(ctx.gate.wrap(self.shop.clone())))));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_show(move |name| act(&w, &m, |m| m.show(name.as_str())));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_back(move || act(&w, &m, ProjectsModel::back));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_act(move |what| act(&w, &m, |m| m.act(what.as_str())));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_ask_delete(move || act(&w, &m, ProjectsModel::ask_delete));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_delete(move || act(&w, &m, ProjectsModel::delete));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_dismiss(move || act(&w, &m, ProjectsModel::dismiss));
    }

    fn refresh(&self, ui: &AppWindow, _ctx: &Ctx, event: &Event) {
        let Some(m) = self.model.get() else { return };
        // a bot working on a project changes it as a job step (Event::Jobs); the first refresh fills the page
        if matches!(event, Event::All | Event::Projects | Event::Jobs) {
            show(ui, &m.borrow());
        }
    }

    fn scenes(&self) -> Vec<ExtraScene> {
        vec![
            ("classic-projects", |_| {}),
            ("projects-open", |ui| {
                let d = ui.global::<ProjectsData>();
                d.invoke_show("Expense Tracker".into());
            }),
            ("projects-delete", |ui| {
                let d = ui.global::<ProjectsData>();
                d.invoke_show("Price Watcher".into());
                d.invoke_ask_delete();
            }),
        ]
    }
}

#[cfg(test)]
mod tests {
    /// A file as the repository has it: Windows checks it out with `\r\n` line ends.
    fn unix(s: &str) -> String {
        s.replace("\r\n", "\n")
    }

    /// No screen takes orders from the environment. (Screens B once had a screenshot variable that clicked buttons;
    /// `Screen::scenes` replaced it, and it must not come back in any build.)
    #[test]
    fn no_screen_reads_the_environment() {
        for (name, src) in [
            ("bots", include_str!("bots.rs")),
            ("email", include_str!("email.rs")),
            ("link", include_str!("link.rs")),
            ("projects", include_str!("projects.rs")),
            ("trade", include_str!("trade.rs")),
        ] {
            let code = src.split("#[cfg(test)]").next().unwrap_or_default();
            assert!(!code.contains("env::"), "{name}.rs");
        }
    }

    /// An approval, a sheet's yes and the switches that give something away can't be pressed through the
    /// accessibility tree's "invoke" (REVIEW.md R8-R2): only a person's click or key does.
    #[test]
    fn consent_controls_have_no_accessible_invoke() {
        let kit = unix(include_str!("../../ui/screens/bots/kit.slint"));
        let sheets = unix(include_str!("../../ui/shell/kit.slint"));
        let shell = unix(include_str!("../../ui/shell/widgets.slint"));
        let hud = unix(include_str!("../../ui/shell/hud.slint"));
        for (file, part) in [
            (&shell, "export component YesBtn inherits Btn {"),
            (&hud, "component HudYes inherits HudBtn {"),
            (&kit, "export component TapSettingRow inherits"),
        ] {
            let at = file.find(part).unwrap_or_else(|| panic!("{part} is gone"));
            let body = file[at..].split("\n}\n").next().unwrap_or("");
            assert!(body.contains("accessible-action-default => { }"), "{part}");
        }
        // a sheet's yes is that button unless the sheet says it isn't a yes, and only the chat, Log and Me sheets may
        assert!(sheets.contains("if root.primary != \"\" && (root.danger || root.guarded): YesBtn {"), "a sheet's yes");
        assert!(sheets.contains("in property <bool> guarded: true;"), "guarded unless told otherwise");
        for page in ["bots", "trade", "link", "projects", "email"] {
            let path = format!("{}/ui/screens/{page}.slint", env!("CARGO_MANIFEST_DIR"));
            let text = std::fs::read_to_string(path).unwrap_or_default();
            assert!(!text.is_empty() && !text.contains("guarded:"), "{page}: its sheets all ask for a yes");
        }
        let bots = unix(include_str!("../../ui/screens/bots.slint"));
        assert!(bots.contains("YesBtn {\n            text: \"Allow Once\";"));
        assert!(bots.contains("for w in root.wider: YesBtn {"));
        assert!(!include_str!("../../ui/screens/link.slint").contains(" SettingRow {"));
    }
}
