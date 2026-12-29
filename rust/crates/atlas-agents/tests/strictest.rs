//! A bot whose limits can't be read has the strictest ones (review 014-R2), and a bot whose record isn't there waits: its
//! jobs never end for good because of it (014-R3).
//!
//! The model asks for reading email, an order and a web search; the fake app would allow everything.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::many_single_char_names)]

mod common;
use atlas_agents::host::{Device, MemDisk};
use atlas_agents::{DeployOpts, Job};
use common::*;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// Asks for all three, then for one more search, then reports.
fn greedy(device: Device, bots: Vec<Value>) -> Fake {
    let mut f = Fake::new(device, |c| {
        turn(match c.n {
            0 => vec![
                call("email_list", json!({})),
                call("trade_order", json!({"symbol": "BTCUSDT"})),
                call("web_search", json!({"query": "q"})),
            ],
            1 => vec![call("web_search", json!({"query": "q"}))],
            _ => vec![call("finish", json!({"report": "ok"}))],
        })
    });
    f.tools = vec!["web_search", "email_list", "trade_order"];
    f.bots = std::sync::Mutex::new(bots);
    f
}

fn for_bot(id: &str) -> DeployOpts {
    DeployOpts { bot: Some(id.into()), ..DeployOpts::default() }
}

fn names(w: &World) -> Vec<String> {
    ran(w).into_iter().map(|r| r.0).collect()
}

