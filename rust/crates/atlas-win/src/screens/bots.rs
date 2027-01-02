//! # The Bots page
//!
//! Your team, built like Grok Bot's as today's PC app has it (desktop/renderer/crewui.js): the list of
//! conversations, each bot's own conversation with its approval cards and questions inline, its Details, New Bot,
//! New Group and a mission's work page. [`crew`] is what the page asks of the bots runtime (wave 2: `atlas-agents`),
//! [`mock`] its stand-in, [`model`] the page's logic (tested without a window); this file copies the model's view
//! into `BotsData` (ui/screens/bots.slint) and sends your clicks back.

#[path = "bots/crew.rs"]
pub mod crew;
#[path = "bots/guard.rs"]
pub mod guard;
#[path = "bots/mock.rs"]
pub mod mock;
#[path = "bots/model.rs"]
pub mod model;

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use slint::{ComponentHandle, Model, SharedString};

use crate::rows::{Rows, arrange, keep};
use crate::services::Event;
use crate::shell::{Ctx, ExtraScene, Screen};
use crate::{
    AppWindow, BotsData, CrewAccess, CrewAction, CrewChoice, CrewItem, CrewMission, CrewMsg, CrewRow, CrewStep,
    CrewTemplate, CrewTrigger, Shell,
};

use self::model::{BotsModel, Effect, Input, Msg, Row, plain, trigger_kinds};

/// The screen, for the shell's registry.
#[must_use]
pub fn screen() -> Box<dyn Screen> {
    let crew = mock::MockCrew::demo();
    // one more, that waits for an answer in words: for his own try of it (docs/rewrite/win-next.md)
    crew.planner_asks();
    Box::new(BotsScreen::new(Arc::new(crew)))
}

/// The Bots page over the bots runtime.
pub struct BotsScreen {
    // the service itself; the model is only ever given it behind the gate (see `attach`)
    crew: Arc<dyn crew::Crew>,
    model: OnceCell<Rc<RefCell<BotsModel>>>,
    // bumped to ask the conversation to show its newest message
    latest: Rc<Cell<i32>>,
    lists: Rc<Lists>,
}

/// The page's lists that change while bots work. They stay the same objects for the life of the window and change row by
/// row: a list made anew takes its buttons away from under a press, Deny as well as Allow (REVIEW.md R8-R7).
#[derive(Default)]
struct Lists {
    bots: RefCell<Rows<Row, CrewRow>>,
    groups: RefCell<Rows<Row, CrewRow>>,
    messages: RefCell<Rows<Msg, CrewMsg>>,
}

impl Lists {
    fn connect(&self, d: &BotsData<'_>) {
        d.set_bots(self.bots.borrow().model());
        d.set_groups(self.groups.borrow().model());
        d.set_c_messages(self.messages.borrow().model());
    }
}

impl BotsScreen {
    /// A page over `crew` (wave 2: `atlas-agents`; until then [`mock::MockCrew`]).
    #[must_use]
    pub fn new(crew: Arc<dyn crew::Crew>) -> Self {
        Self { crew, model: OnceCell::new(), latest: Rc::new(Cell::new(0)), lists: Rc::default() }
    }
}

fn strings(v: Vec<String>) -> Vec<SharedString> {
    v.into_iter().map(SharedString::from).collect()
}

fn choices(v: Vec<crew::Choice>) -> Vec<CrewChoice> {
    v.into_iter().map(|c| CrewChoice { id: c.id.into(), label: c.label.into(), on: c.on }).collect()
}

fn access(v: Vec<crew::Access>) -> Vec<CrewAccess> {
    v.into_iter().map(|a| CrewAccess { cap: a.cap.into(), label: a.label.into(), level: a.level.into() }).collect()
}

fn missions(v: Vec<crew::MissionRow>) -> Vec<CrewMission> {
    v.into_iter()
        .map(|m| CrewMission {
            id: m.id.into(),
            who: m.who.into(),
            goal: m.goal.into(),
            line: m.line.into(),
            tone: m.tone.into(),
            dot: m.dot.into(),
            ago: m.ago.into(),
            depth: i32::try_from(m.depth).unwrap_or(0),
        })
        .collect()
}

