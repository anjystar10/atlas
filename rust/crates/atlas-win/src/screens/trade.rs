//! # The Trade screen (Me → Trading)
//!
//! Your trading accounts (Bybit spot, prop firms on ProjectX), their limits, pre-approved LIVE trades and the stop
//! switch, as `desktop/renderer/trade.js` draws them in today's PC app. The screen only shows and collects: every
//! decision is the trading core's (`atlas-trade`, p6), reached through [`desk::TradeDesk`].
//!
//! Layout of this module:
//! - [`desk`]: the trait the screen talks to, and the plain data it exchanges;
//! - [`mock`]: a stand-in core for tests and screenshots until wave 2 plugs in `atlas-trade`;
//! - [`model`]: the screen's logic, testable without a window;
//! - this file: the glue that copies the model's [`model::View`] into `TradeData` (ui/screens/trade.slint) and
//!   sends your clicks back.

#[path = "trade/desk.rs"]
pub mod desk;
#[path = "trade/mock.rs"]
pub mod mock;
#[path = "trade/model.rs"]
pub mod model;

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::services::Event;
use crate::shell::{Ctx, ExtraScene, Screen};
use crate::{AppWindow, Shell, TradeAccount, TradeData, TradeRemote};

use self::model::{Effect, Fields, Hidden, TradeModel};
use crate::screens::bots::guard::Guarded;

/// The screen, for the shell's registry.
#[must_use]
pub fn screen() -> Box<dyn Screen> {
    Box::new(TradeScreen::new(Arc::new(mock::MockDesk::demo())))
}

/// The Trade screen over a trading core.
pub struct TradeScreen {
    // the service itself; the model is only ever given it behind the gate (see `attach`)
    desk: Arc<dyn desk::TradeDesk>,
    model: OnceCell<Rc<RefCell<TradeModel>>>,
}

impl TradeScreen {
    /// A screen over `desk` (wave 2: `atlas-trade`; until then [`mock::MockDesk`]).
    #[must_use]
    pub fn new(desk: Arc<dyn desk::TradeDesk>) -> Self {
        Self { desk, model: OnceCell::new() }
    }
}

/// What the window's fields hold now.
fn fields(d: &TradeData<'_>) -> Fields {
    Fields {
        broker: d.get_f_broker().into(),
        mode: d.get_f_mode().into(),
        name: d.get_f_name().into(),
        base: d.get_f_base().into(),
        remote: d.get_f_remote().into(),
        key: Hidden(d.get_f_key().into()),
        secret: Hidden(d.get_f_secret().into()),
        user: Hidden(d.get_f_user().into()),
        api_key: Hidden(d.get_f_api_key().into()),
        per_order: d.get_f_per_order().into(),
        daily_loss: d.get_f_daily_loss().into(),
        per_day: d.get_f_per_day().into(),
        open: d.get_f_open().into(),
        symbols: d.get_f_symbols().into(),
        start: d.get_f_start().into(),
        end: d.get_f_end().into(),
        derivatives: d.get_f_derivatives(),
        days: d.get_f_days().into(),
    }
}

fn fill(d: &TradeData<'_>, f: &Fields) {
    d.set_f_broker(f.broker.as_str().into());
    d.set_f_mode(f.mode.as_str().into());
    d.set_f_name(f.name.as_str().into());
    d.set_f_base(f.base.as_str().into());
    d.set_f_remote(f.remote.as_str().into());
    d.set_f_per_order(f.per_order.as_str().into());
    d.set_f_daily_loss(f.daily_loss.as_str().into());
    d.set_f_per_day(f.per_day.as_str().into());
    d.set_f_open(f.open.as_str().into());
    d.set_f_symbols(f.symbols.as_str().into());
    d.set_f_start(f.start.as_str().into());
    d.set_f_end(f.end.as_str().into());
    d.set_f_derivatives(f.derivatives);
    d.set_f_days(f.days.as_str().into());
}

/// Copies the model's view into the window.
fn show(ui: &AppWindow, m: &TradeModel) {
    let v = m.view();
    let d = ui.global::<TradeData>();
    d.set_heading(v.heading.into());
    d.set_killed(v.killed);
    d.set_can_stop(v.can_stop);
    let rows: Vec<TradeAccount> = v
        .accounts
        .into_iter()
        .map(|a| TradeAccount {
            id: a.id.into(),
            name: a.name.into(),
            live: a.live,
            broker_line: a.broker_line.into(),
            limits_line: a.limits_line.into(),
            can_preapprove: a.can_preapprove,
        })
        .collect();
    d.set_accounts(ModelRc::new(VecModel::from(rows)));
    d.set_sheet(v.sheet.id().into());
    d.set_title(v.title.into());
    d.set_status(v.status.into());
    d.set_status_tone(v.status_tone.into());
    d.set_editing(v.editing);
    d.set_futures(v.futures);
    d.set_show_derivatives(v.show_derivatives);
    let remotes: Vec<TradeRemote> =
        v.remotes.into_iter().map(|r| TradeRemote { id: r.id.into(), label: r.label.into() }).collect();
    d.set_remotes(ModelRc::new(VecModel::from(remotes)));
    d.set_per_order_label(v.per_order_label.into());
    d.set_standing_note(v.standing_note.into());
    d.set_secondary(v.secondary.into());
    d.set_confirm_ticket(v.confirm.ticket.into());
    d.set_confirm_message(v.confirm.message.into());
    d.set_confirm_detail(v.confirm.detail.into());
    d.set_confirm_yes(v.confirm.yes.into());
}

