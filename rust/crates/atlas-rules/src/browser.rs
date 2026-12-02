//! The parts of a bot's browser that need no browser: which addresses it may open, safe file names, the page as
//! text for the model, picking an element, and which browser actions need the user's OK (money always does).
//!
//! From the phone's `BrowserRules.kt` (cases: `BrowserRulesTest.kt`, repeated in `tests/browser.rs`), with Kotlin's
//! string semantics ([`crate::bot_files::kt`]). The PC's browser (`desktop/botbrowser.js`) asks on the same money
//! signals (`PAY_PATH`, `MONEY_WORDS` are the same patterns there).

use crate::bot_files::kt;
use crate::js::{self, js_re};
use serde_json::Value;
use std::fmt::Write as _;

/// Readable page text sent after reading a page.
pub const READ_CHARS: usize = 6000;
/// Readable page text sent after an action.
pub const ACTION_CHARS: usize = 2500;
/// Interactive elements listed.
pub const MAX_ELEMENTS: usize = 150;
/// The largest download.
pub const MAX_DOWNLOAD_BYTES: u64 = 50 * 1024 * 1024;

fn local(rest: &str) -> bool {
    rest.starts_with("127.0.0.1") || rest.starts_with("localhost")
}

js_re!(SCHEME, r"^[a-z][a-z0-9+.-]*:");
js_re!(HOST_PORT, r"^[^/:]+:\d+(/|$)");
js_re!(BARE_HOST, r"^[a-z0-9-]+(\.[a-z0-9-]+)+(:\d+)?([/?#].*)?$", "i");

/// An address the bot may open: http(s) only; a bare "example.com/x" becomes https, and plain http only to the phone
/// itself. `None` for anything else (javascript:, file:, intent:, content:, data:), which a page could use to reach
/// into the phone.
pub fn normalize_url(raw: &str) -> Option<String> {
    let u = kt::trim(raw);
    if u.is_empty() || u.chars().any(kt::is_space) {
        return None;
    }
    let lower = u.to_lowercase();
    if lower.starts_with("https://") {
        return (js::len(u) > 8).then(|| u.to_owned());
    }
    if let Some(rest) = lower.strip_prefix("http://") {
        if js::len(u) <= 7 {
            return None;
        }
        return Some(if local(rest) { u.to_owned() } else { format!("https://{}", &u[7..]) });
    }
    if js::test(&SCHEME, &lower) && !js::test(&HOST_PORT, &lower) {
        return None;
    }
    if !js::test(&BARE_HOST, u) && !lower.starts_with("localhost") && !lower.starts_with("127.0.0.1") {
        return None;
    }
    Some(if local(&lower) { format!("http://{u}") } else { format!("https://{u}") })
}

/// `java.net.URLDecoder.decode(s, "UTF-8")`: `+` is a space, `%XX` bytes; `None` when a `%` escape is malformed.
fn url_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' => {
                let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
                if h.starts_with(['+', '-']) {
                    return None;
                }
                out.push(u8::from_str_radix(h, 16).ok()?);
                i += 3;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    Some(String::from_utf8_lossy(&out).into_owned())
}

js_re!(UNSAFE, r"[^A-Za-z0-9._ ()-]", "g");

/// A file name that's safe on disk: no folders, no odd characters, not empty, not too long.
pub fn safe_file_name(raw: Option<&str>, fallback: &str) -> String {
    let r = raw.unwrap_or("");
    let after = |s: &str, c: char| s.rsplit(c).next().unwrap_or("").to_owned();
    let before = |s: &str, c: char| s.split(c).next().unwrap_or("").to_owned();
    let n = before(&before(&after(&after(r, '/'), '\\'), '?'), '#');
    let n = url_decode(&n).unwrap_or(n);
    let mut n = kt::trim(&js::replace_all(&UNSAFE, &n, "_")).trim_start_matches('.').to_owned();
    if n.is_empty() || n.chars().all(|c| c == '_' || c == '.') {
        fallback.clone_into(&mut n);
    }
    if js::len(&n) > 100 {
        let ext = n.rfind('.').map_or(String::new(), |i| js::take(&n[i + 1..], 10).to_owned());
        n = format!("{}{}", js::take(&n, 90), if ext.is_empty() { String::new() } else { format!(".{ext}") });
    }
    n
}

