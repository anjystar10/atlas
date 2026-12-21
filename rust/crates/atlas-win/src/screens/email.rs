//! # The Email screen (Me → Email)
//!
//! Connect one inbox with an app password, see that it works, or remove it, as `desktop/renderer/mailui.js` does
//! today. [`mail`] is the service the screen talks to, [`mock`] its stand-in, [`model`] the screen's logic (tested
//! without a window); this file copies the model's view into `EmailData` (ui/screens/email.slint) and sends your
//! clicks back.

#[path = "email/mail.rs"]
pub mod mail;
#[path = "email/mock.rs"]
pub mod mock;
#[path = "email/model.rs"]
pub mod model;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use slint::{ComponentHandle, SharedString};

use crate::services::Event;
use crate::shell::{Ctx, Screen};
use crate::{AppWindow, EmailData, Shell};

use self::mail::Password;
use self::model::{Effect, EmailModel, Fields};

/// The screen, for the shell's registry.
#[must_use]
pub fn screen() -> Box<dyn Screen> {
    Box::new(EmailScreen::new(Arc::new(mock::MockMail::connected())))
}

/// The Email screen over a mail service.
pub struct EmailScreen {
    model: Rc<RefCell<EmailModel>>,
}

impl EmailScreen {
    /// A screen over `mail` (wave 2: the PC's mail module; until then [`mock::MockMail`]).
    #[must_use]
    pub fn new(mail: Arc<dyn mail::Mail>) -> Self {
        Self { model: Rc::new(RefCell::new(EmailModel::new(mail, cfg!(windows)))) }
    }
}

fn fields(d: &EmailData<'_>) -> Fields {
    Fields {
        email: d.get_f_email().into(),
        password: Password(d.get_f_password().into()),
        name: d.get_f_name().into(),
        imap_host: d.get_f_imap_host().into(),
        imap_port: d.get_f_imap_port().into(),
        smtp_host: d.get_f_smtp_host().into(),
        smtp_port: d.get_f_smtp_port().into(),
        user: d.get_f_user().into(),
    }
}

fn show(ui: &AppWindow, m: &EmailModel) {
    let v = m.view();
    let d = ui.global::<EmailData>();
    d.set_connected(v.connected);
    d.set_heading(v.heading.into());
    d.set_about(v.about.into());
    d.set_can_check(v.can_check);
    d.set_sheet(v.sheet.id().into());
    d.set_status(v.status.into());
}

fn apply(ui: &AppWindow, m: &EmailModel, fx: Effect) {
    let d = ui.global::<EmailData>();
    if let Some(f) = fx.fill {
        d.set_f_email(f.email.into());
        d.set_f_name(f.name.into());
        d.set_f_imap_host(f.imap_host.into());
        d.set_f_imap_port(f.imap_port.into());
        d.set_f_smtp_host(f.smtp_host.into());
        d.set_f_smtp_port(f.smtp_port.into());
        d.set_f_user(f.user.into());
    }
    if fx.clear_password {
        d.set_f_password(SharedString::new());
    }
    show(ui, m);
    if let Some(t) = fx.toast {
        ui.global::<Shell>().invoke_toast(t.into());
    }
}

fn wire(
    ui: &AppWindow,
    model: &Rc<RefCell<EmailModel>>,
    step: impl Fn(&mut EmailModel, &Fields) -> Effect + 'static,
) -> impl Fn() + 'static {
    let weak = ui.as_weak();
    let model = model.clone();
    move || {
        let Some(ui) = weak.upgrade() else { return };
        let f = fields(&ui.global::<EmailData>());
        let fx = step(&mut model.borrow_mut(), &f);
        apply(&ui, &model.borrow(), fx);
    }
}

/// Screenshot hook: `ATLAS_SCENE=email:<state>` puts this screen in one of its states at start, so the pictures in
/// docs/rewrite/ui-b/ can be taken from the real app (docs/rewrite/ui-b/shots.sh) until the shell's suite can ask
/// screens for their scenes (Requests from R8). Without the variable it does nothing,
/// and release builds don't contain it (it clicks buttons, which only you may do).
#[cfg(debug_assertions)]
fn scene(ui: &AppWindow) {
    let Ok(s) = std::env::var("ATLAS_SCENE") else { return };
    let Some(state) = s.strip_prefix("email:") else { return };
    let d = ui.global::<EmailData>();
    match state {
        "connect" => d.invoke_connect(),
        "remove" => d.invoke_remove(),
        _ => {}
    }
}

impl Screen for EmailScreen {
    fn id(&self) -> &'static str {
        "email"
    }

    fn attach(&self, ui: &AppWindow, _ctx: &Ctx) {
        let d = ui.global::<EmailData>();
        let m = &self.model;
        d.on_connect(wire(ui, m, |m, _| m.connect()));
        d.on_check(wire(ui, m, |m, _| m.check_again()));
        d.on_remove(wire(ui, m, |m, _| m.ask_remove()));
        d.on_yes(wire(ui, m, EmailModel::yes));
        d.on_dismiss(wire(ui, m, |m, _| m.dismiss()));
        #[cfg(debug_assertions)]
        scene(ui);
    }

    fn refresh(&self, ui: &AppWindow, _ctx: &Ctx, event: &Event) {
        // no mail event yet (Requests from R8): the card re-reads on the first refresh and after every click
        if matches!(event, Event::All) {
            show(ui, &self.model.borrow());
        }
    }
}
