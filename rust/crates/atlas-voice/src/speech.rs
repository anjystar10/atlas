//! Pure speech, hotword, voice-cache, and laptop-voice rules.
//!
//! Direct port of `Speech.kt`, `Hotword.kt` pure checks, and `LaptopVoice.kt` pure checks.
//! Never uses `\w`, `\s`, `\d`, `\b`, or `\p{...}` inside `regex::Regex` (workspace `regex` omits `unicode-perl`).

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

/// Natural voices: shorter first chunk so audio starts fast, longer subsequent chunks to reduce requests.
pub const NATURAL_FIRST: usize = 220;
/// Maximum size of subsequent natural-voice chunks.
pub const NATURAL_REST: usize = 900;
/// Wake phrase for the legacy Vosk grammar and checks.
pub const WAKE_PHRASE: &str = "hey atlas";
/// Current voice-cache format revision (`Speech.VoiceCache.REV`).
pub const VOICE_CACHE_REV: &str = "v3";
/// How long a refused voice design is remembered before retrying (`Speech.VoiceCache.RETRY_MS`, 6 h).
pub const VOICE_CACHE_RETRY_MS: i64 = 6 * 3_600_000;

/// Transcript parsed from Groq Whisper `verbose_json` or OpenAI `gpt-transcribe`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transcript {
    /// Trimmed recognized text.
    pub text: String,
    /// Detected ISO 639-1 language code, if known.
    pub language: Option<String>,
    /// True when confidence/repetition/no-speech metrics suggest the model may have misheard.
    pub unsure: bool,
}

/// Parses Groq Whisper `verbose_json` or OpenAI `gpt-transcribe` JSON (`Speech.heardFrom`).
pub fn heard_from(json: &str) -> Result<Transcript, String> {
    let o: Value = serde_json::from_str(json).map_err(|e| format!("invalid transcript json: {e}"))?;
    let text = o.get("text").and_then(Value::as_str).unwrap_or("").trim().to_owned();
    let mut lang = o.get("language").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    if lang.is_none() {
        lang = o
            .get("languages")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
    }
    let mut unsure = false;
    if let Some(segs) = o.get("segments").and_then(Value::as_array).filter(|a| !a.is_empty()) {
        let mut weight = 0.0_f64;
        let mut lp = 0.0_f64;
        let mut rep = false;
        let mut silent = true;
        for g in segs {
            let start = g.get("start").and_then(Value::as_f64).unwrap_or(0.0);
            let end = g.get("end").and_then(Value::as_f64).unwrap_or(0.0);
            let d = (end - start).max(0.1);
            weight += d;
            lp += d * g.get("avg_logprob").and_then(Value::as_f64).unwrap_or(0.0);
            if g.get("compression_ratio").and_then(Value::as_f64).unwrap_or(1.0) > 2.4 {
                rep = true;
            }
            if g.get("no_speech_prob").and_then(Value::as_f64).unwrap_or(0.0) < 0.6 {
                silent = false;
            }
        }
        unsure = (weight > 0.0 && lp / weight < -0.7) || rep || silent;
    }
    Ok(Transcript { text, language: iso_name(lang), unsure })
}

/// Normalizes a language name or BCP-47 code to ISO 639-1 (`"english"` / `"en-GB"` -> `"en"`).
pub fn iso_name(lang: Option<&str>) -> Option<String> {
    static ISO_RE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"^[a-z]{2}(?:[-_][a-z]{2,4})?$").ok());
    let raw = lang?.trim().to_ascii_lowercase();
    if ISO_RE.as_ref().is_some_and(|re| re.is_match(&raw)) {
        return Some(raw[..2].to_owned());
    }
    let named = match raw.as_str() {
        "english" => "en",
        "french" => "fr",
        "spanish" => "es",
        "portuguese" => "pt",
        "arabic" => "ar",
        "hausa" => "ha",
        "yoruba" => "yo",
        "igbo" => "ig",
        "german" => "de",
        "italian" => "it",
        "dutch" => "nl",
        "chinese" => "zh",
        "japanese" => "ja",
        "korean" => "ko",
        "hindi" => "hi",
        "russian" => "ru",
        "turkish" => "tr",
        "swahili" => "sw",
        "polish" => "pl",
        "ukrainian" => "uk",
        "urdu" => "ur",
        "bengali" => "bn",
        "indonesian" => "id",
        "vietnamese" => "vi",
        "thai" => "th",
        "persian" => "fa",
        "hebrew" => "he",
        "greek" => "el",
        "swedish" => "sv",
        "tagalog" => "tl",
        _ => return None,
    };
    Some(named.to_owned())
}

