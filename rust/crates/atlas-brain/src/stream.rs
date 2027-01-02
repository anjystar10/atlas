//! # An answer read while it's being written
//!
//! When King Anjy asks something aloud, Atlas starts talking with the first sentence while the rest is still coming. So
//! the answer arrives as events, a few words at a time, and each time there are more words they are passed on. At the end
//! the events are put back together into exactly what the service sends in one go, and the same reader as always takes it
//! from there. Nothing after it can tell the difference, and no part of an answer (a signature, a thinking block that must
//! go back as it came) is lost on the way.
//!
//! The same as the phone's `Sse.kt`, which stays behind it as the fallback; `tools/voice-stream.json` has the shared
//! cases. ([`crate::session::StreamAccumulator`] is the older, simpler reader, for a session that keeps its own history.)

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::catalog::Style;
use crate::http::{Heard, MAX_RESPONSE_BODY_BYTES, post_events};
use crate::pool::{CallFailure, retry_hint};
use crate::session::{TurnRequest, call_turn_with, parse_whole, prepare_turn};
use crate::types::{Turn, cut_short, explain_common, parse_args};
use crate::{gemini, thinking};

/// What there is to tell while an answer is being written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// More words, to add to those before.
    More(String),
    /// All the words so far: some of what came before turned out not to be the answer.
    Instead(String),
    /// It is thinking, not answering yet.
    Thinking,
}

/// No real answer has this many tool calls; a broken service's index never fills the memory.
const MOST_CALLS: u64 = 512;

fn text_of<'a>(v: &'a Value, name: &str) -> &'a str {
    v.get(name).and_then(Value::as_str).unwrap_or("")
}

/// Gemini's `streamGenerateContent?alt=sse`.
#[derive(Default)]
struct Gemini {
    parts: Vec<Value>,
    finish: String,
    blocked: Option<Value>,
}

/// Words and nothing else: a part with a signature stays as it came (Google: never merge those).
fn plain(part: &Value) -> bool {
    part.get("text").is_some() && part.as_object().is_some_and(|o| o.keys().all(|k| k == "text" || k == "thought"))
}

fn is_thought(part: &Value) -> bool {
    part.get("thought").and_then(Value::as_bool).unwrap_or(false)
}

impl Gemini {
    /// Returns whether it's over.
    fn add(&mut self, e: &Value, words: &mut String) -> bool {
        let mut over = false;
        if let Some(b) = e.get("promptFeedback").filter(|b| !text_of(b, "blockReason").is_empty()) {
            self.blocked = Some(b.clone());
            over = true;
        }
        let Some(c) = e.get("candidates").and_then(|c| c.get(0)) else { return over };
        let finish = text_of(c, "finishReason");
        if !finish.is_empty() {
            finish.clone_into(&mut self.finish);
            over = true;
        }
        for p in c.get("content").and_then(|c| c.get("parts")).and_then(Value::as_array).into_iter().flatten() {
            if !p.is_object() {
                continue;
            }
            let text = text_of(p, "text");
            if !is_thought(p) {
                words.push_str(text);
            }
            if plain(p) {
                if let Some(before) = self.parts.last_mut().filter(|b| plain(b) && is_thought(b) == is_thought(p)) {
                    let joined = format!("{}{text}", text_of(before, "text"));
                    if let Some(o) = before.as_object_mut() {
                        o.insert("text".into(), Value::String(joined));
                    }
                } else if !text.is_empty() {
                    self.parts.push(p.clone());
                }
            } else {
                self.parts.push(p.clone());
            }
        }
        over
    }

    fn whole(self) -> Value {
        match self.blocked {
            Some(b) => json!({ "promptFeedback": b }),
            None => json!({ "candidates": [{
                "finishReason": self.finish, "content": { "role": "model", "parts": self.parts }
            }] }),
        }
    }
}

/// `chat.completion.chunk`: OpenAI, and the many services that speak like it.
#[allow(clippy::struct_excessive_bools)] // five separate things seen so far, not one state
struct OpenAi<'a> {
    model: &'a str,
    /// Whether this model's thinking came in its text the last time ([`thinking::words_ready`]).
    was: Option<bool>,
    raw: String,
    tags: bool,
    open: bool,
    apart: bool,
    thinking: bool,
    /// Words that were told turned out not to be the answer, and the new ones haven't been told yet.
    taken_back: bool,
    calls: Vec<Map<String, Value>>,
    finish: String,
    refusal: Option<Value>,
}