fn row(r: &Row, shown: Option<&CrewRow>) -> CrewRow {
    CrewRow {
        id: r.id.as_str().into(),
        group: r.group,
        name: r.name.as_str().into(),
        icon: r.icon.as_str().into(),
        orb: r.orb,
        dot: r.dot.as_str().into(),
        about: r.about.as_str().into(),
        status: r.status.as_str().into(),
        tone: r.tone.as_str().into(),
        last: r.last.as_str().into(),
        ago: r.ago.as_str().into(),
        badge: r.badge.as_str().into(),
        badge_warn: r.badge_warn,
        icons: keep(shown.map(|s| s.icons.clone()), strings(r.icons.clone())),
    }
}

fn message(x: &Msg, shown: Option<&CrewMsg>) -> CrewMsg {
    CrewMsg {
        you: x.you,
        note: x.note,
        name: x.name.as_str().into(),
        icon: x.icon.as_str().into(),
        orb: x.orb,
        label: x.label.as_str().into(),
        ago: x.ago.as_str().into(),
        text: plain(&x.text).into(),
        asks: x.asks,
        awaiting: x.awaiting,
        approval: x.approval,
        approval_id: x.approval_id.as_str().into(),
        open: x.open,
        answered: x.answered.as_str().into(),
        wider: keep(shown.map(|s| s.wider.clone()), choices(x.wider.clone())),
        see_work: x.see_work,
        mission: x.mission.as_str().into(),
    }
}

/// The same message, whatever has become of it since (answered, a minute older). Messages have no id of their own; two
/// that say the same are told apart by their order.
fn same_message(a: &Msg, b: &Msg) -> bool {
    (a.you, &a.name, &a.mission, &a.approval_id, &a.text) == (b.you, &b.name, &b.mission, &b.approval_id, &b.text)
}

