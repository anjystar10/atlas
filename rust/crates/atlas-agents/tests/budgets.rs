//! Budgets are never exceeded, under any input (ROADMAP M3, docs/BOTS_V2.md §4).
//!
//! A scripted model makes random choices (search, spawn agents that run in parallel, delegate, wait, finish, answer in
//! words, call tools that don't exist), on random budgets, with part of the day already used, while the user wraps
//! up, stops, steers or gives more at random moments. Whatever happens, the AI calls counted for a bot never pass its
//! day's calls plus what the user gave, and the model is never called more often than that. Money is never spent
//! without the user: every action that involves it waits for a tap.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::many_single_char_names)]

mod common;
use atlas_agents::DeployOpts;
use atlas_agents::host::{Device, Disk, MemDisk};
use common::*;
use proptest::prelude::*;
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::Ordering;

fn mix(a: u64, b: u64) -> u64 {
    // splitmix64: a cheap, well-spread hash so each (seed, mission, turn) picks its own move
    let mut z = a.wrapping_add(b.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn h(s: &str) -> u64 {
    s.bytes().fold(1_469_598_103_934_665_603_u64, |a, b| (a ^ u64::from(b)).wrapping_mul(1_099_511_628_211))
}

#[derive(Clone, Debug)]
struct Case {
    seed: u64,
    calls_per_day: i64,
    used: i64,
    device: bool,
    slots: usize,
    actions: Vec<(u8, u64)>,
}

fn case() -> impl Strategy<Value = Case> {
    (any::<u64>(), 1i64..25, 0i64..30, any::<bool>(), 2usize..9, prop::collection::vec((0u8..6, 0u64..40), 0..5))
        .prop_map(|(seed, calls_per_day, used, device, slots, actions)| Case {
            seed,
            calls_per_day,
            used,
            device,
            slots,
            actions,
        })
}

async fn run(c: Case) -> Result<(), TestCaseError> {
    let seed = c.seed;
    let mut f = Fake::new(if c.device { Device::Phone } else { Device::Pc }, move |x| {
        let r = mix(seed, h(&x.first) ^ (x.n as u64) << 8 ^ h(&x.brief) >> 3);
        if x.first.starts_with("You are checking") {
            return turn(vec![call("verdict", json!({"ok": !r.is_multiple_of(3), "problems": "check again"}))]);
        }
        let n = 1 + (r >> 8) % 4;
        let mut calls = Vec::new();
        for i in 0..n {
            let m = mix(r, i) % 100;
            calls.push(match m {
                0..=24 => call("web_search", json!({"query": format!("q{m}")})),
                25..=44 => call("spawn_agent", json!({"role": "helper", "task": format!("part {}", m % 7)})),
                45..=49 => call("delegate", json!({"specialist": "Research", "task": "dig"})),
                50..=57 => call("wait_for_helpers", json!({})),
                58..=63 => call("note", json!({"text": "found"})),
                64..=67 => call("no_such_tool", json!({})),
                68..=72 => call("update_plan", json!({"plan": "[x] a\n[ ] b"})),
                73..=84 => call("finish", json!({"report": "done"})),
                _ => call("read_page", json!({"url": "https://x.test"})),
            });
        }
        if r.is_multiple_of(17) {
            return Ok(atlas_agents::Turn { text: "I think that's it.".into(), calls: vec![], usage: None });
        }
        turn(calls)
    });
    f.slots = c.slots;
    f.call_delay_ms = 4;
    f.tools = vec!["web_search", "read_page"];
    let budget = json!({"callsPerDay": c.calls_per_day, "minutesPerDay": 600});
    *f.bots.lock().unwrap() = vec![
        json!({"id": "sp-r", "name": "Research", "budget": budget, "access": null, "triggers": []}),
        json!({"id": "sp-w", "name": "Writer", "budget": budget, "access": null, "triggers": []}),
    ];
    let day = atlas_rules::bots::day_of(1_000, 0);
    let used = json!({
        "sp-r": {"day": day, "calls": c.used.min(c.calls_per_day), "ms": 0, "money": 0, "extraCalls": 0, "extraMs": 0},
        "sp-w": {"day": day, "calls": 0, "ms": 0, "money": 0, "extraCalls": 0, "extraMs": 0},
    });
    let disk = Arc::new(MemDisk::with("crew-usage.json", &used.to_string()));
    let w = world(f, disk.clone(), true);
    w.engine.init().await.unwrap();
    let a = w.engine.deploy("Mission A", "", DeployOpts { bot: Some("sp-r".into()), ..DeployOpts::default() });
    let b = w.engine.deploy("Mission B", "", DeployOpts { bot: Some("sp-w".into()), ..DeployOpts::default() });
    let mut given = std::collections::HashMap::<&str, i64>::new();
    for (act, wait) in &c.actions {
        tokio::time::sleep(std::time::Duration::from_millis(*wait)).await;
        let id = if wait % 2 == 0 { &a.id } else { &b.id };
        let bot = if wait % 2 == 0 { "sp-r" } else { "sp-w" };
        match act {
            0 => w.engine.wrap_up(id),
            1 => {
                w.engine.give_more(bot, 3, 0);
                *given.entry(bot).or_default() += 3;
            }
            2 => {
                w.engine.steer(id, "carry on");
            }
            3 => w.engine.answer(id, "no, stop there"),
            4 => w.engine.stop(id),
            _ => w.engine.approve(id, true, false, None),
        }
    }
    // the missions run until each finishes or waits on the user (budget stops included)
    let done = tokio::time::timeout(std::time::Duration::from_secs(20), settle(&w)).await;
    prop_assert!(done.is_ok(), "the missions settled");
    let usage: serde_json::Value = serde_json::from_str(&disk.read("crew-usage.json").unwrap().unwrap()).unwrap();
    let mut allowed_total = 0;
    for bot in ["sp-r", "sp-w"] {
        let u = &usage[bot];
        let calls = u["calls"].as_i64().unwrap_or(0);
        let extra = u["extraCalls"].as_i64().unwrap_or(0);
        prop_assert_eq!(extra, given.get(bot).copied().unwrap_or(0));
        prop_assert!(
            calls <= c.calls_per_day + extra,
            "{bot}: {calls} calls counted, allowance {} + {extra}",
            c.calls_per_day
        );
        prop_assert_eq!(u["money"].as_i64().unwrap_or(0), 0, "no money is ever spent without the user");
        allowed_total += c.calls_per_day + extra;
    }
    let answered = i64::try_from(w.fake.calls.load(Ordering::SeqCst)).unwrap();
    let already = c.used.min(c.calls_per_day);
    prop_assert!(
        answered <= allowed_total - already,
        "the model answered {answered} calls, allowance {}",
        allowed_total - already
    );
    // every mission ended or waits on the user; nothing is left running
    for j in w.engine.jobs() {
        prop_assert!(j.state != "running" && j.state != "queued", "{} left {}", j.id, j.state);
        prop_assert!(j.pending.is_none(), "no action is left half-way");
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn budgets_are_never_exceeded(c in case()) {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build().unwrap();
        rt.block_on(run(c))?;
    }
}

/// tokio's own clock, paused by the test: hours pass at once and every sleep ends exactly when it should.
struct Virtual(tokio::time::Instant);
impl atlas_agents::Clock for Virtual {
    fn now(&self) -> i64 {
        1_000 + i64::try_from(self.0.elapsed().as_millis()).unwrap()
    }
    fn offset_min(&self, _: i64) -> i64 {
        0
    }
}

/// Runs one mission whose calls take `call_ms`, with `left_ms` of the day left. Returns the milliseconds used.
async fn time_used(left_ms: i64, call_ms: u64, agents: u64, slots: usize) -> (i64, String) {
    let mut f = Fake::new(Device::Pc, move |x| {
        if x.first.starts_with("You are checking") {
            return turn(vec![call("verdict", json!({"ok": true}))]);
        }
        if x.first == "Your job: Top" && x.n == 0 && x.brief.ends_with("Begin.") {
            return turn(
                (0..agents).map(|i| call("spawn_agent", json!({"role": "r", "task": format!("part {i}")}))).collect(),
            );
        }
        turn(vec![if x.first == "Your job: Top" {
            call("wait_for_helpers", json!({}))
        } else {
            call("web_search", json!({"query": "q"}))
        }])
    });
    f.slots = slots;
    f.call_delay_ms = call_ms;
    *f.bots.lock().unwrap() =
        vec![json!({"id": "sp", "name": "S", "access": null, "budget": {"minutesPerDay": 1, "callsPerDay": 100_000}})];
    let used = json!({"sp": {"day": "1970-01-01", "calls": 0, "ms": 60_000 - left_ms, "money": 0, "extraCalls": 0, "extraMs": 0}});
    let disk = Arc::new(MemDisk::with("crew-usage.json", &used.to_string()));
    let e = atlas_agents::Engine::new(
        Arc::new(Host2(Arc::new(f))),
        disk,
        Arc::new(Virtual(tokio::time::Instant::now())),
        atlas_agents::Config::pc("atlas"),
        tokio::runtime::Handle::current(),
    );
    e.init().await.unwrap();
    let j = e.deploy("Top", "", DeployOpts { bot: Some("sp".into()), ..DeployOpts::default() });
    tokio::time::sleep(std::time::Duration::from_secs(3_000)).await;
    e.idle().await;
    (e.usage("sp")["ms"].as_i64().unwrap(), e.job(&j.id).unwrap().state)
}

#[tokio::test(start_paused = true)]
async fn a_long_call_is_cut_off_when_the_days_time_runs_out() {
    let (ms, state) = time_used(30_000, 300_000, 0, 1).await;
    assert_eq!(state, "awaiting_answer", "the user is asked");
    assert!((60_000..60_010).contains(&ms), "{ms}");
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 40, failure_persistence: None, ..ProptestConfig::default() })]

    /// However many agents share a bot's day and however long their calls take, its time doesn't pass the limit (a few
    /// milliseconds of rounding per worker aside; the fake tools take none).
    #[test]
    fn time_is_never_exceeded(left in 1i64..60_000, call_ms in 1u64..200_000, agents in 0u64..7, slots in 1usize..9) {
        // calls at least long enough that the case ends in a sensible number of them
        let call_ms = call_ms.max(u64::try_from(left).unwrap() / 40);
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().start_paused(true).build().unwrap();
        let (ms, state) = rt.block_on(time_used(left, call_ms, agents, slots));
        prop_assert!(ms <= 60_020, "{ms} ms used of 60000 ({state})");
    }
}

#[tokio::test(start_paused = true)]
async fn the_checkers_time_counts() {
    let mut f = Fake::new(Device::Pc, |x| {
        turn(vec![if x.first.starts_with("You are checking") {
            call("verdict", json!({"ok": true}))
        } else {
            call("finish", json!({"report": "r"}))
        }])
    });
    f.call_delay_ms = 10_000;
    let e = atlas_agents::Engine::new(
        Arc::new(Host2(Arc::new(f))),
        Arc::new(MemDisk::new()),
        Arc::new(Virtual(tokio::time::Instant::now())),
        atlas_agents::Config::pc("atlas"),
        tokio::runtime::Handle::current(),
    );
    e.init().await.unwrap();
    e.deploy("Top", "", DeployOpts::default());
    tokio::time::sleep(std::time::Duration::from_secs(60)).await;
    let ms = e.usage("atlas")["ms"].as_i64().unwrap();
    assert!((20_000..20_010).contains(&ms), "one call and its check: {ms}");
}
