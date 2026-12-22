//! Crypto vectors, both ways: Rust opens what the PC (WebCrypto) and the phone (the JVM's AES-GCM) sealed, and writes
//! `tools/rust-crypto-vectors.json`, which the PC's tests (`desktop/test/rustvectors.test.mjs`) and the phone's
//! (`RustSyncTest.kt`) open. The Rust vectors use fixed IVs, so the file is the same on every run; this test fails if
//! the committed file differs from what Rust writes now (run with `ATLAS_WRITE_VECTORS=1` to rewrite it).

// test helpers stop loudly on a broken fixture, as the tests themselves do
#![allow(clippy::unwrap_used, clippy::expect_used)]

use atlas_core::Secret;
use atlas_sync::{LinkKey, owner};
use serde_json::{Value, json};

fn tools(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools").join(name)
}

fn load(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(tools(name)).unwrap()).unwrap()
}

#[test]
fn opens_what_the_pc_and_the_phone_seal() {
    let fx = load("sync-fixtures.json");
    let code = Secret::from(fx["code"].as_str().unwrap());
    assert_eq!(owner(&code), fx["owner"].as_str().unwrap());
    let k = LinkKey::new(&code);
    let plain = fx["plain"].as_str().unwrap();
    assert_eq!(k.decrypt(fx["fromPc"].as_str().unwrap()).unwrap(), plain, "the PC's WebCrypto payload");
    assert_eq!(k.decrypt(fx["fromPhoneJava"].as_str().unwrap()).unwrap(), plain, "the phone's JVM payload");
}

#[test]
fn opens_the_pcs_link_message() {
    let fx = load("link-fixtures.json");
    let code = Secret::from(fx["code"].as_str().unwrap());
    assert_eq!(owner(&code), fx["owner"].as_str().unwrap());
    let m: Value =
        serde_json::from_str(&LinkKey::new(&code).decrypt(fx["ciphertext"].as_str().unwrap()).unwrap()).unwrap();
    assert_eq!(m, fx["message"]);
}

/// The Rust side's vectors: several texts (ASCII, every UTF-8 width, JSON a record would hold, empty, long).
fn rust_vectors() -> Value {
    let code = "ATLS-ABCD-EFGH-JKMN-PQRS-TV23";
    let secret = Secret::from(code);
    let k = LinkKey::new(&secret);
    let texts = [
        "{\"id\":\"m1\",\"text\":\"Pick up my sister — Thursday 4pm ✓ “quoted” 😀\",\"at\":1794383165120}".to_owned(),
        String::new(),
        "plain ascii".to_owned(),
        "ünïcødé 漢字 العربية עברית हिन्दी 👨‍👩‍👧‍👦".to_owned(),
        format!("{{\"id\":\"c1\",\"user\":false,\"text\":\"{}\"}}", "x".repeat(5000)),
    ];
    let cases: Vec<Value> = texts
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let mut iv = [0u8; 12];
            for (j, b) in iv.iter_mut().enumerate() {
                *b = u8::try_from((i * 31 + j * 7) % 256).unwrap();
            }
            json!({"plain": t, "payload": k.encrypt_with_iv(t, iv)})
        })
        .collect();
    json!({
        "_about": "Written by rust/crates/atlas-sync/tests/vectors.rs (ATLAS_WRITE_VECTORS=1). The PC (desktop/test/rustvectors.test.mjs) and the phone (RustSyncTest.kt) must open every payload to its plain text.",
        "code": code,
        "owner": owner(&secret),
        "cases": cases,
    })
}

#[test]
fn rust_vectors_are_current_and_open() {
    let want = rust_vectors();
    let path = tools("rust-crypto-vectors.json");
    if std::env::var_os("ATLAS_WRITE_VECTORS").is_some() {
        std::fs::write(&path, serde_json::to_string_pretty(&want).unwrap() + "\n").unwrap();
    }
    let have = load("rust-crypto-vectors.json");
    assert_eq!(have, want, "tools/rust-crypto-vectors.json is stale: run with ATLAS_WRITE_VECTORS=1");
    let k = LinkKey::new(&Secret::from(have["code"].as_str().unwrap()));
    for c in have["cases"].as_array().unwrap() {
        assert_eq!(k.decrypt(c["payload"].as_str().unwrap()).unwrap(), c["plain"].as_str().unwrap());
    }
}
