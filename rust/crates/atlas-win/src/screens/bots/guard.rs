//! # Screens B behind the gate: only your own hand approves
//!
//! Atlas can move the mouse and type, so a bot could try to press Atlas's own Allow. The shell's gate
//! ([`crate::gate`]) knows when a press may be a bot's. The five services of screens B (the team, trading, devices,
//! projects, mail) are their own, so what the gate does with each of their methods is decided here, with the shell's
//! [`guarded!`] (it explains `reads`, `asks`, `narrows` and `stops`). Each screen wraps its service once, in `attach`.
//!
//! A refused call answers "locked". The gate has shown its notice by then, so the screen itself says nothing and
//! keeps the sheet and what you typed.

use std::sync::Arc;

use crate::guarded;
use crate::screens::email::mail::{Inbox, Mail, Setup};
use crate::screens::link::devices::{Devices, LinkCode, LinkState};
use crate::screens::projects::workshop::{Open, Project, Tool, Workshop};
use crate::screens::trade::desk::{
    AccountForm, Asked, CheckResult, Desk, Keys, LimitsForm, Outcome, Standing, StandingForm, TradeDesk,
};

use super::crew::{Choice, Crew, Details, Draft, Entry, Group, Mission, Template, Thread, TriggerDraft};

/// Why a call that needs your own hand didn't happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The press may have been Atlas's own (the gate is closed). The gate has said so; the screen changes nothing.
    Locked,
    /// Refused, and why, in words.
    Why(String),
}

impl From<&str> for Refusal {
    fn from(s: &str) -> Self {
        Self::Why(s.into())
    }
}

