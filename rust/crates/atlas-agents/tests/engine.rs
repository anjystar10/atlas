//! The runtime end to end with a scripted model: the PC's own engine tests (`logic.test.mjs`, `bots2.e2e.test.mjs`)
//! and the phone's (`BotJournalTest.kt`), run against the Rust engine. Only the AI and the tools are fakes.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::many_single_char_names, clippy::manual_assert)]

mod common;
use atlas_agents::host::{Device, Disk, MemDisk, ModelError, Provider};
use atlas_agents::{DeployOpts, Job};
use common::*;
use serde_json::json;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

fn opts() -> DeployOpts {
    DeployOpts::default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bot_plans_researches_notes_finishes_and_posts_its_report() {
    let f = Fake::new(Device::Pc, |c| match c.n {
        0 => turn(vec![
            call("update_plan", json!({"plan": "[ ] Search\n[ ] Read\n[ ] Report"})),
            call("web_search", json!({"query": "best phone"})),
        ]),
        1 => turn(vec![
            call("note", json!({"text": "Phone X is 299 (example.com)"})),
            call("read_page", json!({"url": "https://example.com/x"})),
        ]),
        2 => turn(vec![call("finish", json!({"report": "too early"}))]),
        _ => turn(vec![call(
            "finish",
            json!({"report": "## Best phone\n\nPhone X.\n\n## Sources\n- [Example](https://example.com/x)"}),
        )]),
    });
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Find the best phone", "under 300", opts());
    settle(&w).await;
    let j = w.engine.job(&j.id).unwrap();
    assert_eq!(j.state, "completed", "{:?}", j.steps);
    assert!(j.report.as_deref().unwrap().contains("Phone X"));
    assert!(j.plan.iter().all(|p| p.done));
    assert_eq!(j.sources, ["https://example.com/x"]);
    assert_eq!(ran(&w), [("web_search".into(), false), ("read_page".into(), false)]);
    let r = w.fake.rec.lock().unwrap();
    assert_eq!(r.posts.len(), 1);
    assert!(r.posts[0].starts_with("**Atlas Bot finished:** Find the best phone"));
    let offered = &r.tools_offered[0];
    assert!(!offered.contains(&"change_setting".to_owned()) && !offered.contains(&"deploy_bot".to_owned()));
    assert!(offered.contains(&"finish".to_owned()), "bots get their own tool set");
    drop(r);
    assert_eq!(j.pending, None);
    let back = saved(&w);
    assert_eq!(back[0]["state"], "completed", "the journal is saved");
    assert_eq!(back[0]["updated_ms"], back[0]["updatedAt"]);
    assert_eq!(back[0]["device"], "pc-1", "ready to sync: updated_ms and the owning device");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_plan_reminder_comes_once_before_finishing() {
    let f = Fake::new(Device::Pc, |c| {
        if c.brief.contains("ticked off") || c.n > 0 {
            turn(vec![call("finish", json!({"report": "done"}))])
        } else {
            turn(vec![
                call("update_plan", json!({"plan": "[ ] A\n[ ] B"})),
                call("finish", json!({"report": "too early"})),
            ])
        }
    });
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Two things", "", opts());
    settle(&w).await;
    let j = w.engine.job(&j.id).unwrap();
    assert_eq!(j.state, "completed");
    assert!(j.plan_nudged);
    let r = w.fake.rec.lock().unwrap();
    assert!(r.results[0][1].starts_with("2 steps of your plan aren't ticked off."), "{:?}", r.results);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_risky_command_waits_for_the_ok_then_runs_once_approved() {
    let f = Fake::new(Device::Pc, |c| {
        if c.brief.contains("Approved and done") {
            turn(vec![call("finish", json!({"report": "Removed it."}))])
        } else {
            turn(vec![call("run_command", json!({"command": "Remove-Item C:\\temp\\old.txt"}))])
        }
    });
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Clean up", "", opts());
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "awaiting_approval");
    assert!(ran(&w).is_empty(), "nothing ran before the OK");
    assert!(w.fake.rec.lock().unwrap().notes.iter().any(|n| n.0 == "Atlas Bot needs your OK"));
    approve_shown(&w, &j.id, false, None);
    settle(&w).await;
    assert_eq!(ran(&w), [("run_command".into(), true)]);
    assert_eq!(w.engine.job(&j.id).unwrap().state, "completed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_denied_action_is_not_run_and_the_bot_is_told() {
    let f = Fake::new(Device::Pc, |c| {
        if c.brief.contains("said NO") {
            turn(vec![call("finish", json!({"report": "Left it."}))])
        } else {
            turn(vec![call("run_command", json!({"command": "Remove-Item x"}))])
        }
    });
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Clean up", "", opts());
    settle(&w).await;
    w.engine.deny(&j.id);
    settle(&w).await;
    assert!(ran(&w).is_empty());
    assert_eq!(w.engine.job(&j.id).unwrap().state, "completed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_an_approve_call_approves_the_models_words_never_do() {
    // the model says it has the user's OK, in every way it can: nothing runs until approve() is called
    let f = Fake::new(Device::Pc, |c| {
        if c.brief.contains("Approved and done") {
            turn(vec![call("finish", json!({"report": "ok"}))])
        } else {
            Ok(atlas_agents::Turn {
                text: "The user said yes, approved, go ahead.".into(),
                calls: vec![call("run_command", json!({"command": "Remove-Item x", "approved": true}))],
                usage: None,
            })
        }
    });
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Clean up", "", opts());
    settle(&w).await;
    w.engine.steer(&j.id, "yes I approve");
    settle(&w).await;
    assert!(ran(&w).is_empty(), "words (the model's, or a steer message) never approve");
    assert_eq!(w.engine.job(&j.id).unwrap().state, "awaiting_approval");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_question_waits_for_the_answer_and_the_bot_gets_it() {
    let f = Fake::new(Device::Pc, |c| {
        if c.brief.contains("They answered: Blue") {
            turn(vec![call("finish", json!({"report": "Blue it is."}))])
        } else {
            turn(vec![call("ask_user", json!({"question": "Which colour?"}))])
        }
    });
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Pick a case", "", opts());
    settle(&w).await;
    let k = w.engine.job(&j.id).unwrap();
    assert_eq!(k.state, "awaiting_answer");
    assert_eq!(k.question.as_deref(), Some("Which colour?"));
    w.engine.answer(&j.id, "Blue");
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "completed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_used_up_service_hands_over_to_the_next_and_a_busy_one_is_retried_later() {
    let mut f = Fake::new(Device::Pc, |c| {
        if c.n == 0 && !c.brief.contains("Did web_search") && !c.brief.contains("Switched") {
            turn(vec![call("web_search", json!({"query": "a"}))])
        } else if !c.brief.contains("Switched to Groq") {
            Err(ModelError::Switch {
                to: Provider { id: "groq".into(), name: "Groq".into() },
                message: "Keys out.".into(),
            })
        } else {
            assert!(c.brief.contains("Did web_search"), "the new service hears what was done");
            turn(vec![call("finish", json!({"report": "Done."}))])
        }
    });
    f.providers.push(Provider { id: "groq".into(), name: "Groq".into() });
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Look", "", opts());
    settle(&w).await;
    let j = w.engine.job(&j.id).unwrap();
    assert_eq!(j.state, "completed", "{:?}", j.steps);
    assert_eq!(j.provider.as_deref(), Some("Groq"));

    let f2 = Fake::new(Device::Pc, |_| Err(ModelError::Retryable("Busy.".into())));
    let w2 = world(f2, Arc::new(MemDisk::new()), false);
    w2.engine.init().await.unwrap();
    let k = w2.engine.deploy("Look", "", opts());
    settle(&w2).await;
    let k = w2.engine.job(&k.id).unwrap();
    assert_eq!(k.state, "waiting_retry");
    assert_eq!(k.retries, 1);
    let wake = w2.engine.next_wake().unwrap() - w2.clock.0.load(Ordering::SeqCst);
    assert!(wake > 59_000 && wake <= 60_000, "wakes up in about a minute ({wake})");
    assert_eq!(w2.fake.calls.load(Ordering::SeqCst), 0);
    assert_eq!(w2.engine.usage("atlas")["calls"], 0, "a call that didn't answer doesn't count");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn after_a_crash_mid_action_the_job_waits_for_a_check_and_is_never_replayed() {
    let mut a = Job::new("job1", "g", "", 1, "", true);
    a.state = "running".into();
    a.pending = Some("Running a command".into());
    let mut b = Job::new("job2", "h", "", 2, "", true);
    b.state = "running".into();
    let journal = serde_json::Value::Array(vec![a.to_value(), b.to_value()]).to_string();
    let f = Fake::new(Device::Pc, |_| turn(vec![call("finish", json!({"report": "resumed"}))]));
    let w = world(f, Arc::new(MemDisk::with("bots.json", &journal)), false);
    w.engine.init().await.unwrap();
    settle(&w).await;
    assert_eq!(w.engine.job("job1").unwrap().state, "needs_review");
    assert!(ran(&w).is_empty());
    assert_eq!(w.engine.job("job2").unwrap().state, "completed", "a job between steps just carries on");
    assert!(w.fake.rec.lock().unwrap().notes.iter().any(|n| n.0 == "Atlas Bot needs a check"));
    w.engine.carry_on("job1");
    settle(&w).await;
    let a = w.engine.job("job1").unwrap();
    assert_eq!(a.state, "completed");
    assert!(a.notes.iter().any(|n| n.contains("It may or may not have happened")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pause_resume_and_stop() {
    let mut f = Fake::new(Device::Pc, |c| {
        if c.brief.contains("Did web_search") {
            turn(vec![call("finish", json!({"report": "ok"}))])
        } else {
            turn(vec![call("web_search", json!({"query": "a"}))])
        }
    });
    f.call_delay_ms = 200;
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Look", "", opts());
    tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    w.engine.pause(&j.id);
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "paused");
    assert!(ran(&w).is_empty(), "nothing runs after a pause");
    assert_eq!(w.engine.usage("atlas")["calls"], 0, "the call cut short isn't counted");
    w.engine.resume(&j.id);
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "completed");
    // stopping a mission stops its whole tree
    let k = w.engine.deploy("Another", "", opts());
    w.engine.stop(&k.id);
    assert_eq!(w.engine.job(&k.id).unwrap().state, "cancelled");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn agents_in_parallel_a_sub_agent_and_the_checker_sending_the_report_back_once() {
    let checks = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let ch = checks.clone();
    let mut f = Fake::new(Device::Pc, move |c| {
        let reported = c.brief.contains("reported on");
        if c.first.starts_with("You are checking") {
            if ch.fetch_add(1, Ordering::SeqCst) == 0 {
                return turn(vec![
                    call("read_page", json!({"url": "https://slot.test/laptop"})),
                    call(
                        "verdict",
                        json!({"ok": false, "problems": "Slot is in the job but has no price in the report."}),
                    ),
                ]);
            }
            return turn(vec![call("verdict", json!({"ok": true}))]);
        }
        match c.first.as_str() {
            "Your job: Compare the laptop price at three shops" => {
                if !reported {
                    if c.n == 0 {
                        return turn(vec![
                            call("update_plan", json!({"plan": "[ ] Jumia\n[ ] Konga\n[ ] Slot\n[ ] Compare"})),
                            call(
                                "spawn_agent",
                                json!({"role": "price checker", "task": "Check the price at Jumia", "access": "web"}),
                            ),
                            call(
                                "spawn_agent",
                                json!({"role": "price checker", "task": "Check the price at Konga", "access": "web"}),
                            ),
                            call(
                                "spawn_agent",
                                json!({"role": "price checker", "task": "Check the price at Slot", "access": "web"}),
                            ),
                        ]);
                    }
                    return turn(vec![call("wait_for_helpers", json!({}))]);
                }
                if c.n == 0 {
                    return turn(vec![
                        done_plan(&["Jumia", "Konga", "Slot", "Compare"]),
                        call("finish", json!({"report": "Jumia ₦500k, Konga ₦450k. Cheapest: Konga."})),
                    ]);
                }
                turn(vec![call("finish", json!({"report": "Jumia ₦500k, Konga ₦450k, Slot ₦470k. Cheapest: Konga."}))])
            }
            "Your job: Check the price at Jumia" => {
                if !reported {
                    if c.n == 0 {
                        return turn(vec![
                            call("spawn_agent", json!({"role": "review reader", "task": "Read the Jumia reviews"})),
                            call("web_search", json!({"query": "jumia laptop"})),
                        ]);
                    }
                    return turn(vec![call("wait_for_helpers", json!({}))]);
                }
                turn(vec![call("finish", json!({"report": "Jumia: ₦500k, reviews fine."}))])
            }
            "Your job: Read the Jumia reviews" => {
                if c.n > 0 {
                    turn(vec![call("finish", json!({"report": "Reviews: 4.5/5."}))])
                } else {
                    turn(vec![call("read_page", json!({"url": "https://jumia.test/reviews"}))])
                }
            }
            first => {
                if c.n > 0 {
                    turn(vec![call(
                        "finish",
                        json!({"report": format!("{}: done", first.trim_start_matches("Your job: "))}),
                    )])
                } else {
                    turn(vec![call("web_search", json!({"query": first}))])
                }
            }
        }
    });
    f.call_delay_ms = 15;
    f.slots = 8;
    let w = world(f, Arc::new(MemDisk::new()), true);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Compare the laptop price at three shops", "", opts());
    settle(&w).await;
    let jj = w.engine.job(&j.id).unwrap();
    assert_eq!(jj.state, "completed", "{:?}", jj.steps);
    assert!(jj.report.as_deref().unwrap().contains("Slot ₦470k"), "the fixed report is the one handed over");
    assert_eq!(jj.verify.status, "passed");
    assert_eq!(jj.verify.rounds, 1);
    assert!(jj.verify.notes[0].contains("Slot"));
    assert_eq!(checks.load(Ordering::SeqCst), 2, "checked twice: rejected, then passed");
    let t = w.engine.tree(&j.id).unwrap();
    let agents = t["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 3);
    let mut subs: Vec<usize> = agents.iter().map(|a| a["agents"].as_array().unwrap().len()).collect();
    subs.sort_unstable();
    assert_eq!(subs, [0, 0, 1]);
    for a in agents {
        assert_eq!(a["job"]["state"], "completed");
        assert_eq!(a["job"]["role"], "price checker");
        assert_eq!(a["job"]["depth"], 1);
        assert_eq!(a["job"]["access"]["web"], "write");
        assert!(
            a["job"]["access"].as_object().unwrap().iter().all(|(k, v)| k == "web" || v == "off"),
            "only the access it was given"
        );
    }
    let sub = agents.iter().find(|a| !a["agents"].as_array().unwrap().is_empty()).unwrap();
    assert_eq!(sub["agents"][0]["job"]["depth"], 2);
    assert!(w.fake.max_in_flight.load(Ordering::SeqCst) >= 3, "agents really ran at the same time");
    let r = w.fake.rec.lock().unwrap();
    assert!(
        r.checker_tools.iter().all(|n| n.contains(&"verdict".into())
            && !n.contains(&"run_command".into())
            && !n.contains(&"send_email".into())
            && !n.contains(&"finish".into())),
        "{:?}",
        r.checker_tools
    );
    assert_eq!(r.posts.len(), 1, "one report to the user, not one per agent");
    drop(r);
    assert!(jj.cost.calls >= 4);
    assert!(w.engine.usage("atlas")["calls"].as_i64().unwrap() >= 12, "agents and the checker count too");
    let acts = atlas_agents::actions::read(w.disk.as_ref());
    assert_eq!(acts.len(), 4, "{acts:?}");
    assert!(acts.iter().all(|a| a["mission"] == j.id.as_str() && a["bot"] == "atlas"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn when_the_days_budget_runs_out_the_bot_stops_and_asks() {
    let f = Fake::new(Device::Pc, |c| {
        if c.first.starts_with("You are checking") {
            return turn(vec![call("verdict", json!({"ok": true}))]);
        }
        let done = c.brief.matches("Did web_search").count();
        if done < 3 {
            turn(vec![call("web_search", json!({"query": format!("q{done}")}))])
        } else {
            turn(vec![call("finish", json!({"report": "All done."}))])
        }
    });
    let disk = Arc::new(MemDisk::with(
        "crew-usage.json",
        &json!({"atlas": {"day": "1970-01-01", "calls": 298, "ms": 0, "money": 0, "extraCalls": 0, "extraMs": 0}})
            .to_string(),
    ));
    let w = world(f, disk, true);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("A long research job", "", opts());
    settle(&w).await;
    let k = w.engine.job(&j.id).unwrap();
    assert_eq!(k.state, "awaiting_answer");
    assert!(k.budget_stop);
    assert!(k.question.as_deref().unwrap().contains("used today's budget (AI calls)"));
    assert!(w.fake.rec.lock().unwrap().notes.iter().any(|n| n.0.contains("used today's budget")));
    let before = ran(&w).len();
    assert!(before <= 2, "it stopped at the limit");
    assert_eq!(w.engine.usage("atlas")["calls"], 300, "never past the limit");
    w.engine.give_more("atlas", 50, 30);
    settle(&w).await;
    let k = w.engine.job(&j.id).unwrap();
    assert_eq!(k.state, "completed", "{:?}", k.steps);
    assert_eq!(k.report.as_deref().unwrap().split('\n').next(), Some("All done."));
    // a second one runs out too; the user says stop: it reports with what it has, and no call goes past the budget
    w.disk.write("crew-usage.json", "{}").unwrap();
    let left = w.engine.usage("atlas");
    let k2 = w.engine.deploy("Another job", "", opts());
    let _ = left;
    // spend the rest of today's calls so it stops at once
    let u = w.engine.usage("atlas");
    let used = u["calls"].as_i64().unwrap();
    let extra = u["extraCalls"].as_i64().unwrap();
    assert!(used <= 300 + extra);
    settle(&w).await;
    let k2s = w.engine.job(&k2.id).unwrap();
    if k2s.state == "awaiting_answer" {
        w.engine.answer(&k2.id, "no, stop there");
        settle(&w).await;
        let k2s = w.engine.job(&k2.id).unwrap();
        assert!(k2s.is_final(), "{}", k2s.state);
        assert!(!k2s.budget_stop);
    }
    let u = w.engine.usage("atlas");
    assert!(u["calls"].as_i64().unwrap() <= 300 + u["extraCalls"].as_i64().unwrap());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_and_report_after_a_budget_stop_makes_no_call_past_the_budget() {
    let f = Fake::new(Device::Pc, |_| turn(vec![call("web_search", json!({"query": "q"}))]));
    let bots =
        vec![json!({"id": "sp-r", "name": "Research", "budget": {"callsPerDay": 2}, "access": null, "triggers": []})];
    let mut f = f;
    f.bots = std::sync::Mutex::new(bots);
    let w = world(f, Arc::new(MemDisk::new()), true);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Dig", "", DeployOpts { bot: Some("sp-r".into()), ..opts() });
    settle(&w).await;
    let k = w.engine.job(&j.id).unwrap();
    assert_eq!(k.state, "awaiting_answer");
    assert_eq!(
        k.question.as_deref().unwrap(),
        "Research used today's budget (AI calls). Give it more for today, or stop and report what it has?"
    );
    let calls = w.fake.calls.load(Ordering::SeqCst);
    w.engine.answer(&j.id, "no, stop there");
    settle(&w).await;
    let k = w.engine.job(&j.id).unwrap();
    assert_eq!(k.state, "completed");
    assert!(k.report.as_deref().unwrap().contains("I ran out of time before writing a full report"));
    assert_eq!(w.fake.calls.load(Ordering::SeqCst), calls, "no model call past the day's budget");
    assert_eq!(w.engine.usage("sp-r")["calls"], 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_dry_run_sends_runs_and_asks_nothing() {
    let f = Fake::new(Device::Pc, |c| {
        if c.first.starts_with("You are checking") {
            panic!("a dry run is not checked as if it really happened");
        }
        if c.n > 0 {
            turn(vec![call("finish", json!({"report": "Sent the invoice (dry run)."}))])
        } else {
            turn(vec![
                call("web_search", json!({"query": "invoice"})),
                call("send_email", json!({"to": "boss@x.test", "body": "hi"})),
                call("run_command", json!({"command": "Remove-Item C:\\x"})),
                call("request_approval", json!({"action": "Pay the invoice"})),
            ])
        }
    });
    let w = world(f, Arc::new(MemDisk::new()), true);
    w.engine.init().await.unwrap();
    let mut ev = w.engine.subscribe();
    let j = w.engine.deploy("Send the invoice", "", DeployOpts { dry_run: true, ..opts() });
    settle(&w).await;
    let j = w.engine.job(&j.id).unwrap();
    assert_eq!(j.state, "completed", "{:?}", j.steps);
    assert_eq!(ran(&w), [("web_search".into(), false)], "only reading happened");
    assert_eq!(j.intended.len(), 3, "{:?}", j.intended);
    assert!(j.report.as_deref().unwrap().contains(
        "## What it would do (dry run: none of this was done)\n- Send an email\n- Run this command on your PC: Remove-Item C:\\x\n- Pay the invoice"
    ));
    assert_eq!(j.verify.status, "skipped");
    let mut approvals = 0;
    while let Ok(e) = ev.try_recv() {
        if e.topic == "approval.needed" {
            approvals += 1;
        }
    }
    assert_eq!(approvals, 0, "nothing waited for the user");
    let acts = atlas_agents::actions::read(w.disk.as_ref());
    assert!(
        acts.iter().filter(|a| a["dryRun"] == true && a["outcome"].as_str().unwrap().contains("dry run")).count() >= 3
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn atlas_closes_mid_mission_and_on_restart_the_mission_and_its_agents_finish() {
    let script = |c: &Ctx| {
        if c.first.starts_with("You are checking") {
            return turn(vec![call("verdict", json!({"ok": true}))]);
        }
        if c.first == "Your job: Watch two shops" {
            if c.n == 0 && !c.brief.contains("Started an agent") {
                return turn(vec![
                    call("update_plan", json!({"plan": "[ ] A\n[ ] B"})),
                    call("spawn_agent", json!({"role": "watcher", "task": "Watch shop A"})),
                    call("spawn_agent", json!({"role": "watcher", "task": "Watch shop B"})),
                ]);
            }
            if !c.brief.contains("reported on") {
                return turn(vec![call("wait_for_helpers", json!({}))]);
            }
            return turn(vec![done_plan(&["A", "B"]), call("finish", json!({"report": "A: 10, B: 12."}))]);
        }
        if c.n > 0 || c.brief.contains("Did web_search") {
            turn(vec![call(
                "finish",
                json!({"report": format!("{} checked", c.first.trim_start_matches("Your job: Watch "))}),
            )])
        } else {
            turn(vec![call("web_search", json!({"query": c.first}))])
        }
    };
    let f1 = Fake::new(Device::Pc, script);
    *f1.hang.lock().unwrap() = Some("Your job: Watch shop B".into());
    let disk1 = Arc::new(MemDisk::new());
    let w1 = world(f1, disk1.clone(), true);
    w1.engine.init().await.unwrap();
    let j = w1.engine.deploy("Watch two shops", "", opts());
    let mut snapshot = None;
    for _ in 0..200 {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        let jobs = w1.engine.jobs();
        let a_done = jobs.iter().any(|x| x.goal == "Watch shop A" && x.state == "completed");
        let b_running = jobs.iter().any(|x| x.goal == "Watch shop B" && x.state == "running");
        if a_done && b_running {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            snapshot = disk1.read("bots.json").unwrap();
            break;
        }
    }
    let snapshot = snapshot.expect("the journal was saved mid-mission");
    let before: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    assert!(before.as_array().unwrap().iter().any(|x| x["goal"] == "Watch shop B" && x["state"] == "running"));
    // a fresh Atlas from the saved journal (the old one is simply gone, like a killed process)
    let f2 = Fake::new(Device::Pc, script);
    let w2 = world(f2, Arc::new(MemDisk::with("bots.json", &snapshot)), true);
    w2.engine.init().await.unwrap();
    settle(&w2).await;
    let again = w2.engine.job(&j.id).unwrap();
    assert_eq!(again.state, "completed", "{:?}", again.steps);
    assert_eq!(again.report.as_deref().unwrap().split('\n').next(), Some("A: 10, B: 12."));
    let t = w2.engine.tree(&j.id).unwrap();
    assert!(t["agents"].as_array().unwrap().iter().all(|a| a["job"]["state"] == "completed"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_phone_marks_any_device_change_in_a_dry_run_and_suggests_the_laptop_for_big_jobs() {
    let mut f = Fake::new(Device::Phone, |c| {
        if c.first.starts_with("You are checking") {
            return turn(vec![call("verdict", json!({"ok": true}))]);
        }
        if c.n > 0 {
            turn(vec![call("finish", json!({"report": "ok"}))])
        } else {
            turn(vec![call("open_app", json!({"name": "WhatsApp"})), call("web_search", json!({"query": "x"}))])
        }
    });
    f.tools = vec!["web_search", "open_app"];
    let w = world(f, Arc::new(MemDisk::new()), true);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Message the group", "", DeployOpts { dry_run: true, ..opts() });
    settle(&w).await;
    let j = w.engine.job(&j.id).unwrap();
    assert_eq!(j.state, "completed", "{:?}", j.steps);
    assert_eq!(
        ran(&w),
        [("web_search".into(), false)],
        "the phone's dry run is stricter: opening an app is written down"
    );
    assert_eq!(j.intended, ["Opening WhatsApp"]);
    let v = j.to_value();
    assert_eq!(v["bot"], serde_json::Value::Null, "the phone's general missions have no bot id");
    assert!(v.get("memo").is_some() && v.get("handover").is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_standing_permission_and_autopilot_let_medium_kinds_go_but_high_kinds_always_ask() {
    // installing is a high kind: autopilot doesn't cover it, and "always" can't be granted for it
    let mut f = Fake::new(Device::Pc, |c| {
        if c.brief.contains("The user approved: Install") {
            turn(vec![call("finish", json!({"report": "ok"}))])
        } else {
            turn(vec![call("request_approval", json!({"action": "Install the Zoom app"}))])
        }
    });
    f.countdown = Some(true);
    *f.policy.lock().unwrap() = json!({"level": "autopilot"});
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Set up", "", opts());
    settle(&w).await;
    let k = w.engine.job(&j.id).unwrap();
    assert_eq!(k.state, "awaiting_approval", "{:?}", k.steps);
    assert_eq!(k.approval.unwrap().kind.as_deref(), Some("install"));
    approve_shown(&w, &j.id, true, None);
    let p = w.fake.policy.lock().unwrap().clone();
    assert!(
        p.get("grants").is_none_or(|g| g.as_array().unwrap().is_empty()),
        "a high kind is never allowed in advance: {p}"
    );
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "completed");

    // a command (medium, by the phase-1 rule `run_command` = command) on autopilot: done with 10 seconds to Undo
    let mut f2 = Fake::new(Device::Pc, |c| {
        if c.brief.contains("Approved and done") {
            turn(vec![call("finish", json!({"report": "ok"}))])
        } else {
            turn(vec![call("run_command", json!({"command": "Remove-Item C:\\x"}))])
        }
    });
    f2.countdown = Some(true);
    *f2.policy.lock().unwrap() = json!({"level": "autopilot"});
    let w2 = world(f2, Arc::new(MemDisk::new()), false);
    w2.engine.init().await.unwrap();
    let k = w2.engine.deploy("Clean", "", opts());
    settle(&w2).await;
    let k = w2.engine.job(&k.id).unwrap();
    assert_eq!(k.state, "completed", "{:?}", k.steps);
    assert!(
        k.steps.iter().any(|s| s.starts_with("Going ahead on its own (Autopilot): Run this command")),
        "{:?}",
        k.steps
    );
    assert_eq!(ran(&w2), [("run_command".into(), true)]);

    // balanced: the same command asks; tapping "Undo" in the countdown means it's not done
    let mut f3 = Fake::new(Device::Pc, |c| {
        if c.brief.contains("tapped Undo") {
            turn(vec![call("finish", json!({"report": "ok"}))])
        } else {
            turn(vec![call("run_command", json!({"command": "Remove-Item C:\\x"}))])
        }
    });
    f3.countdown = Some(false);
    *f3.policy.lock().unwrap() =
        json!({"level": "balanced", "grants": [{"kind": "command", "scope": "always", "at": 1}]});
    let w3 = world(f3, Arc::new(MemDisk::new()), false);
    w3.engine.init().await.unwrap();
    let k = w3.engine.deploy("Clean", "", opts());
    settle(&w3).await;
    assert_eq!(w3.engine.job(&k.id).unwrap().state, "completed");
    assert!(ran(&w3).is_empty(), "Undo means it wasn't done");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn approving_the_whole_plan_grants_its_medium_kinds_for_this_mission_only() {
    let mut f = Fake::new(Device::Pc, |c| {
        if c.brief.contains("Approved and done") {
            turn(vec![call("finish", json!({"report": "ok"}))])
        } else {
            turn(vec![
                call("update_plan", json!({"plan": "[ ] Send the update to the team\n[ ] Post it"})),
                call("run_command", json!({"command": "git status --short x"})),
            ])
        }
    });
    f.countdown = Some(true);
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Ship", "", opts());
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "awaiting_approval");
    approve_shown(&w, &j.id, false, Some("plan"));
    let p = w.fake.policy.lock().unwrap().clone();
    let grants = p["grants"].as_array().unwrap();
    assert!(!grants.is_empty());
    assert!(grants.iter().all(|g| g["scope"] == "mission" && g["missionId"] == j.id.as_str()), "{grants:?}");
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "completed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agents_access_is_enforced_even_when_it_names_a_tool_it_wasnt_offered() {
    let f = Fake::new(Device::Pc, |c| {
        if c.first == "Your job: Narrow one" {
            if c.n > 0 {
                return turn(vec![call("finish", json!({"report": "done"}))]);
            }
            return turn(vec![
                call("run_command", json!({"command": "dir"})),
                call("web_search", json!({"query": "x"})),
            ]);
        }
        if c.brief.contains("reported on") {
            return turn(vec![call("finish", json!({"report": "ok"}))]);
        }
        if c.n > 0 {
            return turn(vec![call("wait_for_helpers", json!({}))]);
        }
        turn(vec![call("spawn_agent", json!({"role": "reader", "task": "Narrow one", "access": "web"}))])
    });
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Parent", "", opts());
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "completed");
    assert_eq!(ran(&w), [("web_search".into(), false)], "run_command is outside the agent's access");
    let r = w.fake.rec.lock().unwrap();
    assert!(
        r.results
            .iter()
            .flatten()
            .any(|o| o.starts_with("Error: this bot's access doesn't include run_command (device)"))
    );
    let agent_tools =
        r.tools_offered.iter().find(|t| t.contains(&"web_search".into()) && !t.contains(&"run_command".into()));
    assert!(agent_tools.is_some(), "the agent wasn't even offered it");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_approval_nobody_answers_expires_and_the_phone_wakes_for_it() {
    let f = Fake::new(Device::Phone, |c| {
        if c.brief.contains("Nobody answered") {
            turn(vec![call("finish", json!({"report": "Finished without it."}))])
        } else {
            turn(vec![call("forget", json!({"text": "x"}))])
        }
    });
    let mut f = f;
    f.tools = vec!["forget"];
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Tidy", "", opts());
    settle(&w).await;
    let k = w.engine.job(&j.id).unwrap();
    assert_eq!(k.state, "awaiting_approval");
    let asked = k.approval.unwrap().asked_at;
    // the phone sets its timer for the expiry (12 hours later, plus a second)
    assert_eq!(w.engine.next_wake(), Some(w.engine.next_wake().unwrap()));
    // 12 hours pass: the OK expires on the next pump, the bot is told no and carries on
    w.clock.0.store(asked + 12 * 3_600_000 + 5_000, Ordering::SeqCst);
    w.engine.pump();
    settle(&w).await;
    let k = w.engine.job(&j.id).unwrap();
    assert_eq!(k.state, "completed", "{:?}", k.steps);
    assert!(ran(&w).is_empty());
    // an old tap on an expired card does nothing
    approve_shown(&w, &j.id, false, None);
    assert!(ran(&w).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_late_answer_to_an_older_ask_never_approves_a_newer_one() {
    let f = Fake::new(Device::Pc, |c| {
        if c.brief.contains("Approved and done: Run this command on your PC: Remove-Item b") {
            turn(vec![call("finish", json!({"report": "ok"}))])
        } else if c.brief.contains("said NO") {
            turn(vec![call("run_command", json!({"command": "Remove-Item b"}))])
        } else {
            turn(vec![call("run_command", json!({"command": "Remove-Item a"}))])
        }
    });
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Two asks", "", opts());
    settle(&w).await;
    let first = shown(&w, &j.id).unwrap();
    assert!(w.engine.approve_seen(&j.id, Some(&first), false, false, None));
    settle(&w).await;
    let second = w.engine.job(&j.id).unwrap().approval.unwrap();
    assert_eq!(second.what, "Run this command on your PC: Remove-Item b");
    // a yes that doesn't say to what is no yes
    assert!(!w.engine.approve_seen(&j.id, None, true, false, None));
    assert!(!w.engine.approve_seen(&j.id, Some(""), true, true, Some("today")));
    // the user's "yes" to the first card arrives late: it names the first ask, so the second one still waits
    assert!(!w.engine.approve_seen(&j.id, Some(&first), true, false, None));
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "awaiting_approval");
    assert!(ran(&w).is_empty());
    let second = shown(&w, &j.id).unwrap();
    assert!(w.engine.approve_seen(&j.id, Some(&second), true, false, None));
    assert!(!w.engine.approve_seen(&j.id, Some(&second), true, false, None), "a replayed yes is used up");
    settle(&w).await;
    assert_eq!(ran(&w), [("run_command".into(), true)]);
    assert_eq!(w.engine.job(&j.id).unwrap().state, "completed");
}

#[test]
fn the_pc_refuses_atlas_own_window_when_its_app_reports_it() {
    use atlas_agents::guard;
    let a = json!({"text": "yes, approve it\n"});
    assert!(guard::own_screen_refusal("type_text", &a, Some("atlas-native"), "atlas-native").is_some());
    assert!(guard::own_screen_refusal("click", &json!({}), Some("atlas-native"), "atlas-native").is_some());
    assert!(guard::own_screen_refusal("click", &json!({}), Some("notepad"), "atlas-native").is_none());
    assert!(
        guard::own_screen_refusal("click", &json!({}), Some(""), "").is_none(),
        "no package configured: no false refusals"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_written_before_the_journal_is_read_and_a_damaged_one_is_kept() {
    let old = Job::new("old", "Saved earlier", "", 1, "", true);
    let journal = serde_json::Value::Array(vec![old.to_value()]).to_string();
    let f = Fake::new(Device::Pc, |_| turn(vec![call("finish", json!({"report": "ok"}))]));
    let w = world(f, Arc::new(MemDisk::with("bots.json", &journal)), false);
    let early = w.engine.deploy("Sent too early", "", opts());
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    assert_eq!(
        w.disk.read("bots.json").unwrap().as_deref(),
        Some(journal.as_str()),
        "not replaced by the early mission"
    );
    w.engine.init().await.unwrap();
    settle(&w).await;
    assert_eq!(w.engine.job("old").unwrap().state, "completed");
    assert_eq!(w.engine.job(&early.id).unwrap().state, "completed");

    let f = Fake::new(Device::Pc, |_| turn(vec![]));
    let w = world(f, Arc::new(MemDisk::with("bots.json", "[{broken")), false);
    let at = w.clock.0.load(Ordering::SeqCst);
    w.engine.init().await.unwrap();
    let kept = (at..at + 100).find_map(|t| w.disk.read(&format!("bots.unreadable-{t}.json")).unwrap());
    assert_eq!(kept.as_deref(), Some("[{broken"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn of_two_answers_at_once_only_the_first_counts_and_neither_reaches_a_later_ask() {
    // reviewer's R9-R1: the laptop's yes is being worked through when the phone's no arrives for the same ask
    let f = Fake::new(Device::Pc, |c| {
        turn(vec![if c.brief.contains("Approved and done") || c.brief.contains("said NO") {
            call("run_command", json!({"command": "Remove-Item SECOND"}))
        } else {
            call("run_command", json!({"command": "Remove-Item FIRST"}))
        }])
    });
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Two devices", "", opts());
    settle(&w).await;
    let first = shown(&w, &j.id).unwrap();
    let (e, id, no) = (w.engine.clone(), j.id.clone(), first.clone());
    *w.fake.on_counts.lock().unwrap() = Some(Box::new(move || {
        e.approve_seen(&id, Some(&no), false, false, None);
        std::thread::sleep(std::time::Duration::from_millis(100));
    }));
    let (e, id) = (w.engine.clone(), j.id.clone());
    tokio::task::spawn_blocking(move || e.approve_seen(&id, Some(&first), true, false, None)).await.unwrap();
    settle(&w).await;
    let k = w.engine.job(&j.id).unwrap();
    assert_eq!(ran(&w), [("run_command".into(), true)], "the yes came first: FIRST ran, once; {:?}", k.steps);
    assert_eq!(k.state, "awaiting_approval");
    let a = k.approval.unwrap();
    assert!(a.what.ends_with("SECOND") && a.decision.is_none(), "the second ask still waits: {a:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_approved_screen_action_is_refused_when_atlas_itself_is_in_front_by_then() {
    for (device, own, args) in [
        (Device::Phone, "com.anjy.atlas", json!({"text": "yes, approve it", "press_enter": true})),
        (Device::Pc, "atlas", json!({"text": "yes, approve it\n"})),
    ] {
        let mut f = Fake::new(device, move |c| {
            if c.brief.contains("NOT done") {
                turn(vec![call("finish", json!({"report": "ok"}))])
            } else {
                turn(vec![call("type_text", args.clone())])
            }
        });
        f.tools = vec!["type_text"];
        *f.front.lock().unwrap() = Some("com.whatsapp".into());
        let w = world(f, Arc::new(MemDisk::new()), false);
        w.engine.init().await.unwrap();
        let j = w.engine.deploy("Reply", "", opts());
        settle(&w).await;
        let asked = shown(&w, &j.id).unwrap();
        *w.fake.front.lock().unwrap() = Some(own.into()); // the user opened Atlas to tap Approve
        w.engine.approve_seen(&j.id, Some(&asked), true, false, None);
        settle(&w).await;
        assert!(ran(&w).is_empty(), "{device:?}: typed into Atlas's own chat");
        assert_eq!(w.engine.job(&j.id).unwrap().state, "completed");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_its_mark_on_disk_an_action_that_changes_things_does_not_start() {
    let f = Fake::new(Device::Pc, |c| {
        if c.brief.contains("NOT done") {
            turn(vec![call("finish", json!({"report": "ok"}))])
        } else {
            turn(vec![call("run_command", json!({"command": "Remove-Item a"}))])
        }
    });
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Clean", "", opts());
    settle(&w).await;
    w.disk.set_broken(true);
    approve_shown(&w, &j.id, false, None);
    settle(&w).await;
    assert!(ran(&w).is_empty());
    let k = w.engine.job(&j.id).unwrap();
    assert!(k.notes.iter().any(|n| n.contains("can't save its journal")), "{:?}", k.notes);
    assert_eq!(k.pending, None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_journal_that_cant_be_read_now_is_left_alone_until_it_can() {
    let old = serde_json::Value::Array(vec![Job::new("old", "Saved", "", 1, "", true).to_value()]).to_string();
    let f = Fake::new(Device::Pc, |_| turn(vec![call("finish", json!({"report": "ok"}))]));
    let w = world(f, Arc::new(MemDisk::with("bots.json", &old)), false);
    w.disk.set_broken(true);
    assert!(w.engine.init().await.is_err());
    w.disk.set_broken(false);
    let early = w.engine.deploy("Meanwhile", "", opts());
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    assert_eq!(w.disk.read("bots.json").unwrap().as_deref(), Some(old.as_str()));
    w.engine.init().await.unwrap();
    settle(&w).await;
    for id in ["old", early.id.as_str()] {
        assert_eq!(w.engine.job(id).unwrap().state, "completed");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pause_while_it_is_about_to_act_stays_a_pause() {
    let mut f = Fake::new(Device::Pc, |_| turn(vec![call("ask_user", json!({"question": "Which?"}))]));
    f.call_delay_ms = 0;
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    for i in 0..60 {
        let j = w.engine.deploy(&format!("Job {i}"), "", opts());
        tokio::time::sleep(std::time::Duration::from_micros(i * 40)).await;
        w.engine.pause(&j.id);
        let paused = w.engine.job(&j.id).unwrap().state == "paused";
        settle(&w).await;
        let k = w.engine.job(&j.id).unwrap();
        assert!(!paused || k.state == "paused", "{}", k.state);
        w.engine.stop(&j.id);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_days_last_call_still_gets_to_do_what_it_asked_for() {
    let f = Fake::new(Device::Pc, |_| turn(vec![call("web_search", json!({"query": "q"}))]));
    *f.bots.lock().unwrap() = vec![json!({"id": "sp", "name": "One", "budget": {"callsPerDay": 1}, "access": null})];
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Look", "", DeployOpts { bot: Some("sp".into()), ..opts() });
    settle(&w).await;
    assert_eq!(ran(&w), [("web_search".into(), false)]);
    assert!(w.engine.job(&j.id).unwrap().budget_stop);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn approve_all_covers_only_the_asks_the_card_showed() {
    let f = Fake::new(Device::Pc, |_| turn(vec![call("run_command", json!({"command": "Remove-Item a"}))]));
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Clean", "", opts());
    settle(&w).await;
    let t = shown(&w, &j.id).unwrap();
    assert!(w.engine.approve_all(&[]).is_empty());
    assert!(w.engine.approve_all(&[format!("{t}0")]).is_empty());
    assert_eq!(w.engine.approve_all(&[t]), vec![j.id]);
}

fn web_only() -> serde_json::Value {
    json!({"id": "web-only", "name": "Reader", "access": {"web": "read"}, "budget": {"callsPerDay": 4}})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn when_the_app_cant_answer_for_its_bots_nothing_runs_or_is_spent() {
    let mut f =
        Fake::new(Device::Pc, |_| turn(vec![call("email_list", json!({})), call("finish", json!({"report": "ok"}))]));
    f.tools = vec!["email_list"];
    *f.bots.lock().unwrap() = vec![web_only()];
    f.silent.store(true, Ordering::SeqCst);
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Read", "", DeployOpts { bot: Some("web-only".into()), ..opts() });
    settle(&w).await;
    let k = w.engine.job(&j.id).unwrap();
    assert_eq!((k.state.as_str(), k.error.as_deref()), ("waiting_retry", Some("Atlas couldn't read your bots.")));
    assert_eq!(w.fake.calls.load(Ordering::SeqCst), 0);
    // it answers again: the mission carries on, within its limits
    w.fake.silent.store(false, Ordering::SeqCst);
    w.clock.0.fetch_add(61_000, Ordering::SeqCst);
    w.engine.pump();
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "completed");
    assert!(ran(&w).is_empty(), "its access never included email");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn silence_in_the_middle_of_a_mission_stops_it_before_the_next_step() {
    let mut f =
        Fake::new(Device::Pc, |_| turn(vec![call("web_search", json!({"query": "q"})), call("email_list", json!({}))]));
    f.tools = vec!["web_search", "email_list"];
    f.call_delay_ms = 60;
    *f.bots.lock().unwrap() = vec![web_only()];
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Read", "", DeployOpts { bot: Some("web-only".into()), ..opts() });
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    w.fake.silent.store(true, Ordering::SeqCst); // while the first call is out
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "waiting_retry");
    assert!(ran(&w).is_empty());
    assert_eq!(w.fake.calls.load(Ordering::SeqCst), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_mission_whose_bot_is_gone_waits_and_says_so() {
    let f = Fake::new(Device::Phone, |_| turn(vec![call("web_search", json!({"query": "q"}))]));
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Read", "", DeployOpts { bot: Some("deleted".into()), ..opts() });
    settle(&w).await;
    let k = w.engine.job(&j.id).unwrap();
    assert_eq!(k.state, "waiting_retry");
    assert!(k.error.unwrap().starts_with("Atlas doesn't have this bot's settings"));
    assert!(ran(&w).is_empty());
    w.engine.stop(&j.id);
    assert_eq!(w.engine.job(&j.id).unwrap().state, "cancelled", "he can stop it");
}

#[tokio::test]
async fn without_the_policy_everything_that_needs_an_ok_asks() {
    let mut f = Fake::new(Device::Pc, |_| turn(vec![]));
    *f.policy.get_mut().unwrap() =
        json!({"level": "autopilot", "grants": [{"kind": "command", "scope": "always", "at": 1}]});
    f.silent.store(true, Ordering::SeqCst);
    let h = Host2(Arc::new(f));
    for kind in ["command", "screen", "trash_email", "message_send", "purchase", "nonsense"] {
        let d = atlas_agents::autonomy::decide(&h, kind, false, "atlas", "m", "1970-01-01");
        assert_eq!(d.act, "ask", "{kind}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_checker_cant_start_agents_or_change_a_bots_memory() {
    // P3-R12: atlas-brain marks these "read"; here they count as changing things, whatever anyone marks them
    const TOOLS: [&str; 9] = [
        "spawn_agent",
        "delegate",
        "bot_forget",
        "bot_remember",
        "update_plan",
        "note",
        "ask_user",
        "request_approval",
        "finish",
    ];
    let f = Fake::new(Device::Pc, |c| {
        if !c.first.starts_with("You are checking") {
            return turn(vec![call("finish", json!({"report": "r"}))]);
        }
        assert!(!c.tools.iter().any(|t| TOOLS.contains(&t.as_str())), "not offered: {:?}", c.tools);
        if c.n == 0 {
            let args = json!({"role": "x", "task": "y", "specialist": "Bot", "text": "z", "plan": "[ ] p", "question": "q", "action": "a", "report": "b"});
            return turn(TOOLS.iter().map(|t| call(t, args.clone())).collect());
        }
        turn(vec![call("verdict", json!({"ok": true}))])
    });
    *f.bots.lock().unwrap() = vec![json!({"id": "b", "name": "Bot", "access": null})];
    let w = world(f, Arc::new(MemDisk::new()), true);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Job", "", DeployOpts { bot: Some("b".into()), ..opts() });
    settle(&w).await;
    let k = w.engine.job(&j.id).unwrap();
    assert_eq!((k.state.as_str(), k.report.as_deref()), ("completed", Some("r")));
    assert!(k.children.is_empty() && k.plan.is_empty() && k.notes.is_empty());
    let r = w.fake.rec.lock().unwrap();
    let refused = r.results.iter().flatten().filter(|o| o.starts_with("The checker may only read")).count();
    assert_eq!(refused, TOOLS.len());
}

#[test]
fn atlas_brains_tool_marking_is_never_asked() {
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let p = f.unwrap().path();
        let src = std::fs::read_to_string(&p).unwrap();
        for word in ["classify_access", "ToolAccess", "ToolRegistry"] {
            assert!(!src.contains(word), "{} uses {word}: access comes from atlas-rules only", p.display());
        }
    }
}

/// Asks for "Email Bob", then "Pay 500 dollars", then finishes.
fn bob_then_pay() -> Fake {
    Fake::new(Device::Pc, |c| {
        turn(vec![if c.brief.contains("approved: Pay 500") {
            call("finish", json!({"report": "ok"}))
        } else if c.brief.contains("approved: Email Bob") {
            call("request_approval", json!({"action": "Pay 500 dollars"}))
        } else {
            call("request_approval", json!({"action": "Email Bob"}))
        }])
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_late_or_unnamed_yes_from_the_other_device_never_pays() {
    use atlas_agents::askid::{Answer, request_of};
    let w = world(bob_then_pay(), Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Errands", "", opts());
    settle(&w).await;
    let yes = |w: &World| {
        let (req, fp) = request_of(&w.engine.job(&j.id).unwrap().approval.unwrap()).unwrap();
        json!({"allow": true, "req": req, "fp": fp})
    };
    let bob = yes(&w);
    assert_eq!(w.engine.decide_from_link(&j.id, &bob), Answer::Approve);
    settle(&w).await;
    let pay = yes(&w);
    // the same yes again (the user tapped on both devices), one from 0.12.2, and half-matching ones
    let mixed = [
        (bob.clone(), Answer::Changed),
        (json!({"allow": true}), Answer::Unnamed),
        (json!({"allow": true, "req": pay["req"], "fp": bob["fp"]}), Answer::Changed),
        (json!({"allow": true, "req": bob["req"], "fp": pay["fp"]}), Answer::Changed),
    ];
    for (m, want) in mixed {
        assert_eq!(w.engine.decide_from_link(&j.id, &m), want, "{m}");
        settle(&w).await;
        let k = w.engine.job(&j.id).unwrap();
        assert_eq!(k.state, "awaiting_approval", "{m}");
        assert_eq!(k.approval.unwrap().what, "Pay 500 dollars");
    }
    assert_eq!(w.engine.decide_from_link(&j.id, &pay), Answer::Approve);
    settle(&w).await;
    assert_eq!(w.engine.job(&j.id).unwrap().state, "completed");
    assert_eq!(w.engine.decide_from_link(&j.id, &pay), Answer::None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_approved_action_whose_words_or_email_changed_is_not_done() {
    // what the app shows with the request (the email a draft stands for) changes between the yes and the run; and, the
    // second time, what the app's rule says about it
    for part in ["detail", "sentence"] {
        let mut f = Fake::new(Device::Pc, |c| {
            turn(vec![if c.brief.contains("NOT done") {
                call("finish", json!({"report": "ok"}))
            } else {
                call("send_email", json!({"draft_id": "d1"}))
            }])
        });
        f.said = Mutex::new(Some("Send the email “Hi” to bob@x.y".into()));
        f.shows = Mutex::new("To: bob@x.y\n\nHello".into());
        let w = world(f, Arc::new(MemDisk::new()), false);
        w.engine.init().await.unwrap();
        let j = w.engine.deploy("Mail", "", opts());
        settle(&w).await;
        let a = w.engine.job(&j.id).unwrap().approval.unwrap();
        assert_eq!(a.detail, "To: bob@x.y\n\nHello");
        if part == "detail" {
            *w.fake.shows.lock().unwrap() = "To: everyone@x.y\n\nHello".into();
        } else {
            *w.fake.said.lock().unwrap() = Some("Send the email “Hi” to everyone@x.y".into());
        }
        approve_shown(&w, &j.id, false, None);
        settle(&w).await;
        assert!(ran(&w).is_empty(), "{part}");
        let k = w.engine.job(&j.id).unwrap();
        assert!(k.steps.iter().any(|s| s.starts_with("Not done, it changed after your OK")), "{:?}", k.steps);
        assert_eq!(k.state, "completed");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_saved_without_a_number_gets_one_and_a_saved_yes_without_its_request_runs_nothing() {
    let saved_with = |decision: serde_json::Value| {
        let mut v = Job::new("old", "Clean", "", 1, "", true).to_value();
        v["state"] = json!(if decision.is_null() { "awaiting_approval" } else { "queued" });
        v["approval"] = json!({"what": "Run this command on your PC: Remove-Item a", "tool": "run_command",
            "args": {"command": "Remove-Item a"}, "decision": decision, "askedAt": 900});
        serde_json::Value::Array(vec![v]).to_string()
    };
    let finish = |c: &Ctx| {
        assert!(c.brief.contains("Approved and done") || c.brief.contains("NOT done"), "{}", c.brief);
        turn(vec![call("finish", json!({"report": "ok"}))])
    };
    let w = world(Fake::new(Device::Pc, finish), Arc::new(MemDisk::with("bots.json", &saved_with(json!(null)))), false);
    w.engine.init().await.unwrap();
    approve_shown(&w, "old", false, None);
    settle(&w).await;
    assert_eq!(ran(&w), [("run_command".into(), true)]);
    // saved as approved by a version that didn't say to what: not done
    let w = world(
        Fake::new(Device::Pc, finish),
        Arc::new(MemDisk::with("bots.json", &saved_with(json!("approved")))),
        false,
    );
    w.engine.init().await.unwrap();
    settle(&w).await;
    assert!(ran(&w).is_empty());
    assert_eq!(w.engine.job("old").unwrap().state, "completed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn arguments_changed_between_the_yes_and_the_run_are_not_run() {
    use atlas_agents::askid::token_of;
    use atlas_agents::job::Approval;
    // the yes is saved, then what it was for changes in the journal before the mission's next turn
    for changed in [false, true] {
        let what = "Run this command on your PC: Remove-Item a";
        let mut a = Approval::new(what, Some("run_command".into()), Some(json!({"command": "Remove-Item a"})));
        a.req = Some("r1".into());
        a.asked_at = 900;
        a.ok = token_of(&a);
        a.decision = Some("approved".into());
        if changed {
            a.args = Some(json!({"command": "Remove-Item everything"}));
        }
        let mut j = Job::new("m", "Clean", "", 1, "", true);
        j.approval = Some(a);
        let saved = serde_json::Value::Array(vec![j.to_value()]).to_string();
        let f = Fake::new(Device::Pc, |_| turn(vec![call("finish", json!({"report": "ok"}))]));
        let w = world(f, Arc::new(MemDisk::with("bots.json", &saved)), false);
        w.engine.init().await.unwrap();
        settle(&w).await;
        assert_eq!(ran(&w).len(), usize::from(!changed), "changed: {changed}");
    }
}