/// OpenRouter and NVIDIA send thinking in one of these; never the answer.
const THOUGHTS: [&str; 3] = ["reasoning_content", "reasoning", "reasoning_details"];

impl<'a> OpenAi<'a> {
    fn new(model: &'a str, was: Option<bool>) -> Self {
        Self {
            model,
            was,
            raw: String::new(),
            tags: false,
            open: false,
            apart: false,
            thinking: false,
            taken_back: false,
            calls: Vec::new(),
            finish: String::new(),
            refusal: None,
        }
    }

    fn ready(&self) -> bool {
        thinking::words_ready(self.was, self.model, &self.raw, self.apart)
    }

    fn add(&mut self, e: &Value, words: &mut String) -> bool {
        let choice = e.get("choices").and_then(|c| c.get(0));
        if e.get("error").is_some_and(|x| !x.is_null())
            || choice.and_then(|c| c.get("error")).is_some_and(Value::is_object)
        {
            self.refusal = Some(e.clone());
            return true;
        }
        let Some(c) = choice else { return false };
        let mut over = false;
        let finish = text_of(c, "finish_reason");
        if !finish.is_empty() {
            finish.clone_into(&mut self.finish);
            over = true;
        }
        let Some(d) = c.get("delta") else { return over };
        let thought = |k: &&str| match d.get(*k) {
            None | Some(Value::Null) => false,
            Some(Value::String(s)) => !s.is_empty(),
            Some(Value::Array(a)) => !a.is_empty(),
            Some(_) => true,
        };
        if THOUGHTS.iter().any(thought) {
            self.thinking = true;
            self.apart = true;
        }
        let new = text_of(d, "content");
        if !new.is_empty() {
            self.words(new, words);
        }
        for t in d.get("tool_calls").and_then(Value::as_array).into_iter().flatten() {
            self.call(t);
        }
        over
    }

    fn words(&mut self, new: &str, words: &mut String) {
        self.raw.push_str(new);
        // a tag may have been cut anywhere, so the look goes a little further back than the new words
        let mut from = self.raw.len().saturating_sub(new.len() + 12);
        while !self.raw.is_char_boundary(from) {
            from -= 1;
        }
        let (tagged, thinks) = (self.raw[from..].contains('<'), self.raw[from..].contains("think"));
        if !self.open {
            self.open = self.ready();
        }
        // only an answer with a tag in it is gone over again: a long one comes in thousands of pieces (R34-R10)
        if self.open && !self.tags && !tagged {
            if words.len() + new.len() == self.raw.len() {
                words.push_str(new);
            } else {
                let all = self.raw.clone();
                self.replace(words, all);
            }
            return;
        }
        if thinks {
            self.tags = true;
            if !self.open {
                self.open = self.ready();
            }
        }
        let now = if self.open { thinking::answer(&self.raw, false) } else { String::new() };
        self.replace(words, now);
        if words.is_empty() {
            self.thinking = true;
        }
    }

    fn replace(&mut self, words: &mut String, now: String) {
        self.taken_back |= !now.starts_with(words.as_str());
        *words = now;
    }

