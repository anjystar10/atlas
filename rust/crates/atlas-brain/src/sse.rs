//! # Incremental SSE (Server-Sent Events) parser
//!
//! Parses chunked `text/event-stream` responses according to the W3C EventSource spec, without assuming UTF-8 code
//! points or line breaks align with TCP chunk boundaries.
//!
//! Safety bounds:
//! - Lines and accumulated event data are capped so a hostile or broken server cannot exhaust memory on the phone.
//! - Invalid UTF-8 sequences are replaced with `U+FFFD` rather than panicking or aborting the stream.
//! - Handles `\n`, `\r\n`, and bare `\r` line endings, comment lines (`:`), multi-line `data:` joined by `\n`,
//!   `event:`, `id:` (ignoring values containing NUL), and `retry:` (ASCII digits only).

/// Default maximum buffered bytes for a single line (256 KiB).
pub const DEFAULT_MAX_LINE_BYTES: usize = 256 * 1024;
/// Default maximum accumulated `data:` bytes for a single event (2 MiB).
pub const DEFAULT_MAX_EVENT_BYTES: usize = 2 * 1024 * 1024;

/// One parsed Server-Sent Event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SseEvent {
    /// Event type (`event:` field), empty if omitted (consumers treat empty as `"message"`).
    pub event: String,
    /// Payload (`data:` lines joined with `\n`).
    pub data: String,
    /// Last seen `id:` field on this event, if any.
    pub id: Option<String>,
    /// Reconnection time hint from `retry:` in milliseconds, if valid digits.
    pub retry_ms: Option<u64>,
}

/// Error returned when a stream violates safety bounds.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SseError {
    /// A single line exceeded `max_line_bytes`.
    #[error("SSE line exceeded maximum length ({0} bytes)")]
    LineTooLong(usize),
    /// A single event's `data:` payload exceeded `max_event_bytes`.
    #[error("SSE event exceeded maximum length ({0} bytes)")]
    EventTooLong(usize),
}

/// Stateful, incremental SSE parser.
#[derive(Clone, Debug)]
pub struct SseParser {
    line_buf: Vec<u8>,
    saw_cr: bool,
    started: bool,
    event_type: String,
    data_buf: String,
    has_data: bool,
    last_id: Option<String>,
    retry_ms: Option<u64>,
    max_line_bytes: usize,
    max_event_bytes: usize,
}

impl Default for SseParser {
    fn default() -> Self {
        Self::new()
    }
}

impl SseParser {
    /// Creates a parser with default mobile-safe buffer limits.
    pub fn new() -> Self {
        Self::with_limits(DEFAULT_MAX_LINE_BYTES, DEFAULT_MAX_EVENT_BYTES)
    }

    /// Creates a parser with explicit buffer limits (useful in tests and fuzzing).
    pub fn with_limits(max_line_bytes: usize, max_event_bytes: usize) -> Self {
        Self {
            line_buf: Vec::new(),
            saw_cr: false,
            started: false,
            event_type: String::new(),
            data_buf: String::new(),
            has_data: false,
            last_id: None,
            retry_ms: None,
            max_line_bytes,
            max_event_bytes,
        }
    }

    /// Feeds raw bytes from the network and returns any complete events produced by this chunk.
    pub fn push(&mut self, chunk: &[u8]) -> Result<Vec<SseEvent>, SseError> {
        let mut events = Vec::new();
        for &b in chunk {
            if self.saw_cr {
                self.saw_cr = false;
                if b == b'\n' {
                    continue;
                }
            }
            if b == b'\r' {
                self.saw_cr = true;
                self.process_line(&mut events)?;
            } else if b == b'\n' {
                self.process_line(&mut events)?;
            } else {
                if self.line_buf.len() >= self.max_line_bytes {
                    self.line_buf.clear();
                    return Err(SseError::LineTooLong(self.max_line_bytes));
                }
                self.line_buf.push(b);
            }
        }
        Ok(events)
    }

    /// Discards any unterminated trailing line or pending event at EOF, per the WHATWG EventSource spec (`P3-R8`).
    pub fn finish(&mut self) -> Result<Vec<SseEvent>, SseError> {
        self.saw_cr = false;
        self.line_buf.clear();
        self.event_type.clear();
        self.data_buf.clear();
        self.has_data = false;
        self.retry_ms = None;
        Ok(Vec::new())
    }

