//! Rust can't place an order in this build, by construction (`docs/rewrite/phase-6.md`). This test reads the crate's
//! own source and checks the construction holds:
//!
//! 1. Every exchange path written anywhere in the crate's source is a read (or the ProjectX sign-in). No order
//!    endpoint's path exists in the crate, so no code here can address one.
//! 2. The one function that makes a URL takes its path as `&'static str` (a fixed string, never text built at run
//!    time), and every request is made through it, in one file: `net.rs`.
//! 3. `net.rs`, the only module that touches the network, never mentions an order (`Mutation`, `MutOp`).
//! 4. An order action (`MutOp`) has no path: its only text is its name.
//! 5. The only way an order gets an answer is `Reads::recorded_reply`, whose default is "none"; the only
//!    implementation that overrides it is the shadow's tape (a recording of what Kotlin already did).
//!
//! `atlas-ffi`'s `tests/p6_no_order_path.rs` checks the same on the shipped library's bytes.

#![allow(missing_docs, clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use atlas_trade::wire::ReadOp;

fn sources() -> Vec<(PathBuf, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut out = Vec::new();
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "rs") {
            out.push((p.clone(), std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n")));
        }
    }
    assert!(out.len() >= 9, "found the crate's source files: {}", out.len());
    out
}

/// Every `/v5/<a>/<b>` and `/api/<A>/<B>` in the text (letters and dashes).
fn exchange_paths(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for prefix in ["/v5/", "/api/"] {
        let mut from = 0;
        while let Some(i) = text[from..].find(prefix) {
            let start = from + i;
            let rest = &text[start + prefix.len()..];
            let seg = |s: &str| s.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).unwrap_or(s.len());
            let a = seg(rest);
            if a > 0 && rest[a..].starts_with('/') {
                let b = seg(&rest[a + 1..]);
                if b > 0 {
                    found.push(format!("{prefix}{}/{}", &rest[..a], &rest[a + 1..a + 1 + b]));
                }
            }
            from = start + prefix.len();
        }
    }
    found
}

#[test]
fn every_exchange_path_in_the_crate_is_a_read() {
    let reads: Vec<&str> = ReadOp::ALL.iter().map(|op| op.path()).chain(["/api/Auth/loginKey"]).collect();
    let mut seen = 0;
    for (file, text) in sources() {
        for p in exchange_paths(&text) {
            seen += 1;
            assert!(reads.contains(&p.as_str()), "{}: {p} is not a read endpoint", file.display());
        }
    }
    assert!(seen >= ReadOp::ALL.len(), "the scan finds the read paths themselves ({seen})");
    // and the scanner does see an order path when one is there
    assert_eq!(exchange_paths("x \"/v5/order/create\" y /api/Order/place"), ["/v5/order/create", "/api/Order/place"]);
}

#[test]
fn requests_are_made_in_one_place_from_fixed_paths() {
    for (file, text) in sources() {
        let name = file.file_name().unwrap().to_string_lossy().to_string();
        // the shipped code: comments and the test module left out
        let shipped = text.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
        let code: String = shipped.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        let makes_requests = [".get(", ".post(", ".put(", ".patch(", ".delete(", ".request("]
            .iter()
            .any(|m| code.lines().any(|l| l.contains(m) && (l.contains("client") || l.contains("self.url"))));
        if name != "net.rs" {
            assert!(!makes_requests && !code.contains("reqwest"), "{name} talks to the network");
            continue;
        }
        assert!(code.contains("fn url(&self, path: &'static str, query: &str) -> String"), "the one URL maker");
        assert!(
            code.contains("let url = self.url(path, query);") && !code.contains("client()"),
            "requests come from url()"
        );
        for l in code.lines().filter(|l| [".get(", ".post("].iter().any(|m| l.contains(m)) && !l.contains("stand_in")) {
            if l.contains("client") || l.contains("http::") || l.trim_start().starts_with('.') {
                assert!(
                    l.contains("self.url(") || l.contains("http::get(&url)") || l.contains("http::post(&url)"),
                    "a request not made through url(): {l}"
                );
            }
        }
        assert!(!code.contains("Mutation") && !code.contains("MutOp"), "net.rs never mentions an order");
    }
}

#[test]
fn an_order_has_a_name_and_no_path() {
    let wire = sources().into_iter().find(|(p, _)| p.ends_with("wire.rs")).unwrap().1;
    let start = wire.find("impl MutOp {").unwrap();
    let end = start + wire[start..].find("\n}\n").unwrap();
    let block: String =
        wire[start..end].lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    assert!(!block.contains("fn path") && !block.contains("\"/"), "MutOp must not carry a path:\n{block}");
    let overrides: Vec<String> = sources()
        .into_iter()
        .filter(|(_, t)| t.contains("fn recorded_reply(&mut self"))
        .map(|(p, _)| p.file_name().unwrap().to_string_lossy().to_string())
        .collect();
    assert!(overrides.iter().all(|n| n == "tape.rs" || n == "wire.rs"), "only the tape answers orders: {overrides:?}");
}