    /// A piece of a tool call. Its pieces share an index; a service that leaves it out begins each call with a new id.
    fn call(&mut self, t: &Value) {
        let Some(piece) = t.as_object() else { return };
        let id = text_of(t, "id");
        let known = self.calls.iter().any(|c| c.get("id").and_then(Value::as_str) == Some(id));
        let at = match piece.get("index") {
            Some(i) => match i.as_u64() {
                Some(n) if n < MOST_CALLS => usize::try_from(n).unwrap_or(0),
                Some(_) => return,
                None => 0,
            },
            None if !id.is_empty() && !known => self.calls.len(),
            None => self.calls.len().saturating_sub(1),
        };
        while self.calls.len() <= at {
            let mut empty = Map::new();
            empty.insert("type".into(), "function".into());
            empty.insert("function".into(), json!({ "name": "", "arguments": "" }));
            self.calls.push(empty);
        }
        let Some(whole) = self.calls.get_mut(at) else { return };
        for (k, v) in piece {
            // also a service's own extras, such as a signature that must go back as it came
            if k != "index" && k != "function" && !v.is_null() && v.as_str() != Some("") {
                whole.insert(k.clone(), v.clone());
            }
        }
        let (Some(new), Some(f)) = (t.get("function"), whole.get_mut("function").and_then(Value::as_object_mut)) else {
            return;
        };
        let name = text_of(new, "name");
        if !name.is_empty() {
            f.insert("name".into(), name.into());
        }
        let more = match new.get("arguments") {
            None | Some(Value::Null) => return,
            Some(Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
        };
        let so_far = f.get("arguments").and_then(Value::as_str).unwrap_or("").to_owned();
        f.insert("arguments".into(), Value::String(so_far + &more));
    }

    fn whole(self) -> Value {
        if let Some(r) = self.refusal {
            return r;
        }
        let mut message = Map::new();
        message.insert("role".into(), "assistant".into());
        message.insert("content".into(), Value::String(self.raw));
        if !self.calls.is_empty() {
            message.insert("tool_calls".into(), self.calls.into_iter().map(Value::Object).collect());
        }
        json!({ "choices": [{ "finish_reason": self.finish, "message": message }] })
    }
}

/// Claude's message events.
#[derive(Default)]
struct Claude {
    blocks: BTreeMap<u64, Value>,
    inputs: BTreeMap<u64, String>,
    stop: String,
    /// An `error` event: the HTTP status it stands for, and the event.
    problem: Option<(u16, Value)>,
}

impl Claude {
    fn add(&mut self, e: &Value, words: &mut String) -> bool {
        let at = e.get("index").and_then(Value::as_u64).unwrap_or(0);
        match text_of(e, "type") {
            "content_block_start" => {
                if let Some(b) = e.get("content_block").filter(|b| b.is_object()) {
                    if text_of(b, "type") == "text" {
                        words.push_str(text_of(b, "text"));
                    }
                    self.blocks.insert(at, b.clone());
                }
            }
            "content_block_delta" => {
                let (Some(d), Some(b)) = (e.get("delta"), self.blocks.get_mut(&at).and_then(Value::as_object_mut))
                else {
                    return false;
                };
                let mut more = |name: &str| {
                    let so_far = b.get(name).and_then(Value::as_str).unwrap_or("").to_owned();
                    b.insert(name.to_owned(), Value::String(so_far + text_of(d, name)));
                };
                match text_of(d, "type") {
                    "text_delta" => {
                        more("text");
                        words.push_str(text_of(d, "text"));
                    }
                    "thinking_delta" => more("thinking"),
                    "signature_delta" => more("signature"),
                    "input_json_delta" => self.inputs.entry(at).or_default().push_str(text_of(d, "partial_json")),
                    _ => {}
                }
            }
            "message_delta" => {
                if let Some(s) = e.get("delta").and_then(|d| d.get("stop_reason")).and_then(Value::as_str) {
                    s.clone_into(&mut self.stop);
                }
            }
            "message_stop" => return true,
            "error" => {
                let code = match e.get("error").map_or("", |x| text_of(x, "type")) {
                    "overloaded_error" => 529,
                    "rate_limit_error" => 429,
                    "authentication_error" => 401,
                    "invalid_request_error" => 400,
                    _ => 500,
                };
                self.problem = Some((code, e.clone()));
                return true;
            }
            _ => {}
        }
        false
    }

    fn whole(mut self, service: &str) -> Result<Value, CallFailure> {
        if let Some((code, e)) = self.problem {
            return Err(CallFailure::new(explain_common(service, code, &e.to_string()), code, false, 0));
        }
        for (at, text) in &self.inputs {
            if text.trim().is_empty() {
                continue;
            }
            // a tool call cut short must never run with half its words, or none (R35-R8)
            let input = parse_args(text).filter(Value::is_object).ok_or_else(|| cut_short(service))?;
            if let Some(b) = self.blocks.get_mut(at).and_then(Value::as_object_mut) {
                b.insert("input".into(), input);
            }
        }
        Ok(json!({ "stop_reason": self.stop, "content": self.blocks.into_values().collect::<Vec<_>>() }))
    }
}

/// About how much of this event is kept until the answer is over. Its wrapping isn't, nor is thinking that comes apart.
fn kept(kind: &Kind<'_>, e: &Value) -> usize {
    let whole = |v: Option<&Value>| v.map_or(0, |v| v.to_string().len());
    match kind {
        Kind::Gemini(_) => {
            let parts = e.pointer("/candidates/0/content/parts").and_then(Value::as_array);
            let size = |p: &Value| if plain(p) { text_of(p, "text").len() } else { p.to_string().len() };
            parts.into_iter().flatten().map(size).sum()
        }
        Kind::OpenAi(_) => {
            e.pointer("/choices/0/delta").map_or(0, |d| text_of(d, "content").len() + whole(d.get("tool_calls")))
        }
        Kind::Claude(_) => {
            let said =
                |d: &Value| ["text", "thinking", "signature", "partial_json"].iter().map(|k| text_of(d, k).len()).sum();
            whole(e.get("content_block")) + e.get("delta").map_or(0, said)
        }
    }
}

enum Kind<'a> {
    Gemini(Gemini),
    OpenAi(OpenAi<'a>),
    Claude(Claude),
}

/// One answer being put together, event by event.
pub struct Answer<'a> {
    kind: Kind<'a>,
    words: String,
    /// The service said it's finished: without that, the connection broke off in the middle.
    over: bool,
    /// How much is being kept ([`kept`]).
    size: usize,
}