/// Splits text into Unicode word tokens (letters, digits, apostrophes).
fn split_words(s: &str) -> Vec<&str> {
    s.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect()
}

/// Words in `expected` (len >= 3) that `heard` missed (`Speech.missedWords`).
pub fn missed_words(expected: &str, heard: &str) -> Vec<String> {
    let got: HashSet<String> = split_words(heard).into_iter().map(str::to_lowercase).collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for w in split_words(expected) {
        if w.chars().count() >= 3 {
            let low = w.to_lowercase();
            if !got.contains(&low) && seen.insert(low) {
                out.push(w.to_owned());
            }
        }
    }
    out
}

/// Capitalized names (after the first word) missed in a teaching phrase (`Speech.missedNames`).
pub fn missed_names(phrase: &str, heard: &str) -> Vec<String> {
    let first = split_words(phrase).first().copied().unwrap_or("");
    missed_words(phrase, heard)
        .into_iter()
        .filter(|w| {
            w.chars().next().is_some_and(char::is_uppercase) && w != first && w != "Atlas" && w != "I'd" && w != "I'll"
        })
        .collect()
}

/// Generates "Teach Atlas Your Voice" phrases (`Speech.teachPhrases`).
pub fn teach_phrases(name: &str, words: &[String]) -> Vec<String> {
    let who = words.first().map(String::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("Tunde");
    let what = words.get(1).map(String::as_str).filter(|s| !s.trim().is_empty());
    let me = name.trim().split(' ').next().filter(|s| s.chars().count() >= 2);
    let mut out = vec![
        "Hey Atlas, what's on my calendar for tomorrow morning?".to_owned(),
        "Set a reminder for half past six to call my sister.".to_owned(),
        format!("Send a message to {who} saying I'll be about ten minutes late."),
    ];
    if let Some(w) = what {
        out.push(format!("Remind me about {w} on Friday at four."));
    }
    out.push("What's the weather going to be like this weekend? And will it rain on Sunday?".to_owned());
    out.push("Play something relaxing, and turn the volume down a little.".to_owned());
    if let Some(m) = me {
        out.push(format!("My name is {m}, and I'd like you to keep my answers short."));
    }
    out
}

/// Counts UTF-16 code units (matching Kotlin `String.length`, `P5-R4`).
fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Returns the largest UTF-8 byte boundary `<= s.len()` whose prefix fits within `max_units` UTF-16 code units.
fn utf16_slice_end(s: &str, max_units: usize) -> usize {
    let mut units = 0usize;
    let mut end = 0usize;
    for (idx, ch) in s.char_indices() {
        let next = units + ch.len_utf16();
        if next > max_units {
            return idx;
        }
        units = next;
        end = idx + ch.len_utf8();
    }
    end
}

/// Returns the UTF-16 offset corresponding to UTF-8 byte index `byte_idx` inside `s`.
fn utf16_index_of(s: &str, byte_idx: usize) -> usize {
    s[..byte_idx].encode_utf16().count()
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn strip_ascii_ci_prefix<'a>(s: &'a str, prefix: &str) -> Option<(&'a str, &'a str)> {
    let plen = prefix.len();
    if s.len() < plen || !s.is_char_boundary(plen) {
        return None;
    }
    if s[..plen].eq_ignore_ascii_case(prefix) { Some((&s[..plen], &s[plen..])) } else { None }
}

/// Joins word groups into a deduplicated speech-model hint string (`Speech.hintOf`).
pub fn hint_of(groups: &[Vec<String>], max_words: usize, max_chars: usize) -> String {
    let mut seen = HashSet::new();
    let mut out = String::new();
    let mut out_u16 = 0usize;
    let mut count = 0usize;
    for g in groups {
        for raw in g {
            let t = raw.trim();
            let t_u16 = utf16_len(t);
            if t.is_empty() || t_u16 > 40 {
                continue;
            }
            if !seen.insert(t.to_lowercase()) {
                continue;
            }
            if count >= max_words || out_u16 + t_u16 + 2 > max_chars {
                return out;
            }
            if !out.is_empty() {
                out.push_str(", ");
                out_u16 += 2;
            }
            out.push_str(t);
            out_u16 += t_u16;
            count += 1;
        }
    }
    out
}

const ABBREV: &[&str] =
    &["mr", "mrs", "ms", "dr", "prof", "sr", "jr", "st", "vs", "etc", "e.g", "i.e", "no", "approx", "a.m", "p.m"];

/// Splits text into sentences without breaking after abbreviations or decimals (`Speech.sentences`).
pub fn sentences(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.trim().chars().collect();
    let mut out = Vec::new();
    let mut sb = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        sb.push(c);
        if matches!(c, '.' | '!' | '?' | '…') {
            while i + 1 < chars.len() && matches!(chars[i + 1], '.' | '!' | '?' | '…' | '"' | '\'' | ')' | '”' | '’')
            {
                i += 1;
                sb.push(chars[i]);
            }
            let at_end = i + 1 >= chars.len();
            let space_next = !at_end && chars[i + 1].is_whitespace();
            let trimmed_end = sb.trim_end_matches(['.', '!', '?', '…', '"', '\'', ')', '”', '’']);
            let last_word = trimmed_end.rsplit(' ').next().unwrap_or("").to_lowercase();
            let is_single_initial = last_word.chars().count() == 1
                && last_word.chars().next().is_some_and(char::is_alphabetic)
                && last_word != "i"
                && last_word != "a";
            let abbrev = c == '.' && (ABBREV.contains(&last_word.as_str()) || is_single_initial);
            if at_end || (space_next && !abbrev) {
                let piece = sb.trim();
                if !piece.is_empty() {
                    out.push(piece.to_owned());
                }
                sb.clear();
            }
        }
        i += 1;
    }
    let tail = sb.trim();
    if !tail.is_empty() {
        out.push(tail.to_owned());
    }
    out
}

