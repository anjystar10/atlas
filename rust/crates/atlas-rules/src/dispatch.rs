//! One entry point to every rule, taking and returning JSON shaped exactly as the PC's JavaScript takes and returns
//! it: `call("trade.check", {order, inst, market, account, state, plan})`. The phone reaches the rules through this
//! (one UniFFI function, `rules_call`, instead of a hand-written binding per rule), and the differential test drives
//! the same function, so the path the phone uses is the one proven against the JavaScript.
//!
//! Rules that need the device's time zone read it from `args.tz` (an IANA name; UTC when missing). A `tz` this tz
//! database doesn't know is an error, so the app answers with its own copy of the rule in its own zone.

#![allow(clippy::too_many_lines)]

use crate::approvals::guess_category;
use crate::autonomy::{self as a, Ctx, Grant, Policy, Where};
use crate::when::{self, Clock, Minutes, Zone};
use crate::{
    around, attach, bot_files, bots, browser, home, kept, link, mail, mind, plain, projects, schedule, screen,
    settings, sync, templates, threads, trade, triggers, uishape, updates, yes,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn s(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_owned()).collect()).unwrap_or_default()
}

/// The device's zone (`args.tz`). Missing: UTC, for the rules that need none. Given but unknown here (Java takes ids
/// such as "GMT+01:00" that the tz database lacks): an error, never a silent UTC, which put reminders hours off.
fn zone_of(x: &Value) -> Result<Zone, String> {
    match x.get("tz").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        None => Ok(Zone::utc()),
        Some(name) => Zone::named(name).ok_or_else(|| format!("unknown time zone {name:?}")),
    }
}

fn call_args(a: &Value) -> crate::approvals::CallArgs {
    crate::approvals::CallArgs {
        label: s(&a["label"]),
        text: s(&a["text"]),
        method: s(&a["method"]),
        path: s(&a["path"]),
        command: s(&a["command"]),
    }
}

fn text(x: &Value, k: &str) -> String {
    x.get(k).and_then(Value::as_str).unwrap_or("").to_owned()
}

fn int(x: &Value, k: &str) -> i64 {
    x.get(k).and_then(Value::as_f64).map_or(0, |n| n as i64)
}

fn bots_list_of(x: &Value) -> Vec<Value> {
    x.get("bots").and_then(Value::as_array).cloned().unwrap_or_default()
}

fn opt(v: &Value) -> Option<&Value> {
    if v.is_null() { None } else { Some(v) }
}

fn map(v: &Value) -> BTreeMap<String, String> {
    v.as_object()
        .map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|x| (k.clone(), x.to_owned()))).collect())
        .unwrap_or_default()
}

pub(crate) fn policy(p: &Value) -> Option<Policy> {
    p.as_object()?;
    let grant = |g: &Value| Grant {
        kind: g["kind"].as_str().unwrap_or("").into(),
        scope: g["scope"].as_str().unwrap_or("").into(),
        bot_id: s(&g["botId"]),
        mission_id: s(&g["missionId"]),
        day: s(&g["day"]),
        at: g["at"].as_i64().unwrap_or(0),
    };
    Some(Policy {
        level: s(&p["level"]),
        bot_levels: map(&p["botLevels"]),
        grants: p["grants"].as_array().map(|a| a.iter().map(grant).collect()).unwrap_or_default(),
        modes: map(&p["modes"]),
        ..Policy::default()
    })
}