impl<'a> Answer<'a> {
    /// An empty answer. `was`: whether this model's thinking came in its text the last time (`None`: not seen yet).
    pub fn new(style: Style, model: &'a str, was: Option<bool>) -> Self {
        let kind = match style {
            Style::Gemini => Kind::Gemini(Gemini::default()),
            Style::OpenAi => Kind::OpenAi(OpenAi::new(model, was)),
            Style::Anthropic => Kind::Claude(Claude::default()),
        };
        Self { kind, words: String::new(), over: false, size: 0 }
    }

    /// The words so far, never the thinking.
    pub fn words(&self) -> &str {
        &self.words
    }

    /// Whether the service said that was all.
    pub fn over(&self) -> bool {
        self.over
    }

    /// Whether there is more than an answer can be: the same limit as for one that comes whole.
    pub fn too_long(&self) -> bool {
        self.size > MAX_RESPONSE_BODY_BYTES
    }

    /// One event's data. Says what there is to tell about it, if anything.
    pub fn add(&mut self, event: &Value) -> Option<Said> {
        let before = self.words.len();
        self.size = self.size.saturating_add(kept(&self.kind, event));
        self.over |= match &mut self.kind {
            Kind::Gemini(g) => g.add(event, &mut self.words),
            Kind::OpenAi(o) => o.add(event, &mut self.words),
            Kind::Claude(c) => c.add(event, &mut self.words),
        };
        if self.words.is_empty() {
            return matches!(&self.kind, Kind::OpenAi(o) if o.thinking).then_some(Said::Thinking);
        }
        if let Kind::OpenAi(o) = &mut self.kind
            && std::mem::take(&mut o.taken_back)
        {
            return Some(Said::Instead(self.words.clone()));
        }
        self.words.get(before..).filter(|new| !new.is_empty()).map(|new| Said::More(new.to_owned()))
    }

    /// The service's own "that was all", outside the answer itself (`[DONE]`).
    pub fn done(&mut self) {
        if matches!(self.kind, Kind::OpenAi(_)) {
            self.over = true;
        }
    }

    /// The whole answer, as the service would have sent it in one go.
    pub fn whole(self, service: &str) -> Result<Value, CallFailure> {
        if !self.over {
            return Err(broke_off(service));
        }
        match self.kind {
            Kind::Gemini(g) => Ok(g.whole()),
            Kind::OpenAi(o) => Ok(o.whole()),
            Kind::Claude(c) => c.whole(service),
        }
    }
}

/// The connection ended before the answer did: it may pass, so it's tried again (502).
fn broke_off(service: &str) -> CallFailure {
    CallFailure::new(format!("{service}'s answer broke off."), 502, false, 0)
}