/// The next retry is due.
async fn a_minute_later(w: &World) {
    w.clock.0.fetch_add(61_000, Ordering::SeqCst);
    w.engine.pump();
    settle(w).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bot_without_a_readable_access_list_gets_no_tool_and_the_smallest_budget_and_he_is_asked() {
    let budget = json!({"minutesPerDay": 60, "callsPerDay": 50, "moneyPerDay": 500});
    // R13-R14's rule (access_of in atlas-rules): none of these says what the bot may do
    let records = [
        json!({"id": "b", "name": "Scout", "v": 2, "groups": [], "budget": budget}),
        json!({"id": "b", "name": "Scout", "v": "x", "groups": [], "budget": budget}),
        json!({"id": "b", "name": "Scout", "v": 2, "access": false, "groups": [], "budget": budget}),
        json!({"id": "b", "name": "Scout", "v": 2, "access": 0, "groups": [], "budget": budget}),
        json!({"id": "b", "name": "Scout", "v": 2, "access": "", "groups": [], "budget": budget}),
        json!({"id": "b", "name": "Scout", "v": 2, "access": "web", "groups": [], "budget": budget}),
        json!({"id": "b", "name": "Scout", "v": 2, "access": [], "groups": [], "budget": budget}),
        json!({"id": "b"}),
    ];
    for device in [Device::Phone, Device::Pc] {
        for r in &records {
            let w = world(greedy(device, vec![r.clone()]), Arc::new(MemDisk::new()), false);
            w.engine.init().await.unwrap();
            let j = w.engine.deploy("Look", "", for_bot("b"));
            settle(&w).await;
            assert_eq!(names(&w), Vec::<String>::new(), "{device:?} {r}");
            assert_eq!(w.fake.calls.load(Ordering::SeqCst), 1, "one call is the smallest budget: {device:?} {r}");
            let k = w.engine.job(&j.id).unwrap();
            assert!(k.state == "awaiting_answer" && k.budget_stop, "he is asked: {} {r}", k.state);
            let told = w.fake.rec.lock().unwrap().notes.iter().filter(|n| n.1.contains("can't read what")).count();
            assert_eq!(told, 1, "he is told why, once: {device:?} {r}");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_damaged_budget_is_the_smallest_not_the_usual_one() {
    let bot = |budget: Value| json!({"id": "b", "name": "Scout", "v": 2, "access": {"web": "write"}, "budget": budget});
    let mut cases: Vec<Value> = [
        json!(null),
        json!("lots"),
        json!(7),
        json!([]),
        json!({}),
        json!({"minutesPerDay": 60}),
        json!({"minutesPerDay": 60, "callsPerDay": "lots"}),
        json!({"minutesPerDay": 60, "callsPerDay": null}),
        json!({"minutesPerDay": 60, "callsPerDay": 1e300}),
        json!({"minutesPerDay": 60, "callsPerDay": -5}),
        json!({"minutesPerDay": 60, "callsPerDay": [50]}),
    ]
    .into_iter()
    .map(bot)
    .collect();
    cases.push(json!({"id": "b", "name": "Scout", "v": 2, "access": {"web": "write"}}));
    for r in cases {
        let w = world(greedy(Device::Phone, vec![r.clone()]), Arc::new(MemDisk::new()), false);
        w.engine.init().await.unwrap();
        let j = w.engine.deploy("Look", "", for_bot("b"));
        settle(&w).await;
        assert_eq!(names(&w), ["web_search"], "its access list still counts: {r}");
        assert_eq!(w.fake.calls.load(Ordering::SeqCst), 1, "{r}");
        assert!(w.engine.job(&j.id).unwrap().budget_stop, "he is asked: {r}");
        assert_eq!(w.engine.usage("b")["callsLeft"], 0, "{r}");
    }
    // a budget he can have chosen stays what it is
    let good = bot(json!({"minutesPerDay": 60, "callsPerDay": "50", "moneyPerDay": 0}));
    let w = world(greedy(Device::Phone, vec![good]), Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Look", "", for_bot("b"));
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "completed");
    assert_eq!(w.engine.usage("b")["callsLeft"], 47);
}

/// The built-in bots, and every bot from before access lists, are saved with `access: null`: their tool groups are what they
/// may do. That is readable, so it isn't damage; but no group ever said yes to orders (R13-R14).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bot_that_goes_by_its_tool_groups_keeps_them_but_places_no_orders() {
    for device in [Device::Phone, Device::Pc] {
        for r in [
            json!({"id": "b", "name": "Scout", "v": 2, "access": null, "groups": ["web"], "budget": {"minutesPerDay": 60, "callsPerDay": 50, "moneyPerDay": 0}}),
            json!({"id": "b", "name": "Scout", "groups": []}),
        ] {
            let w = world(greedy(device, vec![r.clone()]), Arc::new(MemDisk::new()), false);
            w.engine.init().await.unwrap();
            let j = w.engine.deploy("Look", "", for_bot("b"));
            settle(&w).await;
            assert_eq!(names(&w), ["email_list", "web_search", "web_search"], "{device:?} {r}");
            let steps = w.engine.job(&j.id).unwrap().steps;
            assert!(steps.iter().any(|s| s == "Trading is off for this bot. Turn it on in Bots."), "{steps:?}");
            assert_eq!(w.engine.job(&j.id).unwrap().state, "completed", "{device:?} {r}");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_whose_mission_is_gone_does_nothing_and_he_is_told() {
    for (device, parent) in [
        (Device::Phone, json!("gone")),
        (Device::Pc, json!("gone")),
        (Device::Pc, json!("a")),
        (Device::Phone, json!(null)),
    ] {
        let mut v = Job::new("a", "Part one", "", 1, "", device == Device::Pc).to_value();
        v["parent"] = parent.clone();
        v["depth"] = json!(1);
        v["role"] = json!("reader");
        v["access"] = json!({"web": "write", "email": "write", "trading": "write"});
        let disk = Arc::new(MemDisk::with("bots.json", &Value::Array(vec![v]).to_string()));
        let w = world(greedy(device, vec![]), disk, false);
        w.engine.init().await.unwrap();
        settle(&w).await;
        assert_eq!(names(&w), Vec::<String>::new(), "{device:?} {parent}");
        assert_eq!(w.fake.calls.load(Ordering::SeqCst), 0, "nothing is spent on it: {device:?} {parent}");
        assert_eq!(w.engine.job("a").unwrap().state, "waiting_retry", "{device:?} {parent}");
        let notes = w.fake.rec.lock().unwrap().notes.clone();
        assert_eq!(notes.iter().filter(|n| n.0 == "A bot is waiting").count(), 1, "{notes:?}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_action_he_approved_isnt_done_once_its_bots_limits_are_unknown() {
    let f = Fake::new(Device::Pc, |c| {
        turn(vec![if c.brief.contains("NOT done") {
            call("finish", json!({"report": "ok"}))
        } else {
            call("run_command", json!({"command": "Remove-Item a"}))
        }])
    });
    let bot = json!({"id": "b", "name": "Scout", "v": 2, "access": {"device": "write"}, "budget": {"minutesPerDay": 60, "callsPerDay": 50, "moneyPerDay": 0}});
    *f.bots.lock().unwrap() = vec![bot];
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Clean", "", for_bot("b"));
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "awaiting_approval");
    w.fake.bots.lock().unwrap()[0]["access"] = json!("?");
    approve_shown(&w, &j.id, false, None);
    settle(&w).await;
    assert!(ran(&w).is_empty());
}

/// 014-R3: held for as long as it takes, whichever way the app says it (no answer, or a list without this bot).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn while_its_record_isnt_there_a_bots_job_waits_and_never_fails() {
    let bot = json!({"id": "b", "name": "Scout", "v": 2, "access": {"web": "write"}, "budget": {"minutesPerDay": 60, "callsPerDay": 50, "moneyPerDay": 0}});
    let mut lost = bot.clone();
    lost["remade"] = json!(true); // a built-in bot made again after damage: its settings aren't his (R13-R9)
    for device in [Device::Phone, Device::Pc] {
        for (how, now) in
            [("no answer", None), ("not in the list", Some(vec![])), ("made again", Some(vec![lost.clone()]))]
        {
            let f = greedy(device, now.clone().unwrap_or_default());
            f.silent.store(now.is_none(), Ordering::SeqCst);
            let w = world(f, Arc::new(MemDisk::new()), false);
            w.engine.init().await.unwrap();
            let j = w.engine.deploy("Look", "", for_bot("b"));
            settle(&w).await;
            for i in 0..8 {
                assert_eq!(w.engine.job(&j.id).unwrap().state, "waiting_retry", "{how}, {device:?}, look {i}");
                // longer than any wait between two looks
                w.clock.0.fetch_add(20 * 60_000, Ordering::SeqCst);
                a_minute_later(&w).await;
            }
            assert_eq!(w.fake.calls.load(Ordering::SeqCst), 0);
            let told = w.fake.rec.lock().unwrap().notes.len();
            assert_eq!(told, 1, "told once, not at every look: {how}");
            // it's back: the job carries on by itself, and has all its tries for a busy AI service
            *w.fake.bots.lock().unwrap() = vec![bot.clone()];
            w.fake.silent.store(false, Ordering::SeqCst);
            w.clock.0.fetch_add(20 * 60_000, Ordering::SeqCst);
            a_minute_later(&w).await;
            let k = w.engine.job(&j.id).unwrap();
            assert_eq!((k.state.as_str(), k.error, k.retries), ("completed", None, 0), "{how}, {device:?}");
            assert_eq!(names(&w), ["web_search", "web_search"]);
        }
    }
}

/// 014-R11: an agent's own list never takes it past the tool groups of an older bot.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_of_an_older_bot_stays_inside_its_tool_groups() {
    let bot = json!({"id": "b", "name": "Scout", "v": 2, "access": null, "groups": ["web"], "budget": {"minutesPerDay": 60, "callsPerDay": 50, "moneyPerDay": 0}});
    for device in [Device::Phone, Device::Pc] {
        let mut f = greedy(device, vec![bot.clone()]);
        f.legacy = |tool| tool == "web_search";
        let w = world(f, Arc::new(MemDisk::new()), false);
        w.engine.init().await.unwrap();
        let access = Some(json!({"web": "write", "email": "write"}));
        let j = w.engine.deploy("Look", "", DeployOpts { access, ..for_bot("b") });
        settle(&w).await;
        assert_eq!(w.engine.job(&j.id).unwrap().state, "completed");
        assert_eq!(names(&w), ["web_search", "web_search"], "{device:?}: its groups have no email");
    }
}

/// 014-R11: "ok but don't go over" isn't a yes to more budget.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_yes_with_a_no_in_it_gives_no_more_budget() {
    let bot = json!({"id": "b", "name": "Scout", "v": 2, "access": {"web": "write"}, "budget": {"minutesPerDay": 60, "callsPerDay": 1, "moneyPerDay": 0}});
    for (said, extra) in [("ok but don't go over", 0), ("yes, go on", 100)] {
        let w = world(greedy(Device::Phone, vec![bot.clone()]), Arc::new(MemDisk::new()), false);
        w.engine.init().await.unwrap();
        let j = w.engine.deploy("Look", "", for_bot("b"));
        settle(&w).await;
        assert!(w.engine.job(&j.id).unwrap().budget_stop);
        w.engine.answer(&j.id, said);
        settle(&w).await;
        assert_eq!(w.engine.usage("b")["extraCalls"], extra, "{said}");
        assert_eq!(w.engine.job(&j.id).unwrap().state, "completed", "{said}");
    }
}

/// 014-R12: a yes is for now. While his bots' settings can't be read nothing runs; what he approved half a day before they
/// come back isn't done then, and he is asked again if it's still needed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_yes_lapses_when_it_could_not_be_acted_on_in_time() {
    for (hours, done) in [(1, true), (13, false)] {
        let f = Fake::new(Device::Phone, |c| {
            turn(vec![if c.brief.contains("NOT done") || c.brief.contains("Approved and done") {
                call("finish", json!({"report": "ok"}))
            } else {
                call("send_email", json!({"draft_id": "d1"}))
            }])
        });
        let bot = json!({"id": "b", "name": "Scout", "v": 2, "access": {"other": "write"}, "budget": {"minutesPerDay": 60, "callsPerDay": 50, "moneyPerDay": 0}});
        *f.bots.lock().unwrap() = vec![bot];
        let w = world(f, Arc::new(MemDisk::new()), false);
        w.engine.init().await.unwrap();
        let j = w.engine.deploy("Mail", "", for_bot("b"));
        settle(&w).await;
        assert_eq!(w.engine.job(&j.id).unwrap().state, "awaiting_approval");
        w.fake.silent.store(true, Ordering::SeqCst);
        approve_shown(&w, &j.id, false, None);
        settle(&w).await;
        assert_eq!(w.engine.job(&j.id).unwrap().state, "waiting_retry");
        w.clock.0.fetch_add(hours * 3_600_000, Ordering::SeqCst);
        w.fake.silent.store(false, Ordering::SeqCst);
        a_minute_later(&w).await;
        let k = w.engine.job(&j.id).unwrap();
        assert_eq!(ran(&w).len(), usize::from(done), "{hours} hours later: {:?}", k.steps);
        assert_eq!(k.state, "completed", "{:?}", k.steps);
        assert_eq!(k.steps.iter().any(|s| s.starts_with("Your OK ran out")), !done, "{:?}", k.steps);
    }
}