/// Cuts text into speakable chunks: short `first` piece, longer `rest` pieces (`Speech.chunks`).
/// Uses UTF-16 code unit lengths to match Kotlin `String.length` (`P5-R4`).
pub fn chunks(text: &str, first: usize, rest: usize) -> Vec<String> {
    let mut parts = Vec::new();
    for s in sentences(text) {
        if utf16_len(&s) <= rest {
            parts.push(s);
        } else {
            parts.extend(split_long(&s, rest));
        }
    }
    let mut out = Vec::new();
    let mut sb = String::new();
    let mut sb_u16 = 0usize;
    for p in parts {
        let p_u16 = utf16_len(&p);
        let limit = if out.is_empty() { first } else { rest };
        if !sb.is_empty() && sb_u16 + 1 + p_u16 > limit {
            out.push(std::mem::take(&mut sb));
            sb_u16 = 0;
        }
        if !sb.is_empty() {
            sb.push(' ');
            sb_u16 += 1;
        }
        sb.push_str(&p);
        sb_u16 += p_u16;
    }
    if !sb.is_empty() {
        out.push(sb);
    }
    out
}

fn split_long(s: &str, limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut left = s;
    while utf16_len(left) > limit {
        let end = utf16_slice_end(left, limit);
        if end == 0 {
            break;
        }
        let window = &left[..end];
        let mut cut = window.rfind(", ").into_iter().chain(window.rfind("; ")).chain(window.rfind(": ")).max();
        if cut.is_none_or(|c| utf16_index_of(window, c) < limit / 3) {
            cut = window.rfind(' ');
        }
        let split_at = match cut {
            Some(c) if utf16_index_of(window, c) >= limit / 3 => c + 1,
            _ => end,
        };
        let head = left[..split_at].trim();
        if !head.is_empty() {
            out.push(head.to_owned());
        }
        left = left[split_at..].trim();
    }
    if !left.is_empty() {
        out.push(left.to_owned());
    }
    out
}