guarded! {
    impl Crew for Arc {
        // (an answer to a waiting question is a yes; any other message is only words, but yours)
        yes if (!question.is_empty()) else asks for (question) fn post(&self, thread: &str, text: &str, fresh: bool, question: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        yes for (question) fn answer(&self, mission: &str, question: &str, text: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        asks fn sum_up(&self, thread: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        asks fn new_group(&self, title: &str, bots: &[String]) -> Result<String, Refusal> => Err(Refusal::Locked);
        asks fn edit_group(&self, thread: &str, title: &str, bots: &[String]) -> Result<(), Refusal> => Err(Refusal::Locked);
        asks fn delete_group(&self, thread: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        asks fn add_trigger(&self, bot: &str, t: &TriggerDraft) -> Result<String, Refusal> => Err(Refusal::Locked);
        yes for (bot) fn give_more(&self, bot: &str) -> Result<String, Refusal> => Err(Refusal::Locked);
        asks fn set_budget(&self, bot: &str, preset: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        yes if (level == "write") else asks for (&format!("{bot}/{cap}")) fn set_access(&self, bot: &str, cap: &str, level: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        asks fn set_home(&self, bot: &str, home: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        asks fn duplicate(&self, bot: &str) -> Result<String, Refusal> => Err(Refusal::Locked);
        asks fn delete_bot(&self, bot: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        asks fn save_bot(&self, editing: &str, d: &Draft) -> Result<String, Refusal> => Err(Refusal::Locked);
        yes for (mission) fn resume(&self, mission: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        yes for (step) fn carry_on(&self, mission: &str, step: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        asks fn remove(&self, mission: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        reads fn roster(&self) -> Vec<Entry>;
        reads fn groups(&self) -> Vec<Group>;
        reads fn direct(&self, bot: &str) -> Option<String>;
        reads fn thread(&self, id: &str) -> Option<Thread>;
        narrows fn seen(&self, thread: &str);
        reads fn details(&self, bot: &str) -> Option<Details>;
        // gate: Crew::remove_trigger only takes away a way for a bot to start by itself
        narrows fn remove_trigger(&self, bot: &str, trigger: &str);
        reads fn templates(&self) -> Vec<Template>;
        reads fn draft(&self, template: &str, editing: &str) -> Draft;
        reads fn choices(&self, budget: &str, home: &str) -> (Vec<Choice>, Vec<Choice>);
        reads fn mission(&self, id: &str) -> Option<Mission>;
        narrows fn pause(&self, mission: &str);
        stops fn stop(&self, mission: &str);
        yes if (allow) for (approval) fn approve(&self, mission: &str, approval: &str, allow: bool, scope: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        yes if (on) for (&format!("{bot}/{trigger}")) fn set_trigger(&self, bot: &str, trigger: &str, on: bool) -> Result<(), Refusal> => Err(Refusal::Locked);
        yes if (!paused) for (bot) fn set_paused(&self, bot: &str, paused: bool) -> Result<(), Refusal> => Err(Refusal::Locked);
    }
}

guarded! {
    impl TradeDesk for Arc {
        // it sends the keys you typed, or the saved ones, to the address in the form
        asks fn check(&self, form: &AccountForm, keys: Option<Keys>) -> CheckResult => CheckResult::Locked;
        asks fn save(&self, form: &AccountForm, keys: Option<Keys>) -> Outcome => Outcome::Locked;
        asks fn set_limits(&self, account: &str, form: &LimitsForm) -> Outcome => Outcome::Locked;
        // only a question comes back, never "done": `Asked` can't say it
        yes for ("trading-on") fn resume(&self) -> Asked => Asked::Locked;
        reads fn desk(&self) -> Desk;
        reads fn standing(&self, account: &str) -> Option<Standing>;
        stops fn stop_all(&self, reason: &str) -> Outcome;
        // turning pre-approval off always works
        yes if (form.is_some()) for (account) fn set_standing(&self, account: &str, form: Option<&StandingForm>) -> Outcome => Outcome::Locked;
        yes if (yes) for (ticket) fn confirm(&self, ticket: &str, yes: bool) -> Outcome => Outcome::Locked;
    }
}

guarded! {
    impl Devices for Arc {
        asks fn link(&self, code: &LinkCode) -> Result<(), Refusal> => Err(Refusal::Locked);
        asks fn new_link(&self) -> Result<(), Refusal> => Err(Refusal::Locked);
        asks fn unlink(&self) -> Result<(), Refusal> => Err(Refusal::Locked);
        asks fn control_phone(&self, device: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        asks fn set_pc_name(&self, name: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        reads fn state(&self) -> LinkState;
        narrows fn sync_now(&self) -> String;
        yes if (on) for ("share-keys") fn set_share_keys(&self, on: bool) -> Result<(), Refusal> => Err(Refusal::Locked);
        // taking control back always works
        yes if (on) for (device) fn allow_control(&self, device: &str, on: bool) -> Result<(), Refusal> => Err(Refusal::Locked);
    }
}

guarded! {
    impl Workshop for Arc {
        // a project's check and its app run its code
        asks fn check(&self, project: &str) -> Result<String, Refusal> => Err(Refusal::Locked);
        asks fn zip(&self, project: &str) -> Result<String, Refusal> => Err(Refusal::Locked);
        asks fn delete(&self, project: &str) -> Result<(), Refusal> => Err(Refusal::Locked);
        reads fn projects(&self) -> Vec<Project>;
        reads fn tools(&self) -> Vec<Tool>;
        asks if (how != Open::Stop) fn open(&self, project: &str, how: Open) -> Result<String, Refusal> => Err(Refusal::Locked);
    }
}

guarded! {
    impl Mail for Arc {
        asks fn setup(&self, s: &Setup) -> Result<String, Refusal> => Err(Refusal::Locked);
        asks fn forget(&self) -> Result<(), Refusal> => Err(Refusal::Locked);
        reads fn inbox(&self) -> Option<Inbox>;
        narrows fn check(&self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::Gate;
    use crate::screens::bots::mock::MockCrew;
    use crate::screens::email::mock::MockMail;
    use crate::screens::link::mock::MockDevices;
    use crate::screens::projects::mock::MockWorkshop;
    use crate::screens::trade::mock::MockDesk;

    struct World {
        crew: Arc<MockCrew>,
        desk: Arc<MockDesk>,
        dev: Arc<MockDevices>,
        shop: Arc<MockWorkshop>,
        mail: Arc<MockMail>,
        gate: Gate,
    }

    /// The five services behind a gate that is shut, or open.
    fn world(shut: bool) -> World {
        World {
            crew: Arc::new(MockCrew::demo()),
            desk: Arc::new(MockDesk::demo()),
            dev: Arc::new(MockDevices::linked()),
            shop: Arc::new(MockWorkshop::demo()),
            mail: Arc::new(MockMail::connected()),
            gate: Gate::fixed(shut),
        }
    }

    impl World {
        fn crew(&self) -> Arc<dyn Crew> {
            self.gate.wrap(self.crew.clone() as Arc<dyn Crew>)
        }
        fn desk(&self) -> Arc<dyn TradeDesk> {
            self.gate.wrap(self.desk.clone() as Arc<dyn TradeDesk>)
        }
        fn dev(&self) -> Arc<dyn Devices> {
            self.gate.wrap(self.dev.clone() as Arc<dyn Devices>)
        }
        fn shop(&self) -> Arc<dyn Workshop> {
            self.gate.wrap(self.shop.clone() as Arc<dyn Workshop>)
        }
        fn mail(&self) -> Arc<dyn Mail> {
            self.gate.wrap(self.mail.clone() as Arc<dyn Mail>)
        }
        /// Everything the five services hold and were asked, to compare before and after.
        fn all(&self) -> String {
            format!(
                "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                self.crew.roster(),
                self.crew.groups(),
                self.crew.details("research"),
                self.crew.details("developer"),
                self.crew.mission("m-mail"),
                self.desk.desk(),
                self.dev.state(),
                self.shop.projects(),
                self.mail.inbox(),
                (self.crew.calls(), self.desk.calls(), self.dev.calls()),
                (self.shop.calls(), self.mail.calls()),
            )
        }
    }

    type Ask = (&'static str, fn(&World) -> bool);

    /// Every call that needs your own hand, as `Trait::method`; `true`: it answered "locked".
    #[allow(clippy::needless_pass_by_value)] // it only looks, and a reference at 35 calls reads worse
    fn asks() -> Vec<Ask> {
        fn no<T>(r: Result<T, Refusal>) -> bool {
            matches!(r, Err(Refusal::Locked))
        }
        fn o(r: &Outcome) -> bool {
            *r == Outcome::Locked
        }
        vec![
            ("Crew::post", |w| no(w.crew().post("t-inbox", "yes", false, ""))),
            ("Crew::approve", |w| no(w.crew().approve("m-mail", "a-1", true, ""))),
            ("Crew::answer", |w| no(w.crew().answer("m-research", "q-1", "yes"))),
            ("Crew::sum_up", |w| no(w.crew().sum_up("t-launch"))),
            ("Crew::new_group", |w| no(w.crew().new_group("x", &["inbox".into()]))),
            ("Crew::edit_group", |w| no(w.crew().edit_group("t-launch", "x", &[]))),
            ("Crew::delete_group", |w| no(w.crew().delete_group("t-launch"))),
            ("Crew::set_trigger", |w| no(w.crew().set_trigger("research", "tr-2", true))),
            ("Crew::add_trigger", |w| no(w.crew().add_trigger("research", &TriggerDraft::default()))),
            ("Crew::give_more", |w| no(w.crew().give_more("research"))),
            ("Crew::set_budget", |w| no(w.crew().set_budget("research", "Generous"))),
            ("Crew::set_access", |w| no(w.crew().set_access("research", "trading", "write"))),
            ("Crew::set_home", |w| no(w.crew().set_home("research", "pc"))),
            ("Crew::set_paused", |w| no(w.crew().set_paused("developer", false))),
            ("Crew::duplicate", |w| no(w.crew().duplicate("research"))),
            ("Crew::delete_bot", |w| no(w.crew().delete_bot("research"))),
            ("Crew::save_bot", |w| no(w.crew().save_bot("", &Draft { name: "x".into(), ..Draft::default() }))),
            ("Crew::resume", |w| no(w.crew().resume("m-mail"))),
            ("Crew::carry_on", |w| no(w.crew().carry_on("m-mail", "s-1"))),
            ("Crew::remove", |w| no(w.crew().remove("m-mail"))),
            ("TradeDesk::check", |w| w.desk().check(&AccountForm::default(), None) == CheckResult::Locked),
            ("TradeDesk::save", |w| o(&w.desk().save(&AccountForm::default(), None))),
            ("TradeDesk::set_limits", |w| o(&w.desk().set_limits("acct-demo", &LimitsForm::default()))),
            ("TradeDesk::set_standing", |w| o(&w.desk().set_standing("acct-topstep", Some(&StandingForm::default())))),
            ("TradeDesk::resume", |w| w.desk().resume() == Asked::Locked),
            ("TradeDesk::confirm", |w| o(&w.desk().confirm("t1", true))),
            ("Devices::link", |w| no(w.dev().link(&LinkCode("ATLS-AAAA-BBBB-CCCC-DDDD-EEEE".into())))),
            ("Devices::new_link", |w| no(w.dev().new_link())),
            ("Devices::unlink", |w| no(w.dev().unlink())),
            ("Devices::set_share_keys", |w| no(w.dev().set_share_keys(true))),
            ("Devices::allow_control", |w| no(w.dev().allow_control("phone-1", true))),
            ("Devices::control_phone", |w| no(w.dev().control_phone("phone-1"))),
            ("Devices::set_pc_name", |w| no(w.dev().set_pc_name("x"))),
            ("Workshop::open", |w| no(w.shop().open("Study Timer", Open::App))),
            ("Workshop::check", |w| no(w.shop().check("Study Timer"))),
            ("Workshop::zip", |w| no(w.shop().zip("Study Timer"))),
            ("Workshop::delete", |w| no(w.shop().delete("Study Timer"))),
            ("Mail::setup", |w| no(w.mail().setup(&Setup::default()))),
            ("Mail::forget", |w| no(w.mail().forget())),
        ]
    }

    /// Methods that never ask: they read, take something back, or stop.
    const NEVER: &str = "Crew::roster Crew::groups Crew::direct Crew::thread Crew::seen Crew::details \
        Crew::remove_trigger Crew::templates Crew::draft Crew::choices Crew::mission Crew::pause Crew::stop \
        TradeDesk::desk TradeDesk::standing TradeDesk::stop_all Devices::state Devices::sync_now \
        Workshop::projects Workshop::tools Mail::inbox Mail::check";

    #[test]
    fn what_gives_something_away_gets_through_only_an_open_gate() {
        for shut in [true, false] {
            let w = world(shut);
            let before = w.all();
            for (name, call) in asks() {
                assert_eq!(call(&w), shut, "{name} says it's locked exactly when it is");
                assert!(!shut || w.all() == before, "{name} reached the service");
            }
        }
    }

    /// R25-R4: with the gate open, but called by a button that isn't the one yes button: whatever says yes does nothing.
    #[test]
    fn nothing_says_yes_without_a_press_on_the_yes_button() {
        let mut w = world(false);
        w.gate = Gate::fixed(false).without_a_yes();
        let src = include_str!("guard.rs").split("#[cfg(test)]").next().unwrap_or_default();
        let mut tried = 0;
        for (name, call) in asks() {
            let method = format!("fn {}(", name.split("::").nth(1).unwrap_or_default());
            let service = name.split("::").next().unwrap_or_default();
            let block = src.split(&format!("impl {service} for Arc")).nth(1).and_then(|b| b.split("\n}").next());
            let line = block.and_then(|b| b.lines().find(|l| l.contains(&method))).unwrap_or_default().trim_start();
            // a message that answers nothing isn't a yes; the calls in `asks` for everything else are the yes half
            if line.starts_with("yes") && name != "Crew::post" {
                let before = w.all();
                assert!(call(&w), "{name} went through without the yes button");
                assert_eq!(w.all(), before, "{name} reached the service");
                tried += 1;
            }
        }
        assert_eq!(tried, 13);
        assert_eq!(w.crew().post("t-inbox", "yes", false, "q-1"), Err(Refusal::Locked));
        assert_eq!(w.crew().post("t-inbox", "hello", false, ""), Ok(()));
        assert_eq!(w.crew().set_access("research", "trading", "off"), Ok(()));
    }

    #[test]
    fn no_and_stop_work_whatever_the_gate_says() {
        let w = world(true);
        assert_eq!(w.crew().approve("m-mail", "a-1", false, ""), Ok(()));
        assert_eq!(w.crew().set_trigger("research", "tr-1", false), Ok(()));
        assert_eq!(w.crew().set_paused("research", true), Ok(()));
        w.crew().pause("m-research");
        w.crew().stop("m-research");
        assert_eq!(w.crew.calls(), ["approve m-mail false ", "stop m-research"]);
        assert!(w.crew.details("research").is_some_and(|d| d.paused && !d.triggers[0].enabled));
        assert_eq!(w.dev().set_share_keys(false), Ok(()));
        assert_eq!(w.dev().allow_control("phone-1", false), Ok(()));
        assert!(w.shop().open("Study Timer", Open::Stop).is_ok());
        assert_ne!(w.desk().set_standing("acct-topstep", None), Outcome::Locked);
        assert_ne!(w.desk().confirm("t1", false), Outcome::Locked);
        assert_ne!(w.desk().stop_all("you"), Outcome::Locked);
        assert!(w.desk.desk().killed);
    }

    #[test]
    fn every_method_has_been_decided_on() {
        let asks: Vec<&str> = asks().into_iter().map(|(n, _)| n).collect();
        let mut seen = 0;
        for (name, src) in [
            ("Crew", include_str!("crew.rs")),
            ("TradeDesk", include_str!("../trade/desk.rs")),
            ("Devices", include_str!("../link/devices.rs")),
            ("Workshop", include_str!("../projects/workshop.rs")),
            ("Mail", include_str!("../email/mail.rs")),
        ] {
            let mut inside = false;
            for line in src.lines() {
                if line.starts_with(&format!("pub trait {name}:")) {
                    inside = true;
                } else if line == "}" {
                    inside = false;
                } else if inside && let Some(rest) = line.trim_start().strip_prefix("fn ") {
                    let method = format!("{name}::{}", rest.split('(').next().unwrap_or_default());
                    seen += 1;
                    let (a, n) = (asks.contains(&method.as_str()), NEVER.split_whitespace().any(|x| x == method));
                    assert!(a != n, "{method}: add it to one of the two lists above");
                }
            }
        }
        assert_eq!(seen, asks.len() + NEVER.split_whitespace().count(), "a list names a method that is gone");
    }

    /// The mark in front of each method, pinned, so ordinary CI (where the gate is open) notices when one is
    /// weakened: everything in `asks` must ask, only these may ask conditionally and with exactly this condition, and
    /// nothing in `NEVER` may ask.
    #[test]
    fn the_marks_are_pinned() {
        const ONLY_IF: [(&str, &str); 15] = [
            ("Crew::give_more", "yes for (bot)"),
            ("TradeDesk::resume", "yes for (\"trading-on\")"),
            ("Crew::answer", "yes for (question)"),
            ("Crew::resume", "yes for (mission)"),
            ("Crew::carry_on", "yes for (step)"),
            ("Crew::post", "yes if (!question.is_empty()) else asks for (question)"),
            ("Crew::set_access", "yes if (level == \"write\") else asks for (&format!(\"{bot}/{cap}\"))"),
            ("Crew::approve", "yes if (allow) for (approval)"),
            ("Crew::set_trigger", "yes if (on) for (&format!(\"{bot}/{trigger}\"))"),
            ("Crew::set_paused", "yes if (!paused) for (bot)"),
            ("TradeDesk::set_standing", "yes if (form.is_some()) for (account)"),
            ("TradeDesk::confirm", "yes if (yes) for (ticket)"),
            ("Devices::set_share_keys", "yes if (on) for (\"share-keys\")"),
            ("Devices::allow_control", "yes if (on) for (device)"),
            ("Workshop::open", "asks if (how != Open::Stop)"),
        ];
        const STOPS: [&str; 2] = ["Crew::stop", "TradeDesk::stop_all"];
        let asks: Vec<&str> = asks().into_iter().map(|(n, _)| n).collect();
        // one space between words, so neither rustfmt nor Windows' line ends matter
        let src = include_str!("guard.rs").split("#[cfg(test)]").next().unwrap_or_default();
        let src = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join(" ");
        let src = src.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut seen = 0;
        for block in src.split("guarded! { impl ").skip(1) {
            let (service, body) = block.split_once(" for Arc { ").unwrap_or_default();
            for decision in body.split(';').filter(|d| d.contains(" fn ")) {
                let (mark, rest) = decision.trim().split_once(" fn ").unwrap_or_default();
                let method = format!("{service}::{}", rest.split('(').next().unwrap_or_default());
                let method = method.as_str();
                let want = match ONLY_IF.iter().find(|(m, _)| *m == method) {
                    Some((_, mark)) => vec![(*mark).to_owned()],
                    None if asks.contains(&method) => vec!["asks".into()],
                    None if STOPS.contains(&method) => vec!["stops".into()],
                    None => vec!["reads".into(), "narrows".into()],
                };
                assert!(want.iter().any(|w| w == mark), "{method} is marked `{mark}`, not {want:?}");
                assert!(
                    !(mark.starts_with("asks") || mark.starts_with("yes")) || rest.contains("Locked"),
                    "{method} must answer that it's locked"
                );
                seen += 1;
            }
        }
        assert_eq!(seen, asks.len() + NEVER.split_whitespace().count(), "every method was looked at");
    }

    /// A screen builds its model only from a guarded service.
    #[test]
    fn every_screen_puts_its_service_behind_the_gate() {
        for (name, src) in [
            ("bots", include_str!("../bots.rs")),
            ("trade", include_str!("../trade.rs")),
            ("link", include_str!("../link.rs")),
            ("projects", include_str!("../projects.rs")),
            ("email", include_str!("../email.rs")),
        ] {
            assert_eq!(src.matches("Model::new(").count(), 1, "{name}");
            assert_eq!(src.matches("Model::new(ctx.gate.wrap(").count(), 1, "{name}");
        }
    }
}
