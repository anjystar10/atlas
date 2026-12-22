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

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use slint::{ComponentHandle, SharedString};

use crate::services::Event;
use crate::shell::{Ctx, ExtraScene, Screen};
use crate::{AppWindow, EmailData, Shell};

use self::mail::Password;
use self::model::{Effect, EmailModel, Fields};
use crate::screens::bots::guard::Guarded;

/// The screen, for the shell's registry.
#[must_use]
pub fn screen() -> Box<dyn Screen> {
    Box::new(EmailScreen::new(Arc::new(mock::MockMail::connected())))
}

/// The Email screen over a mail service.
pub struct EmailScreen {
    // the service itself; the model is only ever given it behind the gate (see `attach`)
    mail: Arc<dyn mail::Mail>,
    model: OnceCell<Rc<RefCell<EmailModel>>>,
}

impl EmailScreen {
    /// A screen over `mail` (wave 2: the PC's mail module; until then [`mock::MockMail`]).
    #[must_use]
    pub fn new(mail: Arc<dyn mail::Mail>) -> Self {
        Self { mail, model: OnceCell::new() }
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

impl Screen for EmailScreen {
    fn id(&self) -> &'static str {
        "email"
    }

    fn attach(&self, ui: &AppWindow, ctx: &Ctx) {
        let d = ui.global::<EmailData>();
        // everything the page does goes through the gate: only your own hand approves (bots/guard.rs)
        let m = self.model.get_or_init(|| {
            Rc::new(RefCell::new(EmailModel::new(Guarded::new(self.mail.clone(), &ctx.gate), cfg!(windows))))
        });
        d.on_connect(wire(ui, m, |m, _| m.connect()));
        d.on_check(wire(ui, m, |m, _| m.check_again()));
        d.on_remove(wire(ui, m, |m, _| m.ask_remove()));
        d.on_yes(wire(ui, m, EmailModel::yes));
        d.on_dismiss(wire(ui, m, |m, _| m.dismiss()));
    }

    fn refresh(&self, ui: &AppWindow, _ctx: &Ctx, event: &Event) {
        let Some(m) = self.model.get() else { return };
        if matches!(event, Event::All | Event::Mail) {
            show(ui, &m.borrow());
        }
    }

    fn scenes(&self) -> Vec<ExtraScene> {
        vec![
            ("classic-email", |_| {}),
            ("email-connect", |ui| {
                let d = ui.global::<EmailData>();
                d.invoke_connect();
            }),
            ("email-remove", |ui| {
                let d = ui.global::<EmailData>();
                d.invoke_remove();
            }),
        ]
    }
}