/// Strips trailing Sources sections from a bot report and truncates cleanly at a sentence boundary (`Speech.memoText`).
/// Counts UTF-16 code units to match Kotlin `String.length` (`P5-R4`).
pub fn memo_text(report: &str, max: usize) -> String {
    static SOURCES_RE: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"(?i)^[ \t]*(?:#+[ \t]*|\*\*)?sources(?:$|[^A-Za-z0-9_])").ok());
    let mut kept = Vec::new();
    for line in report.lines() {
        if SOURCES_RE.as_ref().is_some_and(|re| re.is_match(line)) {
            break;
        }
        kept.push(line);
    }
    let body = kept.join("\n").trim().to_owned();
    if utf16_len(&body) <= max {
        return body;
    }
    let cut_at = utf16_slice_end(&body, max);
    let cut = &body[..cut_at];
    let end = cut.rfind(". ").into_iter().chain(cut.rfind("! ")).chain(cut.rfind("? ")).max();
    let head = match end {
        Some(e) if utf16_index_of(cut, e) > max / 3 => cut[..=e].to_owned(),
        _ => match cut.rfind(' ') {
            Some(sp) => format!("{}…", &cut[..sp]),
            None => format!("{cut}…"),
        },
    };
    format!("{head} The full report is in the chat.")
}

const GHOSTS: &[&str] = &[
    "thank you",
    "thanks for watching",
    "thank you for watching",
    "you",
    "bye",
    "okay",
    "thanks",
    "so",
    "the",
    "uh",
    "um",
    "hmm",
    "subtitles by the amara.org community",
    "please subscribe",
];

/// Replaces a leading `^(hey|hi|ok|okay|yo)[ ,]+(at last|atlus|...)\b[,.!]?` without consuming trailing characters
/// and treating Unicode letters/digits as word characters (`P5-R6`).
fn replace_leading_hey_atlas(s: &str) -> String {
    const GREETINGS: &[&str] = &["okay", "hey", "ok", "hi", "yo"];
    const MISHEARD: &[&str] =
        &["atlas's", "outlast", "at last", "atless", "atlass", "at las", "atlus", "atlis", "alas"];
    for g in GREETINGS {
        let Some((matched_g, after_g)) = strip_ascii_ci_prefix(s, g) else {
            continue;
        };
        let sep_len = after_g.bytes().take_while(|&b| b == b' ' || b == b',').count();
        if sep_len == 0 {
            continue;
        }
        let after_sep = &after_g[sep_len..];
        for name in MISHEARD {
            let Some((_m, mut rest)) = strip_ascii_ci_prefix(after_sep, name) else {
                continue;
            };
            if rest.chars().next().is_some_and(is_word_char) {
                continue;
            }
            if let Some(ch) = rest.chars().next()
                && matches!(ch, ',' | '.' | '!')
            {
                rest = &rest[ch.len_utf8()..];
            }
            let mut chs = matched_g.chars();
            let cap = match chs.next() {
                Some(c) => format!("{}{}", c.to_uppercase(), chs.as_str()),
                None => String::new(),
            };
            return format!("{cap} Atlas,{rest}");
        }
    }
    s.to_owned()
}