js_re!(DISPOSITION_STAR, r"filename\*\s*=\s*[^']*'[^']*'([^;]+)", "i");
js_re!(DISPOSITION, r#"filename\s*=\s*"?([^";]+)"?"#, "i");

/// The file name a Content-Disposition header gives, if any.
pub fn name_from_disposition(cd: Option<&str>) -> Option<String> {
    let cd = cd.filter(|c| !kt::is_blank(c))?;
    if let Some(m) = js::exec(&DISPOSITION_STAR, cd) {
        return Some(kt::trim(m[1].unwrap_or("")).trim_matches('"').to_owned());
    }
    js::exec(&DISPOSITION, cd).map(|m| kt::trim(m[1].unwrap_or("")).to_owned())
}

/// One interactive element the page script reported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    /// Its number, for the model to name it by.
    pub n: i64,
    /// link, button, field, checkbox…
    pub kind: String,
    /// What it says (whitespace collapsed, at most 120).
    pub label: String,
    /// Where a link goes.
    pub href: Option<String>,
    /// A field's value.
    pub value: Option<String>,
    /// A checkbox's state.
    pub checked: Option<bool>,
    /// Greyed out.
    pub disabled: bool,
    /// Inside a form (Enter would submit it).
    pub in_form: bool,
}

js_re!(SPACES, r"\s+", "g");

fn opt_string(o: &Value, k: &str) -> String {
    match o.get(k) {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    }
}

/// The elements from the page script's JSON list.
pub fn parse_elements(arr: &Value) -> Vec<Element> {
    js::arr(Some(arr))
        .iter()
        .filter(|o| o.is_object())
        .map(|o| {
            let label = js::take(kt::trim(&js::replace_all(&SPACES, &opt_string(o, "label"), " ")), 120).to_owned();
            let href = Some(opt_string(o, "href")).filter(|h| !kt::is_blank(h));
            let kind =
                if o.get("kind").is_some_and(|k| !k.is_null()) { opt_string(o, "kind") } else { "element".into() };
            Element {
                n: o.get("n").and_then(Value::as_f64).map_or(0, |x| x as i64),
                kind,
                label,
                href,
                value: o.get("value").map(|_| js::take(&opt_string(o, "value"), 80).to_owned()),
                checked: o.get("checked").map(|c| c.as_bool().unwrap_or(c.as_str() == Some("true"))),
                disabled: o.get("disabled").and_then(Value::as_bool).unwrap_or(false),
                in_form: o.get("inForm").and_then(Value::as_bool).unwrap_or(false),
            }
        })
        .collect()
}

/// One line per element, the way the model sees it: `[3] button “Search”`.
pub fn element_line(e: &Element) -> String {
    let mut s = format!("[{}] {}", e.n, e.kind);
    if !e.label.is_empty() {
        let _ = write!(s, " “{}”", e.label);
    }
    if let Some(v) = &e.value {
        if v.is_empty() {
            s.push_str(" (empty)");
        } else {
            let _ = write!(s, " = “{v}”");
        }
    }
    if let Some(c) = e.checked {
        s.push_str(if c { " (on)" } else { " (off)" });
    }
    if e.disabled {
        s.push_str(" (disabled)");
    }
    if let Some(h) = &e.href
        && !h.to_lowercase().starts_with("javascript")
    {
        s.push_str(" → ");
        s.push_str(js::take(h, 90));
    }
    s
}

js_re!(TABS_SPACES, r"[ \t]+", "g");
js_re!(MANY_NEWLINES, r"\n{3,}", "g");