/// Runs rule `rule` on `args` (JSON shaped as the JavaScript takes it) and returns its answer, shaped as the
/// JavaScript returns it. `Err` for a rule this version doesn't know.
pub fn call(rule: &str, x: &Value) -> Result<Value, String> {
    let local = &zone_of(x)?;
    Ok(match rule {
        "autonomy.decide" => {
            let w = &x["where"];
            let wh = Where {
                must_ask: w["mustAsk"].as_bool().unwrap_or(false),
                bot_id: s(&w["botId"]),
                mission_id: s(&w["missionId"]),
                day: s(&w["day"]),
                plan_kinds: w["planKinds"].as_array().map(|_| strs(&w["planKinds"])),
            };
            let p = policy(&x["policy"]);
            let d = a::decide(p.as_ref(), x["kind"].as_str().unwrap_or(""), &wh);
            json!({ "act": d.act, "tier": d.tier, "kind": d.kind, "why": d.why })
        }
        "autonomy.kindFor" => {
            let c = &x["ctx"];
            let ctx = Ctx {
                known: strs(&c["known"]),
                reply_thread: c["replyThread"].as_bool().unwrap_or(false),
                to: s(&c["to"]),
                live: c["live"].as_bool().unwrap_or(false),
                money: c["money"].as_bool().unwrap_or(false),
                what: c["what"].as_str().unwrap_or("").into(),
            };
            json!(a::kind_for(x["tool"].as_str(), &map(&x["args"]), x["category"].as_str(), &ctx))
        }
        "approvals.guess" => json!(guess_category(x["text"].as_str().unwrap_or_default())),
        "autonomy.normRecipient" => json!(a::norm_recipient(x["r"].as_str().unwrap_or_default())),
        "autonomy.recipientsIn" => json!(a::recipients_in(x["to"].as_str().unwrap_or_default())),
        "autonomy.planKindsOf" => {
            // `guesses`: the caller's own guess for each step (the phone runs its callback), else the category guess
            let steps = strs(&x["steps"]);
            let given: Option<BTreeMap<String, Option<String>>> = x["guesses"].as_array().map(|g| {
                steps.iter().zip(g).map(|(t, v)| (t.clone(), v.as_str().map(str::to_owned))).collect()
            });
            let g = move |t: &str| match &given {
                Some(m) => m.get(t).cloned().flatten(),
                None => Some(guess_category(t).to_owned()),
            };
            json!(a::plan_kinds_of(&steps, Some(&g)))
        }
        "settings.find" => json!(settings::find(&text(x, "words"), &text(x, "device"))),
        "settings.resolve" => json!(settings::named(&text(x, "name"))),
        "settings.labels" => json!(settings::labels(&x["list"])),
        "settings.decide" => settings::decide(x),
        "settings.undo" => settings::undo(x),
        "settings.describe" => json!(settings::describe(x)),
        "schedule.parse" => schedule::parse(x["text"].as_str().unwrap_or_default(), x["now"].as_i64().unwrap_or_default(), local).unwrap_or(Value::Null),
        "schedule.describe" => json!(schedule::describe(Some(&x["s"]))),
        "schedule.nextRun" => json!(schedule::next_run(Some(&x["s"]), x["after"].as_i64().unwrap_or_default(), local)),
        "triggers.clean" => triggers::clean_trigger(&x["t"], x["i"].as_u64().unwrap_or(0) as usize, int(x, "now"), local),
        "triggers.summary" => json!(triggers::summary(&x["t"])),
        "triggers.goal" => {
            let (id, bot) = (x["t"]["id"].as_str().unwrap_or(""), x["botId"].as_str().unwrap_or("b1"));
            json!({ "goal": triggers::goal_for(&x["bot"], &x["t"], &x["ev"]), "key": triggers::event_key(bot, id, &x["ev"]), "claim": triggers::claim_key(bot, id, &x["ev"]) })
        }
        "triggers.notification" => {
            let at = x["at"].as_i64().unwrap_or_default();
            json!({ "match": triggers::notification_matches(&x["cfg"], &x["n"]), "event": triggers::notification_event(&x["n"], at) })
        }
        "triggers.app" => json!({ "match": triggers::app_matches(&x["cfg"], &x["o"]), "event": triggers::app_event(&x["o"], x["at"].as_i64().unwrap_or_default()) }),
        "triggers.glob" => json!(triggers::glob_match(x["pattern"].as_str().unwrap_or_default(), x["name"].as_str().unwrap_or_default())),
        "triggers.price" => {
            let mut st = json!({});
            let mut out = Vec::new();
            for step in x["steps"].as_array().map_or(&[][..], Vec::as_slice) {
                let (events, next) = triggers::price_events(&st, step.get("p").unwrap_or(&Value::Null), step["at"].as_i64().unwrap_or_default(), &x["cfg"]);
                st = next;
                out.push(json!({ "events": events, "state": st }));
            }
            json!(out)
        }
        "threads.mentions" => {
            let t = x["text"].as_str().unwrap_or_default();
            json!({ "mentions": threads::mentions_in(t, &bots_list_of(x)), "stripped": threads::strip_mentions(t, &bots_list_of(x)) })
        }
        "threads.decide" => {
            let d = threads::decide(&x["thread"], &x["msg"], &bots_list_of(x));
            json!({ "starts": d.starts, "waiting": d.waiting, "hint": d.hint })
        }
        "threads.transcript" => json!(threads::transcript(&x["thread"], &bots_list_of(x), x["max"].as_u64().unwrap_or_default() as usize)),
        "trade.check" => match trade::check(&x["order"], &x["inst"], &x["market"], &x["account"], &x["state"], &x["plan"]) {
            Ok(c) => json!({ "ok": true, "order": c.order, "needsApproval": c.needs_approval, "coveredByPlan": c.covered_by_plan,
                "coveredByLimits": c.covered_by_limits, "estUsd": c.est_usd, "worstCaseUsd": c.worst_case_usd, "summary": c.summary }),
            Err(r) => json!({ "ok": false, "reasons": r.iter().map(|r| json!({ "code": r.code, "text": r.text })).collect::<Vec<_>>() }),
        },
        "trade.round" => {
            let (v, st) = (x.get("value").unwrap_or(&Value::Null), x.get("step").unwrap_or(&Value::Null));
            json!({ "floor": trade::floor_to(v, st), "round": trade::round_to(v, st) })
        }
        "trade.symbol" => json!(trade::symbol_allowed(x["sym"].as_str().unwrap_or_default(), x["entry"].as_str().unwrap_or_default())),
        "trade.money" => json!(trade::money(crate::js::to_num(x.get("x")))),
        "when.resolve" => {
            let z = zone_of(x)?;
            match when::resolve(x["text"].as_str().unwrap_or_default(), x["now"].as_i64().unwrap_or_default(), &z, false) {
                Ok(r) => json!({ "ok": true, "ms": r.ms, "local": r.local, "long": r.long, "relative": r.relative }),
                Err(e) => json!({ "ok": false, "error": e }),
            }
        }
        "when.clock" => match when::parse_clock(x["text"].as_str().unwrap_or_default()) {
            Some(Clock::At(h, m)) => json!([h, m]),
            Some(Clock::Bad) => json!({ "bad": true }),
            None => Value::Null,
        },
        "when.repeat" => json!(when::norm_repeat(x["text"].as_str().unwrap_or_default())),
        "when.minutes" => {
            let v = match x.get("v") {
                None | Some(Value::Null) => None,
                Some(Value::String(t)) => Some(t.clone()),
                Some(v) => Some(v.to_string()),
            };
            // the range: 1-1440 unless the caller names one (the phone's timers take 1-600)
            let (lo, hi) = (x["min"].as_i64().unwrap_or(1), x["max"].as_i64().unwrap_or(1440));
            match when::norm_minutes(v.as_deref(), lo, hi) {
                Minutes::None => Value::Null,
                Minutes::Ok(n) => json!(n),
                Minutes::Bad => json!("NaN"),
            }
        }
        "plain" => {
            let t = x["text"].as_str().unwrap_or_default();
            json!({ "reply": plain::reply(t), "memory": plain::memory(t), "spoken": plain::spoken(t) })
        }
        "bots.normalize" => bots::normalize_bot(&x["b"], x["now"].as_i64().unwrap_or_default(), x["id"].as_str().unwrap_or_default()),
        "bots.capability" => {
            let (cap, write) = bots::capability_of(x["tool"].as_str().unwrap_or_default());
            json!({ "cap": cap, "write": write })
        }
        "bots.allows" => {
            // `legacy`: the v1 rule's answer from the caller (the phone computes it in Kotlin), null for no v1 rule;
            // absent, the v1 rule allows everything (the differential's JavaScript passes `() => true`)
            let yes = |_: &Value, _: &str| true;
            let v1 = x.get("legacy").and_then(Value::as_bool).unwrap_or(true);
            let fixed = move |_: &Value, _: &str| v1;
            let legacy: Option<&bots::Legacy> = match x.get("legacy") {
                None => Some(&yes),
                Some(Value::Null) => None,
                Some(_) => Some(&fixed),
            };
            json!(bots::allows(&x["bot"], x["tool"].as_str().unwrap_or_default(), legacy, opt(&x["access"])))
        }
        "bots.budget" => bots::budget_check(&x["budget"], &x["u"]),
        "bots.money" => {
            let amount = if x["amount"] == "NaN" { json!("NaN") } else { x.get("amount").cloned().unwrap_or(Value::Null) };
            json!(bots::money_allowed(&x["budget"], &x["u"], &amount))
        }
        "bots.planTree" => json!(bots::parse_plan_tree(x["text"].as_str().unwrap_or_default())),
        "bots.mission" => bots::mission_defaults(&x["j"]),
        "bots.dryRun" => json!(bots::dry_run_skips(x["tool"].as_str().unwrap_or_default(), x["needs"].as_bool().unwrap_or_default())),
        "sync.profile" => {
            let of = sync::profile_of(&x["s"]);
            json!({ "of": of, "untouched": sync::untouched_profile(&of), "fields": sync::profile_fields(&x["s"]) })
        }
        "sync.problem" => {
            let p = sync::problem(x["status"].as_i64().unwrap_or_default(), x["body"].as_str().unwrap_or_default());
            json!({ "kind": p.kind, "text": p.text, "fix": p.fix })
        }
        "sync.canonical" => json!(sync::canonical(&x["v"])),
        "uishape.split" => json!(
            uishape::split_with(
                x["text"].as_str().unwrap_or_default(),
                x["minRun"].as_u64().map_or(3, |n| n as usize),
                x["bold"].as_bool().unwrap_or(false)
            )
                .iter()
                .map(|seg| match seg {
                    uishape::Segment::Text(t) => json!({ "text": t }),
                    uishape::Segment::Rows(rows) => json!({ "rows": rows.iter().map(|r| json!({ "key": r.key, "value": r.value, "tone": r.tone })).collect::<Vec<_>>() }),
                })
                .collect::<Vec<_>>()
        ),
        "attach.kind" => json!(attach::kind(x["name"].as_str().unwrap_or_default(), x["mime"].as_str().unwrap_or_default())),
        "attach.route" => {
            let k = x["k"].as_str().unwrap_or_default();
            let style = x["style"].as_str().unwrap_or_default();
            let r = attach::route(k, x["size"].as_f64().unwrap_or_default(), style, x["chars"].as_f64().unwrap_or_default());
            json!({ "route": r, "note": attach::note(k, r, if style == "gemini" { "Gemini" } else { "Claude" }) })
        }
        "attach.size" => json!(attach::size_text(x["b"].as_f64().unwrap_or_default())),
        "link.input" => link::input_plan(&x["inp"], x["w"].as_i64().unwrap_or_default(), x["h"].as_i64().unwrap_or_default()).unwrap_or(Value::Null),
        "updates.compare" => {
            let t = |v: &Value| v.as_str().unwrap_or("").to_owned();
            json!(updates::compare_versions(&t(&x["a"]), &t(&x["b"])))
        }
        "updates.latest" => updates::parse_latest(&x["latest"]).unwrap_or(Value::Null),
        "around" => json!({
            "now": around::now_line(&x["f"]),
            "alerts": around::alerts(&x["f"], &x["c"]).iter().map(|a| json!({ "key": a.key, "text": a.text })).collect::<Vec<_>>(),
            "detail": around::detail(&x["f"]),
        }),
        "mail.query" => mail::parse_query(x["q"].as_str().unwrap_or_default()),
        "mail.html" => json!(mail::html_to_text(x["html"].as_str().unwrap_or_default())),
        "mail.strip" => {
            let (text, hidden) = mail::strip_quoted(x["body"].as_str().unwrap_or_default());
            json!({ "text": text, "hidden": hidden })
        }
        "mail.split" => json!(mail::split_addresses(x["addrs"].as_str().unwrap_or_default())),
        "mail.preset" => mail::preset_for(x["email"].as_str().unwrap_or_default()),
        "projects.check" => match projects::check_command(x["cmd"].as_str().unwrap_or_default(), x["venv"].as_bool().unwrap_or(false)) {
            None => json!({ "ask": false }),
            Some(q) => json!({ "ask": true, "why": q.why, "category": q.category }),
        },
        "projects.relPath" => json!(projects::rel_path(x["p"].as_str().unwrap_or_default())),
        "projects.name" => json!(projects::project_name(x["p"].as_str().unwrap_or_default())),
        "templates.match" => {
            let ts = x.get("templates").and_then(Value::as_array).cloned().unwrap_or_default();
            json!(templates::match_templates(x["r"].as_str().unwrap_or_default(), &ts).iter().map(|(i, s)| json!([ts[*i]["id"], s])).collect::<Vec<_>>())
        }
        "templates.scheduleIn" => templates::schedule_in(x["r"].as_str().unwrap_or_default(), x["now"].as_i64().unwrap_or_default(), local)
            .map_or(Value::Null, |(text, schedule)| json!({ "text": text, "schedule": schedule })),
        "aware.pick" => json!(around::pick(&strs(&x["refs"]), x["ref"].as_str())),
        "keyshare" => {
            let obs = sync::keys_observe(&x["rec"], &strs(&x["seen"]), &strs(&x["now"]), x["at"].as_f64().unwrap_or_default());
            json!({ "observe": obs, "present": sync::keys_present(&x["rec"]), "merge": sync::keys_merge(&x["rec"], &obs) })
        }
        _ => return call_more(rule, x, local),
    })
}

