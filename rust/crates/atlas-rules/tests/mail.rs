//! `tools/mail-fixtures.json` (made by desktop/test/make-mail-fixtures.js from mailtext.js) through the Rust rules.

#![allow(missing_docs)]

mod common;
use atlas_rules::mail as m;
use common::{Report, cases, fixture};
use serde_json::{Value, json};

#[test]
fn mail_text_matches_every_case() {
    let fx = fixture("mail-fixtures.json");
    let mut r = Report::default();
    for c in cases(&fx, "htmlToText") {
        r.eq(&format!("htmlToText {}", c["in"]), &c["out"], &json!(m::html_to_text(c["in"].as_str().unwrap())));
    }
    for c in cases(&fx, "stripQuoted") {
        let (text, hidden) = m::strip_quoted(c["in"].as_str().unwrap());
        r.eq(&format!("stripQuoted {}", c["in"]), &c["out"], &json!({ "text": text, "hidden": hidden }));
    }
    for c in cases(&fx, "quoteForReply") {
        r.eq(
            &format!("quoteForReply {}", c["body"]),
            &c["out"],
            &json!(m::quote_for_reply(c["body"].as_str().unwrap(), &c["original"])),
        );
    }
    for c in cases(&fx, "replySubject") {
        r.eq(&format!("replySubject {}", c["in"]), &c["out"], &json!(m::reply_subject(c["in"].as_str().unwrap())));
    }
    for c in cases(&fx, "parseQuery") {
        r.eq(&format!("parseQuery {}", c["in"]), &c["out"], &m::parse_query(c["in"].as_str().unwrap()));
    }
    for c in cases(&fx, "presetFor") {
        r.eq(&format!("presetFor {}", c["in"]), &c["out"], &m::preset_for(c["in"].as_str().unwrap()));
    }
    for c in cases(&fx, "parseId") {
        let got = m::parse_id(c["in"].as_str().unwrap())
            .map_or(Value::Null, |(folder, uid)| json!({ "folder": folder, "uid": uid }));
        r.eq(&format!("parseId {}", c["in"]), &c["out"], &got);
    }
    for c in cases(&fx, "splitAddresses") {
        r.eq(&format!("splitAddresses {}", c["in"]), &c["out"], &json!(m::split_addresses(c["in"].as_str().unwrap())));
    }
    for c in cases(&fx, "addr") {
        let a = &c["in"];
        r.eq(
            &format!("addr {a}"),
            &c["out"],
            &json!(m::addr(a["name"].as_str().unwrap_or(""), a["address"].as_str().unwrap_or(""))),
        );
    }
    r.done("mail text");
}