/// Replaces every whole-word occurrence of `atlus`/`atlass`/`atlis` (case-insensitive) without consuming adjacent
/// characters (`P5-R6`).
fn replace_misheard_names(s: &str) -> String {
    const NAMES: &[&str] = &["atlass", "atlus", "atlis"];
    let mut out = String::with_capacity(s.len());
    let mut idx = 0usize;
    let mut prev: Option<char> = None;
    while idx < s.len() {
        let tail = &s[idx..];
        if !prev.is_some_and(is_word_char)
            && let Some(matched) = NAMES.iter().find_map(|n| {
                let (_, rest) = strip_ascii_ci_prefix(tail, n)?;
                if rest.chars().next().is_some_and(is_word_char) { None } else { Some(n.len()) }
            })
        {
            out.push_str("Atlas");
            prev = Some('s');
            idx += matched;
            continue;
        }
        let Some(ch) = tail.chars().next() else {
            break;
        };
        out.push(ch);
        prev = Some(ch);
        idx += ch.len_utf8();
    }
    out
}

/// Tidies what a speech model heard (`Speech.fixHeard`).
pub fn fix_heard(text: Option<&str>, speech_ms: i32, hint: &str) -> String {
    let mut t = text.unwrap_or("").trim().trim_matches('"').trim().to_owned();
    if t.is_empty() {
        return String::new();
    }
    let bare = t.to_lowercase().trim_matches(|c| matches!(c, '.' | '!' | '?' | ',' | ' ' | '…')).to_owned();
    if bare.is_empty() {
        return String::new();
    }
    if speech_ms < 700 && GHOSTS.contains(&bare.as_str()) {
        return String::new();
    }
    if !hint.trim().is_empty() && bare == hint.to_lowercase().trim_matches(|c| matches!(c, '.' | '!' | '?' | ',' | ' '))
    {
        return String::new();
    }
    t = replace_leading_hey_atlas(&t);
    t = replace_misheard_names(&t);
    let collapsed = t.split_whitespace().collect::<Vec<_>>().join(" ").replace(",,", ",");
    collapsed.trim().trim_end_matches(',').to_owned()
}

/// True when the phrase ends the spoken conversation (`Speech.endsTalk`).
pub fn ends_talk(text: &str) -> bool {
    static END_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(
            r"(?i)^(?:no[, ]+)?(?:thanks?(?: you)?[, ]+)?(?:that'?s all|that is all|that will be all|that'?ll be all|never ?mind|stop listening|good ?bye|bye(?: bye)?|nothing else|that'?s it|i'?m done|we'?re done)(?: for now)?(?:[, ]+(?:thanks?(?: you)?|atlas))*$",
        )
        .ok()
    });
    let t = text.trim().trim_matches(|c| matches!(c, '.' | '!' | ' '));
    END_RE.as_ref().is_some_and(|re| re.is_match(t))
}

/// Meaning of something spoken while Atlas is working (`Speech.WhileWorking`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhileWorking {
    /// Stop current work.
    Stop,
    /// End the spoken conversation (work continues).
    EndTalk,
    /// Pass the utterance on to Atlas.
    PassOn,
}

/// Classifies an utterance spoken while Atlas is busy (`Speech.whileWorking`).
pub fn while_working(text: &str) -> WhileWorking {
    static STOP_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(
            r"(?i)^(?:please[, ]+)?(?:stop(?: it| that| now| everything| working)?|cancel(?: it| that)?|abort|halt|hold on,? stop|wait,? stop|don'?t do (?:it|that)|never ?mind,? stop)(?:[, ]+(?:please|atlas|now))*$",
        )
        .ok()
    });
    let t = text.trim().trim_matches(|c| matches!(c, '.' | '!' | '?' | ',' | ' '));
    if STOP_RE.as_ref().is_some_and(|re| re.is_match(t)) {
        WhileWorking::Stop
    } else if ends_talk(t) {
        WhileWorking::EndTalk
    } else {
        WhileWorking::PassOn
    }
}

