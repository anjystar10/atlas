//! A whole mission on the real `atlas-brain`, over HTTP to a stand-in service on this machine.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::many_single_char_names)]

mod common;
use atlas_agents::brain::{BrainModel, Keys};
use atlas_agents::host::{Device, MemDisk, SystemClock};
use atlas_agents::{DeployOpts, Turn};
use atlas_brain::{Provider, Style};
use atlas_core::Secret;
use common::*;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Answers like an OpenAI-style service: `dead…` keys are refused; others get a search first, then a report.
async fn service(seen: Arc<Mutex<Vec<(String, Value)>>>) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut c, _)) = l.accept().await {
            let seen = seen.clone();
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let (head, body) = loop {
                    let mut b = [0u8; 16_384];
                    let n = c.read(&mut b).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&b[..n]);
                    let t = String::from_utf8_lossy(&buf).into_owned();
                    let Some((h, rest)) = t.split_once("\r\n\r\n") else { continue };
                    let low = h.to_lowercase();
                    let len: usize = low
                        .split("content-length: ")
                        .nth(1)
                        .and_then(|x| x.lines().next()?.trim().parse().ok())
                        .unwrap_or(0);
                    if rest.len() >= len {
                        break (h.to_owned(), rest.to_owned());
                    }
                };
                let key = head
                    .lines()
                    .find_map(|x| x.split_once("Bearer ").map(|k| k.1.trim().to_owned()))
                    .unwrap_or_default();
                let body: Value = serde_json::from_str(&body).unwrap();
                let searched = body["messages"].as_array().unwrap().iter().any(|m| m["role"] == "tool");
                seen.lock().unwrap().push((key.clone(), body));
                let f = |name: &str, args: Value| {
                    json!({"choices": [{"finish_reason": "tool_calls", "message": {"role": "assistant", "content": null,
                    "tool_calls": [{"id": "c1", "type": "function", "function": {"name": name, "arguments": args.to_string()}}]}}]})
                };
                let (code, out) = if key.starts_with("dead") {
                    ("401 Unauthorized", json!({"error": {"message": "Incorrect API key provided"}}))
                } else if searched {
                    ("200 OK", f("finish", json!({"report": "Found it."})))
                } else {
                    ("200 OK", f("web_search", json!({"query": "it"})))
                };
                let out = out.to_string();
                let r = format!(
                    "HTTP/1.1 {code}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{out}",
                    out.len()
                );
                let _ = c.write_all(r.as_bytes()).await;
            });
        }
    });
    url
}

struct Pool {
    services: Vec<Provider>,
    keys: Vec<(&'static str, &'static str)>,
    rested: Mutex<Vec<(String, u16)>>,
}

impl Keys for Pool {
    fn active(&self) -> Option<Provider> {
        self.services.first().cloned()
    }
    fn service(&self, id: &str) -> Option<Provider> {
        self.services.iter().find(|p| p.id == id).cloned()
    }
    fn ready_key(&self, service: &str, except: &str) -> Option<Secret<String>> {
        let rested = self.rested.lock().unwrap();
        self.keys
            .iter()
            .find(|k| k.0 == service && k.1 != except && !rested.iter().any(|r| r.0 == k.1))
            .map(|k| Secret::new(k.1.to_owned()))
    }
    fn rest(&self, _service: &str, key: &str, code: u16, _problem: &str, _wait_ms: u64) {
        self.rested.lock().unwrap().push((key.into(), code));
    }
    fn worked(&self, _service: &str, _key: &str) {}
    fn fallback(&self, except: &str) -> Option<Provider> {
        self.services.iter().find(|p| p.id != except && self.ready_key(&p.id, "").is_some()).cloned()
    }
    fn dont_switch(&self) -> bool {
        false
    }
}

async fn mission(
    keys: Vec<(&'static str, &'static str)>,
) -> (atlas_agents::Job, Vec<String>, Vec<(String, u16)>, Vec<(String, Value)>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let url = service(seen.clone()).await;
    let mut a = atlas_brain::catalog::built_in().into_iter().find(|p| p.style == Style::OpenAi).unwrap();
    a.base_url = url;
    (a.id, a.name) = ("a".into(), "First".into());
    let mut b = a.clone();
    (b.id, b.name) = ("b".into(), "Second".into());
    let pool = Arc::new(Pool { services: vec![a, b], keys, rested: Mutex::new(Vec::new()) });
    let mut f = Fake::new(Device::Pc, |_| Ok(Turn::default()));
    f.brain = Some(BrainModel::new(pool.clone(), Arc::new(SystemClock)));
    let w = world(f, Arc::new(MemDisk::new()), false);
    w.engine.init().await.unwrap();
    let j = w.engine.deploy("Find it", "", DeployOpts::default());
    settle(&w).await;
    let ran = ran(&w).into_iter().map(|r| r.0).collect();
    let rested = pool.rested.lock().unwrap().clone();
    let seen = seen.lock().unwrap().clone();
    (w.engine.job(&j.id).unwrap(), ran, rested, seen)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_dead_key_is_passed_over_and_the_mission_finishes() {
    let (j, ran, rested, seen) = mission(vec![("a", "dead-1"), ("a", "good-1")]).await;
    assert_eq!(j.state, "completed", "{:?} {:?}", j.error, j.steps);
    assert_eq!(j.report.as_deref(), Some("Found it."));
    assert_eq!(ran, ["web_search"]);
    assert_eq!(rested, [("dead-1".to_owned(), 401)]);
    assert_eq!(
        seen.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(),
        ["dead-1", "good-1", "good-1"],
        "it stays on the good key"
    );
    let last = seen[2].1["messages"].as_array().unwrap();
    assert!(last.iter().any(|m| m["role"] == "tool" && m["content"].as_str().unwrap().contains("web_search result")));
    assert!(!format!("{:?}", j.to_value()).contains("good-1"), "no key in the journal");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_every_key_of_a_service_dead_the_next_service_carries_on() {
    let (j, _, rested, _) = mission(vec![("a", "dead-1"), ("b", "good-2")]).await;
    assert_eq!(j.state, "completed", "{:?} {:?}", j.error, j.steps);
    assert_eq!(j.provider.as_deref(), Some("Second"));
    assert!(j.steps.contains(&"Switched to Second".to_owned()));
    assert_eq!(rested, [("dead-1".to_owned(), 401)]);
}