/// Copies the model's view into the window.
fn show(ui: &AppWindow, m: &BotsModel, lists: &Lists) {
    let v = m.view();
    let d = ui.global::<BotsData>();
    d.set_place(v.place.as_str().into());
    d.set_sheet(v.sheet.id().into());
    d.set_status(v.status.as_str().into());
    d.set_breathing(v.breathing);
    lists.bots.borrow_mut().set(v.bots, |a, b| a.id == b.id, row);
    lists.groups.borrow_mut().set(v.groups, |a, b| a.id == b.id, row);

    let conv = v.conversation;
    d.set_c_direct(conv.direct);
    d.set_c_title(conv.title.into());
    d.set_c_icon(conv.icon.into());
    d.set_c_orb(conv.orb);
    d.set_c_dot(conv.dot.into());
    d.set_c_line(conv.line.into());
    d.set_c_tone(conv.tone.into());
    d.set_c_icons(keep(Some(d.get_c_icons()), strings(conv.icons)));
    d.set_c_busy(conv.busy);
    lists.messages.borrow_mut().set(conv.messages, same_message, message);
    d.set_c_question(conv.question.into());
    d.set_c_asked(conv.asked.into());
    d.set_c_empty(conv.empty.into());
    d.set_c_mentions(keep(Some(d.get_c_mentions()), strings(conv.mentions)));
    d.set_c_placeholder(conv.placeholder.into());
    d.set_c_show_fresh(conv.show_fresh);
    d.set_c_gone(conv.gone.into());

    let det = v.details.unwrap_or_default();
    d.set_i_id(det.bot.id.as_str().into());
    d.set_i_name(det.bot.name.as_str().into());
    d.set_i_icon(det.bot.icon.into());
    d.set_i_orb(det.bot.chief);
    d.set_i_dot(det.bot.status.dot.into());
    d.set_i_role(det.bot.role.into());
    d.set_i_status(det.bot.status.label.into());
    d.set_i_tone(det.bot.status.tone.into());
    d.set_i_builtin(det.bot.built_in);
    let (live_id, live_goal) = det.live.unwrap_or_default();
    d.set_i_live_id(live_id.into());
    d.set_i_live_goal(live_goal.into());
    d.set_i_triggers(arrange(
        d.get_i_triggers(),
        det.triggers
            .into_iter()
            .map(|t| CrewTrigger {
                id: t.id.into(),
                summary: t.summary.into(),
                then: format!("{}{}", t.then, t.more).into(),
                problem: t.problem.into(),
                enabled: t.enabled,
            })
            .collect(),
        |a, b| a.id == b.id,
    ));
    d.set_i_awake(det.awake.into());
    d.set_i_skills(keep(
        Some(d.get_i_skills()),
        det.skills.into_iter().map(|(t, n)| CrewItem { title: t.into(), note: n.into() }).collect(),
    ));
    d.set_i_usage(det.usage.line.into());
    d.set_i_usage_pct(det.usage.pct);
    d.set_i_usage_ok(det.usage.ok);
    d.set_i_presets(arrange(d.get_i_presets(), choices(det.presets), |a, b| a.id == b.id));
    d.set_i_notes(keep(Some(d.get_i_notes()), strings(det.notes)));
    d.set_i_missions(arrange(d.get_i_missions(), missions(det.missions), |a, b| a.id == b.id));
    d.set_i_actions(keep(
        Some(d.get_i_actions()),
        det.actions.into_iter().map(|(a, w, dry)| CrewAction { ago: a.into(), what: w.into(), dry }).collect(),
    ));
    d.set_i_instructions(det.instructions.into());
    d.set_i_access(arrange(d.get_i_access(), access(det.access), |a, b| a.cap == b.cap));
    d.set_i_homes(arrange(d.get_i_homes(), choices(det.homes), |a, b| a.id == b.id));
    d.set_i_paused(det.paused);

    d.set_n_editing(if v.editing.is_empty() { SharedString::new() } else { v.draft.name.as_str().into() });
    d.set_n_templates(arrange(
        d.get_n_templates(),
        v.templates
            .into_iter()
            .map(|(t, on)| CrewTemplate {
                id: t.id.into(),
                icon: t.icon.into(),
                name: t.name.into(),
                role: t.role.into(),
                on,
            })
            .collect(),
        |a, b| a.id == b.id,
    ));
    d.set_n_asks(keep(Some(d.get_n_asks()), strings(v.draft.asks.clone())));
    d.set_n_setup(keep(Some(d.get_n_setup()), strings(v.draft.setup.clone())));
    d.set_n_presets(arrange(d.get_n_presets(), choices(v.presets), |a, b| a.id == b.id));
    d.set_n_homes(arrange(d.get_n_homes(), choices(v.homes), |a, b| a.id == b.id));
    d.set_n_access(arrange(d.get_n_access(), access(v.draft.access), |a, b| a.cap == b.cap));
    d.set_members(arrange(d.get_members(), choices(v.members), |a, b| a.id == b.id));

    let mi = v.mission.unwrap_or_default();
    d.set_m_id(mi.id.into());
    d.set_m_agent(!mi.parent.is_empty());
    d.set_m_goal(mi.goal.into());
    d.set_m_details(mi.details.into());
    d.set_m_now(mi.now.into());
    d.set_m_tone(mi.tone.into());
    d.set_m_stats(mi.stats.into());
    let (what, ap) = mi.approval.unwrap_or_default();
    d.set_m_approval(what.into());
    d.set_m_approval_id(ap.id.into());
    d.set_m_approval_open(ap.open);
    d.set_m_approval_answered(if ap.answered.is_empty() { "Answered.".into() } else { ap.answered.into() });
    d.set_m_wider(arrange(
        d.get_m_wider(),
        choices(ap.wider.into_iter().map(|(id, label)| crew::Choice { id, label, on: false }).collect()),
        |a, b| a.id == b.id,
    ));
    d.set_m_question(mi.question.into());
    d.set_m_question_id(mi.question_id.into());
    d.set_m_review(mi.review.into());
    d.set_m_review_id(mi.review_id.into());
    d.set_m_can_pause(mi.can_pause && !mi.done);
    d.set_m_paused(mi.paused && !mi.done);
    d.set_m_done(mi.done);
    d.set_m_dry(mi.dry_run);
    let (chk, tone, notes) = mi.checker.unwrap_or_default();
    d.set_m_checker(chk.into());
    d.set_m_checker_tone(tone.into());
    d.set_m_checker_notes(keep(Some(d.get_m_checker_notes()), strings(notes)));
    d.set_m_agents(arrange(d.get_m_agents(), missions(mi.agents), |a, b| a.id == b.id));
    let made = match mi.made.len() {
        0 => String::new(),
        many if many > 8 => format!("{} and {} more", mi.made[..8].join(", "), many - 8),
        _ => mi.made.join(", "),
    };
    d.set_m_made(made.into());
    d.set_m_report(plain(&mi.report).into());
    d.set_m_plan(keep(
        Some(d.get_m_plan()),
        mi.plan.into_iter().map(|(t, done)| CrewStep { text: t.into(), done }).collect(),
    ));
    d.set_m_steps(keep(Some(d.get_m_steps()), strings(mi.steps)));
    d.set_m_earlier(if mi.earlier > 0 {
        format!("and {} earlier steps", mi.earlier).into()
    } else {
        SharedString::new()
    });
    d.set_m_cost(mi.cost.into());

    d.set_about(v.about.into());
    d.set_t_kinds(arrange(d.get_t_kinds(), choices(trigger_kinds(&v.trigger_kind)), |a, b| a.id == b.id));
    d.set_t_kind(v.trigger_kind.into());
    d.set_t_fields(keep(Some(d.get_t_fields()), strings(v.trigger_fields)));
    d.set_t_source(v.trigger_source.into());
}