/// Spoken-reply manner instructions (`Speech.manner`).
pub fn manner(sir: bool) -> String {
    let mut s = String::from(
        "- This message came by voice and your answer will be read aloud. \
         Reply in the language the user spoke (if they mixed languages, the main one). \
         Keep it short: usually one or two sentences, three at most, the key fact first. \
         No lists, no formatting, no links, no emoji; say numbers, times and units the way a person says them. \
         Your manner: composed, precise and unflappable, like a superbly capable butler; courteous and quietly warm, \
         with a dry, understated wit when it fits (never forced, and never about bad news or anything serious); never gushing. \
         Confirm what you did in a few words (\"Done.\" \"Reminder set for six.\") rather than describing it. \
         The words were written down from speech, so a word may be misheard (accents, names, a stammer): read it sensibly in context, \
         and if it still could mean two different things that matter, ask one short question (\"Tunde or Tunji?\") instead of guessing.",
    );
    if sir {
        s.push_str(" Address the user as \"sir\" now and then: at most once in a reply, and not in every reply.");
    }
    s
}

/// Note added to Atlas's prompt about detected language / low confidence (`Speech.heardNote`).
pub fn heard_note(language: Option<&str>, unsure: bool) -> String {
    let mut out = String::new();
    if let Some(l) = language
        && l != "en"
    {
        use std::fmt::Write as _;
        let _ = write!(out, " The speech model heard this in the language with code \"{l}\"; reply in it.");
    }
    if unsure {
        out.push_str(
            " The speech model was unsure of these words: if the request doesn't make clear sense, or a name or number in it could be misheard and matters, ask in one short question before acting.",
        );
    }
    out
}

/// Finds where the user's request starts in a Vosk word-timed JSON result (`Speech.requestStart`).
pub fn request_start(vosk_json: Option<&str>) -> Option<f64> {
    let v: Value = serde_json::from_str(vosk_json?).ok()?;
    let arr = v.get("result")?.as_array()?;
    let mut at = None;
    for (i, item) in arr.iter().enumerate() {
        if item.get("word").and_then(Value::as_str) == Some("atlas") {
            at = Some(i);
        }
    }
    let idx = at?;
    let w = &arr[idx];
    let start = w.get("start").and_then(Value::as_f64)?;
    let end = w.get("end").and_then(Value::as_f64)?;
    let next = arr.get(idx + 1).and_then(|x| x.get("start")).and_then(Value::as_f64);
    let edge = next.map_or(end, |n| end.min(n));
    Some(start.max(edge - 0.25))
}

/// Removes leftover wake-word fragments at the start of a request (`Speech.dropWakeLeftover`).
/// Checks a Unicode word boundary without consuming the following character (`P5-R6`).
pub fn drop_wake_leftover(text: &str) -> String {
    const LEFTOVERS: &[&str] = &["atlas", "at las", "lass", "less", "las", "les", "lis"];
    let mut s = text.trim_start_matches([' ', '\t']);
    if let Some((_, after_hey)) = strip_ascii_ci_prefix(s, "hey") {
        let sep_len = after_hey.bytes().take_while(|&b| b == b' ' || b == b',').count();
        if sep_len > 0 {
            s = &after_hey[sep_len..];
        }
    }
    let mut stripped = text;
    for tok in LEFTOVERS {
        if let Some((_, mut rest)) = strip_ascii_ci_prefix(s, tok)
            && !rest.chars().next().is_some_and(is_word_char)
        {
            if let Some(ch) = rest.chars().next()
                && matches!(ch, ',' | '.' | '!')
            {
                rest = &rest[ch.len_utf8()..];
            }
            stripped = rest.trim_start_matches([' ', '\t']);
            break;
        }
    }
    let cleaned = stripped.trim();
    if cleaned.is_empty() {
        return text.trim().to_owned();
    }
    let mut ch = cleaned.chars();
    match ch.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), ch.as_str()),
        None => cleaned.to_owned(),
    }
}

/// True if a wake tail recording was written within the last 8 seconds (`Speech.tailFresh`).
pub fn tail_fresh(written_at: i64, now: i64) -> bool {
    let diff = now.saturating_sub(written_at);
    (0..=8_000).contains(&diff)
}

/// True for Google's British male Android TTS voice identifiers (`Speech.britishMale`).
pub fn british_male(name: Option<&str>) -> bool {
    static BM_RE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)en-gb-x-(?:rjs|gbb|gbd)(?:-|$)").ok());
    name.is_some_and(|n| BM_RE.as_ref().is_some_and(|re| re.is_match(n)))
}

