//! `tools/threads-fixtures.json` (made by desktop/test/make-thread-fixtures.mjs from threadcore.js) through the Rust
//! rules: mentions, who starts, the turn limits, cleaning, transcripts and goals.

#![allow(
    missing_docs,
    clippy::cast_possible_truncation,
    clippy::many_single_char_names,
    clippy::type_complexity,
    clippy::uninlined_format_args
)]

mod common;
use atlas_rules::threads as t;
use common::{Report, cases, fixture};
use serde_json::{Value, json};

#[test]
fn threads_match_every_case() {
    let fx = fixture("threads-fixtures.json");
    let bots = cases(&fx, "bots");
    let mut r = Report::default();
    let l = &fx["limits"];
    r.check(
        l["MAX_MESSAGES"] == json!(t::MAX_MESSAGES)
            && l["MAX_TEXT"] == json!(t::MAX_TEXT)
            && l["MAX_BOT_TURNS"] == json!(t::MAX_BOT_TURNS)
            && l["MAX_PAIR_HOPS"] == json!(t::MAX_PAIR_HOPS)
            && l["MAX_PARTICIPANTS"] == json!(t::MAX_PARTICIPANTS),
        || format!("  limits {l}"),
    );
    for c in cases(&fx, "mentions") {
        let text = c["text"].as_str().unwrap();
        r.eq(&format!("mentions {text:?}"), &c["out"], &json!(t::mentions_in(text, bots)));
        r.eq(&format!("stripped {text:?}"), &c["stripped"], &json!(t::strip_mentions(text, bots)));
    }
    for c in cases(&fx, "decide") {
        let d = t::decide(&c["thread"], &c["msg"], bots);
        r.eq(
            &format!("decide {}", c["name"]),
            &c["out"],
            &json!({ "starts": d.starts, "waiting": d.waiting, "hint": d.hint }),
        );
    }
    for c in cases(&fx, "clean") {
        let got = t::clean_thread(&c["in"], c["now"].as_i64().unwrap_or(0), c["id"].as_str().unwrap_or(""));
        r.eq(&format!("clean {}", c["in"]), &c["out"], &got);
    }
    for c in cases(&fx, "transcript") {
        r.eq(
            &format!("transcript max {}", c["max"]),
            &c["out"],
            &json!(t::transcript(&c["thread"], bots, c["max"].as_u64().unwrap() as usize)),
        );
    }
    for c in cases(&fx, "goal") {
        r.eq(&format!("goal {}", c["msg"]), &c["out"], &json!(t::goal_from(&c["msg"], bots, c["fromName"].as_str())));
    }
    let tu = &fx["turns"];
    r.eq("botTurns", &tu["botTurns"], &json!(t::bot_turns_since_user(&tu["thread"])));
    r.eq("pairHops", &tu["pairHops"], &json!(t::pair_hops(&tu["thread"], "bot-reels", "sp-research")));
    let _: &Value = &fx;
    r.done("threads");
}
