//! Keeps the machinery out of sight: no ids, tool calls, JSON or model tokens in what Atlas shows, says or saves;
//! real code only when the user asked for code.
//!
//! From `desktop/renderer/plain.js` and `Plain.kt` (cases: `tools/accuracy-fixtures.json`, `plain`).

use crate::js::{self, js_re};

const TOOLS: [&str; 31] = [
    "set_reminder",
    "update_reminder",
    "remember",
    "forget",
    "read_log",
    "open_app",
    "open_link",
    "read_screen",
    "tap",
    "long_press",
    "type_text",
    "scroll",
    "press_key",
    "press_keys",
    "wait",
    "web_search",
    "read_page",
    "change_setting",
    "start_focus",
    "look_at_screen",
    "click",
    "run_command",
    "write_file",
    "read_file",
    "list_files",
    "open_path",
    "list_apps",
    "default_api",
    "tool_code",
    "tool_call",
    "function_call",
];

// Atlas's own ids, as tools print them: "[3f2a…]", "(3f2a…)", "(id 3f2a…)", "#3f2a…". A bare one in a sentence is
// kept: it may be the user's own code or key.
js_re!(
    UUID,
    r"\s*(?:\[\s*|\(\s*(?:id[:\s]+)?|#)[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\b(?:\s*[\])])?",
    "g"
);
js_re!(TOKENS, r"<\|[^|>]{1,40}\|>|<\/?s>|<think>[\s\S]*?<\/think>|<\/?(start_of_turn|end_of_turn)>", "g");
js_re!(WHAT_I_DID, r"\(What I did:[^)]*\)", "g");
js_re!(FENCE, r"```([a-zA-Z_]*)\n?([\s\S]*?)```", "g");
js_re!(NAME_ARGS, r#""(name|args|arguments)""#);
js_re!(SPACE_PUNCT, r"[ \t]+([.,;:!?])", "g");
js_re!(DOUBLE_SPACE, r"[ \t]{2,}", "g");
js_re!(MANY_NEWLINES, r"\n{3,}", "g");

static TOOL_LINE: std::sync::LazyLock<js::Re> = std::sync::LazyLock::new(|| {
    js::re(&format!(r#"^\s*(print\()?\s*(default_api\.)?({})\((.*=.*|\s*["'{{].*|\s*\).*)$"#, TOOLS.join("|")), "")
});

fn looks_like_tool_call(code: &str) -> bool {
    let c = js::trim(code);
    TOOLS.iter().any(|t| c.contains(&format!("{t}(")) || c.contains(&format!("\"{t}\"")))
        || (c.starts_with('{') && js::test(&NAME_ARGS, c))
}

/// What Atlas shows: tokens, "(What I did: …)", tool-call code and lines, and Atlas's own ids taken out.
pub fn reply(s: &str) -> String {
    let mut t = js::replace_all(&WHAT_I_DID, &js::replace_all(&TOKENS, s, ""), "");
    t = js::replace_with(&FENCE, &t, true, |g| {
        let lang = js::lower(g[1].unwrap_or(""));
        if lang == "tool_code" || lang == "tool_call" || looks_like_tool_call(g[2].unwrap_or("")) {
            String::new()
        } else {
            g[0].unwrap_or("").to_owned()
        }
    });
    t = t.split('\n').filter(|l| !js::test(&TOOL_LINE, l)).collect::<Vec<_>>().join("\n");
    t = js::replace_all(&UUID, &t, "");
    let t = js::replace_all(&SPACE_PUNCT, &t, "$1");
    let t = js::replace_all(&DOUBLE_SPACE, &t, " ");
    js::trim(&js::replace_all(&MANY_NEWLINES, &t, "\n\n")).to_owned()
}

js_re!(JSON_PAIR, r#""[^"]*"\s*:\s*"([^"]*)""#, "g");
js_re!(BACKTICK, r"`", "g");
js_re!(BRACKETS, r"[{}[\]<>]", "g");
js_re!(SPACES, r"\s+", "g");
js_re!(EDGE_QUOTES, r#"^["']|["']$"#, "g");
js_re!(UPPER, r"[A-Z]");
js_re!(WS, r"\s");

/// What Atlas saves as a memory: plain words, no JSON or code marks, a capital to start (unless the first word is
/// written its own way: iPhone, eBay).
pub fn memory(s: &str) -> String {
    let mut t = reply(s);
    if js::trim_start(&t).starts_with('{') {
        t = js::exec_all(&JSON_PAIR, &t).iter().map(|m| m[1].unwrap_or("")).collect::<Vec<_>>().join(". ");
    }
    t = js::replace_with(&FENCE, &t, true, |g| g[2].unwrap_or("").to_owned());
    t = js::replace_all(&BACKTICK, &t, "");
    t = js::replace_all(&BRACKETS, &t, "");
    t = js::replace_all(&SPACES, &t, " ");
    let t = js::replace_all(&EDGE_QUOTES, js::trim(&t), "");
    let first = js::split(&WS, &t).first().copied().unwrap_or("").to_owned();
    if !t.is_empty() && !js::test(&UPPER, &first) {
        let mut cs = t.chars();
        let c = cs.next().map(|c| js::upper(&c.to_string())).unwrap_or_default();
        format!("{c}{}", cs.as_str())
    } else {
        t
    }
}

js_re!(MD_LINK, r"!?\[([^\]]*)\]\((?:[^()\s]|\([^()\s]*\))*\)", "g");
js_re!(BARE_URL, r"(https?:\/\/|www\.)\S+", "g");
js_re!(TABLE_DIVIDER, r"^\|?[\s:|-]*-{2,}[\s:|-]*\|?$");
js_re!(LEAD_MARKS, r"^[#> ]+");
js_re!(EDGE_PIPES, r"^[| ]+|[| ]+$", "g");
js_re!(CELL_PIPES, r"\s*\|\s*", "g");
js_re!(BULLET, r"^([-*•]|\d+[.)])\s+");
js_re!(END_PUNCT, r"[.!?…:;,]$");
js_re!(MARKS, r"[*_#`~^\\]", "g");
js_re!(DASHES, r"\s*[–—]\s*", "g");
js_re!(AMP, r"&", "g");
js_re!(PERCENT, r"(\d)\s*%", "g");
// "?", "!" and "…" are what a voice makes its tune from (R34, R35): they get through as written
js_re!(ELLIPSIS, r"\.{3,}", "g");
js_re!(TUNE, r#"([.!?…]["'”’)]*)\.(?=\s|$)"#, "g");
js_re!(EMPTY_PARENS, r"\(\s*\)", "g");
js_re!(DOTS, r"\.\s*\.+", "g");
js_re!(COMMA_PUNCT, r",\s*([.,!?])", "g");

/// What Atlas says aloud: link words not addresses, tables read with pauses, no markdown marks, one sentence a line.
pub fn spoken(s: &str) -> String {
    let t = js::replace_all(&FENCE, &reply(s), " There's some code on screen. ");
    let t = js::replace_all(&ELLIPSIS, &t, "…"); // the voice hears a pause in it; three full stops became one
    let t = js::replace_all(&BARE_URL, &js::replace_all(&MD_LINK, &t, "$1"), "a link");
    let lines: Vec<String> = t
        .split('\n')
        .filter(|l| !js::test(&TABLE_DIVIDER, js::trim(l)))
        .map(|l| {
            let l = js::replace(&LEAD_MARKS, js::trim(l), false, "");
            let l = js::replace_all(&EDGE_PIPES, &l, "");
            let l = js::replace_all(&CELL_PIPES, &l, ", ");
            js::replace(&BULLET, &l, false, "")
        })
        .filter(|l| !l.is_empty())
        .collect();
    let t = lines
        .iter()
        .map(|l| {
            if js::test(&END_PUNCT, l) {
                if let Some(x) = l.strip_suffix(':') { format!("{x}.") } else { l.clone() }
            } else {
                format!("{l}.")
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut t = js::replace_all(&MARKS, &t, "");
    for (r, w) in [
        (&DASHES, ", "),
        (&AMP, " and "),
        (&PERCENT, "$1 percent"),
        (&TUNE, "$1"), // the tune of a question or a quotation, not a full stop after it
        (&EMPTY_PARENS, ""),
        (&DOTS, "."),
        (&COMMA_PUNCT, "$1"),
        (&SPACES, " "),
    ] {
        t = js::replace_all(r, &t, w);
    }
    js::trim(&t).to_owned()
}
