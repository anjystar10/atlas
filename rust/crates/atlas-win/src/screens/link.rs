//! # The Link screen (Me → Your Devices)
//!
//! The sync link with your phone and control across devices, as today's PC app shows them (app.js "Your Devices"
//! and linkui.js). [`devices`] is the service the screen talks to, [`mock`] its stand-in, [`model`] the screen's
//! logic (tested without a window); this file copies the model's view into `LinkData` (ui/screens/link.slint) and
//! sends your clicks back.

#[path = "link/devices.rs"]
pub mod devices;
#[path = "link/mock.rs"]
pub mod mock;
#[path = "link/model.rs"]
pub mod model;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::services::Event;
use crate::shell::{Ctx, Screen};
use crate::{AppWindow, LinkData, LinkNote, LinkPeer, Shell};

use self::model::{Effect, LinkModel};

/// The screen, for the shell's registry.
#[must_use]
pub fn screen() -> Box<dyn Screen> {
    Box::new(LinkScreen::new(Arc::new(mock::MockDevices::linked())))
}

/// The Link screen over sync and Device Link.
pub struct LinkScreen {
    model: Rc<RefCell<LinkModel>>,
}

impl LinkScreen {
    /// A screen over `devices` (wave 2: `atlas-sync`; until then [`mock::MockDevices`]).
    #[must_use]
    pub fn new(devices: Arc<dyn devices::Devices>) -> Self {
        Self { model: Rc::new(RefCell::new(LinkModel::new(devices))) }
    }
}

fn show(ui: &AppWindow, m: &LinkModel) {
    let v = m.view();
    let d = ui.global::<LinkData>();
    d.set_linked(v.linked);
    d.set_code(v.code.0.into());
    d.set_code_note(v.code_note.into());
    d.set_headline(v.headline.text.into());
    d.set_headline_warn(v.headline.warn);
    let lines: Vec<LinkNote> = v.lines.into_iter().map(|n| LinkNote { text: n.text.into(), warn: n.warn }).collect();
    d.set_lines(ModelRc::new(VecModel::from(lines)));
    d.set_share_keys(v.share_keys);
    let peers: Vec<LinkPeer> = v
        .peers
        .into_iter()
        .map(|p| LinkPeer {
            id: p.id.into(),
            name: p.name.into(),
            seen: p.seen.into(),
            online: p.online,
            kind: p.kind.into(),
            phone: p.phone,
            allow_title: p.allow_title.into(),
            may_control: p.may_control,
        })
        .collect();
    d.set_peers(ModelRc::new(VecModel::from(peers)));
    d.set_controlled(v.controlled.into());
    let out: Vec<SharedString> = v.outgoing.into_iter().map(SharedString::from).collect();
    d.set_outgoing(ModelRc::new(VecModel::from(out)));
    d.set_pc_name(v.pc_name.into());
    d.set_relay_error(v.relay_error.into());
    d.set_sheet(v.sheet.id().into());
}

fn apply(ui: &AppWindow, m: &LinkModel, fx: Effect) {
    let d = ui.global::<LinkData>();
    if fx.clear_code {
        d.set_f_code(SharedString::new());
    }
    if let Some(n) = fx.fill_name {
        d.set_f_name(n.into());
    }
    show(ui, m);
    if let Some(t) = fx.toast {
        ui.global::<Shell>().invoke_toast(t.into());
    }
}

/// Runs a step of the model for a callback and shows the result.
fn act(
    ui: &slint::Weak<AppWindow>,
    model: &Rc<RefCell<LinkModel>>,
    step: impl FnOnce(&mut LinkModel, &LinkData<'_>) -> Effect,
) {
    let Some(ui) = ui.upgrade() else { return };
    let fx = step(&mut model.borrow_mut(), &ui.global::<LinkData>());
    apply(&ui, &model.borrow(), fx);
}

/// Screenshot hook: `ATLAS_SCENE=link:<state>` puts this screen in one of its states at start, so the pictures in
/// docs/rewrite/ui-b/ can be taken from the real app (docs/rewrite/ui-b/shots.sh) until the shell's suite can ask
/// screens for their scenes (Requests from R8). Without the variable it does nothing,
/// and release builds don't contain it (it clicks buttons, which only you may do).
#[cfg(debug_assertions)]
fn scene(ui: &AppWindow) {
    let Ok(s) = std::env::var("ATLAS_SCENE") else { return };
    let Some(state) = s.strip_prefix("link:") else { return };
    let d = ui.global::<LinkData>();
    match state {
        "name" => d.invoke_rename(),
        "unlink" => d.invoke_unlink(),
        "unlinked" => {
            d.invoke_unlink();
            d.invoke_yes();
        }
        _ => {}
    }
}

impl Screen for LinkScreen {
    fn id(&self) -> &'static str {
        "link"
    }

    fn attach(&self, ui: &AppWindow, _ctx: &Ctx) {
        let d = ui.global::<LinkData>();
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_link(move || act(&w, &m, |m, d| m.link(d.get_f_code().as_str())));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_new_link(move || act(&w, &m, |m, _| m.new_link()));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_sync_now(move || act(&w, &m, |m, _| m.sync_now()));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_unlink(move || act(&w, &m, |m, _| m.ask_unlink()));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_rename(move || act(&w, &m, |m, _| m.ask_name()));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_yes(move || act(&w, &m, |m, d| m.yes(d.get_f_name().as_str())));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_dismiss(move || act(&w, &m, |m, _| m.dismiss()));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_share_keys_changed(move |on| act(&w, &m, |m, _| m.share_keys(on)));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_allow(move |id, on| act(&w, &m, |m, _| m.allow(id.as_str(), on)));
        let (w, m) = (ui.as_weak(), self.model.clone());
        d.on_control(move |id| act(&w, &m, |m, _| m.control(id.as_str())));
        #[cfg(debug_assertions)]
        scene(ui);
    }

    fn refresh(&self, ui: &AppWindow, _ctx: &Ctx, event: &Event) {
        // the shell's own Link event (a sync, the phone coming online) and the first refresh
        if matches!(event, Event::All | Event::Link) {
            show(ui, &self.model.borrow());
        }
    }
}