/// The page as text for the model, from what the page script reported (`chars` caps the readable text).
pub fn page_text(page: &Value, chars: usize) -> String {
    let mut s = String::new();
    let title = opt_string(page, "title");
    let title = if kt::is_blank(&title) { "(no title)".to_owned() } else { title };
    let _ = write!(s, "Page: {}\nURL: {}\n", js::take(&title, 150), js::take(&opt_string(page, "url"), 300));
    let flag = |k: &str| page.get(k).and_then(Value::as_bool).unwrap_or(false);
    if flag("password") {
        s.push_str("Note: This page has a password field: the user must sign in themselves. Use ask_user to ask them to sign in in the bot's browser, then carry on.\n");
    }
    if flag("captcha") {
        s.push_str("Note: This page shows a human check (CAPTCHA). Don't try to solve it: use ask_user to ask the user to complete it in the bot's browser.\n");
    }
    let els = parse_elements(page.get("elements").unwrap_or(&Value::Null));
    if els.is_empty() {
        s.push_str("\nNo buttons, links or fields found on this part of the page.\n");
    } else {
        s.push_str("\nWhat you can use (by number):\n");
        for e in &els {
            s.push_str(&element_line(e));
            s.push('\n');
        }
        let more = page.get("more").and_then(Value::as_i64).unwrap_or(0);
        if more > 0 {
            let _ = writeln!(s, "(and {more} more further down: scroll, then read the page again)");
        }
    }
    let text = js::replace_all(&MANY_NEWLINES, &js::replace_all(&TABS_SPACES, &opt_string(page, "text"), " "), "\n\n");
    let text = kt::trim(&text);
    if !text.is_empty() {
        s.push_str("\nText on the page:\n");
        s.push_str(js::take(text, chars));
        if js::len(text) > chars {
            s.push_str("\n(… cut: scroll and read again for more)");
        }
    }
    kt::trim(&s).to_owned()
}

/// Finds an element by number (`12`, `[12]`) or by its words: exact words first, then the first that contains them.
pub fn pick<'a>(target: &str, els: &'a [Element]) -> Option<&'a Element> {
    let t = kt::trim(target);
    let t = t.strip_prefix('[').unwrap_or(t);
    let t = kt::trim(t.strip_suffix(']').unwrap_or(t));
    if let Ok(n) = t.parse::<i32>() {
        return els.iter().find(|e| e.n == i64::from(n));
    }
    if t.is_empty() {
        return None;
    }
    let lt = t.to_lowercase();
    els.iter()
        .find(|e| e.label.to_lowercase() == lt)
        .or_else(|| els.iter().find(|e| e.label.to_lowercase().contains(&lt)))
}

// `iu`: the phone's regex folds case by Unicode (Android: "Case-insensitive matching is Unicode-aware"), so "Purchaſe"
// and a Kelvin-sign "Book now" ask there; these must not ask less
js_re!(
    RISKY_WORDS,
    r"\b(send|post|publish|share|tweet|reply|buy|purchase|pay|payment|checkout|check out|order|place order|book|reserve|confirm|delete|remove|erase|transfer|donate|subscribe|unsubscribe|submit|sign up|signup|register|create account|join|apply|agree|accept|i agree|sign out|log out|logout|deactivate|close account|cancel subscription|report|block)\b",
    "iu"
);

/// Whether an element's words make clicking it need an OK.
pub fn risky(label: Option<&str>) -> bool {
    label.is_some_and(|l| js::test(&RISKY_WORDS, l))
}

/// What the page says about an action, read right before it: the address, payment or card fields, the target's
/// hidden words (aria-label, title, name, id, value) and its form (address and submit buttons).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signals {
    /// The page address.
    pub url: String,
    /// Payment or card fields on the page.
    pub pay_fields: bool,
    /// The target element's words beyond its visible text.
    pub element_text: String,
    /// Its form's address and submit buttons.
    pub form_text: String,
    /// The page couldn't be checked (its script failed or didn't answer): money can't be ruled out, so it counts as a
    /// payment page (0.11.5, `BrowserRules.kt`).
    pub unread: bool,
}

/// The browser actions the money rule covers.
pub const MONEY_TOOLS: [&str; 5] =
    ["browser_click", "browser_type", "browser_press", "browser_select", "browser_fill_login"];
js_re!(
    PAY_PATH,
    r"(check-?out|/pay(ment)?s?(\b|/|\?|$)|/billing|/purchase|/place-?order|/order/(confirm|review|pay)|/cart/pay|/donate|/subscribe)",
    "iu"
);
js_re!(
    MONEY_WORDS,
    r"\b(buy|purchase|pay|payment|checkout|check ?out|place ?order|order now|complete order|confirm order|subscribe|donate|book now|card number|cvv|cvc|iban)\b",
    "iu"
);

/// A page where money changes hands: payment fields, or an address whose path reads like checkout/payment.
pub fn payment_page(s: &Signals) -> bool {
    s.pay_fields || s.unread || pay_path(s)
}

