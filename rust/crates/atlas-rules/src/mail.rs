//! Email, the plain part: which servers an address uses, HTML → readable text, leaving out the quoted history under
//! a reply, quoting for a reply, reading a search like "from:anna is:unread", email ids, and what went wrong.
//!
//! From `desktop/mailtext.js` and `MailText.kt` (cases: `tools/mail-fixtures.json`). No network here.

use crate::js::{self, js_re};
use crate::when::Zone;
use serde_json::{Value, json};

/// A known mail provider.
pub struct Provider {
    /// Stable id.
    pub id: &'static str,
    /// What the user calls it.
    pub name: &'static str,
    /// Address domains.
    pub domains: &'static [&'static str],
    /// IMAP host, port, TLS (none for webmail-only providers).
    pub imap: Option<(&'static str, u16, bool)>,
    /// SMTP host, port, TLS.
    pub smtp: Option<(&'static str, u16, bool)>,
    /// Webmail-only: the provider no longer lets apps sign in with a password, so Atlas reads it in its browser.
    pub webmail: Option<&'static str>,
    /// How to sign in.
    pub help: &'static str,
}

/// The providers Atlas knows by domain.
pub const PROVIDERS: [Provider; 9] = [
    Provider {
        id: "gmail",
        name: "Gmail",
        domains: &["gmail.com", "googlemail.com"],
        imap: Some(("imap.gmail.com", 993, true)),
        smtp: Some(("smtp.gmail.com", 465, true)),
        webmail: None,
        help: "Gmail needs an app password, not your normal password: turn on 2-Step Verification, then make one at https://myaccount.google.com/apppasswords and paste its 16 letters here.",
    },
    Provider {
        id: "yahoo",
        name: "Yahoo Mail",
        domains: &["yahoo.com", "ymail.com", "rocketmail.com", "yahoo.co.uk", "yahoo.fr"],
        imap: Some(("imap.mail.yahoo.com", 993, true)),
        smtp: Some(("smtp.mail.yahoo.com", 465, true)),
        webmail: None,
        help: "Yahoo needs an app password: Yahoo Account Security → Generate app password, then paste it here.",
    },
    Provider {
        id: "icloud",
        name: "iCloud Mail",
        domains: &["icloud.com", "me.com", "mac.com"],
        imap: Some(("imap.mail.me.com", 993, true)),
        smtp: Some(("smtp.mail.me.com", 587, false)),
        webmail: None,
        help: "iCloud needs an app-specific password: account.apple.com → Sign-In and Security → App-Specific Passwords.",
    },
    Provider {
        id: "aol",
        name: "AOL Mail",
        domains: &["aol.com"],
        imap: Some(("imap.aol.com", 993, true)),
        smtp: Some(("smtp.aol.com", 465, true)),
        webmail: None,
        help: "AOL needs an app password: Account Security → Generate app password.",
    },
    Provider {
        id: "zoho",
        name: "Zoho Mail",
        domains: &["zoho.com", "zohomail.com"],
        imap: Some(("imap.zoho.com", 993, true)),
        smtp: Some(("smtp.zoho.com", 465, true)),
        webmail: None,
        help: "With two-factor sign-in on, Zoho needs an app-specific password (Zoho Accounts → Security → App Passwords).",
    },
    Provider {
        id: "fastmail",
        name: "Fastmail",
        domains: &["fastmail.com", "fastmail.fm"],
        imap: Some(("imap.fastmail.com", 993, true)),
        smtp: Some(("smtp.fastmail.com", 465, true)),
        webmail: None,
        help: "Fastmail needs an app password: Settings → Privacy & Security → App passwords.",
    },
    Provider {
        id: "gmx",
        name: "GMX",
        domains: &["gmx.com", "gmx.net", "gmx.de"],
        imap: Some(("imap.gmx.com", 993, true)),
        smtp: Some(("mail.gmx.com", 587, false)),
        webmail: None,
        help: "In GMX settings, allow access through POP3 and IMAP first.",
    },
    Provider {
        id: "outlook",
        name: "Outlook.com",
        domains: &["outlook.com", "hotmail.com", "live.com", "msn.com", "outlook.co.uk", "hotmail.co.uk"],
        imap: None,
        smtp: None,
        webmail: Some("https://outlook.live.com/mail/"),
        help: "Outlook.com stopped letting apps sign in with a password (September 2024), so Atlas reads it in its own browser instead: you sign in there once.",
    },
    Provider {
        id: "proton",
        name: "Proton Mail",
        domains: &["proton.me", "protonmail.com", "pm.me"],
        imap: None,
        smtp: None,
        webmail: Some("https://mail.proton.me/"),
        help: "Proton Mail only allows other apps through its paid Bridge app, so Atlas reads it in its own browser instead: you sign in there once.",
    },
];

js_re!(DOMAIN, r"@([^@\s]+)$");

/// The domain of an address, lower case ("" when it has none).
pub fn domain_of(email: &str) -> String {
    let t = js::lower(js::trim(email));
    js::exec(&DOMAIN, &t).and_then(|m| m[1].map(str::to_owned)).unwrap_or_default()
}

/// The servers for an address: a known provider, or a guess (`imap.<domain>` / `smtp.<domain>`) the user can change.
pub fn preset_for(email: &str) -> Value {
    let d = domain_of(email);
    let server = |s: (&str, u16, bool)| json!({ "host": s.0, "port": s.1, "secure": s.2 });
    match PROVIDERS.iter().find(|p| p.domains.contains(&d.as_str())) {
        Some(p) if p.webmail.is_some() => {
            json!({ "id": p.id, "name": p.name, "webmail": p.webmail, "help": p.help, "known": true })
        }
        Some(p) => {
            json!({ "id": p.id, "name": p.name, "imap": p.imap.map(server), "smtp": p.smtp.map(server), "help": p.help, "known": true })
        }
        None => json!({
            "id": "other",
            "name": if d.is_empty() { "Email".to_owned() } else { d.clone() },
            "imap": { "host": if d.is_empty() { String::new() } else { format!("imap.{d}") }, "port": 993, "secure": true },
            "smtp": { "host": if d.is_empty() { String::new() } else { format!("smtp.{d}") }, "port": 465, "secure": true },
            "help": "If your provider uses two-step sign-in, it probably needs an app password rather than your normal one.",
            "known": false,
        }),
    }
}

js_re!(VALID, r#"^[^\s@<>(),;:"]+@[^\s@<>(),;:"]+\.[^\s@<>(),;:"]+$"#);
js_re!(ADDR_SPLIT, r#"[,;]\s*(?=(?:[^"]*"[^"]*")*[^"]*$)"#);
js_re!(ANGLE_END, r"<([^>]+)>\s*$");

/// Whether `s` is one plain address.
pub fn valid_email(s: &str) -> bool {
    js::test(&VALID, js::trim(s))
}

/// `"Anna <a@x.com>, b@y.com"` → `["Anna <a@x.com>", "b@y.com"]`; `None` when one of them isn't an address.
pub fn split_addresses(s: &str) -> Option<Vec<String>> {
    let parts: Vec<String> =
        js::split(&ADDR_SPLIT, s).iter().map(|x| js::trim(x).to_owned()).filter(|x| !x.is_empty()).collect();
    for p in &parts {
        let inner = js::exec(&ANGLE_END, p).and_then(|m| m[1]).unwrap_or(p);
        if !valid_email(inner) {
            return None;
        }
    }
    Some(parts)
}

fn entity(name: &str) -> Option<&'static str> {
    Some(match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => "\u{A0}",
        "ndash" => "–",
        "mdash" => "—",
        "hellip" => "…",
        "rsquo" => "’",
        "lsquo" => "‘",
        "rdquo" => "”",
        "ldquo" => "“",
        "copy" => "©",
        "reg" => "®",
        "trade" => "™",
        "bull" => "•",
        "middot" => "·",
        "euro" => "€",
        "pound" => "£",
        "eacute" => "é",
        "egrave" => "è",
        "ecirc" => "ê",
        "euml" => "ë",
        "aacute" => "á",
        "agrave" => "à",
        "acirc" => "â",
        "auml" => "ä",
        "aring" => "å",
        "oacute" => "ó",
        "ograve" => "ò",
        "ocirc" => "ô",
        "ouml" => "ö",
        "oslash" => "ø",
        "iacute" => "í",
        "igrave" => "ì",
        "iuml" => "ï",
        "uacute" => "ú",
        "ugrave" => "ù",
        "uuml" => "ü",
        "ntilde" => "ñ",
        "ccedil" => "ç",
        "szlig" => "ß",
        "Eacute" => "É",
        "Agrave" => "À",
        "Auml" => "Ä",
        "Ouml" => "Ö",
        "Uuml" => "Ü",
        _ => return None,
    })
}

js_re!(ENTITY, r"&(#x[0-9a-f]+|#\d+|[a-z]+);", "gi");

/// HTML entities decoded (named ones Atlas knows, and numeric ones).
pub fn decode_entities(s: &str) -> String {
    js::replace_with(&ENTITY, s, true, |g| {
        let e = g[1].unwrap_or("");
        if let Some(num) = e.strip_prefix('#') {
            let n = match num.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok(),
                None => num.parse::<u32>().ok(),
            };
            return n.filter(|n| *n > 0).and_then(char::from_u32).map(String::from).unwrap_or_default();
        }
        entity(e).or_else(|| entity(&js::lower(e))).map_or_else(|| g[0].unwrap_or("").to_owned(), str::to_owned)
    })
}