fn grant_json(g: &Grant) -> Value {
    let mut o = json!({ "kind": g.kind, "scope": g.scope, "at": g.at });
    if let Some(d) = &g.day {
        o["day"] = json!(d);
    }
    if let Some(b) = &g.bot_id {
        o["botId"] = json!(b);
    }
    if let Some(m) = &g.mission_id {
        o["missionId"] = json!(m);
    }
    o
}

fn grant_of(g: &Value) -> Grant {
    Grant {
        kind: text(g, "kind"),
        scope: text(g, "scope"),
        bot_id: s(&g["botId"]),
        mission_id: s(&g["missionId"]),
        day: s(&g["day"]),
        at: int(g, "at"),
    }
}

fn browser_args(a: &Value) -> browser::Args {
    let t = |k: &str| match a.get(k) {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    };
    browser::Args {
        target: t("target"),
        text: t("text"),
        option: t("option"),
        key: t("key"),
        entry: t("entry"),
        // org.json's optBoolean, which BotBrowser submits by: true, or the string "true" in any case
        submit: match &a["submit"] {
            Value::Bool(b) => *b,
            Value::String(s) => s.eq_ignore_ascii_case("true"),
            _ => false,
        },
    }
}

fn signals(sg: &Value) -> browser::Signals {
    browser::Signals {
        url: text(sg, "url"),
        pay_fields: sg["payFields"].as_bool().unwrap_or(false),
        element_text: text(sg, "elementText"),
        form_text: text(sg, "formText"),
        unread: sg["unread"].as_bool().unwrap_or(false),
    }
}

fn rows_of(v: &Value) -> Vec<Vec<String>> {
    v.as_array().map(|r| r.iter().map(strs).collect()).unwrap_or_default()
}

fn sheets_of(v: &Value) -> Vec<(String, Vec<Vec<String>>)> {
    v.as_array().map(|a| a.iter().map(|s| (text(s, "name"), rows_of(&s["rows"]))).collect()).unwrap_or_default()
}

fn trust_of(x: &Value) -> yes::Trust {
    yes::Trust::named(x["trust"].as_str().unwrap_or(""))
}
fn put_of(x: &Value) -> yes::Put {
    yes::Put { can: strs(&x["can"]), missed: x["missed"] == true }
}
fn put_json(p: &yes::Put) -> Value {
    json!({ "can": p.can, "missed": p.missed })
}