    fn process_line(&mut self, out: &mut Vec<SseEvent>) -> Result<(), SseError> {
        let raw = std::mem::take(&mut self.line_buf);
        let is_first = !self.started;
        self.started = true;
        if raw.is_empty() {
            if let Some(ev) = self.dispatch_event() {
                out.push(ev);
            }
            return Ok(());
        }
        let line = String::from_utf8_lossy(&raw);
        let line = if is_first { line.strip_prefix('\u{feff}').unwrap_or(&line) } else { &line };
        if line.starts_with(':') {
            // Comment / heartbeat line: ignore.
            return Ok(());
        }
        let (field, value) = match line.split_once(':') {
            Some((f, v)) => (f, v.strip_prefix(' ').unwrap_or(v)),
            None => (line, ""),
        };
        match field {
            "data" => {
                let extra = usize::from(self.has_data) + value.len();
                if self.data_buf.len().saturating_add(extra) > self.max_event_bytes {
                    self.data_buf.clear();
                    self.has_data = false;
                    return Err(SseError::EventTooLong(self.max_event_bytes));
                }
                if self.has_data {
                    self.data_buf.push('\n');
                }
                self.data_buf.push_str(value);
                self.has_data = true;
            }
            "event" => {
                self.event_type.clear();
                self.event_type.push_str(value);
            }
            "id" => {
                if !value.contains('\0') {
                    self.last_id = Some(value.to_owned());
                }
            }
            "retry"
                if !value.is_empty()
                    && value.bytes().all(|b| b.is_ascii_digit())
                    && let Ok(ms) = value.parse::<u64>() =>
            {
                self.retry_ms = Some(ms);
            }
            _ => {
                // Unknown fields are ignored per spec.
            }
        }
        Ok(())
    }

    fn dispatch_event(&mut self) -> Option<SseEvent> {
        let event = std::mem::take(&mut self.event_type);
        let data = std::mem::take(&mut self.data_buf);
        let has_data = std::mem::replace(&mut self.has_data, false);
        let retry_ms = self.retry_ms.take();
        if !has_data {
            return None;
        }
        Some(SseEvent { event, data, id: self.last_id.clone(), retry_ms })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn parses_split_chunks_and_crlf() {
        let mut p = SseParser::new();
        let mut out = Vec::new();
        for b in
            b": keepalive\r\nevent: delta\r\ndata: hello\r\ndata: world\r\nid: 7\r\nretry: 1500\r\n\r\ndata: [DONE]\n\n"
        {
            out.extend(p.push(std::slice::from_ref(b)).unwrap());
        }
        out.extend(p.finish().unwrap());
        assert_eq!(out.len(), 2);
        assert_eq!(
            out[0],
            SseEvent { event: "delta".into(), data: "hello\nworld".into(), id: Some("7".into()), retry_ms: Some(1500) }
        );
        assert_eq!(out[1].data, "[DONE]");
        assert_eq!(out[1].event, "");
    }

    #[test]
    fn enforces_limits() {
        let mut p = SseParser::with_limits(8, 12);
        assert_eq!(p.push(b"data: 1234567890"), Err(SseError::LineTooLong(8)));

        let mut p = SseParser::with_limits(32, 8);
        p.push(b"data: 12345\n").unwrap();
        assert_eq!(p.push(b"data: 67890\n"), Err(SseError::EventTooLong(8)));
    }

    #[test]
    fn handles_invalid_utf8_and_nul_id() {
        let mut p = SseParser::new();
        let out = p.push(b"id: bad\0id\ndata: \xff\xfeok\n\n").unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, None);
        assert!(out[0].data.ends_with("ok"));
    }

