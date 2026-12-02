//! The older approval categories: what kind of risky action a described action is, from its wording or its tool.
//!
//! From `desktop/renderer/botx.js` (`guessCategory`, `categoryFor`, `connectionCategory`, `projectCategory`,
//! `modeFor`) and the phone's `BotExtras.Rules`. Autonomy ([`crate::autonomy`]) turns a category into a kind.

use crate::js::{self, js_re};

/// The categories, in the order the apps list them; the last is the catch-all.
pub const CATEGORIES: [(&str, &str); 8] = [
    ("message", "Send a message or email"),
    ("publish", "Publish or post something"),
    ("purchase", "Buy or pay"),
    ("delete", "Delete or overwrite"),
    ("account", "Change an account, permission or security setting"),
    ("terms", "Accept terms or sign up"),
    ("command", "Run a command that changes things"),
    ("other", "Anything else that needs an OK"),
];

/// A category's label (unknown ids get the catch-all's).
pub fn category_label(id: &str) -> &'static str {
    CATEGORIES.iter().find(|c| c.0 == id).unwrap_or(&CATEGORIES[7]).1
}

js_re!(
    PURCHASE,
    r"\b(buy|purchase|pay|payment|checkout|check out|order|subscribe|donate|transfer money|book(ing)?|ticket)\b"
);
js_re!(DELETE, r"\b(delete|remove|erase|wipe|overwrite|discard|clear|uninstall|trash|empty)\b");
js_re!(
    ACCOUNT,
    r"\b(password|permission|security|account setting|settings|two[- ]factor|2fa|log ?out|sign ?out|privacy|role|access)\b"
);
js_re!(TERMS, r"\b(accept|agree|terms|sign ?up|register|create an account|consent)\b");
js_re!(PUBLISH, r"\b(post|publish|tweet|share publicly|upload|comment|reply publicly|go live)\b");
js_re!(MESSAGE, r"\b(send|email|e-mail|message|text|sms|whatsapp|dm|call|invite|reply|forward)\b");
js_re!(COMMAND, r"\b(command|script|install|run)\b");

/// The kind of risky action a described action is, from its wording (`guessCategory`).
pub fn guess_category(text: &str) -> &'static str {
    let t = js::lower(text);
    for (re, cat) in [
        (&PURCHASE, "purchase"),
        (&DELETE, "delete"),
        (&ACCOUNT, "account"),
        (&TERMS, "terms"),
        (&PUBLISH, "publish"),
        (&MESSAGE, "message"),
        (&COMMAND, "command"),
    ] {
        if js::test(re, &t) {
            return cat;
        }
    }
    "other"
}

/// The arguments the category rules read from a tool call.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CallArgs {
    /// `label` (a tapped button's words).
    pub label: Option<String>,
    /// `text` (typed text).
    pub text: Option<String>,
    /// `method` (call_api).
    pub method: Option<String>,
    /// `path` (call_api).
    pub path: Option<String>,
    /// `command` (project_run).
    pub command: Option<String>,
}

/// The strongest risk in everything an action says (`strongestCategory`).
pub fn strongest_category(text: &str, tool: Option<&str>, a: &CallArgs) -> &'static str {
    let g = guess_category(text);
    match tool {
        Some(t) if g == "other" => category_for(t, a),
        _ => g,
    }
}

/// The kind of risky action a tool call is (`categoryFor`). The phone's own tools are here too (`calendar_change`,
/// `reply_message`, `send_sms`, `long_press`, from `BotExtras.kt`); the PC has no tools by those names.
pub fn category_for(tool: &str, a: &CallArgs) -> &'static str {
    match tool {
        "run_command" => "command",
        "write_file" | "forget" | "update_reminder" | "email_delete" | "calendar_change" => "delete",
        "open_link" | "email_send" | "reply_message" | "send_sms" => "message",
        "press_keys" | "type_text" | "tap" | "click" | "long_press" => {
            let words = a.label.as_deref().filter(|s| !s.is_empty()).or(a.text.as_deref()).unwrap_or("");
            match guess_category(words) {
                "other" => "message",
                g => g,
            }
        }
        _ => connection_category(tool, a).unwrap_or("other"),
    }
}

/// The kind of an action from its tool, arguments and description, as the approval asks it (`categoryOf` in the
/// PC's `botx.js` and the phone's `BotExtras.kt`): a saved sign-in is always the account kind, a project action its
/// project kind, a connection its connection kind; otherwise the description's strongest risk, then the tool's.
pub fn category_of(tool: Option<&str>, a: &CallArgs, what: &str) -> &'static str {
    let t = tool.unwrap_or("");
    if t == "browser_fill_login" {
        return "account";
    }
    if t.starts_with("project_") {
        return project_category(t, a);
    }
    if let Some(c) = connection_category(t, a) {
        return c;
    }
    let g = guess_category(what);
    match tool {
        Some(t) if g == "other" && !t.is_empty() => category_for(t, a),
        _ => g,
    }
}

js_re!(PATH_PUNCT, r"[/_.?=&-]+", "g");
js_re!(PLURAL, r"(\w{3,})s\b", "g");
js_re!(UNDERSCORES, r"_+", "g");

/// The kind of an MCP tool (`mcp__server__tool`) or web API call (`call_api`); `None` when it isn't one.
pub fn connection_category(tool: &str, a: &CallArgs) -> Option<&'static str> {
    if tool == "call_api" {
        let m = js::upper(a.method.as_deref().filter(|s| !s.is_empty()).unwrap_or("GET"));
        if m == "DELETE" {
            return Some("delete");
        }
        let words = js::replace_all(&PATH_PUNCT, a.path.as_deref().unwrap_or(""), " ");
        let g = guess_category(&format!("{words} {}", js::replace_all(&PLURAL, &words, "$1")));
        return Some(if g == "command" { "other" } else { g });
    }
    if !tool.starts_with("mcp__") {
        return None;
    }
    let name = tool.split("__").skip(2).collect::<Vec<_>>().join(" ");
    let g = guess_category(&js::replace_all(&UNDERSCORES, &name, " "));
    Some(if g == "command" { "other" } else { g })
}

js_re!(
    PROJECT_PUBLISH,
    r"\b(git\s+push|publish|deploy|vercel|netlify|firebase|wrangler|twine|nuget\s+push|surge|gh-pages)\b",
    "i"
);
js_re!(PROJECT_ACCOUNT, r"\b(sudo|runas|--global)\b|config\s+--global", "i");

/// The kind of a project action that needs an OK, from the tool and its command (`projectCategory`).
pub fn project_category(tool: &str, a: &CallArgs) -> &'static str {
    if tool == "project_delete" {
        return "delete";
    }
    let c = a.command.as_deref().unwrap_or("");
    if js::test(&PROJECT_PUBLISH, c) {
        "publish"
    } else if js::test(&PROJECT_ACCOUNT, c) {
        "account"
    } else {
        "command"
    }
}

/// `ask` (the default), `allow` or `deny`: the user's choice for a category (`modeFor`).
pub fn mode_for(mode: Option<&str>) -> &'static str {
    match mode {
        Some("allow") => "allow",
        Some("deny") => "deny",
        _ => "ask",
    }
}