/// What he has seen of a message: `{had, id, w, h, from, slack, strips | span}` → `{seen, missing, all}`, where `seen` is what to give back
/// as `had` the next time. Not drawn: nothing new, and not all.
fn seen_json(x: &Value) -> Value {
    let n = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
    let id = text(x, "id");
    let had = x["had"].as_object().map(|_| {
        let h = &x["had"];
        let mut s = yes::Seen::nothing(&text(h, "id"), n(&h["w"]), n(&h["h"]));
        for (strip, c) in s.strips.iter_mut().zip(h["strips"].as_str().unwrap_or("").bytes()) {
            *strip = c == b'1';
        }
        s
    });
    let view = yes::View {
        strips: x["strips"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .filter_map(|i| usize::try_from(i).ok())
            .collect(),
        span: x["span"].as_array().and_then(|s| Some((s.first()?.as_f64()?, s.get(1)?.as_f64()?))),
    };
    let slack = x["slack"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
    let Some(s) = yes::seen(had, &id, (n(&x["w"]), n(&x["h"])), slack, &view) else {
        return json!({ "seen": x["had"], "missing": [], "all": false });
    };
    let missing = s.missing(x["from"].as_f64().unwrap_or(0.0));
    let strips: String = s.strips.iter().map(|b| if *b { '1' } else { '0' }).collect();
    json!({ "seen": { "id": s.id, "w": s.w, "h": s.h, "strips": strips }, "missing": missing, "all": missing.is_empty() })
}

/// Working on the PC's screen (screen.rs). A fact that is missing or no number is an error, and then the app does nothing.
fn screen_json(rule: &str, x: &Value) -> Result<Value, String> {
    let num = |v: &Value, k: &str| v[k].as_f64().ok_or_else(|| format!("{rule}: {k} is no number"));
    let whole = |v: &Value, k: &str| num(v, k).map(|n| n.round() as i64);
    let yes = |k: &str| x[k].as_bool().ok_or_else(|| format!("{rule}: {k} isn't said"));
    let rect = |v: &Value| -> Result<screen::Rect, String> {
        Ok(screen::Rect { x: whole(v, "x")?, y: whole(v, "y")?, w: whole(v, "w")?, h: whole(v, "h")? })
    };
    let place = |r: screen::Rect| json!({ "x": r.x, "y": r.y, "w": r.w, "h": r.h });
    // what Windows didn't say about a window counts against it
    let window = |v: &Value| screen::Window {
        own: v["own"] != false,
        higher: v["higher"] != false,
        exe: text(v, "exe"),
        class: text(v, "class"),
        title: text(v, "title"),
    };
    let windows = || -> Result<Vec<(i64, screen::Window)>, String> {
        x["windows"].as_array().into_iter().flatten().map(|w| Ok((whole(w, "id")?, window(w)))).collect()
    };
    let numbers =
        |k: &str| -> Vec<i64> { x[k].as_array().into_iter().flatten().map(|v| v.as_i64().unwrap_or(0)).collect() };
    Ok(match rule {
        "screen.aside" => {
            let b = screen::Before {
                away: yes("away")?,
                full: yes("full")?,
                pinned: yes("pinned")?,
                focused: yes("focused")?,
                draft: yes("draft")?,
                typed_ago: x["typedAgo"].as_f64(),
                waited: num(x, "waited")?,
            };
            let (what, say) = match screen::aside(&b) {
                screen::Aside::Nothing => ("nothing", ""),
                screen::Aside::Minimise => ("minimise", ""),
                screen::Aside::Hide => ("hide", ""),
                screen::Aside::Wait(say) => ("wait", say),
                screen::Aside::GiveUp(say) => ("giveUp", say),
            };
            json!({ "do": what, "say": say })
        }
        "screen.back" => {
            let why = match x["why"].as_str() {
                Some("ask") => screen::Why::Ask,
                Some("called") => screen::Why::Called,
                _ => screen::Why::Over,
            };
            let b = screen::back(
                why,
                yes("wasAway")?,
                yes("sentAway")?,
                yes("worked")?,
                yes("hadKeyboard")?,
                yes("hisHand")?,
            );
            json!({ "show": b.show, "focus": b.focus })
        }
        "screen.hand" => {
            let at = |k: &str| -> Result<screen::Input, String> {
                let v = &x[k];
                Ok(screen::Input { tick: whole(v, "tick")?, x: whole(v, "x")?, y: whole(v, "y")? })
            };
            json!(screen::hand(at("base")?, at("before")?, at("now")?, yes("sending")?))
        }
        "screen.look" => {
            let skip = x["skip"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| Ok(screen::Patch { x: num(p, "x")?, y: num(p, "y")?, w: num(p, "w")?, h: num(p, "h")? }))
                .collect::<Result<Vec<_>, String>>()?;
            let columns = x["columns"].as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
            let changed = screen::changed(&numbers("before"), &numbers("after"), columns, &skip);
            let tries = screen::tried(whole(x, "tries")?, changed, &text(x, "tool"), &text(x, "keys"));
            json!({ "changed": changed, "tries": tries, "stop": tries >= screen::TRIES })
        }
        "screen.pick" => {
            let screens = x["screens"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| Ok((rect(s)?, s["main"] == true)))
                .collect::<Result<Vec<_>, String>>()?;
            let front = match &x["front"] {
                Value::Null => None,
                f => Some((whole(f, "x")?, whole(f, "y")?)),
            };
            let ask = match &x["ask"] {
                Value::Null => None,
                _ => Some(whole(x, "ask")?),
            };
            match screen::pick(&screens, ask, front) {
                Ok(p) => json!({ "at": p.at, "say": p.say }),
                Err(e) => json!({ "error": e }),
            }
        }
        "screen.point" => {
            let shot = &x["shot"];
            let p = screen::point(num(x, "x")?, num(x, "y")?, num(shot, "w")?, num(shot, "h")?, rect(&x["display"])?);
            json!(p.map(|(x, y)| json!({ "x": x, "y": y })))
        }
        "screen.half" => json!(screen::half(&text(x, "side"), rect(&x["free"])?).map(place)),
        "screen.may" => {
            let (may, why) = match screen::may(&text(x, "action"), &window(&x["window"])) {
                screen::May::Yes => ("yes", ""),
                screen::May::Ask => ("ask", ""),
                screen::May::No(why) => ("no", why),
            };
            json!({ "may": may, "why": why })
        }
        "screen.list" => json!(screen::listed(&windows()?)),
        "screen.find" => json!(screen::find(&text(x, "what"), &windows()?)),
        "screen.app" => json!({ "app": screen::app(&text(x, "exe")), "name": screen::name(&text(x, "title")) }),
        other => return Err(format!("no rule {other:?} in this version of the core")),
    })
}

/// Home's list. A job: `{id, parent, who, goal, state, what, token, question, updatedAt}` (`what` and `token` of its waiting
/// request, if it has one); a task: `{id, title, startAt}`. The note of a reminder is its time in milliseconds: the app puts
/// it in words.
fn home_items(x: &Value) -> Value {
    let list = |k: &str| x[k].as_array().cloned().unwrap_or_default();
    let jobs: Vec<home::Job> = list("jobs")
        .iter()
        .map(|j| home::Job {
            id: text(j, "id"),
            helper: j["parent"].as_bool().unwrap_or(false),
            who: text(j, "who"),
            goal: text(j, "goal"),
            stand: match j["state"].as_str() {
                Some("awaiting_approval") if j["token"].is_string() => {
                    home::Stand::Approval { what: text(j, "what"), token: text(j, "token") }
                }
                Some("awaiting_answer") => home::Stand::Question(text(j, "question")),
                Some("awaiting_approval" | "needs_review") => home::Stand::Check,
                Some("completed") => home::Stand::Done,
                _ => home::Stand::Other,
            },
            updated_at: j["updatedAt"].as_f64().unwrap_or(0.0),
        })
        .collect();
    let tasks: Vec<home::Task> = list("tasks")
        .iter()
        .map(|t| home::Task { id: text(t, "id"), title: text(t, "title"), start_at: t["startAt"].as_f64() })
        .collect();
    let max = x["max"].as_u64().unwrap_or(home::MAX as u64) as usize;
    let items = home::items(&jobs, &tasks, x["now"].as_f64().unwrap_or(0.0), max, |ms| ms.to_string());
    items
        .iter()
        .map(|i| {
            let mut v = json!({ "kind": i.kind.as_str(), "id": i.id, "title": i.title, "note": i.note });
            if i.kind == home::Kind::Approval {
                v["token"] = json!(i.token);
            }
            v
        })
        .collect()
}

/// What the Atlas Mind is made of: each cluster's id, its things, and whether something in it works or needs you.
fn mind_parts(x: &Value) -> Value {
    let list = |k: &str| x[k].as_array().cloned().unwrap_or_default();
    let yes = |v: &Value| v.as_bool().unwrap_or(false);
    let src = mind::Source {
        memories: strs(&x["memories"]),
        tasks: list("tasks")
            .iter()
            .map(|t| mind::Task {
                title: text(t, "title"),
                open: yes(&t["open"]),
                start_at: t["startAt"].as_f64(),
                when: text(t, "when"),
            })
            .collect(),
        bots: list("bots").iter().map(|b| mind::Bot { id: text(b, "id"), name: text(b, "name") }).collect(),
        jobs: list("jobs")
            .iter()
            .map(|j| mind::Job {
                bot: text(j, "bot"),
                helper: yes(&j["helper"]),
                waiting: yes(&j["waiting"]),
                running: yes(&j["running"]),
            })
            .collect(),
        accounts: list("accounts")
            .iter()
            .map(|a| mind::Account { name: text(a, "name"), mode: text(a, "mode") })
            .collect(),
        devices: list("devices")
            .iter()
            .map(|d| mind::Device { name: text(d, "name"), online: yes(&d["online"]) })
            .collect(),
        apps: strs(&x["apps"]),
    };
    mind::parts_from(&src)
        .iter()
        .map(|c| {
            let items: Value = c.items.iter().map(|i| json!({ "title": i.title, "note": i.note })).collect();
            json!({ "id": c.part.id, "items": items, "busy": c.busy, "needs": c.needs })
        })
        .collect()
}

/// The rules the differential set doesn't cover: stateful steps, the phone's own rules, and helpers the apps call.
fn call_more(rule: &str, x: &Value, local: &Zone) -> Result<Value, String> {
    Ok(match rule {
        // ---------------------------------------------------------------- autonomy
        "autonomy.effectiveLevel" => json!(a::effective_level(policy(&x["policy"]).as_ref(), x["botId"].as_str())),
        "autonomy.makeGrant" => match a::make_grant(
            &text(x, "kind"),
            &text(x, "scope"),
            x["botId"].as_str(),
            x["missionId"].as_str(),
            x["day"].as_str(),
            int(x, "at"),
        ) {
            Ok(g) => json!({ "grant": grant_json(&g) }),
            Err(e) => json!({ "error": e }),
        },
        "autonomy.addGrant" => {
            let gs: Vec<Grant> = x["grants"].as_array().map(|g| g.iter().map(grant_of).collect()).unwrap_or_default();
            json!(a::add_grant(&gs, grant_of(&x["g"]), x["today"].as_str()).iter().map(grant_json).collect::<Vec<_>>())
        }
        "autonomy.afterApproval" => {
            let (count, offer) = a::after_approval(int(x, "count"), &strs(&x["suggested"]), &text(x, "kind"));
            json!({ "count": count, "offer": offer })
        }
        "autonomy.expired" => json!(a::expired(int(x, "at"), int(x, "now"), &text(x, "where"))),
        "autonomy.canChangeLevel" => match a::can_change_level(
            &text(x, "from"),
            &text(x, "to"),
            x["byTap"].as_bool().unwrap_or(false),
            x["consentYes"].as_bool().unwrap_or(false),
        ) {
            Ok(()) => json!({ "ok": true }),
            Err(why) => json!({ "ok": false, "why": why }),
        },
        "autonomy.listed" => json!(a::listed(&text(x, "what"), x["result"].as_str(), x["step"].as_str())),
        "autonomy.briefLine" => json!(a::brief_line(policy(&x["policy"]).as_ref())),
        "approvals.connection" => {
            json!(crate::approvals::connection_category(&text(x, "tool"), &call_args(&x["args"])))
        }
        "approvals.categoryOf" => {
            json!(crate::approvals::category_of(x["tool"].as_str(), &call_args(&x["args"]), &text(x, "what")))
        }
        "approvals.modeFor" => json!(crate::approvals::mode_for(x["policy"]["modes"][text(x, "category")].as_str())),
        "approvals.categoryFor" => {
            let args = crate::approvals::CallArgs {
                label: s(&x["args"]["label"]),
                text: s(&x["args"]["text"]),
                method: s(&x["args"]["method"]),
                path: s(&x["args"]["path"]),
                command: s(&x["args"]["command"]),
            };
            json!({
                "category": crate::approvals::category_for(&text(x, "tool"), &args),
                "strongest": crate::approvals::strongest_category(&text(x, "text"), x["tool"].as_str(), &args),
                "project": crate::approvals::project_category(&text(x, "tool"), &args),
            })
        }
        // ---------------------------------------------------------------- what the user's own words say
        "consent.userSaid" => json!(crate::user_said(&text(x, "text")).map(crate::Said::as_str)),
        "consent.consent" => {
            let c = crate::consent(&text(x, "text"));
            json!({ "yes": c.yes, "always": c.always, "why": c.why })
        }
        "consent.refused" => json!(crate::refused(&text(x, "text"))),
        // ---------------------------------------------------------------- whose yes it is, and to what (yes.rs)
        "yes.judge" => {
            let j = yes::judge(&text(x, "text"), x["hand"] == true, trust_of(x));
            json!({ "yes": j.no.is_none(), "always": j.always, "no": j.no.map(yes::No::as_str), "why": j.why })
        }
        "yes.sure" => json!(yes::sure(trust_of(x))),
        "yes.put" => put_json(&yes::put(&strs(&x["told"]), x["newest"] == true, x["reached"] == true)),
        "yes.heard" => {
            let only = x["only"].as_array().map(|_| strs(&x["only"]));
            let listened = x["listened"].as_object().map(|_| put_of(&x["listened"]));
            put_json(&yes::heard(only, x["spoken"] == true, listened, put_of(&x["now"])))
        }
        "yes.closing" => {
            let items: Vec<yes::Item> = x["items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|i| yes::Item {
                    token: text(i, "token"),
                    r#ref: text(i, "ref"),
                    what: text(i, "what"),
                    detail: text(i, "detail"),
                })
                .collect();
            let reply = text(x, "reply");
            let c = yes::closing(&reply, &items, x["must"].as_str(), x["raw"].as_str().unwrap_or(&reply));
            let shown: Vec<Value> =
                c.shown.iter().map(|s| json!({ "what": s.what, "detail": s.detail, "note": s.note })).collect();
            json!({ "text": c.text, "told": c.told, "asks": c.asks, "written": c.written, "shown": shown })
        }
        "yes.detail" => {
            let most = x["most"].as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or(yes::ALL);
            json!(yes::detail_of(&text(x, "tool"), &x["args"], &text(x, "what"), &text(x, "extra"), most))
        }
        "page.typed" => crate::page::typed(&x["record"], &x["field"]),
        "page.sends" => json!(crate::page::sends(x)),
        "page.hidden" => {
            let f = &x["field"];
            json!(crate::page::hidden(&text(f, "label"), &text(f, "hint"), &text(f, "kind"), &text(f, "value")))
        }
        "page.fieldScript" => json!(crate::page::field_script(x["id"].as_str())),
        "yes.answers" => json!(yes::answers(&strs(&x["can"]), &strs(&x["waiting"]))),
        "yes.join" => {
            let parts: Vec<yes::Added> = x["parts"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| yes::Added { hand: p["hand"] == true, trust: trust_of(p), can: strs(&p["can"]) })
                .collect();
            let all = yes::join(&parts);
            json!({ "hand": all.hand, "trust": all.trust.as_str(), "can": all.can })
        }
        // (what isn't said about the others means that there may be some)
        "yes.mayPassOn" => json!(yes::may_pass_on(
            &text(x, "answer"),
            &text(x, "text"),
            trust_of(x),
            x["hand"] == true,
            x["others"] != false
        )),
        "yes.saysAll" => json!(x["text"].as_str().is_some_and(yes::says_all)),
        "yes.reached" => {
            json!(x["text"].as_str().is_some_and(|t| yes::reached(x["seen"] == true, x["saidAll"] == true, t)))
        }
        "yes.seen" => seen_json(x),
        // ---------------------------------------------------------------- copies kept before something is replaced (kept.rs)
        rule if rule.starts_with("screen.") => screen_json(rule, x)?,
        "kept.time" => json!(kept::time(strs(&x["names"]), int(x, "now"))),
        // ---------------------------------------------------------------- Home and the Mind (the PC)
        "home.items" => home_items(x),
        "home.countLine" => json!(home::count_line(x["n"].as_u64().unwrap_or(0) as usize)),
        "mind.parts" => mind_parts(x),
        // ---------------------------------------------------------------- triggers and schedules (stateful steps)
        "triggers.dedupe" => {
            let (fresh, state) = triggers::dedupe(&x["state"], &text(x, "key"), int(x, "now"));
            json!({ "fresh": fresh, "state": state })
        }
        "triggers.rate" => {
            let (ok, state) =
                triggers::rate_allow(&x["state"], &text(x, "key"), x["perHour"].as_f64().unwrap_or(0.0), int(x, "now"));
            json!({ "ok": ok, "state": state })
        }
        "triggers.scheduleDue" => {
            let (fire, state) = triggers::schedule_due(&x["state"], opt(&x["schedule"]), int(x, "now"), local);
            json!({ "fire": fire, "state": state })
        }
        "triggers.email" => {
            let (events, state) =
                triggers::email_events(&x["state"], x["messages"].as_array().map_or(&[][..], Vec::as_slice), &x["cfg"]);
            json!({ "events": events, "state": state })
        }
        "triggers.priceStep" => {
            let (events, state) = triggers::price_events(&x["state"], &x["price"], int(x, "now"), &x["cfg"]);
            json!({ "events": events, "state": state })
        }
        "triggers.file" => {
            let (events, state) = triggers::file_events(
                &x["state"],
                x["listing"].as_array().map_or(&[][..], Vec::as_slice),
                int(x, "now"),
                &x["cfg"],
            );
            json!({ "events": events, "state": state })
        }
        "triggers.where" => json!(triggers::where_(&x["bot"], &text(x, "device"))),
        "triggers.awake" => json!(triggers::awake_label(&x["bot"])),
        "triggers.watchable" => json!(triggers::watchable(&text(x, "type"), &text(x, "device"))),
        "triggers.words" => json!(triggers::words(opt(&x["x"]))),
        // ---------------------------------------------------------------- when
        "when.zoneRules" => json!(when::zone_rules()),
        "when.nextOccurrence" => json!(when::next_occurrence(int(x, "ms"), &text(x, "rec"), local)),
        "when.nextAfter" => json!(when::next_after(int(x, "start"), &text(x, "rec"), int(x, "now"), local)),
        "when.format" => {
            let ms = int(x, "ms");
            json!({ "local": when::fmt_local(ms, local), "long": when::fmt_long(ms, local), "relative": when::relative_day(ms, int(x, "now"), local) })
        }
        "when.resolveAny" => {
            match when::resolve(&text(x, "text"), int(x, "now"), local, x["allowPast"].as_bool().unwrap_or(false)) {
                Ok(r) => json!({ "ok": true, "ms": r.ms, "local": r.local, "long": r.long, "relative": r.relative }),
                Err(e) => json!({ "ok": false, "error": e }),
            }
        }
        // ---------------------------------------------------------------- threads
        "threads.clean" => threads::clean_thread(&x["thread"], int(x, "now"), &text(x, "id")),
        "threads.goal" => json!(threads::goal_from(&x["msg"], &bots_list_of(x), x["fromName"].as_str())),
        "threads.turns" => {
            json!({ "botTurns": threads::bot_turns_since_user(&x["thread"]), "pairHops": threads::pair_hops(&x["thread"], &text(x, "a"), &text(x, "b")) })
        }
        // ---------------------------------------------------------------- trade
        "trade.stop" => json!({
            "stopId": trade::stop_id_of(&x["state"]),
            "record": trade::stop_record(&x["state"]),
            "fromOther": trade::stop_from_other(&x["state"], &x["rec"]),
        }),
        "trade.guard" => json!(match trade::guard_of(&x["order"], &x["positions"]) {
            trade::Guard::Yes => "yes",
            trade::Guard::No => "no",
            trade::Guard::Unsure => "unsure",
        }),
        "trade.protects" => json!(trade::protects_position(&x["order"], &x["positions"])),
        "trade.addStop" => json!(trade::add_stop(&x["stops"], &text(x, "id"))),
        "trade.inHours" => {
            json!(trade::in_hours(&x["hours"], x["minuteOfDay"].as_f64().unwrap_or(f64::NAN), &x["isoDay"]))
        }
        "trade.asked" => match trade::asked_order(&x["args"]) {
            Ok(order) => json!({ "order": order }),
            Err(error) => json!({ "error": error }),
        },
        "trade.unknownArgs" => json!(trade::unknown_args(&text(x, "tool"), &x["args"])),
        "trade.plan" => match trade::plan_of(&x["args"], &x["account"], x["now"].as_f64().unwrap_or(f64::NAN)) {
            Ok(plan) => json!({ "plan": plan }),
            Err(error) => json!({ "error": error }),
        },
        "trade.planText" => {
            json!(trade::plan_text(&x["plan"], &text(x, "label"), x["now"].as_f64().unwrap_or(f64::NAN)))
        }
        "trade.held" => trade::held_match(&x["asked"], &x["held"]),
        "trade.rollDay" => trade::roll_day(&x["state"], &text(x, "day"), &x["equity"]),
        "trade.hmac" => json!(trade::hmac_sha256_hex(text(x, "key").as_bytes(), text(x, "data").as_bytes())),
        // ---------------------------------------------------------------- sync
        "sync.stamp" => {
            let mut sent = x["sent"].as_object().cloned().unwrap_or_default();
            let mut dirty = x["dirty"].as_object().cloned().unwrap_or_default();
            let local_recs: Vec<(String, sync::Local)> = x["local"]
                .as_object()
                .map(|o| {
                    o.iter()
                        .map(|(k, l)| {
                            (
                                k.clone(),
                                sync::Local { fp: text(l, "fp"), own_time: l["ownTime"].as_f64().unwrap_or(0.0) },
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            let gone: Vec<(String, f64)> = x["gone"]
                .as_object()
                .map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap_or(0.0))).collect())
                .unwrap_or_default();
            let now = x["now"].as_f64().unwrap_or(0.0);
            sync::stamp(
                &mut sent,
                &mut dirty,
                &local_recs,
                &gone,
                now,
                x["first"].as_bool().unwrap_or(false),
                &strs(&x["skip"]),
                &strs(&x["extraImplicit"]),
            );
            json!({ "sent": sent, "dirty": dirty })
        }
        "sync.mineWins" => json!(sync::mine_wins(
            x["myAt"].as_f64().unwrap_or(0.0),
            &text(x, "me"),
            x["theirAt"].as_f64().unwrap_or(0.0),
            &text(x, "theirDevice")
        )),
        "sync.advance" => {
            let recent: Vec<(f64, f64)> = x["recent"]
                .as_array()
                .map(|a| a.iter().map(|p| (p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0))).collect())
                .unwrap_or_default();
            let (c, keep) =
                sync::advance(x["cursor"].as_f64().unwrap_or(0.0), &recent, x["now"].as_f64().unwrap_or(0.0));
            let n = crate::js::num;
            json!({ "cursor": n(c), "recent": keep.iter().map(|(a, b)| json!([n(*a), n(*b)])).collect::<Vec<_>>() })
        }
        "sync.alreadyTaken" => {
            json!(sync::already_taken(x["seen"].as_f64().unwrap_or(0.0), x["rev"].as_f64().unwrap_or(0.0)))
        }
        "sync.batches" => json!(sync::batches(
            &x["sizes"]
                .as_array()
                .map(|a| a.iter().map(|n| n.as_u64().unwrap_or(0) as usize).collect::<Vec<_>>())
                .unwrap_or_default()
        )),
        "sync.untouched" => json!(sync::untouched_profile(&x["p"])),
        "sync.presenceDue" => {
            json!(sync::presence_due(x["last"].as_f64().unwrap_or(0.0), x["now"].as_f64().unwrap_or(0.0)))
        }
        "sync.fingerprint" => {
            let canon = sync::canonical_text(&text(x, "json"));
            json!({ "canonical": canon, "sha1": canon.as_deref().map(sync::fingerprint) })
        }
        "keyshare.fingerprint" => json!(sync::key_fingerprint(&text(x, "key"))),
        "keyshare.merge" => sync::keys_merge(&x["a"], &x["b"]),
        "keyshare.present" => json!(sync::keys_present(&x["rec"])),
        "keyshare.observe" => {
            sync::keys_observe(&x["rec"], &strs(&x["seen"]), &strs(&x["now"]), x["at"].as_f64().unwrap_or(0.0))
        }
        // ---------------------------------------------------------------- bots v2
        "bots.narrow" => bots::narrow_access(&x["parent"], &x["child"]),
        "bots.cleanBudget" => bots::clean_budget(&x["budget"]),
        "bots.usageToday" => bots::usage_today(&x["u"], &text(x, "day")),
        "bots.agentSlice" => {
            let (calls, ms) =
                bots::agent_slice(x["callsLeft"].as_f64().unwrap_or(0.0), x["msLeft"].as_f64().unwrap_or(0.0));
            json!({ "maxCalls": crate::js::num(calls), "maxMs": crate::js::num(ms) })
        }
        "bots.planText" => json!(bots::plan_text(x["plan"].as_array().map_or(&[][..], Vec::as_slice))),
        "bots.addLog" => bots::add_log(&x["bot"], int(x, "at"), x["mission"].as_str(), &text(x, "text")),
        "bots.dayOf" => json!(bots::day_of(int(x, "ms"), int(x, "offsetMin"))),
        // ---------------------------------------------------------------- the smaller ones
        "plain.reply" => json!(plain::reply(&text(x, "text"))),
        "plain.memory" => json!(plain::memory(&text(x, "text"))),
        "plain.spoken" => json!(plain::spoken(&text(x, "text"))),
        "around.now" => json!(around::now_line(&x["f"])),
        "around.alerts" => json!(
            around::alerts(&x["f"], &x["c"])
                .iter()
                .map(|a| json!({ "key": a.key, "text": a.text }))
                .collect::<Vec<_>>()
        ),
        "around.detail" => json!(around::detail(&x["f"])),
        "mail.htmlToText" => json!(mail::html_to_text(&text(x, "html"))),
        "uishape.row" => uishape::row_with(&text(x, "line"), x["bold"].as_bool().unwrap_or(false))
            .map_or(Value::Null, |r| json!({ "key": r.key, "value": r.value, "tone": r.tone })),
        "attach.chunkStarts" => json!(attach::chunk_starts(&text(x, "text"), x["size"].as_u64().unwrap_or(0) as usize)),
        "link.accept" => json!(link::accept(&x["msg"], &text(x, "me"))),
        "updates.changelog" => json!(
            updates::parse_changelog(&x["changelog"])
                .iter()
                .map(|e| json!({ "version": e.version, "versionCode": crate::js::num(e.version_code), "date": e.date,
                    "released": e.released, "notes": e.notes, "abilities": e.abilities }))
                .collect::<Vec<_>>()
        ),
        "updates.available" => json!(updates::available_message(&x["latest"], &x["installed"], &text(x, "where"))),
        "updates.isNewer" => json!(updates::is_newer(&x["latest"], &x["installed"])),
        "updates.launch" => {
            let (kind, from) =
                updates::launch_state(x["last"].as_str(), &text(x, "current"), x["hadData"].as_bool().unwrap_or(false));
            json!({ "kind": kind, "from": from })
        }
        "updates.message" => json!(updates::updated_message(
            &updates::parse_changelog(&x["changelog"]),
            x["from"].as_str(),
            &text(x, "to"),
            &text(x, "where")
        )),
        "updates.brief" => json!(updates::brief_lines(
            &updates::parse_changelog(&x["changelog"]),
            &x["s"],
            x["now"].as_f64().unwrap_or(0.0)
        )),
        "around.section" => {
            let (lines, seen) = around::section(&x["f"], &x["c"], &strs(&x["seen"]));
            json!({ "lines": lines, "seen": seen })
        }
        "aware.cap" => json!(around::cap(&text(x, "s"), x["max"].as_u64().unwrap_or(2400) as usize)),
        "mail.quote" => json!(mail::quote_for_reply(&text(x, "body"), &x["original"])),
        "mail.replySubject" => json!(mail::reply_subject(&text(x, "s"))),
        "mail.parseId" => {
            mail::parse_id(&text(x, "id")).map_or(Value::Null, |(folder, uid)| json!({ "folder": folder, "uid": uid }))
        }
        "mail.addr" => json!(mail::addr(&text(x, "name"), &text(x, "address"))),
        "mail.error" => json!(mail::friendly_error(
            &text(x, "msg"),
            &text(x, "code"),
            x["authFailed"].as_bool().unwrap_or(false),
            &x["preset"]
        )),
        // ---------------------------------------------------------------- the phone's own: browser, bot files
        "browser.normalizeUrl" => json!(browser::normalize_url(&text(x, "url"))),
        "browser.safeFileName" => {
            json!(browser::safe_file_name(x["raw"].as_str(), x["fallback"].as_str().unwrap_or("download")))
        }
        "browser.nameFromDisposition" => json!(browser::name_from_disposition(x["cd"].as_str())),
        "browser.pageText" => {
            json!(browser::page_text(&x["page"], x["chars"].as_u64().unwrap_or(browser::READ_CHARS as u64) as usize))
        }
        "browser.pick" => {
            let els = browser::parse_elements(&x["elements"]);
            json!(browser::pick(&text(x, "target"), &els).map(|e| e.n))
        }
        "browser.approval" => json!(browser::approval(
            &text(x, "tool"),
            &browser_args(&x["args"]),
            x["label"].as_str(),
            x["inForm"].as_bool().unwrap_or(false),
            &text(x, "site"),
            &signals(&x["signals"])
        )),
        "browser.money" => {
            let sg = signals(&x["signals"]);
            json!({ "moneyRisk": browser::money_risk(&text(x, "tool"), &sg), "paymentPage": browser::payment_page(&sg), "riskText": browser::risk_text(x["label"].as_str(), &sg) })
        }
        "browser.host" => json!(browser::host(&text(x, "url"))),
        "files.fileName" => json!(bot_files::file_name(x["name"].as_str(), x["fallbackExt"].as_str().unwrap_or("txt"))),
        "files.freshName" => json!(bot_files::fresh_name(&text(x, "name"), &strs(&x["existing"]))),
        "files.size" => json!(bot_files::size(int(x, "n"))),
        "files.cleanSpec" => {
            bot_files::clean_spec(&text(x, "title"), &text(x, "intro"), opt(&x["tables"]), opt(&x["charts"]))
        }
        "files.pageHtml" => json!(bot_files::page_html(&text(x, "template"), &x["spec"])),
        "files.parseCsv" => json!(bot_files::parse_csv(&text(x, "text"))),
        "files.toCsv" => json!(bot_files::to_csv(&rows_of(&x["rows"]))),
        "files.xlsxFiles" => json!(
            bot_files::xlsx_files(&sheets_of(&x["sheets"])).iter().map(|(n, d)| json!([n, d])).collect::<Vec<_>>()
        ),
        "files.sheetsFrom" => json!(
            bot_files::sheets_from(&text(x, "title"), &x["args"])
                .iter()
                .map(|(n, r)| json!({ "name": n, "rows": r }))
                .collect::<Vec<_>>()
        ),
        "files.footer" => json!(bot_files::footer(&strs(&x["made"]))),
        "files.split" => json!(
            bot_files::split(&text(x, "md"))
                .iter()
                .map(|p| match p {
                    bot_files::Part::Text(t) => json!({ "text": t }),
                    bot_files::Part::Table(r) => json!({ "table": r }),
                })
                .collect::<Vec<_>>()
        ),
        "templates.instantiate" => {
            let o = &x["opts"];
            let opts = templates::Opts {
                name: s(&o["name"]),
                schedule: s(&o["schedule"]),
                goal: s(&o["goal"]),
                extra_instructions: s(&o["extraInstructions"]),
                created_by: s(&o["createdBy"]),
            };
            templates::instantiate(&x["template"], &opts, int(x, "now"), &text(x, "id"), local)
        }
        "templates.validate" => {
            json!(templates::validate(x["templates"].as_array().map_or(&[][..], Vec::as_slice), int(x, "now")))
        }
        "projects.checkPlan" => {
            let files = strs(&x["files"]);
            json!(projects::check_plan(&|n| files.iter().any(|f| f == n), x["check"].as_str()))
        }
        "projects.tail" => json!(projects::tail(&text(x, "text"), x["max"].as_u64().unwrap_or(12_000) as usize)),
        other => return Err(format!("no rule {other:?} in this version of the core")),
    })
}

/// [`call`] with JSON text in and out (what crosses to the phone).
pub fn call_json(rule: &str, args_json: &str) -> Result<String, String> {
    let args: Value = serde_json::from_str(args_json).map_err(|e| format!("{rule}: the arguments aren't JSON: {e}"))?;
    call(rule, &args).map(|v| v.to_string())
}