    #[test]
    fn discards_unterminated_event_and_strips_bom_only_at_start() {
        let mut p = SseParser::new();
        assert!(p.push(b"data: cut off").unwrap().is_empty());
        assert!(p.finish().unwrap().is_empty());

        let mut p = SseParser::new();
        let evs = p.push(b"\xef\xbb\xbfdata: first\n\n\xef\xbb\xbfdata: second\n\n").unwrap();
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].data, "first");
    }

    /// Full-buffer reference implementation of the WHATWG EventSource line/event rules for differential proptests.
    fn whatwg_reference(input: &[u8]) -> Vec<SseEvent> {
        let text = String::from_utf8_lossy(input);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let bytes = text.as_bytes();
        let mut lines = Vec::new();
        let mut start = 0usize;
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'\r' {
                lines.push(&text[start..i]);
                i += if i + 1 < bytes.len() && bytes[i + 1] == b'\n' { 2 } else { 1 };
                start = i;
            } else if bytes[i] == b'\n' {
                lines.push(&text[start..i]);
                i += 1;
                start = i;
            } else {
                i += 1;
            }
        }
        let mut events = Vec::new();
        let mut event_type = String::new();
        let mut data_buf = String::new();
        let mut has_data = false;
        let mut last_id: Option<String> = None;
        let mut retry_ms: Option<u64> = None;
        for line in lines {
            if line.is_empty() {
                let ev = std::mem::take(&mut event_type);
                let data = std::mem::take(&mut data_buf);
                let had = std::mem::replace(&mut has_data, false);
                let retry = retry_ms.take();
                if had {
                    events.push(SseEvent { event: ev, data, id: last_id.clone(), retry_ms: retry });
                }
                continue;
            }
            if line.starts_with(':') {
                continue;
            }
            let (field, value) = match line.split_once(':') {
                Some((f, v)) => (f, v.strip_prefix(' ').unwrap_or(v)),
                None => (line, ""),
            };
            match field {
                "data" => {
                    if has_data {
                        data_buf.push('\n');
                    }
                    data_buf.push_str(value);
                    has_data = true;
                }
                "event" => {
                    event_type.clear();
                    event_type.push_str(value);
                }
                "id" if !value.contains('\0') => last_id = Some(value.to_owned()),
                "retry" if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) => {
                    if let Ok(ms) = value.parse::<u64>() {
                        retry_ms = Some(ms);
                    }
                }
                _ => {}
            }
        }
        events
    }

    proptest! {
        #[test]
        fn fuzz_arbitrary_bytes_never_panic(data in proptest::collection::vec(any::<u8>(), 0..512), split in 1usize..32) {
            let mut p = SseParser::with_limits(256, 512);
            for chunk in data.chunks(split) {
                let _ = p.push(chunk);
            }
            let _ = p.finish();
        }

        #[test]
        fn split_invariance_matches_single_push(data in proptest::collection::vec(any::<u8>(), 0..256), split in 1usize..16) {
            let mut whole = SseParser::new();
            let expected = whole.push(&data).and_then(|mut evs| {
                evs.extend(whole.finish()?);
                Ok(evs)
            });

            let mut chunked = SseParser::new();
            let mut got = Vec::new();
            let mut err = None;
            for chunk in data.chunks(split) {
                match chunked.push(chunk) {
                    Ok(evs) => got.extend(evs),
                    Err(e) => {
                        err = Some(e);
                        break;
                    }
                }
            }
            let actual = if let Some(e) = err {
                Err(e)
            } else {
                chunked.finish().map(|tail| {
                    got.extend(tail);
                    got
                })
            };
            prop_assert_eq!(actual, expected);
        }

        #[test]
        fn matches_whatwg_reference_model(
            lines in proptest::collection::vec(
                prop_oneof![
                    Just(String::new()),
                    Just(":comment".to_owned()),
                    Just("\u{feff}data: bom".to_owned()),
                    "[a-zA-Z0-9_ ]{0,16}".prop_map(|v| format!("data: {v}")),
                    "[a-zA-Z0-9_]{0,8}".prop_map(|v| format!("event: {v}")),
                    "[a-zA-Z0-9\0]{0,8}".prop_map(|v| format!("id: {v}")),
                    "[0-9a-z]{0,6}".prop_map(|v| format!("retry: {v}")),
                ],
                0..24,
            ),
            endings in proptest::collection::vec(prop_oneof![Just("\n"), Just("\r\n"), Just("\r")], 0..24),
            split in 1usize..16,
        ) {
            let mut buf = String::new();
            for (idx, line) in lines.iter().enumerate() {
                buf.push_str(line);
                if let Some(eol) = endings.get(idx) {
                    buf.push_str(eol);
                } else {
                    buf.push('\n');
                }
            }
            let expected = whatwg_reference(buf.as_bytes());
            let mut p = SseParser::new();
            let mut got = Vec::new();
            for chunk in buf.as_bytes().chunks(split) {
                got.extend(p.push(chunk).unwrap());
            }
            got.extend(p.finish().unwrap());
            prop_assert_eq!(got, expected);
        }
    }
}
