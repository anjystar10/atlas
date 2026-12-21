//! What needs the user's OK before a bot may do it, from the tool and its arguments alone.
//!
//! Ported from the phone's `BotRules` (`phoneApproval`, `pcApproval`, `approvalControl`, `ownScreenRefusal`,
//! `isReadOnlyCommand` in `BotJournal.kt`) and the PC's `approvalFor` / `readOnlyCommand` (`bots.js`). Each returns a
//! sentence saying what would happen (shown on the approval card), or `None` when the bot may go ahead. These are the
//! first line of defence; the autonomy rules ([`atlas_rules::autonomy`]) then decide whether the user is asked, and
//! money and the high kinds always are (ROADMAP §2).
//!
//! The device's own facts (what the tapped element says, which app is in front) are gathered by the app and passed
//! in; the decision is made here.

use crate::text::{self, take};
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

// `(?-u:\b)` and `(?-u:\s)`: JavaScript's word boundary and whitespace over ASCII words, as both originals match them
// (the regex crate here is built without the Unicode word tables, to keep the phone's library small).
static RISKY_WORDS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(send|post|publish|share|tweet|reply|buy|purchase|pay|payment|checkout|check out|order|place order|book|confirm|delete|remove|erase|transfer|subscribe|unsubscribe|submit|call|dial|sign out|log out|uninstall|reset|accept|decline|block|report)(?-u:\b)").ok()
});
static APPROVAL_CONTROLS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)^(approve|approve all( [0-9]+)?|approve whole plan|allow today|allow once|always allow|always allow this kind|go ahead|for today|for this bot|whole plan|carry on|give it more today)$").ok()
});
static READ_ONLY_COMMAND: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?-u:\s)*(get-[a-z]+|test-path|test-connection|select-string|measure-object|resolve-path|where\.exe|where|dir|ls|cat|type|echo|hostname|whoami|ipconfig|systeminfo|tasklist|ping)(?-u:\b)[^;|&>]*$").ok()
});
static ENTER_KEY: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)enter(?-u:\b)|(?-u:\b)return(?-u:\b)").ok());

fn matches(re: &LazyLock<Option<Regex>>, s: &str) -> bool {
    // a pattern that didn't compile can't happen (they're literals, tested below); failing closed would ask for
    // everything, failing open would ask for nothing: the tests make sure neither is ever reached
    re.as_ref().is_some_and(|r| r.is_match(s))
}

const RISKY_SCHEMES: [&str; 5] = ["tel:", "sms:", "smsto:", "mms:", "mailto:"];

fn arg(args: &Value, k: &str) -> String {
    text::field(args, k)
}

/// Anything that could chain or hide a second command (new lines, `$( )`, backticks, script blocks, pipes,
/// redirects) is never "read-only".
fn chains(c: &str) -> bool {
    c.chars().any(|ch| matches!(ch, '\r' | '\n' | '`' | '$' | '(' | '{' | ';' | '|' | '&' | '<' | '>'))
}

/// Whether a PC command only looks at things (then a bot may run it without asking).
pub fn is_read_only_command(c: &str) -> bool {
    !chains(c) && matches(&READ_ONLY_COMMAND, c)
}

fn risky_link(args: &Value) -> Option<String> {
    let url = arg(args, "url");
    let u = text::trim(&url).to_lowercase();
    if RISKY_SCHEMES.iter().any(|s| u.starts_with(s)) { Some(url) } else { None }
}

