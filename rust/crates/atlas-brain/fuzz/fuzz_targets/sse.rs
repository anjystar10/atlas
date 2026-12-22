#![no_main]

use atlas_brain::Style;
use atlas_brain::session::{StreamAccumulator, parse_sse_event};
use atlas_brain::sse::SseParser;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut parser = SseParser::new();
    let mut events = Vec::new();
    for chunk in data.chunks(7) {
        if let Ok(evs) = parser.push(chunk) {
            events.extend(evs);
        } else {
            return;
        }
    }
    if let Ok(tail) = parser.finish() {
        events.extend(tail);
    }
    for style in [Style::OpenAi, Style::Anthropic, Style::Gemini] {
        let mut acc = StreamAccumulator::new(style);
        for ev in &events {
            if let Ok(chunks) = parse_sse_event(style, "FuzzService", ev) {
                for ch in chunks {
                    acc.apply(ch);
                }
            }
        }
        let _ = acc.finish("FuzzService");
    }
});
