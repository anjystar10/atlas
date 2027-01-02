//! The Atlas Mind (what it is made of, and its shape) and Home's list, against the PC's JavaScript
//! (`tools/mind-fixtures.json`, written by `desktop/test/make-mind-fixtures.mjs`).

#![allow(missing_docs, clippy::cast_possible_truncation, clippy::cast_precision_loss, clippy::cast_sign_loss)]

mod common;
use atlas_rules::home::{self, Stand};
use atlas_rules::mind::{self, Account, Bot, Device, Job, LINE, POINT, Source, Task};
use common::{Report, cases, fixture, strs};
use serde_json::{Value, json};

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
fn list<T>(v: &Value, f: impl Fn(&Value) -> T) -> Vec<T> {
    v.as_array().map(|a| a.iter().map(f).collect()).unwrap_or_default()
}
fn waits(state: &Value) -> bool {
    matches!(state.as_str(), Some("awaiting_approval" | "awaiting_answer" | "needs_review"))
}

fn source(s: &Value) -> Source {
    Source {
        memories: match s["memories"].as_u64() {
            Some(n) => (0..n).map(|i| format!("Memory {i}")).collect(),
            None => strs(&s["memories"]),
        },
        tasks: list(&s["tasks"], |t| Task {
            title: text(&t["title"]),
            open: matches!(t["status"].as_str(), Some("planned" | "confirmed")),
            start_at: t["startAt"].as_f64(),
            when: text(&t["when"]),
        }),
        bots: list(&s["bots"], |b| Bot { id: text(&b["id"]), name: text(&b["name"]) }),
        jobs: list(&s["jobs"], |j| Job {
            bot: text(&j["specialist"]),
            helper: j["parent"].is_string(),
            waiting: waits(&j["state"]),
            running: j["state"] == "running",
        }),
        accounts: list(&s["accounts"], |a| Account { name: text(&a["name"]), mode: text(&a["mode"]) }),
        devices: list(&s["devices"], |d| Device { name: text(&d["name"]), online: d["online"] == true }),
        apps: list(&s["apps"], |a| text(&a["name"])),
    }
}

#[test]
fn the_mind_holds_the_same_things() {
    let fx = fixture("mind-fixtures.json");
    let mut r = Report::default();
    for (i, c) in cases(&fx, "parts").iter().enumerate() {
        let got = mind::parts_from(&source(&c["src"]));
        r.eq(&format!("{i} shape"), &c["shape"], &json!(mind::shape_of(&got)));
        for (want, p) in cases(c, "out").iter().zip(&got) {
            let items: Vec<Value> = (p.items.iter().take(5))
                .zip(cases(want, "items"))
                // JavaScript leaves out the note where there can't be one
                .map(|(x, w)| {
                    if w.get("note").is_some() || !x.note.is_empty() {
                        json!({ "title": x.title, "note": x.note })
                    } else {
                        json!({ "title": x.title })
                    }
                })
                .collect();
            let same =
                json!({ "id": p.part.id, "count": p.items.len(), "items": items, "busy": p.busy, "needs": p.needs });
            r.eq(&format!("{i} {}", p.part.id), want, &same);
        }
    }
    r.done("mind: parts");
}

/// Close enough to be the same dot on any screen.
fn near(want: &Value, got: f64, within: f64) -> bool {
    want.as_f64().is_some_and(|w| (w - got).abs() <= within)
}

fn columns(r: &mut Report, label: &str, want: &Value, got: &[f32], width: usize) {
    let rows = got.len() / width;
    r.eq(&format!("{label}: how many"), &want["rows"], &json!(rows));
    for (k, sum) in cases(want, "sums").iter().enumerate() {
        let total: f64 = got.iter().skip(k).step_by(width).map(|x| f64::from(*x)).sum();
        r.check(near(sum, total, 0.11), || format!("  {label}: column {k} adds up to {total}, want {sum}"));
    }
    for (i, row) in cases(want, "every97").iter().enumerate() {
        let mine = got.get(i * 97 * width..(i * 97 + 1) * width).unwrap_or_default();
        let ok = row
            .as_array()
            .is_some_and(|w| w.len() == mine.len() && w.iter().zip(mine).all(|(a, b)| near(a, f64::from(*b), 2e-4)));
        r.check(ok, || format!("  {label}: number {} is {mine:?}, want {row}", i * 97));
    }
}