/// What the window's fields hold now.
fn input(d: &BotsData<'_>) -> Input {
    Input {
        composer: d.get_composer().into(),
        fresh: d.get_fresh(),
        answer: d.get_f_answer().into(),
        icon: d.get_f_icon().into(),
        name: d.get_f_name().into(),
        role: d.get_f_role().into(),
        instructions: d.get_f_instructions().into(),
        title: d.get_f_title().into(),
        fields: [d.get_t_f1(), d.get_t_f2(), d.get_t_f3(), d.get_t_f4()].into_iter().map(String::from).collect(),
        goal: d.get_t_goal().into(),
    }
}

fn apply(ui: &AppWindow, m: &BotsModel, fx: Effect, latest: &Cell<i32>, lists: &Lists) {
    let d = ui.global::<BotsData>();
    if let Some(t) = fx.composer {
        d.set_composer(t.into());
        d.set_fresh(false);
    }
    if let Some((icon, name, role, instructions)) = fx.form {
        d.set_f_icon(icon.into());
        d.set_f_name(name.into());
        d.set_f_role(role.into());
        d.set_f_instructions(instructions.into());
    }
    if let Some(t) = fx.title {
        d.set_f_title(t.into());
    }
    if fx.clear {
        d.set_t_f1(SharedString::new());
        d.set_t_f2(SharedString::new());
        d.set_t_f3(SharedString::new());
        d.set_t_f4(SharedString::new());
        d.set_t_goal(SharedString::new());
        d.set_f_answer(SharedString::new());
    }
    show(ui, m, lists);
    if fx.to_latest {
        latest.set(latest.get().wrapping_add(1));
        d.set_c_latest(latest.get());
    }
    if let Some(t) = fx.toast {
        ui.global::<Shell>().invoke_toast(t.into());
    }
}

/// The things every callback needs: the window, the model, the "show the newest" counter.
#[derive(Clone)]
struct Wire {
    ui: slint::Weak<AppWindow>,
    model: Rc<RefCell<BotsModel>>,
    latest: Rc<Cell<i32>>,
    lists: Rc<Lists>,
}

impl Wire {
    /// Reads the fields, runs a step of the model, shows the result.
    fn run(&self, step: impl FnOnce(&mut BotsModel, &Input) -> Effect) {
        let Some(ui) = self.ui.upgrade() else { return };
        let inp = input(&ui.global::<BotsData>());
        let fx = step(&mut self.model.borrow_mut(), &inp);
        apply(&ui, &self.model.borrow(), fx, &self.latest, &self.lists);
    }
}

