//! The real HTTP transport against a local server that answers slowly (P2-R6): an answer that keeps moving succeeds
//! however long it takes in total (as the phone's per-read `readTimeout` allows), a silent server fails within the idle
//! time, and an error status keeps the words sync's problem text needs.

// test helpers stop loudly on a broken fixture, as the tests themselves do
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

use atlas_sync::cloud::{Cloud, CloudError, HttpCloud};
use serde_json::json;

/// A one-request server: reads the request, sends `head`, then each piece of `chunks` after `gap` (chunked body).
fn serve(head: &'static str, chunks: Vec<&'static str>, gap: Duration, then_hold: Duration) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut buf = Vec::new();
        let mut b = [0u8; 4096];
        // read the headers and the body (Content-Length)
        loop {
            let n = s.read(&mut b).unwrap();
            buf.extend_from_slice(&b[..n]);
            if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&buf[..end]).to_lowercase();
                let len: usize = head
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse().unwrap()))
                    .unwrap_or(0);
                while buf.len() < end + 4 + len {
                    let n = s.read(&mut b).unwrap();
                    buf.extend_from_slice(&b[..n]);
                }
                break;
            }
        }
        s.write_all(head.as_bytes()).unwrap();
        for c in chunks {
            std::thread::sleep(gap);
            if s.write_all(format!("{:x}\r\n{c}\r\n", c.len()).as_bytes()).is_err() {
                return;
            }
        }
        std::thread::sleep(then_hold);
        let _ = s.write_all(b"0\r\n\r\n");
    });
    format!("http://{addr}")
}

const OK_CHUNKED: &str = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n";

#[test]
fn a_slow_answer_that_keeps_moving_succeeds_past_the_old_total_limit() {
    // the reviewer's reproduction: a valid answer arriving in pieces 2.75 s apart, 33 s in all. The 4a84821 transport
    // had a 30 s total deadline and failed this as "offline" every time; 0.12's per-read timeout lets it through.
    let mut pieces = vec![" "; 11];
    pieces.push("[]");
    let base = serve(OK_CHUNKED, pieces, Duration::from_millis(2750), Duration::ZERO);
    let cloud = HttpCloud::new(&base, "k");
    let t0 = Instant::now();
    let got = cloud.rpc("sync_pull", &json!({"p_since": 0}), Duration::ZERO).unwrap();
    assert_eq!(got.trim(), "[]");
    assert!(t0.elapsed() > Duration::from_secs(30), "{:?}", t0.elapsed());
}

#[test]
fn a_silent_cloud_fails_within_the_idle_time() {
    let base = serve(OK_CHUNKED, vec!["["], Duration::ZERO, Duration::from_secs(8));
    let cloud = HttpCloud::with_idle(&base, "k", Duration::from_secs(1));
    let t0 = Instant::now();
    assert_eq!(cloud.rpc("sync_pull", &json!({}), Duration::ZERO), Err(CloudError::Unreachable));
    assert!(t0.elapsed() < Duration::from_secs(4), "{:?}", t0.elapsed());
}

#[test]
fn an_error_status_keeps_its_words_scrubbed() {
    let head = "HTTP/1.1 540 Paused\r\nTransfer-Encoding: chunked\r\n\r\n";
    let base = serve(head, vec!["Project paused (key AIzaSyLEAKED123)"], Duration::ZERO, Duration::ZERO);
    let err = HttpCloud::new(&base, "k").rpc("sync_time", &json!({}), Duration::ZERO).unwrap_err();
    assert_eq!(err.status(), 540);
    assert!(err.body().contains("Project paused") && !err.body().contains("LEAKED"), "{}", err.body());
}

#[test]
fn nothing_listening_is_unreachable() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    drop(l);
    let err = HttpCloud::new(&format!("http://{addr}"), "k").rpc("sync_time", &json!({}), Duration::ZERO).unwrap_err();
    assert_eq!(err, CloudError::CantConnect, "nothing was sent: the phone may try its own client");
}

#[test]
fn a_connection_that_breaks_after_the_request_isnt_mistaken_for_never_sent() {
    // the server took the request, then hung up without an answer: another client must not send it again
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let _ = s.read(&mut [0u8; 4096]);
    });
    let err = HttpCloud::new(&format!("http://{addr}"), "k").rpc("sync_push2", &json!({}), Duration::ZERO).unwrap_err();
    assert_eq!(err, CloudError::Unreachable);
}

#[test]
fn a_server_that_isnt_https_gets_no_request() {
    // the TLS handshake can't finish: nothing of the request may reach it, and it counts as never sent
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let got = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut b = [0u8; 8192];
        let n = s.read(&mut b).unwrap();
        s.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n").unwrap();
        b[..n].to_vec()
    });
    let err = HttpCloud::new(&format!("https://{addr}"), "KEY-CANARY").rpc(
        "sync_push2",
        &json!({"p": "BODY-CANARY"}),
        Duration::ZERO,
    );
    assert_eq!(err, Err(CloudError::CantConnect));
    let seen = String::from_utf8_lossy(&got.join().unwrap()).into_owned();
    assert!(!seen.contains("CANARY"), "only the TLS hello");
}

#[test]
fn a_connection_that_hangs_counts_as_never_sent_for_device_link_too() {
    // P2-R17's reproduction: the server accepts and never answers the TLS hello, so no request can have left. At
    // adf238d Device Link's 9 s ran out before the 15 s for connecting, and it said "sent, no answer".
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        let held: Vec<_> = l.incoming().collect();
        drop(held);
    });
    let t0 = Instant::now();
    let err = HttpCloud::with_idle(&format!("https://{addr}"), "k", HttpCloud::LINK_IDLE).rpc(
        "link_send",
        &json!({}),
        Duration::ZERO,
    );
    assert_eq!(err, Err(CloudError::CantConnect), "after {:?}", t0.elapsed());
    assert!(t0.elapsed() < HttpCloud::LINK_IDLE, "{:?}", t0.elapsed());
}
