//! # Screens B behind the gate: only your own hand approves
//!
//! Atlas can move the mouse and type, so a bot could try to press Atlas's own Allow. The shell's gate
//! ([`crate::gate`]) knows when a press may be a bot's, and wraps the services it owns. The five service traits of
//! screens B (the team, trading, devices, projects, mail) are their own, so they are wrapped here, the same way: a
//! screen is only ever given a [`Guarded`] service, and the check sits in the service, so no button can forget it.
//!
//! Each trait's methods are sorted below, in the code that forwards them:
//!
//! - `asks`: gives something away, sends words as yours, or deletes. While the gate is closed it answers "locked"
//!   and nothing reaches the service. The shell shows its one notice; the screen itself says nothing and keeps the
//!   sheet and what you typed.
//! - `free`: reads, or takes something back (Deny, Cancel, pause, turn off). Never asks.
//! - `stops`: Stop. Never asks, and also ends what Atlas is doing with the mouse and keyboard.
//! - `by_hand`: depends on the argument (Allow asks, Deny doesn't), so it is written out.
//!
//! A method nobody has sorted doesn't compile (the trait would be missing it), and the tests check the sorting.

use std::sync::Arc;

use crate::gate::Gate;
use crate::screens::email::mail::{Inbox, Mail, Setup};
use crate::screens::link::devices::{Devices, LinkCode, LinkState};
use crate::screens::projects::workshop::{Open, Project, Tool, Workshop};
use crate::screens::trade::desk::{
    AccountForm, CheckResult, Desk, Keys, LimitsForm, Outcome, Standing, StandingForm, TradeDesk,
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

/// Whose hand is on the mouse: the gate's question, and what Stop also does.
#[derive(Clone)]
pub struct Hand {
    open: Arc<dyn Fn() -> bool + Send + Sync>,
    stop: Arc<dyn Fn() + Send + Sync>,
}

impl Hand {
    fn yours(&self) -> Result<(), Refusal> {
        if (self.open)() { Ok(()) } else { Err(Refusal::Locked) }
    }

    /// A gate for tests that is closed while `locked` is true, and counts the stops.
    #[cfg(test)]
    pub(crate) fn test(
        locked: &Arc<std::sync::atomic::AtomicBool>,
        stops: &Arc<std::sync::atomic::AtomicUsize>,
    ) -> Self {
        use std::sync::atomic::Ordering;
        let (l, s) = (Arc::clone(locked), Arc::clone(stops));
        Self {
            open: Arc::new(move || !l.load(Ordering::SeqCst)),
            stop: Arc::new(move || {
                s.fetch_add(1, Ordering::SeqCst);
            }),
        }
    }
}

impl From<&Gate> for Hand {
    fn from(g: &Gate) -> Self {
        let (a, b) = (g.clone(), g.clone());
        Self { open: Arc::new(move || a.open()), stop: Arc::new(move || b.stop_screen_control()) }
    }
}

/// A service behind the gate. What a screen's model gets is this, never the service itself.
pub struct Guarded<T: ?Sized> {
    inner: Arc<T>,
    hand: Hand,
}

impl<T: ?Sized> Guarded<T> {
    /// Puts `inner` behind the gate.
    #[must_use]
    pub fn new(inner: Arc<T>, hand: impl Into<Hand>) -> Arc<Self> {
        Arc::new(Self { inner, hand: hand.into() })
    }
}

/// Forwards a trait's methods to the service inside, asking the gate first where the list says so.
macro_rules! guarded {
    (impl $trait:ident {
        asks { $(fn $a:ident($($ap:ident: $at:ty),*) -> $ar:ty;)* }
        free { $(fn $f:ident($($fp:ident: $ft:ty),*) $(-> $fr:ty)?;)* }
        stops { $(fn $s:ident($($sp:ident: $st:ty),*) $(-> $sr:ty)?;)* }
        by_hand { $($rest:tt)* }
    }) => {
        impl $trait for Guarded<dyn $trait> {
            $(fn $a(&self, $($ap: $at),*) -> $ar {
                if self.hand.yours().is_err() {
                    return <$ar as Locked>::locked();
                }
                self.inner.$a($($ap),*)
            })*
            $(fn $f(&self, $($fp: $ft),*) $(-> $fr)? { self.inner.$f($($fp),*) })*
            $(fn $s(&self, $($sp: $st),*) $(-> $sr)? {
                (self.hand.stop)();
                self.inner.$s($($sp),*)
            })*
            $($rest)*
        }
    };
}

/// How each answer says "locked".
trait Locked {
    fn locked() -> Self;
}
impl<T> Locked for Result<T, Refusal> {
    fn locked() -> Self {
        Err(Refusal::Locked)
    }
}
impl Locked for Outcome {
    fn locked() -> Self {
        Self::Locked
    }
}
impl Locked for CheckResult {
    fn locked() -> Self {
        Self::Locked
    }
}

guarded!(impl Crew {
    asks {
        fn post(thread: &str, text: &str, fresh: bool) -> Result<(), Refusal>;
        fn answer(mission: &str, text: &str) -> Result<(), Refusal>;
        fn sum_up(thread: &str) -> Result<(), Refusal>;
        fn new_group(title: &str, bots: &[String]) -> Result<String, Refusal>;
        fn edit_group(thread: &str, title: &str, bots: &[String]) -> Result<(), Refusal>;
        fn delete_group(thread: &str) -> Result<(), Refusal>;
        fn add_trigger(bot: &str, t: &TriggerDraft) -> Result<String, Refusal>;
        fn give_more(bot: &str) -> Result<String, Refusal>;
        fn set_budget(bot: &str, preset: &str) -> Result<(), Refusal>;
        fn set_access(bot: &str, cap: &str, level: &str) -> Result<(), Refusal>;
        fn set_home(bot: &str, home: &str) -> Result<(), Refusal>;
        fn duplicate(bot: &str) -> Result<String, Refusal>;
        fn delete_bot(bot: &str) -> Result<(), Refusal>;
        fn save_bot(editing: &str, d: &Draft) -> Result<String, Refusal>;
        fn resume(mission: &str) -> Result<(), Refusal>;
        fn carry_on(mission: &str) -> Result<(), Refusal>;
        fn remove(mission: &str) -> Result<(), Refusal>;
    }
    free {
        fn roster() -> Vec<Entry>;
        fn groups() -> Vec<Group>;
        fn direct(bot: &str) -> Option<String>;
        fn thread(id: &str) -> Option<Thread>;
        fn seen(thread: &str);
        fn details(bot: &str) -> Option<Details>;
        fn remove_trigger(bot: &str, trigger: &str);
        fn templates() -> Vec<Template>;
        fn draft(template: &str, editing: &str) -> Draft;
        fn choices(budget: &str, home: &str) -> (Vec<Choice>, Vec<Choice>);
        fn mission(id: &str) -> Option<Mission>;
        fn pause(mission: &str);
    }
    stops {
        fn stop(mission: &str);
    }
    by_hand {
        fn approve(&self, mission: &str, approval: &str, allow: bool, scope: &str) -> Result<(), Refusal> {
            // Deny always works
            if allow {
                self.hand.yours()?;
            }
            self.inner.approve(mission, approval, allow, scope)
        }
        fn set_trigger(&self, bot: &str, trigger: &str, on: bool) -> Result<(), Refusal> {
            if on {
                self.hand.yours()?;
            }
            self.inner.set_trigger(bot, trigger, on)
        }
        fn set_paused(&self, bot: &str, paused: bool) -> Result<(), Refusal> {
            if !paused {
                self.hand.yours()?;
            }
            self.inner.set_paused(bot, paused)
        }
    }
});

guarded!(impl TradeDesk {
    asks {
        // it sends the keys you typed, or the saved ones, to the address in the form
        fn check(form: &AccountForm, keys: Option<Keys>) -> CheckResult;
        fn save(form: &AccountForm, keys: Option<Keys>) -> Outcome;
        fn set_limits(account: &str, form: &LimitsForm) -> Outcome;
        fn resume() -> Outcome;
    }
    free {
        fn desk() -> Desk;
        fn standing(account: &str) -> Option<Standing>;
    }
    stops {
        fn stop_all(reason: &str) -> Outcome;
    }
    by_hand {
        fn set_standing(&self, account: &str, form: Option<&StandingForm>) -> Outcome {
            // turning pre-approval off always works
            if form.is_some() && self.hand.yours().is_err() {
                return Outcome::Locked;
            }
            self.inner.set_standing(account, form)
        }
        fn confirm(&self, ticket: &str, yes: bool) -> Outcome {
            if yes && self.hand.yours().is_err() {
                return Outcome::Locked;
            }
            self.inner.confirm(ticket, yes)
        }
    }
});

guarded!(impl Devices {
    asks {
        fn link(code: &LinkCode) -> Result<(), Refusal>;
        fn new_link() -> Result<(), Refusal>;
        fn unlink() -> Result<(), Refusal>;
        fn control_phone(device: &str) -> Result<(), Refusal>;
        fn set_pc_name(name: &str) -> Result<(), Refusal>;
    }
    free {
        fn state() -> LinkState;
        fn sync_now() -> String;
    }
    stops {}
    by_hand {
        fn set_share_keys(&self, on: bool) -> Result<(), Refusal> {
            if on {
                self.hand.yours()?;
            }
            self.inner.set_share_keys(on)
        }
        fn allow_control(&self, device: &str, on: bool) -> Result<(), Refusal> {
            // taking control back always works
            if on {
                self.hand.yours()?;
            }
            self.inner.allow_control(device, on)
        }
    }
});

guarded!(impl Workshop {
    asks {
        // a project's check and its app run its code
        fn check(project: &str) -> Result<String, Refusal>;
        fn zip(project: &str) -> Result<String, Refusal>;
        fn delete(project: &str) -> Result<(), Refusal>;
    }
    free {
        fn projects() -> Vec<Project>;
        fn tools() -> Vec<Tool>;
    }
    stops {}
    by_hand {
        fn open(&self, project: &str, how: Open) -> Result<String, Refusal> {
            if how != Open::Stop {
                self.hand.yours()?;
            }
            self.inner.open(project, how)
        }
    }
});

guarded!(impl Mail {
    asks {
        fn setup(s: &Setup) -> Result<String, Refusal>;
        fn forget() -> Result<(), Refusal>;
    }
    free {
        fn inbox() -> Option<Inbox>;
        fn check();
    }
    stops {}
    by_hand {}
});

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::*;
    use crate::screens::bots::mock::MockCrew;
    use crate::screens::email::mock::MockMail;
    use crate::screens::link::mock::MockDevices;
    use crate::screens::projects::mock::MockWorkshop;
    use crate::screens::trade::mock::MockDesk;

    struct World {
        locked: Arc<AtomicBool>,
        stops: Arc<AtomicUsize>,
        crew: Arc<MockCrew>,
        desk: Arc<MockDesk>,
        dev: Arc<MockDevices>,
        shop: Arc<MockWorkshop>,
        mail: Arc<MockMail>,
        hand: Hand,
    }

    fn world() -> World {
        let (locked, stops) = (Arc::new(AtomicBool::new(true)), Arc::default());
        let hand = Hand::test(&locked, &stops);
        World {
            locked,
            stops,
            crew: Arc::new(MockCrew::demo()),
            desk: Arc::new(MockDesk::demo()),
            dev: Arc::new(MockDevices::linked()),
            shop: Arc::new(MockWorkshop::demo()),
            mail: Arc::new(MockMail::connected()),
            hand,
        }
    }

    impl World {
        fn crew(&self) -> Arc<Guarded<dyn Crew>> {
            Guarded::new(self.crew.clone() as Arc<dyn Crew>, self.hand.clone())
        }
        fn desk(&self) -> Arc<Guarded<dyn TradeDesk>> {
            Guarded::new(self.desk.clone() as Arc<dyn TradeDesk>, self.hand.clone())
        }
        fn dev(&self) -> Arc<Guarded<dyn Devices>> {
            Guarded::new(self.dev.clone() as Arc<dyn Devices>, self.hand.clone())
        }
        fn shop(&self) -> Arc<Guarded<dyn Workshop>> {
            Guarded::new(self.shop.clone() as Arc<dyn Workshop>, self.hand.clone())
        }
        fn mail(&self) -> Arc<Guarded<dyn Mail>> {
            Guarded::new(self.mail.clone() as Arc<dyn Mail>, self.hand.clone())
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

    /// Every call that needs your own hand, as `Trait::method`; `true`: it answered "locked".
    fn asks() -> Vec<(&'static str, fn(&World) -> bool)> {
        fn no<T>(r: Result<T, Refusal>) -> bool {
            matches!(r, Err(Refusal::Locked))
        }
        fn o(r: &Outcome) -> bool {
            *r == Outcome::Locked
        }
        vec![
            ("Crew::post", |w| no(w.crew().post("t-inbox", "yes", false))),
            ("Crew::approve", |w| no(w.crew().approve("m-mail", "a-1", true, ""))),
            ("Crew::answer", |w| no(w.crew().answer("m-research", "yes"))),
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
            ("Crew::carry_on", |w| no(w.crew().carry_on("m-mail"))),
            ("Crew::remove", |w| no(w.crew().remove("m-mail"))),
            ("TradeDesk::check", |w| w.desk().check(&AccountForm::default(), None) == CheckResult::Locked),
            ("TradeDesk::save", |w| o(&w.desk().save(&AccountForm::default(), None))),
            ("TradeDesk::set_limits", |w| o(&w.desk().set_limits("acct-demo", &LimitsForm::default()))),
            ("TradeDesk::set_standing", |w| o(&w.desk().set_standing("acct-topstep", Some(&StandingForm::default())))),
            ("TradeDesk::resume", |w| o(&w.desk().resume())),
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
    fn nothing_that_gives_something_away_gets_past_a_closed_gate() {
        let w = world();
        let before = w.all();
        for (name, call) in asks() {
            assert!(call(&w), "{name} must answer that it's locked");
            assert_eq!(w.all(), before, "{name} reached the service");
        }
        w.locked.store(false, Ordering::SeqCst);
        for (name, call) in asks() {
            assert!(!call(&w), "{name} must work with the gate open");
        }
    }

    #[test]
    fn no_and_stop_work_with_the_gate_closed() {
        let w = world();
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
        // Stop and Stop All Trading also end the screen control
        assert_eq!(w.stops.load(Ordering::SeqCst), 2);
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
                    assert!(a != n, "{method}: put it in exactly one list (does it need your own hand?)");
                }
            }
        }
        assert_eq!(seen, asks.len() + NEVER.split_whitespace().count(), "a list names a method that is gone");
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
            assert_eq!(src.matches("Model::new(Guarded::new(").count(), 1, "{name}");
        }
    }
}