js_re!(COMMENTS, r"<!--[\s\S]*?-->", "g");
js_re!(DROP_BLOCKS, r"<(script|style|head|title)\b[\s\S]*?<\/\1\s*>", "gi");
js_re!(LINKS, r#"<a\b[^>]*?href\s*=\s*["']([^"']+)["'][^>]*>([\s\S]*?)<\/a\s*>"#, "gi");
js_re!(TAG, r"<[^>]+>", "g");
js_re!(MAILTO, r"^mailto:", "i");
js_re!(HTTP, r"^https?:", "i");
js_re!(BR, r"<br\s*\/?>", "gi");
js_re!(LI, r"<li\b[^>]*>", "gi");
js_re!(BLOCK_END, r"<\/(p|div|h[1-6]|tr|table|ul|ol|blockquote)\s*>", "gi");
js_re!(BLOCK_START, r"<(p|div|h[1-6]|tr|table|ul|ol|blockquote)\b[^>]*>", "gi");
js_re!(CELL_END, r"<\/t[dh]\s*>", "gi");
js_re!(NBSP, "\u{A0}", "g");
js_re!(CR, r"\r", "g");
js_re!(SPACES_TABS, r"[ \t]+", "g");
js_re!(MANY_NEWLINES, r"\n{3,}", "g");

/// Readable text from an email's HTML: no styles or scripts, paragraphs and lists kept, links as "text (url)".
pub fn html_to_text(html: &str) -> String {
    let mut s = js::replace_all(&DROP_BLOCKS, &js::replace_all(&COMMENTS, html, ""), "");
    s = js::replace_with(&LINKS, &s, true, |g| {
        let t = js::trim(&js::replace_all(&TAG, g[2].unwrap_or(""), "")).to_owned();
        let u = decode_entities(js::trim(g[1].unwrap_or("")));
        if t.is_empty() {
            return String::new();
        }
        if js::test(&MAILTO, &u) || t == u || !js::test(&HTTP, &u) {
            return t;
        }
        format!("{t} ({u})")
    });
    s = js::replace_all(&BR, &s, "\n");
    s = js::replace_all(&LI, &s, "\n• ");
    s = js::replace_all(&BLOCK_END, &s, "\n");
    s = js::replace_all(&BLOCK_START, &s, "\n");
    s = js::replace_all(&CELL_END, &s, "\t");
    s = js::replace_all(&TAG, &s, "");
    s = js::replace_all(&CR, &js::replace_all(&NBSP, &decode_entities(&s), " "), "");
    let s = s
        .split('\n')
        .map(|l| js::trim(&js::replace_all(&SPACES_TABS, l, " ")).to_owned())
        .collect::<Vec<_>>()
        .join("\n");
    js::trim(&js::replace_all(&MANY_NEWLINES, &s, "\n\n")).to_owned()
}

js_re!(HEAD_ON, r"^On .{4,200}(wrote|écrit|schrieb|escribió):\s*$", "i");
js_re!(
    HEAD_ORIGINAL,
    r"^-{2,}\s*(Original Message|Forwarded message|Mensaje original|Message d'origine)\s*-{2,}\s*$",
    "i"
);
js_re!(HEAD_LINE, r"^_{5,}\s*$");
js_re!(HEAD_FROM, r"^From:\s.+$", "i");
js_re!(FROM_START, r"^From:", "i");
js_re!(OUTLOOK_FIELD, r"^(Sent|Date|To|Subject):", "i");
js_re!(ON_START, r"^On .{4,120}$", "i");
js_re!(WROTE_END, r"(wrote|écrit|schrieb|escribió):\s*$", "i");

/// The new part of a message without the quoted history under it ("On … wrote:", "> …", "-----Original
/// Message-----", an Outlook "From:" block): (text, whether something was hidden). A message that is only quotes
/// (a forward) is kept whole.
pub fn strip_quoted(text: &str) -> (String, bool) {
    let norm = js::replace_all(&CR, text, "");
    let lines: Vec<&str> = norm.split('\n').collect();
    let mut cut: Option<usize> = None;
    for i in 0..lines.len() {
        let l = js::trim(lines[i]);
        if [&HEAD_ON, &HEAD_ORIGINAL, &HEAD_LINE, &HEAD_FROM].iter().any(|r| js::test(r, l)) {
            // "From:" counts only as the start of an Outlook block (Sent:/To:/Subject: in the next lines)
            if js::test(&FROM_START, l)
                && !lines.iter().skip(i + 1).take(4).any(|x| js::test(&OUTLOOK_FIELD, js::trim(x)))
            {
                continue;
            }
            cut = Some(i);
            break;
        }
        if js::test(&ON_START, l) && i + 1 < lines.len() && js::test(&WROTE_END, js::trim(lines[i + 1])) {
            cut = Some(i);
            break;
        }
        if l.starts_with('>') {
            let mut j = i;
            while j < lines.len() && (js::trim(lines[j]).starts_with('>') || js::trim(lines[j]).is_empty()) {
                j += 1;
            }
            if j >= lines.len() || lines[j..].iter().all(|x| js::trim(x).is_empty()) {
                cut = Some(i);
                break;
            }
        }
    }
    let whole = (js::trim(text).to_owned(), false);
    let Some(cut) = cut else { return whole };
    let head = js::trim(&lines[..cut].join("\n")).to_owned();
    if head.is_empty() { whole } else { (head, true) }
}

/// A date the way `new Date(s)` reads the forms mail uses (ISO 8601 and RFC 2822), as ms since the epoch.
fn parse_date(s: &str) -> Option<i64> {
    let t = js::trim(s);
    if let Ok(ts) = t.parse::<jiff::Timestamp>() {
        return Some(ts.as_millisecond());
    }
    if let Ok(z) = jiff::fmt::rfc2822::parse(t) {
        return Some(z.timestamp().as_millisecond());
    }
    // a date or date-time without a zone: a date alone is UTC, a time is local (here: UTC, as the PC's tests run)
    if let Ok(d) = t.parse::<jiff::civil::Date>() {
        return jiff::tz::TimeZone::UTC
            .to_timestamp(d.to_datetime(jiff::civil::Time::midnight()))
            .ok()
            .map(jiff::Timestamp::as_millisecond);
    }
    if let Ok(dt) = t.parse::<jiff::civil::DateTime>() {
        return jiff::tz::TimeZone::UTC.to_timestamp(dt).ok().map(jiff::Timestamp::as_millisecond);
    }
    None
}

/// `new Date(ms).toUTCString()` without the seconds: "Mon, 09 Nov 2026 10:00 GMT".
fn utc_string(ms: i64) -> String {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let p = Zone::utc().parts(ms);
    format!("{}, {:02} {} {} {:02}:{:02} GMT", DAYS[p.wd as usize], p.d, MONTHS[(p.mo - 1) as usize], p.y, p.h, p.mi)
}

/// The body of a reply: what they write, then `On <date>, <name> wrote:` and the original, each line with `> `.
/// `original`: `{date, from, text}`.
pub fn quote_for_reply(body: &str, original: &Value) -> String {
    let date = js::str_or_empty(original.get("date"));
    let d =
        if date.is_empty() { None } else { parse_date(&date) }.map_or_else(|| "an earlier date".to_owned(), utc_string);
    let who = if js::truthy(original.get("from")) { js::to_str(original.get("from")) } else { "they".into() };
    let text = js::replace_all(&CR, &js::str_or_empty(original.get("text")), "");
    let quoted = js::trim(&text).split('\n').map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n");
    format!("{}\n\nOn {d}, {who} wrote:\n{quoted}\n", js::trim(body))
}

js_re!(REPLY_PREFIX, r"^(re|aw|sv|antw)\s*:", "i");

/// "Re: Lunch" (an existing Re:/AW:/SV:/Antw: is kept).
pub fn reply_subject(s: &str) -> String {
    let t = js::trim(s);
    if js::test(&REPLY_PREFIX, t) {
        t.to_owned()
    } else {
        format!("Re: {}", if t.is_empty() { "(no subject)" } else { t })
    }
}

js_re!(QUERY_TOKEN, r#"(\w+):("([^"]*)"|\S+)|"([^"]*)"|(\S+)"#, "g");
js_re!(UNREAD, r"^unread$", "i");
js_re!(READ, r"^read$", "i");
js_re!(STARRED, r"^(starred|flagged)$", "i");
js_re!(DATE, r"^\d{4}[-/]\d{1,2}[-/]\d{1,2}$");
js_re!(SLASH, r"/", "g");

/// "from:anna subject:invoice is:unread after:2026-11-01 lunch" → `{from, to, cc, subject, unread, starred, since,
/// before, text}`.
pub fn parse_query(q: &str) -> Value {
    let mut out = serde_json::Map::new();
    let mut rest: Vec<String> = Vec::new();
    for m in js::exec_all(&QUERY_TOKEN, q) {
        if let Some(key) = m[1] {
            let k = js::lower(key);
            let v = m[3].or(m[2]).unwrap_or("");
            match k.as_str() {
                "from" | "to" | "subject" | "cc" => {
                    out.insert(k, json!(v));
                }
                "is" if js::test(&UNREAD, v) => {
                    out.insert("unread".into(), json!(true));
                }
                "is" if js::test(&READ, v) => {
                    out.insert("unread".into(), json!(false));
                }
                "is" if js::test(&STARRED, v) => {
                    out.insert("starred".into(), json!(true));
                }
                "after" | "since" | "newer" if js::test(&DATE, v) => {
                    out.insert("since".into(), json!(js::replace_all(&SLASH, v, "-")));
                }
                "before" | "older" if js::test(&DATE, v) => {
                    out.insert("before".into(), json!(js::replace_all(&SLASH, v, "-")));
                }
                _ => rest.push(m[0].unwrap_or("").to_owned()),
            }
        } else {
            rest.push(m[4].or(m[5]).unwrap_or("").to_owned());
        }
    }
    if !rest.is_empty() {
        out.insert("text".into(), json!(rest.join(" ")));
    }
    Value::Object(out)
}

/// An email's id: `<folder>#<uid>`.
pub fn make_id(folder: &str, uid: &str) -> String {
    format!("{folder}#{uid}")
}

/// "INBOX#12" → (folder, uid); `None` when it isn't one.
pub fn parse_id(id: &str) -> Option<(String, u64)> {
    let s = js::trim(id);
    let i = s.rfind('#').filter(|&i| i > 0)?;
    let uid = js::str_to_num(&s[i + 1..]);
    (js::is_integer(uid) && uid > 0.0).then(|| (s[..i].to_owned(), uid as u64))
}

js_re!(NEEDS_QUOTES, r#"[,;<>"@()]"#);
js_re!(QUOTE_BACKSLASH, r#"["\\]"#, "g");

/// "Anna Smith <a@x.org>", quoting a name that has commas or brackets in it.
pub fn addr(name: &str, address: &str) -> String {
    let n = js::trim(name);
    if n.is_empty() {
        return address.to_owned();
    }
    if js::test(&NEEDS_QUOTES, n) {
        format!("\"{}\" <{address}>", js::replace_all(&QUOTE_BACKSLASH, n, ""))
    } else {
        format!("{n} <{address}>")
    }
}

js_re!(
    AUTH_FAILED,
    r"AUTHENTICATIONFAILED|Invalid credentials|authentication failed|LOGIN failed|Application-specific password|535|Username and Password not accepted|AUTHENTICATE failed",
    "i"
);
js_re!(NOT_FOUND, r"getaddrinfo", "i");
js_re!(TIMEOUT, r"timed? ?out|ETIMEDOUT|socket hang up", "i");
js_re!(CERT, r"certificate|self.signed|CERT_", "i");
js_re!(NO_MAILBOX, r"Mailbox doesn't exist|NONEXISTENT|Unknown Mailbox|no such mailbox", "i");

/// What went wrong with the mail server, in plain words. `msg`: the server's words; `code`: the error code
/// (EAUTH, ENOTFOUND…); `auth_failed`: the client said so; `preset`: [`preset_for`].
pub fn friendly_error(msg: &str, code: &str, auth_failed: bool, preset: &Value) -> String {
    if auth_failed || js::test(&AUTH_FAILED, msg) || code == "EAUTH" {
        let name =
            if js::truthy(preset.get("name")) { js::to_str(preset.get("name")) } else { "The mail server".into() };
        let help = if js::truthy(preset.get("help")) {
            js::to_str(preset.get("help"))
        } else {
            "Check the address and password.".into()
        };
        return format!("{name} turned down the password. {help}");
    }
    if code == "ENOTFOUND" || code == "EAI_AGAIN" || js::test(&NOT_FOUND, msg) {
        return "Couldn't find the mail server. Check the server name, or your internet connection.".into();
    }
    if matches!(code, "ECONNREFUSED" | "ETIMEDOUT" | "ECONNRESET") || js::test(&TIMEOUT, msg) {
        return "Couldn't reach the mail server. Check your internet connection (and the server name and port).".into();
    }
    if js::test(&CERT, msg) {
        return "The mail server's security certificate didn't check out, so Atlas didn't connect.".into();
    }
    if js::test(&NO_MAILBOX, msg) {
        return "That folder doesn't exist on the mail server.".into();
    }
    if msg.is_empty() {
        "Something went wrong with the mail server.".into()
    } else {
        format!("The mail server said: {}", js::take(msg, 200))
    }
}