/// Phone tools that need the user's OK, as a sentence; `None` when it can go ahead. `element_label` is what the screen
/// element a `tap`/`long_press` points at says. Tools this doesn't know are the app's to judge (its connections,
/// email, messages and calendar rules), passed in as `extra`.
pub fn phone_approval(tool: &str, args: &Value, element_label: Option<&str>, extra: Option<&str>) -> Option<String> {
    match tool {
        "forget" => Some("Delete a saved memory".into()),
        "update_reminder" => match arg(args, "action").as_str() {
            "delete" => Some("Delete a reminder from your Log".into()),
            "cancel" => Some("Cancel a reminder".into()),
            _ => None,
        },
        "open_link" => {
            risky_link(args).map(|url| format!("Open {} (starts a call, message or email)", take(text::trim(&url), 80)))
        }
        "tap" | "long_press" => element_label
            .filter(|l| matches(&RISKY_WORDS, l))
            .map(|l| format!("{} “{}”", if tool == "tap" { "Tap" } else { "Press and hold" }, take(l, 60))),
        "type_text" => {
            let enter = args.get("press_enter").and_then(Value::as_bool).unwrap_or(false);
            if enter { Some(format!("Type “{}” and press send/enter", take(&arg(args, "text"), 60))) } else { None }
        }
        _ => extra.map(str::to_owned),
    }
}