/// An address that reads like checkout or payment.
fn pay_path(s: &Signals) -> bool {
    let after_scheme = s.url.split_once("://").map_or(s.url.as_str(), |(_, r)| r);
    let path = after_scheme.split_once('/').map_or("", |(_, p)| p);
    js::test(&PAY_PATH, &format!("/{path}"))
}

/// True when `tool` on this page must always wait for a tap: no standing rule and no "allow on this site" skips it.
pub fn money_risk(tool: &str, s: &Signals) -> bool {
    MONEY_TOOLS.contains(&tool)
        && (payment_page(s) || js::test(&MONEY_WORDS, &s.element_text) || js::test(&MONEY_WORDS, &s.form_text))
}

/// The text the action's kind is judged by: everything it says, so the strongest risk wins.
pub fn risk_text(label: Option<&str>, s: &Signals) -> String {
    let pay = if payment_page(s) { Some("payment") } else { None };
    [label, Some(s.element_text.as_str()), Some(s.form_text.as_str()), pay]
        .iter()
        .flatten()
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The arguments of a browser action that its approval sentence names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// `target`.
    pub target: String,
    /// `text`.
    pub text: String,
    /// `option`.
    pub option: String,
    /// `key`.
    pub key: String,
    /// `entry` (a saved sign-in).
    pub entry: String,
    /// `submit`.
    pub submit: bool,
}

/// A browser action that needs the user's OK, as a sentence saying what would happen; `None` when the bot can go
/// ahead. `label`: what the target says; `in_form`: it sits in a form; `site`: the page's host.
pub fn approval(
    tool: &str,
    args: &Args,
    label: Option<&str>,
    in_form: bool,
    site: &str,
    signals: &Signals,
) -> Option<String> {
    let where_ = if kt::is_blank(site) { String::new() } else { format!(" on {site}") };
    // money first: on a payment page, or where the element or its form says buy/pay/order, every action asks
    // (a page Atlas couldn't check is said as it is, not called a payment page)
    if money_risk(tool, signals) {
        let pay = if signals.unread && !signals.pay_fields && !pay_path(signals) {
            "a page Atlas couldn't check for payments"
        } else {
            "a payment page"
        };
        return Some(match tool {
            "browser_click" => format!("Click “{}” on {pay}{where_}", js::take(label.unwrap_or(&args.target), 60)),
            "browser_type" => format!("Type into {pay}{where_}{}", if args.submit { " and submit it" } else { "" }),
            "browser_select" => format!("Choose “{}” on {pay}{where_}", js::take(&args.option, 40)),
            "browser_press" => format!("Press {} on {pay}{where_}", js::take(&args.key, 20)),
            _ => format!("Sign in on {pay}{where_} with your saved sign-in “{}”", js::take(&args.entry, 40)),
        });
    }
    match tool {
        "browser_click" if risky(label) => Some(format!("Click “{}”{where_}", js::take(label.unwrap_or(""), 60))),
        "browser_fill_login" => {
            Some(format!("Sign in{where_} with your saved sign-in “{}”", js::take(&args.entry, 40)))
        }
        "browser_type" if args.submit => Some(format!("Type “{}” and submit{where_}", js::take(&args.text, 60))),
        // "return" is pressed as Enter too, so it needs the same OK
        "browser_press" if matches!(kt::trim(&args.key).to_lowercase().as_str(), "enter" | "return") && in_form => {
            let what = label.map(|l| format!(" (“{}”)", js::take(l, 40))).unwrap_or_default();
            Some(format!("Press Enter, which submits the form{what}{where_}"))
        }
        _ => None,
    }
}

/// The host of a URL for messages ("amazon.com"), "" when it has none.
pub fn host(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return String::new() };
    if scheme.is_empty()
        || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
        || url.chars().any(char::is_whitespace)
    {
        return String::new();
    }
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let hostport = auth.rsplit('@').next().unwrap_or("");
    let h = if hostport.starts_with('[') {
        hostport.split(']').next().map(|x| format!("{x}]")).unwrap_or_default()
    } else {
        hostport.split(':').next().unwrap_or("").to_owned()
    };
    h.strip_prefix("www.").map_or(h.clone(), str::to_owned)
}
