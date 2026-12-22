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

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::services::Event;
use crate::shell::{Ctx, Screen};
use crate::{AppWindow, ProjectFact, ProjectRow, ProjectStep, ProjectsData, Shell};

use self::model::{Effect, ProjectsModel};

/// The screen, for the shell's registry.
#[must_use]
pub fn screen() -> Box<dyn Screen> {
    Box::new(ProjectsScreen::new(Arc::new(mock::MockWorkshop::demo())))
}

/// The Projects screen over the project workshop.
pub struct ProjectsScreen {
    model: Rc<RefCell<ProjectsModel>>,
}

impl ProjectsScreen {
    /// A screen over `shop` (wave 2: the PC's projects module; until then [`mock::MockWorkshop`]).
    #[must_use]
    pub fn new(shop: Arc<dyn workshop::Workshop>) -> Self {
        Self { model: Rc::new(RefCell::new(ProjectsModel::new(shop))) }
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

/// Screenshot hook: `ATLAS_SCENE=projects:<state>` puts this screen in one of its states at start, so the pictures in
/// docs/rewrite/ui-b/ can be taken from the real app (docs/rewrite/ui-b/shots.sh) until the shell's suite can ask
/// screens for their scenes (Requests from R8). Without the variable it does nothing,
/// and release builds don't contain it (it clicks buttons, which only you may do).
#[cfg(debug_assertions)]
fn scene(ui: &AppWindow) {
    let Ok(s) = std::env::var("ATLAS_SCENE") else { return };
    let Some(state) = s.strip_prefix("projects:") else { return };
    let d = ui.global::<ProjectsData>();
    match state {
        "open" => d.invoke_show("Expense Tracker".into()),
        "delete" => {
            d.invoke_show("Price Watcher".into());
            d.invoke_ask_delete();
        }
        _ => {}
    }
}

impl Screen for ProjectsScreen {
    fn id(&self) -> &'static str {
        "projects"
    }

    fn attach(&self, ui: &AppWindow, _ctx: &Ctx) {
        let d = ui.global::<ProjectsData>();
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_show(move |name| act(&w, &m, |m| m.show(name.as_str())));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_back(move || act(&w, &m, ProjectsModel::back));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_act(move |what| act(&w, &m, |m| m.act(what.as_str())));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_ask_delete(move || act(&w, &m, ProjectsModel::ask_delete));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_delete(move || act(&w, &m, ProjectsModel::delete));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_dismiss(move || act(&w, &m, ProjectsModel::dismiss));
        #[cfg(debug_assertions)]
        scene(ui);
    }

    fn refresh(&self, ui: &AppWindow, _ctx: &Ctx, event: &Event) {
        // a bot working on a project changes it as a job step (Event::Jobs); the first refresh fills the page
        if matches!(event, Event::All | Event::Projects | Event::Jobs) {
            show(ui, &self.model.borrow());
        }
    }
}

#[cfg(test)]
mod tests {
    /// The screens that carry the screenshot hook, with their source (debug only: the release test below searches its
    /// own binary, which mustn't hold this text).
    #[cfg(debug_assertions)]
    const HOOKED: [(&str, &str); 5] = [
        ("bots", include_str!("bots.rs")),
        ("email", include_str!("email.rs")),
        ("link", include_str!("link.rs")),
        ("projects", include_str!("projects.rs")),
        ("trade", include_str!("trade.rs")),
    ];

    /// The screenshot hook clicks buttons, so it may exist only in debug builds. Every debug `cargo test` (CI) checks
    /// that both the hook and its call are compiled out of release.
    #[cfg(debug_assertions)]
    #[test]
    fn the_screenshot_hook_is_debug_only_in_every_screen() {
        for (name, src) in HOOKED {
            let gated = src.matches("#[cfg(debug_assertions)]\nfn scene(ui: &AppWindow) {").count();
            assert_eq!(gated, 1, "{name}.rs: the hook is behind cfg(debug_assertions)");
            let all = src.lines().filter(|l| l.trim_start().starts_with("fn scene(")).count();
            assert_eq!(all, 1, "{name}.rs: there is no other");
        }
    }

    /// The same, proven on machine code: a build without debug assertions reads its own binary, which holds every
    /// screen, and must not find the variable's name. (The name is put together here so this test doesn't plant it.) Run it with
    /// `cargo test --release`, or without a second profile:
    /// `cargo test -p atlas-win --lib --config 'profile.dev.package.atlas-win.debug-assertions=false'`.
    #[cfg(not(debug_assertions))]
    #[test]
    fn a_release_build_does_not_contain_the_screenshot_hook() -> Result<(), Box<dyn std::error::Error>> {
        let needle: Vec<u8> = ["ATLAS", "SCENE"].join("_").into_bytes();
        let exe = std::fs::read(std::env::current_exe()?)?;
        assert!(!exe.windows(needle.len()).any(|w| w == needle));
        Ok(())
    }

    /// An approval, a sheet's yes and the switches that give something away can't be pressed through the
    /// accessibility tree's "invoke" (REVIEW.md R8-R2): only a person's click or key does.
    #[test]
    fn consent_controls_have_no_accessible_invoke() {
        let kit = include_str!("../../ui/screens/bots/kit.slint");
        for part in ["export component TapBtn inherits Btn {", "export component TapSettingRow inherits"] {
            let at = kit.find(part).unwrap_or_else(|| panic!("{part} is gone"));
            let body = kit[at..].split("\n}\n").next().unwrap_or("");
            assert!(body.contains("accessible-action-default => { }"), "{part}");
        }
        assert!(kit.contains("if root.primary != \"\": TapBtn {"), "a sheet's yes");
        let bots = include_str!("../../ui/screens/bots.slint");
        assert!(bots.contains("TapBtn {\n            text: \"Allow Once\";"));
        assert!(bots.contains("for w in root.wider: TapBtn {"));
        assert!(!include_str!("../../ui/screens/link.slint").contains(" SettingRow {"));
    }
}