impl Screen for BotsScreen {
    fn id(&self) -> &'static str {
        "bots"
    }

    fn attach(&self, ui: &AppWindow, ctx: &Ctx) {
        let d = ui.global::<BotsData>();
        // everything the page does goes through the gate: only your own hand approves (bots/guard.rs)
        let m = self.model.get_or_init(|| Rc::new(RefCell::new(BotsModel::new(ctx.gate.wrap(self.crew.clone())))));
        self.lists.connect(&d);
        let w = Wire { ui: ui.as_weak(), model: m.clone(), latest: self.latest.clone(), lists: self.lists.clone() };
        macro_rules! on {
            ($set:ident, [$($a:ident),*], $step:expr) => {{
                let w = w.clone();
                d.$set(move |$($a),*| w.run($step));
            }};
        }
        on!(on_open_row, [id, group], move |m, i| m.open_row(id.as_str(), group, i));
        on!(on_back, [], BotsModel::back);
        on!(on_new_bot, [], |m, i| m.new_bot(None, i));
        on!(on_new_group, [], BotsModel::new_group);
        on!(on_info_here, [], BotsModel::info_here);
        on!(on_work_here, [], BotsModel::work_here);
        on!(on_stop_here, [], |m, _| m.stop_here());
        on!(on_sum_up, [], |m, _| m.sum_up());
        on!(on_group_settings, [], |m, _| m.group_settings());
        on!(on_send, [question], move |m, i| m.send(question.as_str(), i));
        on!(on_mention, [name], move |m, i| m.mention(name.as_str(), i));
        // approvals: only from your click on an open card (the model checks it's open)
        on!(on_approve, [mission, id, allow, scope], move |m, _| {
            m.approve(mission.as_str(), id.as_str(), allow, scope.as_str())
        });
        on!(on_open_mission, [id], move |m, i| m.open_mission(id.as_str(), i));
        on!(on_pick, [id], move |m, _| m.pick(id.as_str()));
        on!(on_start_group, [], BotsModel::start_group);
        on!(on_template, [id], move |m, _| m.template(id.as_str()));
        on!(on_draft_choice, [what, id, level], move |m, _| m.draft_choice(what.as_str(), id.as_str(), level.as_str()));
        on!(on_save_bot, [], BotsModel::save_bot);
        on!(on_info_key, [key, arg], move |m, i| m.info_key(key.as_str(), arg.as_str(), i));
        on!(on_set_access, [cap, level], move |m, _| m.set_access(cap.as_str(), level.as_str()));
        on!(on_trigger_choice, [what, id], move |m, _| m.trigger_choice(what.as_str(), id.as_str()));
        on!(on_answer, [question], move |m, i| m.answer(question.as_str(), i));
        // the words of the card, not what the box holds by now
        on!(on_say, [field, question, words], move |m, i| {
            let words = String::from(words.as_str());
            if field == "answer" {
                m.answer(question.as_str(), &Input { answer: words, ..i.clone() })
            } else {
                m.send(question.as_str(), &Input { composer: words, ..i.clone() })
            }
        });
        on!(on_carry_on, [step], move |m, _| m.carry_on(step.as_str()));
        // every letter: only noted, nothing is drawn again
        let typing = m.clone();
        d.on_composing(move |text| typing.borrow_mut().typing(text.as_str()));
        let typing = m.clone();
        d.on_answering(move |text| typing.borrow_mut().typing(text.as_str()));
        on!(on_mission_key, [key], move |m, i| m.mission_key(key.as_str(), i));
        on!(on_ask_delete_group, [], |m, _| m.ask_delete_group());
        on!(on_yes, [], BotsModel::yes);
        on!(on_dismiss, [], |m, _| m.dismiss());
    }

    fn refresh(&self, ui: &AppWindow, _ctx: &Ctx, event: &Event) {
        let Some(m) = self.model.get() else { return };
        // a bot's step, an approval needed, a mission done: re-read (conversations ride on the same event until
        // the runtime has its own, docs/rewrite/ui-b.md Requests)
        if matches!(event, Event::All | Event::Jobs) {
            let d = ui.global::<BotsData>();
            let before = d.get_c_messages().row_count();
            show(ui, &m.borrow(), &self.lists);
            // a new message in the open conversation brings it into view
            if d.get_c_messages().row_count() > before {
                self.latest.set(self.latest.get().wrapping_add(1));
                d.set_c_latest(self.latest.get());
            }
        }
    }

    fn scenes(&self) -> Vec<ExtraScene> {
        vec![
            ("bots-thread", |ui| {
                let d = ui.global::<BotsData>();
                d.invoke_open_row("research".into(), false);
            }),
            ("bots-approval", |ui| {
                let d = ui.global::<BotsData>();
                d.invoke_open_row("inbox".into(), false);
            }),
            ("bots-group", |ui| {
                let d = ui.global::<BotsData>();
                d.invoke_open_row("t-launch".into(), true);
            }),
            ("bots-info", |ui| {
                let d = ui.global::<BotsData>();
                d.invoke_open_row("research".into(), false);
                d.invoke_info_here();
            }),
            ("bots-newbot", |ui| {
                let d = ui.global::<BotsData>();
                d.invoke_new_bot();
            }),
            ("bots-newbot-trader", |ui| {
                let d = ui.global::<BotsData>();
                d.invoke_new_bot();
                d.invoke_template("trader".into());
            }),
            ("bots-newgroup", |ui| {
                let d = ui.global::<BotsData>();
                d.invoke_new_group();
            }),
            ("bots-mission", |ui| {
                let d = ui.global::<BotsData>();
                d.invoke_open_mission("m-research".into());
            }),
            ("bots-trigger", |ui| {
                let d = ui.global::<BotsData>();
                d.invoke_open_row("research".into(), false);
                d.invoke_info_here();
                d.invoke_info_key("add-trigger".into(), "".into());
            }),
        ]
    }
}