/// Walks a JSON value to extract the first `voice_…` identifier (skipping `sample_audio`).
pub fn voice_id(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            for k in ["id", "name", "voice"] {
                if let Some(s) = map.get(k).and_then(Value::as_str) {
                    let tail = s.rsplit('/').next().unwrap_or(s);
                    if tail.starts_with("voice_") {
                        return Some(tail.to_owned());
                    }
                }
            }
            for (k, val) in map {
                if k != "sample_audio"
                    && let Some(found) = voice_id(val)
                {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(voice_id),
        _ => None,
    }
}

/// Normalizes a speed setting string (`Speech.speed`).
pub fn speed(s: Option<&str>) -> &'static str {
    let low = s.unwrap_or("").to_ascii_lowercase();
    if low.contains("slow") {
        "slow"
    } else if low.contains("fast") || low.contains("quick") {
        "fast"
    } else {
        "normal"
    }
}

/// Numeric TTS playback rate multiplier (`Speech.rate`).
pub fn rate(speed_name: &str) -> f32 {
    match speed_name {
        "slow" => 0.88,
        "fast" => 1.15,
        _ => 1.0,
    }
}

/// Plain-language pace hint for prompt-directed TTS (`Speech.pace`).
pub fn pace(speed_name: &str) -> &'static str {
    match speed_name {
        "slow" => "speaking slowly and clearly",
        "fast" => "speaking briskly",
        _ => "",
    }
}

// ------------------------------------------------------------------ VoiceCache & TTS key pool rules

/// Result of consulting the remembered voice cache (`Speech.VoiceCache.Hit`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoiceCacheHit {
    /// Reuse the cached voice ID.
    Use(String),
    /// Refused recently; do not re-request until retry window expires.
    Refused,
    /// Cache miss or stale revision/key.
    Miss,
}

/// Builds a revision string matching `Speech.VoiceCache.rev` (FNV/Java-style hex hash avoided; deterministic).
pub fn voice_cache_rev(design: &str, model: &str) -> String {
    let mut h: i32 = 0;
    for b in design.encode_utf16().chain(std::iter::once(u16::from(b'|'))).chain(model.encode_utf16()) {
        h = h.wrapping_mul(31).wrapping_add(i32::from(b));
    }
    format!("{VOICE_CACHE_REV}-{h:x}")
}

/// Serializes a voice-cache entry (`rev|keyTag|id|madeAtMs`).
pub fn voice_cache_entry(rev: &str, key_tag: &str, id: Option<&str>, now: i64) -> String {
    format!("{rev}|{key_tag}|{}|{now}", id.unwrap_or("-"))
}

/// Reads a voice-cache entry (`Speech.VoiceCache.read`).
pub fn voice_cache_read(saved: Option<&str>, rev: &str, key_tag: &str, now: i64) -> VoiceCacheHit {
    let Some(raw) = saved else {
        return VoiceCacheHit::Miss;
    };
    let parts: Vec<&str> = raw.split('|').collect();
    if parts.len() != 4 || parts[0] != rev || parts[1] != key_tag {
        return VoiceCacheHit::Miss;
    }
    if parts[2] == "-" {
        let made_at = parts[3].parse::<i64>().unwrap_or(0);
        return if now.saturating_sub(made_at) < VOICE_CACHE_RETRY_MS {
            VoiceCacheHit::Refused
        } else {
            VoiceCacheHit::Miss
        };
    }
    if parts[2].is_empty() { VoiceCacheHit::Miss } else { VoiceCacheHit::Use(parts[2].to_owned()) }
}

/// True when a TTS HTTP status warrants trying the next key (`Speech.ttsKeyProblem`).
pub fn tts_key_problem(code: u16) -> bool {
    matches!(code, 429 | 401 | 403)
}

