//! # Home
//!
//! The Rust half of `ui/screens/home.slint`. What comes first, and in what words, is the shared rules' answer
//! ([`atlas_rules::home`], [`atlas_rules::mind`]); this file hands them what the services say and shows what they give
//! back. Approvals go through the gated service like everywhere else, naming the request the line showed.

use std::cell::RefCell;

use atlas_rules::home::{self, Item, Stand};
use atlas_rules::mind::{self, Cluster};
use slint::{Color, ComponentHandle};

use crate::rows::{Rows, keep};
use crate::services::{Event, Job, Services};
use crate::shell::{Ctx, Screen};
use crate::{AppWindow, HomeData, HomePart, HomeRow};

/// The Home screen, for the shell to attach.
#[must_use]
pub fn screen() -> Box<dyn Screen> {
    Box::new(HomeScreen::default())
}

/// A line, and the whole of what it is about.
#[derive(Clone, PartialEq)]
struct Line {
    item: Item,
    whole: String,
}

#[derive(Default)]
struct HomeScreen {
    // one list for the life of the window: Allow and Deny are in it (src/rows.rs)
    rows: RefCell<Rows<Line, HomeRow>>,
}

/// How a job stands, for Home.
fn stand(j: &Job) -> Stand {
    match j.state.as_str() {
        "awaiting_approval" if j.approval => Stand::Approval { what: j.asks.clone(), token: j.request.clone() },
        "awaiting_answer" => Stand::Question(j.question.clone()),
        "needs_review" => Stand::Check,
        "completed" => Stand::Done,
        _ => Stand::Other,
    }
}

/// Home's lines at `now` (milliseconds).
fn lines(s: &Services, now: f64) -> Vec<Line> {
    let jobs = s.bots.jobs();
    let for_rules: Vec<home::Job> = jobs
        .iter()
        .map(|j| home::Job {
            id: j.id.clone(),
            helper: j.helper,
            who: j.who.clone(),
            goal: j.goal.clone(),
            stand: stand(j),
            updated_at: j.updated_at,
        })
        .collect();
    let upcoming = s.log.upcoming();
    let tasks: Vec<home::Task> = upcoming
        .iter()
        .map(|u| home::Task { id: u.id.clone(), title: u.title.clone(), start_at: u.start_at })
        .collect();
    let when = |at: f64| upcoming.iter().find(|u| u.start_at == Some(at)).map(|u| u.when.clone()).unwrap_or_default();
    home::items(&for_rules, &tasks, now, home::MAX, when)
        .into_iter()
        .map(|item| {
            let whole = jobs.iter().find(|j| j.id == item.id).map(|j| j.asks.clone()).unwrap_or_default();
            Line { item, whole }
        })
        .collect()
}

fn show(l: &Line, _: Option<&HomeRow>) -> HomeRow {
    HomeRow {
        id: l.item.id.as_str().into(),
        kind: l.item.kind.as_str().into(),
        title: l.item.title.as_str().into(),
        note: l.item.note.as_str().into(),
        whole: l.whole.as_str().into(),
        cut: l.item.cut,
        request: l.item.token.as_str().into(),
    }
}