fn apply(ui: &AppWindow, m: &TradeModel, fx: Effect) {
    let d = ui.global::<TradeData>();
    if let Some(f) = &fx.fill {
        fill(&d, f);
    }
    if fx.clear_secrets {
        // the keys have gone to the core (or the sheet closed): nothing secret stays in the window
        d.set_f_key(SharedString::new());
        d.set_f_secret(SharedString::new());
        d.set_f_user(SharedString::new());
        d.set_f_api_key(SharedString::new());
    }
    show(ui, m);
    if let Some(t) = fx.toast {
        ui.global::<Shell>().invoke_toast(t.into());
    }
}

/// Connects a callback of `TradeData` to a step of the model: read the fields, run the step, show the result.
fn wire(
    ui: &AppWindow,
    model: &Rc<RefCell<TradeModel>>,
    step: impl Fn(&mut TradeModel, &Fields) -> Effect + 'static,
) -> impl Fn() + 'static {
    let weak = ui.as_weak();
    let model = model.clone();
    move || {
        let Some(ui) = weak.upgrade() else { return };
        let f = fields(&ui.global::<TradeData>());
        let fx = step(&mut model.borrow_mut(), &f);
        apply(&ui, &model.borrow(), fx);
    }
}

/// Same as [`wire`], for a callback that names an account.
fn wire_id(
    ui: &AppWindow,
    model: &Rc<RefCell<TradeModel>>,
    step: impl Fn(&mut TradeModel, &str) -> Effect + 'static,
) -> impl Fn(SharedString) + 'static {
    let weak = ui.as_weak();
    let model = model.clone();
    move |id| {
        let Some(ui) = weak.upgrade() else { return };
        let fx = step(&mut model.borrow_mut(), id.as_str());
        apply(&ui, &model.borrow(), fx);
    }
}

impl Screen for TradeScreen {
    fn id(&self) -> &'static str {
        "trade"
    }

    fn attach(&self, ui: &AppWindow, ctx: &Ctx) {
        let d = ui.global::<TradeData>();
        // everything the page does goes through the gate: only your own hand approves (bots/guard.rs)
        let m = self
            .model
            .get_or_init(|| Rc::new(RefCell::new(TradeModel::new(Guarded::new(self.desk.clone(), &ctx.gate)))));
        d.on_connect(wire(ui, m, |m, _| m.connect()));
        d.on_stop(wire(ui, m, |m, _| m.ask_stop()));
        d.on_resume(wire(ui, m, |m, _| m.resume()));
        d.on_check(wire(ui, m, TradeModel::check));
        let (weak, model) = (ui.as_weak(), m.clone());
        d.on_yes(move |ticket| {
            let Some(ui) = weak.upgrade() else { return };
            let f = fields(&ui.global::<TradeData>());
            let fx = model.borrow_mut().yes(&f, ticket.as_str(), Instant::now());
            apply(&ui, &model.borrow(), fx);
        });
        d.on_opened(wire(ui, m, |m, _| m.opened()));
        d.on_no(wire(ui, m, |m, _| m.no()));
        d.on_dismiss(wire(ui, m, |m, _| m.dismiss()));
        d.on_edit(wire_id(ui, m, TradeModel::edit));
        d.on_limits(wire_id(ui, m, TradeModel::limits));
        d.on_preapprove(wire_id(ui, m, TradeModel::preapprove));
    }

    fn refresh(&self, ui: &AppWindow, _ctx: &Ctx, event: &Event) {
        let Some(m) = self.model.get() else { return };
        // a stop from the tray or the phone, an account changed; the page also re-reads whenever it's opened
        if matches!(event, Event::All | Event::Trade) {
            show(ui, &m.borrow());
        }
    }

    fn scenes(&self) -> Vec<ExtraScene> {
        vec![
            ("trade-connect", |ui| {
                let d = ui.global::<TradeData>();
                d.invoke_connect();
            }),
            ("trade-connect-projectx", |ui| {
                let d = ui.global::<TradeData>();
                d.invoke_connect();
                d.set_f_broker("projectx".into());
                d.set_f_user("trader".into());
                d.set_f_api_key("k".into());
                d.invoke_check();
            }),
            ("trade-limits", |ui| {
                let d = ui.global::<TradeData>();
                d.invoke_limits("acct-topstep".into());
            }),
            ("trade-preapprove", |ui| {
                let d = ui.global::<TradeData>();
                d.invoke_preapprove("acct-topstep".into());
            }),
            ("trade-live", |ui| {
                let d = ui.global::<TradeData>();
                d.invoke_edit("acct-demo".into());
                d.set_f_mode("live".into());
                d.invoke_yes("".into());
            }),
            ("trade-stop", |ui| {
                let d = ui.global::<TradeData>();
                d.invoke_stop();
            }),
            ("trade-stopped", |ui| {
                let d = ui.global::<TradeData>();
                d.invoke_stop();
                d.invoke_yes("".into());
            }),
        ]
    }
}