/// One model turn whose words are told as they're written. `extra`: fields to add to the request (asking for no thinking).
/// `tell` returns false once nobody wants the answer: that ends the connection.
///
/// A service that ignores the wish to stream sends its answer whole, and that is simply read; one that refuses it
/// (400, naming "stream") is asked again without.
pub async fn write_turn(
    req: &TurnRequest<'_>,
    extra: Option<&Value>,
    was: Option<bool>,
    mut tell: impl FnMut(Said) -> bool + Send,
) -> Result<Turn, CallFailure> {
    let mut wire = prepare_turn(req, true, extra)?;
    if req.style != Style::Gemini
        && let Some(body) = wire.body.as_object_mut()
    {
        body.insert("stream".into(), Value::Bool(true));
    }
    let service = req.service_name;
    let is_gemini = req.style == Style::Gemini;
    let mut answer = Answer::new(req.style, req.model, was);
    let headers: Vec<(&str, &str)> = wire.headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let heard =
        post_events(&wire.url, &headers, &wire.body, service, is_gemini, req.idle, req.now_ms, req.zone, |data| {
            if data.trim() == "[DONE]" {
                answer.done();
                return Ok(answer.over());
            }
            // one that can't be read is left out, as on the PC: if it mattered, the answer never says it's over
            let Ok(mut event) = serde_json::from_str::<Value>(data) else { return Ok(false) };
            data_clean(&mut event, &wire.url, &headers);
            if is_gemini && let Some(e) = event.get("error").filter(|e| e.is_object()) {
                return Err(gemini_problem(e, &event, req));
            }
            let said = answer.add(&event);
            if answer.too_long() {
                return Err(CallFailure::new(format!("{service} sent back too large a reply."), 0, false, 0));
            }
            if let Some(said) = said
                && !tell(said)
            {
                return Err(CallFailure::new(format!("Couldn't reach {service}: stopped"), 0, true, 0));
            }
            Ok(answer.over())
        })
        .await;
    let whole = match heard {
        Ok(Heard::Whole(v)) => v,
        Ok(Heard::Events) => answer.whole(service)?,
        Err(f)
            if !is_gemini
                && f.code == 400
                && answer.words().is_empty()
                && f.message.to_ascii_lowercase().contains("stream") =>
        {
            return call_turn_with(req, extra).await;
        }
        Err(f) => return Err(f),
    };
    parse_whole(req, &whole)
}

/// Takes the keys that were sent out of an error a service put in an event (P3-R20).
fn data_clean(event: &mut Value, url: &str, headers: &[(&str, &str)]) {
    if event.get("error").is_some()
        || event.get("choices").and_then(|c| c.get(0)).and_then(|c| c.get("error")).is_some()
    {
        let keys = crate::http::sent_keys(url, headers);
        atlas_core::echo::mask_error(event, &crate::http::refs(&keys));
    }
}

fn gemini_problem(e: &Value, event: &Value, req: &TurnRequest<'_>) -> CallFailure {
    let code = e.get("code").and_then(Value::as_u64).and_then(|c| u16::try_from(c).ok()).unwrap_or(500);
    let body = event.to_string();
    let words = gemini::explain_in_zone(code, &body, req.now_ms, req.zone);
    CallFailure::new(words, code, false, retry_hint(Some(&body), None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(a: &mut Answer<'_>, events: &[Value]) -> Vec<Said> {
        events.iter().filter_map(|e| a.add(e)).collect()
    }
    fn content(s: &str) -> Value {
        json!({ "choices": [{ "index": 0, "delta": { "content": s }, "finish_reason": null }] })
    }

    #[test]
    fn words_come_bit_by_bit_and_a_tag_takes_them_back() {
        let mut a = Answer::new(Style::OpenAi, "m", None);
        assert_eq!(told(&mut a, &[content("It "), content("is")]), [Said::More("It ".into()), Said::More("is".into())]);
        // his host only marks the end: everything before it was thinking
        assert_eq!(told(&mut a, &[content(" x</think>Five o'clock")]), [Said::Instead("Five o'clock".into())]);
        assert_eq!(told(&mut a, &[content(", sir")]), [Said::More(", sir".into())]);
        assert_eq!(a.words(), "Five o'clock, sir");
        assert_eq!(a.whole("X").unwrap_err().code, 502, "it never said it was over");
    }

    #[test]
    fn words_taken_back_to_nothing_dont_come_before_the_next_ones() {
        let mut a = Answer::new(Style::OpenAi, "m", None);
        let all = told(&mut a, &[content("Hm"), content("</think>"), content("Five.")]);
        assert_eq!(all, [Said::More("Hm".into()), Said::Thinking, Said::Instead("Five.".into())]);
    }

    #[test]
    fn a_long_answer_isnt_gone_over_again_at_every_word() {
        let mut a = Answer::new(Style::OpenAi, "m", None);
        let word = content("word ");
        let start = std::time::Instant::now();
        for _ in 0..20_000 {
            a.add(&word);
        }
        assert_eq!(a.words().len(), 100_000);
        assert!(start.elapsed().as_secs() < 3);
    }

    #[test]
    fn a_wild_index_fills_nothing() {
        let mut a = Answer::new(Style::OpenAi, "m", None);
        a.add(&json!({ "choices": [{ "delta": { "tool_calls": [{ "index": 4_000_000_000_u64, "id": "x" }] } }] }));
        let Kind::OpenAi(o) = &a.kind else { unreachable!() };
        assert!(o.calls.is_empty());
    }
}