/// Key rest duration (ms) after a TTS failure (`Speech.ttsRestMs`).
pub fn tts_rest_ms(code: u16, message: &str, retry_after_ms: Option<i64>) -> i64 {
    static DAILY_RE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)per ?day|daily").ok());
    match code {
        429 if DAILY_RE.as_ref().is_some_and(|re| re.is_match(message)) => 6 * 3_600_000,
        429 => retry_after_ms.unwrap_or(0).clamp(30_000, 10 * 60_000),
        401 | 403 => 60 * 60_000,
        _ => 0,
    }
}

/// Plain-language fallback note when natural TTS fails (`Speech.fallbackNote`).
pub fn fallback_note(problem: Option<&str>, phone: &str) -> String {
    match problem.map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => format!(
            "Atlas's natural voice didn't work ({p}), so {phone} spoke. Me → Voice → Test Each Voice shows why."
        ),
        None => format!(
            "Atlas's natural voice isn't available, so {phone} spoke. Add a Gemini, ElevenLabs or OpenAI key (Me → Voice)."
        ),
    }
}

// ------------------------------------------------------------------ Hotword pure rules

/// Stage-one finished-utterance check (`Hotword.listenerHeard`).
pub fn hotword_listener_heard(json: Option<&str>) -> bool {
    let Some(raw) = json.filter(|s| !s.trim().is_empty()) else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return false;
    };
    v.get("text").and_then(Value::as_str).is_some_and(|t| t.contains(WAKE_PHRASE))
}

/// Stage-one partial-result check (`Hotword.partialHeard`).
pub fn hotword_partial_heard(json: Option<&str>) -> bool {
    let Some(raw) = json.filter(|s| !s.trim().is_empty()) else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return false;
    };
    v.get("partial").and_then(Value::as_str).is_some_and(|t| t.contains(WAKE_PHRASE))
}

/// Stage-two full-vocabulary confirmation (`Hotword.checkPasses`).
pub fn hotword_check_passes(json: Option<&str>, sensitive: bool) -> bool {
    let Some(raw) = json else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return false;
    };
    let Some(t) = v.get("text").and_then(Value::as_str) else {
        return false;
    };
    let words: Vec<&str> = t.split(' ').collect();
    if words.contains(&"atlas") {
        return true;
    }
    if !sensitive {
        return false;
    }
    words.iter().any(|&w| w == "atlases" || w == "atlas's")
        || ["at las", "at less", "at lass"].iter().any(|pat| t.contains(pat))
}

// ------------------------------------------------------------------ LaptopVoice pure rules

/// True when a peer beat info JSON advertises `"voice"` in `caps` (`LaptopVoice.canSpeak`).
pub fn laptop_can_speak(info: Option<&Value>) -> bool {
    info.and_then(|v| v.get("caps"))
        .and_then(Value::as_array)
        .is_some_and(|caps| caps.iter().any(|c| c.as_str() == Some("voice")))
}

/// Picks which voice speaks (`LaptopVoice.choose`).
pub fn laptop_choose_voice<'a>(have: &'a [String], pick: Option<&'a str>, laptop_off: bool) -> Option<&'a str> {
    if have.iter().any(|h| h == "laptop") && (pick == Some("laptop") || !laptop_off) {
        return Some("laptop");
    }
    if let Some(p) = pick
        && have.iter().any(|h| h == p)
    {
        return Some(p);
    }
    have.iter().find(|h| h.as_str() != "laptop").or_else(|| have.first()).map(String::as_str)
}

/// Maps an ISO code or name to the language name Qwen3-TTS expects (`LaptopVoice.languageName`).
pub fn laptop_language_name(code: Option<&str>) -> &'static str {
    let raw = code.unwrap_or("").trim().to_ascii_lowercase();
    let head = raw.split(['-', '_']).next().unwrap_or("");
    match head {
        "zh" | "chinese" => "Chinese",
        "ja" | "japanese" => "Japanese",
        "ko" | "korean" => "Korean",
        "de" | "german" => "German",
        "fr" | "french" => "French",
        "ru" | "russian" => "Russian",
        "pt" | "portuguese" => "Portuguese",
        "es" | "spanish" => "Spanish",
        "it" | "italian" => "Italian",
        _ => "English",
    }
}