#[test]
fn the_mind_has_the_same_shape() {
    let fx = fixture("mind-fixtures.json");
    let mut r = Report::default();
    for c in cases(&fx, "shapes") {
        let counts: Vec<usize> = list(&c["counts"], |n| n.as_u64().unwrap_or(0) as usize);
        let got = mind::build(counts.as_slice().try_into().expect("six counts"), c["mini"] == true);
        let label = format!("{counts:?} mini {}", c["mini"]);
        columns(&mut r, &format!("{label} points"), &c["points"], &got.points, POINT);
        columns(&mut r, &format!("{label} lines"), &c["lines"], &got.lines, LINE);
        for (i, (want, p)) in cases(c, "places").iter().zip(&got.places).enumerate() {
            r.eq(&format!("{label} place {i}"), &want["nodes"], &json!(p.nodes.len()));
            let at = cases(want, "at").iter().zip(p.at).all(|(w, g)| near(w, g, 2e-4));
            let last = p.nodes.last().copied().unwrap_or_default();
            let last = cases(want, "last").iter().zip(last).all(|(w, g)| near(w, g, 2e-4));
            r.check(at && last, || format!("  {label} place {i}: {:?}, want {want}", p.at));
        }
        r.eq(&format!("{label} places"), &json!(6), &json!(got.places.len()));
    }
    r.done("mind: shape");
}

/// Remembering one more thing changes the memories' cluster and nothing else.
#[test]
fn one_more_thing_doesnt_rearrange_the_others() {
    let a = mind::build(&[3, 2, 5, 1, 2, 4], false);
    let b = mind::build(&[4, 2, 5, 1, 2, 4], false);
    assert_ne!(a.places[0], b.places[0]);
    assert_eq!(a.places[1..], b.places[1..]);
}

#[test]
fn home_puts_the_same_things_first() {
    let fx = fixture("mind-fixtures.json");
    let mut r = Report::default();
    for (i, c) in cases(&fx, "home").iter().enumerate() {
        let now = c["now"].as_f64().unwrap_or(0.0);
        let jobs = list(&c["jobs"], |j| home::Job {
            id: text(&j["id"]),
            helper: j["parent"].is_string(),
            who: text(&j["who"]),
            goal: text(&j["goal"]),
            stand: match j["state"].as_str() {
                Some("awaiting_approval") => {
                    Stand::Approval { what: text(&j["approval"]["what"]), token: text(&j["token"]) }
                }
                Some("awaiting_answer") => Stand::Question(text(&j["question"])),
                Some("needs_review") => Stand::Check,
                Some("completed") => Stand::Done,
                _ => Stand::Other,
            },
            updated_at: j["updatedAt"].as_f64().unwrap_or(0.0),
        });
        let tasks = list(&c["tasks"], |t| home::Task {
            id: text(&t["id"]),
            title: text(&t["title"]),
            start_at: t["startAt"].as_f64(),
        });
        let got = home::items(&jobs, &tasks, now, home::MAX, |ms| format!("at {}", (ms - now) / 3_600_000.0));
        let got: Vec<Value> = got
            .iter()
            .map(|x| {
                let mut v = json!({ "kind": x.kind.as_str(), "id": x.id, "title": x.title, "note": x.note });
                if x.kind == home::Kind::Approval {
                    v["token"] = json!(x.token);
                }
                v
            })
            .collect();
        r.eq(&format!("home {i}"), &c["out"], &json!(got));
    }
    for c in cases(&fx, "counts") {
        r.eq("count line", &c[1], &json!(home::count_line(c[0].as_u64().unwrap_or(0) as usize)));
    }
    r.done("home");
}
