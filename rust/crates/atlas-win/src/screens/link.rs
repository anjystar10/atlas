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

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use slint::{ComponentHandle, SharedString};

use crate::rows::{arrange, keep};
use crate::services::Event;
use crate::shell::{Ctx, ExtraScene, Screen};
use crate::{AppWindow, LinkData, LinkNote, LinkPeer, Shell};

use self::model::{Effect, LinkModel};

/// The screen, for the shell's registry.
#[must_use]
pub fn screen() -> Box<dyn Screen> {
    Box::new(LinkScreen::new(Arc::new(mock::MockDevices::linked())))
}

/// The Link screen over sync and Device Link.
pub struct LinkScreen {
    // the service itself; the model is only ever given it behind the gate (see `attach`)
    devices: Arc<dyn devices::Devices>,
    model: OnceCell<Rc<RefCell<LinkModel>>>,
}

impl LinkScreen {
    /// A screen over `devices` (wave 2: `atlas-sync`; until then [`mock::MockDevices`]).
    #[must_use]
    pub fn new(devices: Arc<dyn devices::Devices>) -> Self {
        Self { devices, model: OnceCell::new() }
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
    d.set_lines(keep(Some(d.get_lines()), lines));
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
    // the switches in it must not be made anew under a press, nor belong to another device after it (R25-R4)
    d.set_peers(arrange(d.get_peers(), peers, |a, b| a.id == b.id));
    d.set_controlled(v.controlled.into());
    let out: Vec<SharedString> = v.outgoing.into_iter().map(SharedString::from).collect();
    d.set_outgoing(keep(Some(d.get_outgoing()), out));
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

impl Screen for LinkScreen {
    fn id(&self) -> &'static str {
        "link"
    }

    fn attach(&self, ui: &AppWindow, ctx: &Ctx) {
        let d = ui.global::<LinkData>();
        // everything the page does goes through the gate: only your own hand approves (bots/guard.rs)
        let model =
            self.model.get_or_init(|| Rc::new(RefCell::new(LinkModel::new(ctx.gate.wrap(self.devices.clone())))));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_link(move || act(&w, &m, |m, d| m.link(d.get_f_code().as_str())));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_new_link(move || act(&w, &m, |m, _| m.new_link()));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_sync_now(move || act(&w, &m, |m, _| m.sync_now()));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_unlink(move || act(&w, &m, |m, _| m.ask_unlink()));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_rename(move || act(&w, &m, |m, _| m.ask_name()));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_yes(move || act(&w, &m, |m, d| m.yes(d.get_f_name().as_str())));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_dismiss(move || act(&w, &m, |m, _| m.dismiss()));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_share_keys_changed(move |on| act(&w, &m, |m, _| m.share_keys(on)));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_allow(move |id, on| act(&w, &m, |m, _| m.allow(id.as_str(), on)));
        let (w, m) = (ui.as_weak(), model.clone());
        d.on_control(move |id| act(&w, &m, |m, _| m.control(id.as_str())));
    }

    fn refresh(&self, ui: &AppWindow, _ctx: &Ctx, event: &Event) {
        let Some(m) = self.model.get() else { return };
        // the shell's own Link event (a sync, the phone coming online) and the first refresh
        if matches!(event, Event::All | Event::Link) {
            show(ui, &m.borrow());
        }
    }

    fn scenes(&self) -> Vec<ExtraScene> {
        vec![
            ("classic-link", |_| {}),
            ("link-name", |ui| {
                let d = ui.global::<LinkData>();
                d.invoke_rename();
            }),
            ("link-unlink", |ui| {
                let d = ui.global::<LinkData>();
                d.invoke_unlink();
            }),
            ("link-unlinked", |ui| {
                let d = ui.global::<LinkData>();
                d.invoke_unlink();
                d.invoke_yes();
            }),
        ]
    }
}
