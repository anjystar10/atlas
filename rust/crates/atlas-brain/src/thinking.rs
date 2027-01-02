//! # Models that think before they answer
//!
//! Some models write their thinking down first. It is never the answer: not on screen, not aloud, not in the chat's
//! history. Most services send it in a field of its own ([`crate::stream`] leaves that out); some hosts leave it in the
//! text, as `<think>…</think>`, or with only its end marked because their template opened it.
//!
//! The same rules as the phone's `Thinking.kt` and the PC's `thinking.js`; `tools/voice-stream.json` holds all three to
//! them. What is remembered about each model, and whether to ask for no thinking at all, stays with the phone's code: it
//! keeps that on the disk, and it holds for both ways of sending.

/// Parts of the names of models known to think.
const THINKERS: [&str; 13] = [
    "nemotron",
    "deepseek",
    "qwq",
    "qwen3",
    "qwen-3",
    "think",
    "reason",
    "glm",
    "magistral",
    "minimax",
    "kimi",
    "gpt-oss",
    "gemma4",
];

/// A model known to think, by its name. Until it has been seen how its thinking arrives, its first words are held back once.
pub fn thinker(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    THINKERS.iter().any(|t| m.contains(t))
        || m.contains("gemma-4")
        || m.match_indices("r1").any(|(at, name)| !m[at + name.len()..].starts_with(word))
}

/// May the words so far be shown and said? `was`: whether this model's thinking came in its text the last time (`None`:
/// not seen yet). `apart`: this answer's thinking came in a field of its own.
pub fn words_ready(was: Option<bool>, model: &str, text: &str, apart: bool) -> bool {
    text.contains("</think>") || was.map_or_else(|| apart || !thinker(model), |in_text| !in_text)
}

/// Whether some of the thinking stands in the text itself.
pub fn marked(text: &str) -> bool {
    text.contains("</think>") || text.contains("<think>")
}

/// The first `<think>` or `<thinking>` (or its end, by `name`) in `s`: where it begins and ends.
fn tag(s: &str, name: &str) -> Option<(usize, usize)> {
    s.match_indices(name).find_map(|(at, _)| {
        let after = at + name.len();
        let rest = &s[after..];
        if rest.starts_with('>') {
            Some((at, after + 1))
        } else if rest.starts_with("ing>") {
            Some((at, after + 4))
        } else {
            None
        }
    })
}

const OPEN: &str = "<think";
const END: &str = "</think";

/// The same space characters a regular expression's `\s` means.
fn after_spaces(s: &str) -> &str {
    s.trim_start_matches([' ', '\t', '\n', '\u{b}', '\u{c}', '\r'])
}

/// The answer in `raw`, a reply as far as it's written, without the thinking some hosts leave in it. `over`: `raw` is all
/// of it; otherwise a tag that is only half there yet is left out too.
pub fn answer(raw: &str, over: bool) -> String {
    let mut kept = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some((at, inside)) = tag(rest, OPEN) {
        let Some((_, after)) = tag(&rest[inside..], END) else { break };
        kept.push_str(&rest[..at]);
        rest = after_spaces(&rest[inside + after..]);
    }
    kept.push_str(rest);
    let mut t = kept.as_str();
    while let Some((_, after)) = tag(t, END) {
        t = after_spaces(&t[after..]);
    }
    if let Some((at, _)) = tag(t, OPEN) {
        t = &t[..at];
    }
    if !over && let Some(at) = t.rfind('<') {
        let half = &t[at..];
        if ["<think>", "<thinking>", "</think>", "</thinking>"].iter().any(|whole| whole.starts_with(half)) {
            t = &t[..at];
        }
    }
    if t.len() == raw.len() { raw.to_owned() } else { t.trim_start().to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thinking_is_taken_out_wherever_it_is_cut() {
        assert_eq!(answer("<think>He wants.</think>\n\nIt is five.", true), "It is five.");
        assert_eq!(answer("a <thinking>x</thinking> b <think>y</think>c", true), "a b c");
        assert_eq!(answer("Hm.</think>It is five.", true), "It is five.");
        assert_eq!(answer("It is. <think>and now", true), "It is. ");
        for half in ["<", "<thi", "<thinking", "</", "</think"] {
            assert_eq!(answer(&format!("a {half}"), false), "a ", "{half}");
        }
        assert_eq!(answer("a <b", false), "a <b");
        assert_eq!(answer("a < b", false), "a < b");
        assert_eq!(answer("a <thi", true), "a <thi", "a finished answer may end like that");
    }

    #[test]
    fn r1_is_a_name_of_its_own() {
        assert!(thinker("some/r1") && thinker("R1-distill") && thinker("google/gemma-4-27b"));
        assert!(!thinker("r16") && !thinker("gemini-3.8-flash"));
    }
}
