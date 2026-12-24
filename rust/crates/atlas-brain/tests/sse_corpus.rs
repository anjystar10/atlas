//! Committed SSE parser edge-case corpus (`P3-R14`).
//! Verifies split-invariance across every chunk size 1..=8 for real-world and adversarial streams.

#![allow(clippy::unwrap_used)]

use atlas_brain::sse::{SseEvent, SseParser};

fn parse_with_chunk_size(input: &[u8], chunk_size: usize) -> Vec<SseEvent> {
    let mut p = SseParser::new();
    let mut out = Vec::new();
    for chunk in input.chunks(chunk_size) {
        out.extend(p.push(chunk).unwrap());
    }
    out.extend(p.finish().unwrap());
    out
}

#[test]
fn corpus_is_split_invariant_and_matches_whatwg_rules() {
    let corpus: &[(&str, &[u8], Vec<SseEvent>)] = &[
        ("empty", b"", vec![]),
        ("comments_only", b": ping\r\n: keepalive\n\n", vec![]),
        (
            "leading_bom_only_stripped_at_start",
            b"\xef\xbb\xbfdata: a\n\n\xef\xbb\xbfdata: b\n\n",
            vec![SseEvent { event: String::new(), data: "a".into(), id: None, retry_ms: None }],
        ),
        (
            "mixed_line_endings_and_multiline_data",
            b"event: message\rdata: line1\r\ndata:line2\ndata: line3\n\n",
            vec![SseEvent { event: "message".into(), data: "line1\nline2\nline3".into(), id: None, retry_ms: None }],
        ),
        ("unterminated_event_discarded_at_eof", b"data: partial", vec![]),
        ("unterminated_event_with_newline_no_blank", b"data: partial\n", vec![]),
        (
            "nul_id_ignored_and_retry_digits_only",
            b"id: 42\nid: bad\0id\nretry: abc\nretry: 2500\ndata: ok\n\n",
            vec![SseEvent { event: String::new(), data: "ok".into(), id: Some("42".into()), retry_ms: Some(2500) }],
        ),
        (
            "invalid_utf8_replaced",
            b"data: \xff\xfehello\n\n",
            vec![SseEvent { event: String::new(), data: "\u{fffd}\u{fffd}hello".into(), id: None, retry_ms: None }],
        ),
        (
            "openai_done_sentinel",
            b"data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\ndata: [DONE]\n\n",
            vec![
                SseEvent {
                    event: String::new(),
                    data: r#"{"choices":[{"delta":{"content":"Hi"}}]}"#.into(),
                    id: None,
                    retry_ms: None,
                },
                SseEvent { event: String::new(), data: "[DONE]".into(), id: None, retry_ms: None },
            ],
        ),
        (
            "multibyte_emoji_split",
            "data: Привет 👋🏽\n\n".as_bytes(),
            vec![SseEvent { event: String::new(), data: "Привет 👋🏽".into(), id: None, retry_ms: None }],
        ),
    ];

    for (name, bytes, expected) in corpus {
        for chunk_size in 1..=8 {
            let got = parse_with_chunk_size(bytes, chunk_size);
            assert_eq!(&got, expected, "corpus={name} chunk_size={chunk_size}");
        }
    }
}