/// The PC's tools (and the Log's) that need the user's OK, as a sentence; `None` when it can go ahead (`approvalFor`).
pub fn pc_approval(tool: &str, args: &Value) -> Option<String> {
    match tool {
        "run_command" => {
            let c = arg(args, "command");
            if is_read_only_command(&c) {
                None
            } else {
                Some(format!("Run this command on your PC: {}", take(&c, 160)))
            }
        }
        // a new line in typed text is pressed as Enter on the PC, which may send or submit something
        "type_text" => {
            let t = arg(args, "text");
            if t.contains('\n') || t.contains('\r') {
                Some(format!(
                    "Type “{}” with Enter (this may send or submit something)",
                    take(&text::squash_spaces(&t), 60)
                ))
            } else {
                None
            }
        }
        "write_file" => Some(format!("Write the file {}", take(&arg(args, "path"), 120))),
        "forget" => Some("Delete a saved memory".into()),
        "update_reminder" => match arg(args, "action").as_str() {
            "delete" => Some("Delete a reminder from your Log".into()),
            "cancel" => Some("Cancel a reminder".into()),
            _ => None,
        },
        "open_link" => risky_link(args).map(|url| format!("Open {} (starts a call, message or email)", take(&url, 80))),
        "press_keys" => {
            let keys = arg(args, "keys");
            if matches(&ENTER_KEY, &keys) {
                Some(format!("Press {keys} (this may send or submit something)"))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Atlas's own approval controls (its notifications' and cards' buttons). A bot driving the screen could otherwise
/// pull down the notifications and tap "Approve" on its own (or another bot's) request: a tap on one of these always
/// waits for the user's own tap, whatever standing permission there is.
pub fn approval_control(label: Option<&str>) -> bool {
    label.is_some_and(|l| matches(&APPROVAL_CONTROLS, text::trim(&text::squash_spaces(l))))
}

/// A bot may never work Atlas's own screens (its chat would take typed text as the user's own words; its cards and
/// settings grant permissions). `front`: the app on screen now; `me`: Atlas's own package. The error, or `None`.
pub fn own_screen_refusal(tool: &str, args: &Value, front: Option<&str>, me: &str) -> Option<&'static str> {
    if me.is_empty() || front != Some(me) {
        return None;
    }
    // `click` and `press_keys` are the PC's names for the same things (the PC's app passes its own window as `front`)
    let drives = matches!(tool, "tap" | "long_press" | "type_text" | "swipe" | "click" | "press_keys")
        || (tool == "press_key" && text::trim(&arg(args, "key")).to_lowercase() == "enter");
    drives.then_some(
        "Error: a bot can't use Atlas's own screens (only the user answers Atlas). Go home or open the app you need first, or do it another way.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_patterns_compile() {
        for re in [&RISKY_WORDS, &APPROVAL_CONTROLS, &READ_ONLY_COMMAND, &ENTER_KEY] {
            assert!(re.is_some());
        }
    }

    #[test]
    fn consequential_phone_actions_need_an_ok() {
        let none = json!({});
        assert!(phone_approval("tap", &json!({"element": 3}), Some("Send"), None).is_some());
        assert!(phone_approval("tap", &none, Some("Place order"), None).is_some());
        assert!(phone_approval("tap", &none, Some("Search"), None).is_none());
        assert!(phone_approval("tap", &none, None, None).is_none());
        assert!(phone_approval("type_text", &json!({"text": "hi", "press_enter": true}), None, None).is_some());
        assert!(phone_approval("type_text", &json!({"text": "hi"}), None, None).is_none());
        assert!(phone_approval("open_link", &json!({"url": "tel:123"}), None, None).is_some());
        assert!(phone_approval("open_link", &json!({"url": "https://example.com"}), None, None).is_none());
        assert!(phone_approval("forget", &none, None, None).is_some());
        assert!(phone_approval("update_reminder", &json!({"action": "delete"}), None, None).is_some());
        assert!(phone_approval("update_reminder", &json!({"action": "done"}), None, None).is_none());
        assert!(phone_approval("web_search", &none, None, None).is_none());
        assert_eq!(
            phone_approval("calendar_change", &none, None, Some("Change an event")).as_deref(),
            Some("Change an event")
        );
        assert_eq!(phone_approval("tap", &none, Some("Send"), None).as_deref(), Some("Tap “Send”"));
        assert_eq!(
            phone_approval("long_press", &none, Some("Delete"), None).as_deref(),
            Some("Press and hold “Delete”")
        );
    }

    #[test]
    fn consequential_pc_actions_need_an_ok_the_same_rule_as_the_phone() {
        assert!(pc_approval("run_command", &json!({"command": "Get-ChildItem C:\\Users"})).is_none());
        assert!(pc_approval("run_command", &json!({"command": "Remove-Item C:\\x"})).is_some());
        assert!(pc_approval("run_command", &json!({"command": "Get-ChildItem | Remove-Item"})).is_some());
        assert!(pc_approval("run_command", &json!({"command": "echo $(rm x)"})).is_some());
        assert!(pc_approval("write_file", &json!({"path": "a.txt"})).is_some());
        assert!(pc_approval("press_keys", &json!({"keys": "enter"})).is_some());
        assert!(pc_approval("press_keys", &json!({"keys": "ctrl+t"})).is_none());
        assert!(pc_approval("open_link", &json!({"url": "mailto:a@b.c"})).is_some());
        assert!(pc_approval("open_link", &json!({"url": "https://example.com"})).is_none());
        assert!(pc_approval("web_search", &json!({"query": "x"})).is_none());
        assert_eq!(
            pc_approval("run_command", &json!({"command": "Remove-Item C:\\x"})).as_deref(),
            Some("Run this command on your PC: Remove-Item C:\\x")
        );
        assert!(pc_approval("type_text", &json!({"text": "hello\nthere"})).is_some());
        assert!(pc_approval("type_text", &json!({"text": "hello"})).is_none());
    }

    #[test]
    fn a_bot_cant_approve_for_itself() {
        for l in [
            "Approve",
            " approve all 3 ",
            "Approve Whole Plan",
            "Allow Today",
            "Always Allow",
            "Go Ahead",
            "Allow Once",
            "For This Bot",
            "Give It More Today",
        ] {
            assert!(approval_control(Some(l)), "{l}");
        }
        for l in [
            None,
            Some(""),
            Some("Approved orders"),
            Some("Allow"),
            Some("Deny"),
            Some("Undo"),
            Some("Keep Asking"),
            Some("Send"),
            Some("Approve the merge request now"),
        ] {
            assert!(!approval_control(l), "{l:?}");
        }
        let me = "com.anjy.atlas";
        assert!(own_screen_refusal("tap", &json!({}), Some(me), me).is_some());
        assert!(own_screen_refusal("type_text", &json!({"text": "yes approve"}), Some(me), me).is_some());
        assert!(own_screen_refusal("press_key", &json!({"key": " Enter"}), Some(me), me).is_some());
        assert!(own_screen_refusal("press_key", &json!({"key": "home"}), Some(me), me).is_none(), "it may still leave");
        assert!(own_screen_refusal("tap", &json!({}), Some("com.whatsapp"), me).is_none());
        assert!(own_screen_refusal("tap", &json!({}), None, me).is_none());
    }
}