/// What Atlas is made of, from the services.
fn source(s: &Services) -> mind::Source {
    mind::Source {
        memories: s.log.entries().into_iter().filter(|e| e.tag == "memory").map(|e| e.title).rev().collect(),
        tasks: s
            .log
            .upcoming()
            .into_iter()
            .map(|u| mind::Task { title: u.title, open: true, start_at: u.start_at, when: u.when })
            .collect(),
        bots: s.bots.bots().into_iter().map(|b| mind::Bot { id: b.id, name: b.name }).collect(),
        jobs: s
            .bots
            .jobs()
            .into_iter()
            .map(|j| mind::Job { bot: j.bot, helper: j.helper, waiting: j.waiting, running: j.state == "running" })
            .collect(),
        // the shell's trade service names one account, or none
        accounts: Some(s.trade.account())
            .filter(|a| !a.is_empty())
            .map(|name| mind::Account { name, mode: s.trade.mode() })
            .into_iter()
            .collect(),
        devices: std::iter::once(mind::Device { name: "This PC".into(), online: true })
            .chain(s.link.devices().into_iter().map(|d| mind::Device { name: d.name, online: d.online }))
            .collect(),
        apps: s.mail.inboxes().into_iter().map(|i| format!("Email · {}", i.address)).collect(),
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0..1 to 0..255, and a place on screen
fn part(c: &Cluster) -> HomePart {
    let (sin, cos) = c.part.angle.to_radians().sin_cos();
    let [r, g, b] = c.part.color.map(|x| (x * 255.0).round() as u8);
    HomePart {
        name: c.part.name.into(),
        count: i32::try_from(c.items.len()).unwrap_or(i32::MAX),
        page: c.part.tab.into(),
        x: cos as f32,
        // up is positive in the Mind, down on screen
        y: -sin as f32,
        ink: Color::from_rgb_u8(r, g, b),
        needs: c.needs,
        busy: c.busy,
    }
}

fn greeting(hour: i8) -> &'static str {
    match hour {
        ..5 => "Still up",
        5..12 => "Good morning",
        12..18 => "Good afternoon",
        _ => "Good evening",
    }
}

impl Screen for HomeScreen {
    fn id(&self) -> &'static str {
        "home"
    }

    fn attach(&self, ui: &AppWindow, ctx: &Ctx) {
        let d = ui.global::<HomeData>();
        d.set_rows(self.rows.borrow().model());
        let voice = ctx.services.voice.clone();
        d.on_listen(move || voice.listen());
        // only your own press gets here (the shell's yes button, and the gate in the service)
        let bots = ctx.services.bots.clone();
        d.on_approve(move |job, request, allow| bots.approve(&job, &request, allow));
    }

    #[allow(clippy::cast_precision_loss)] // milliseconds since 1970
    fn refresh(&self, ui: &AppWindow, ctx: &Ctx, event: &Event) {
        if !matches!(event, Event::All | Event::Jobs | Event::Log | Event::Trade | Event::Mail | Event::Link) {
            return;
        }
        let (d, s) = (ui.global::<HomeData>(), &ctx.services);
        let now = jiff::ZonedDateTime::now();
        d.set_greeting(greeting(now.hour()).into());
        let lines = lines(s, now.timestamp().as_millisecond() as f64);
        d.set_count(home::count_line(lines.len()).into());
        // the same line: the same thing about the same job. A new request of that job is a new line
        let same =
            |a: &Line, b: &Line| (a.item.kind, &a.item.id, &a.item.token) == (b.item.kind, &b.item.id, &b.item.token);
        self.rows.borrow_mut().set(lines, same, show);
        let parts = mind::parts_from(&source(s)).iter().map(part).collect();
        d.set_parts(keep(Some(d.get_parts()), parts));
        let note = if s.chat.brain().is_none() {
            "To think, Atlas needs an AI key (Gemini's is free) or a local model: Me → Brain."
        } else {
            ""
        };
        d.set_note(note.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::{MockAtlas, Scenario};
    use crate::services::Hub;

    #[test]
    fn what_waits_for_you_comes_first_and_names_its_request() {
        let s = MockAtlas::new(Scenario::Busy, Hub::new()).services();
        let now = s.log.upcoming()[0].start_at.unwrap_or(0.0) - 1000.0;
        let l = lines(&s, now);
        assert_eq!(l[0].item.kind, home::Kind::Approval);
        assert_eq!(l[0].item.note, "Inbox Bot is waiting for your OK");
        assert_eq!(l[0].item.token, s.bots.jobs()[0].request);
        assert!(l[0].whole.starts_with("Send the reply to Ada"));
        assert_eq!(l[1].item.kind, home::Kind::Due);
        assert!(!l[1].item.note.is_empty());
    }

    #[test]
    fn the_parts_show_only_what_is_there() {
        let count = |sc| {
            let s = MockAtlas::new(sc, Hub::new()).services();
            mind::parts_from(&source(&s)).iter().map(|c| c.items.len()).collect::<Vec<_>>()
        };
        let (fresh, busy) = (count(Scenario::Fresh), count(Scenario::Busy));
        assert_eq!((fresh[0], fresh[1]), (0, 0), "nothing remembered, nothing coming up");
        assert_eq!((busy[0], busy[1]), (1, 2));
        assert!(fresh[2] > 0, "Atlas's own team is always there");
    }

    #[test]
    fn greetings_follow_the_clock() {
        assert_eq!(
            [0, 5, 12, 18, 23].map(greeting),
            ["Still up", "Good morning", "Good afternoon", "Good evening", "Good evening"]
        );
    }
}
