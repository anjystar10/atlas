//! The phone's BrowserRulesTest.kt cases through the Rust rules.

#![allow(missing_docs, clippy::case_sensitive_file_extension_comparisons)]

use atlas_rules::approvals::guess_category;
use atlas_rules::browser::{self as b, Args, Signals};
use serde_json::{Value, json};

#[test]
fn urls() {
    assert_eq!(b::normalize_url("https://example.com").as_deref(), Some("https://example.com"));
    assert_eq!(b::normalize_url("http://127.0.0.1:8080/x").as_deref(), Some("http://127.0.0.1:8080/x"));
    assert_eq!(b::normalize_url("example.com/a?b=1").as_deref(), Some("https://example.com/a?b=1"));
    assert_eq!(b::normalize_url("shop.example.co.uk:8443/p").as_deref(), Some("https://shop.example.co.uk:8443/p"));
    assert_eq!(b::normalize_url("http://news.example.com/a").as_deref(), Some("https://news.example.com/a"));
    assert_eq!(b::normalize_url("localhost:8000/t").as_deref(), Some("http://localhost:8000/t"));
    for bad in [
        "javascript:alert(1)",
        "file:///sdcard/x",
        "intent://scan#Intent;end",
        "content://x",
        "data:text/html,hi",
        "tel:123",
        "",
        "hello world",
        "https://",
        "notadomain",
    ] {
        assert_eq!(b::normalize_url(bad), None, "{bad}");
    }
}

#[test]
fn file_names() {
    assert_eq!(b::safe_file_name(Some("https://x.com/files/report.pdf?token=1#p"), "download"), "report.pdf");
    assert_eq!(b::safe_file_name(Some("my%20file.pdf"), "download"), "my file.pdf");
    assert_eq!(b::safe_file_name(Some("../../etc/passwd"), "download"), "passwd");
    assert_eq!(b::safe_file_name(Some(""), "download"), "download");
    assert_eq!(b::safe_file_name(Some("..."), "download"), "download");
    assert_eq!(b::safe_file_name(Some("a:b*c.txt"), "download"), "a_b_c.txt");
    let long = b::safe_file_name(Some(&format!("{}.pdf", "x".repeat(300))), "download");
    assert!(long.len() <= 100 && long.ends_with(".pdf"));
    assert_eq!(b::name_from_disposition(Some("attachment; filename=\"q1.csv\"")).as_deref(), Some("q1.csv"));
    assert_eq!(
        b::name_from_disposition(Some("attachment; filename*=UTF-8''résumé.pdf")).as_deref(),
        Some("résumé.pdf")
    );
    assert_eq!(b::name_from_disposition(Some("inline")), None);
}

fn page() -> Value {
    json!({ "title": "Shop", "url": "https://shop.example.com/cart", "more": 3, "text": "Your cart\n\n\n\nTotal £20", "elements": [
        { "n": 1, "kind": "link", "label": "Home", "href": "/" },
        { "n": 2, "kind": "field", "label": "Search", "value": "" },
        { "n": 3, "kind": "button", "label": "Place order", "inForm": true },
        { "n": 4, "kind": "checkbox", "label": "Gift wrap", "checked": true },
        { "n": 5, "kind": "button", "label": "Add  to\n cart", "disabled": true },
    ] })
}

#[test]
fn page_text() {
    let t = b::page_text(&page(), 1000);
    assert!(t.starts_with("Page: Shop\nURL: https://shop.example.com/cart"), "{t}");
    for want in [
        "[1] link “Home” → /",
        "[2] field “Search” (empty)",
        "[4] checkbox “Gift wrap” (on)",
        "[5] button “Add to cart” (disabled)",
        "(and 3 more further down",
        "Your cart\n\nTotal £20",
    ] {
        assert!(t.contains(want), "{want} in {t}");
    }
    assert!(!t.contains("Note:"));
    let mut p = page();
    p["text"] = json!("x".repeat(50));
    assert!(b::page_text(&p, 10).contains("(… cut"));
    let mut p = page();
    p["password"] = json!(true);
    p["captcha"] = json!(true);
    let s = b::page_text(&p, 100);
    assert!(s.contains("password field") && s.contains("CAPTCHA"));
}

#[test]
fn picking() {
    let els = b::parse_elements(&page()["elements"]);
    assert_eq!(b::pick("3", &els).map(|e| e.n), Some(3));
    assert_eq!(b::pick("[3]", &els).map(|e| e.n), Some(3));
    assert_eq!(b::pick("place order", &els).map(|e| e.n), Some(3));
    assert_eq!(b::pick("add to", &els).map(|e| e.n), Some(5));
    assert!(b::pick("9", &els).is_none());
    assert!(b::pick("checkout", &els).is_none());
}

#[test]
fn approvals() {
    let none = Args::default();
    let n = Signals::default();
    let ap = |tool: &str, a: &Args, label: Option<&str>, in_form: bool, site: &str| {
        b::approval(tool, a, label, in_form, site, &n)
    };
    assert!(ap("browser_click", &none, Some("Place order"), true, "shop.com").is_some());
    assert!(ap("browser_click", &none, Some("Sign up"), false, "x.com").is_some());
    assert!(ap("browser_click", &none, Some("I agree to the terms"), false, "").is_some());
    assert!(ap("browser_click", &none, Some("Pay £20"), false, "").is_some());
    assert!(ap("browser_click", &none, Some("Next page"), false, "").is_none());
    assert!(ap("browser_click", &none, None, false, "").is_none());
    assert!(ap("browser_type", &Args { text: "shoes".into(), ..Args::default() }, Some("Search"), true, "").is_none());
    assert!(
        ap("browser_type", &Args { text: "hi".into(), submit: true, ..Args::default() }, Some("Message"), true, "")
            .is_some()
    );
    let key = |k: &str| Args { key: k.into(), ..Args::default() };
    assert!(ap("browser_press", &key("Enter"), Some("Comment"), true, "").is_some());
    assert!(ap("browser_press", &key("Enter"), None, false, "").is_none());
    assert!(ap("browser_press", &key("Tab"), None, true, "").is_none());
    assert!(ap("browser_press", &key("Return"), Some("Comment"), true, "").is_some());
    assert!(ap("browser_press", &key(" return "), None, true, "").is_some());
    assert!(ap("browser_open", &none, None, false, "").is_none());
    assert_eq!(
        ap("browser_click", &none, Some("Place order"), true, "shop.com").as_deref(),
        Some("Click “Place order” on shop.com")
    );
}

#[test]
fn hosts() {
    assert_eq!(b::host("https://www.amazon.com/dp/1"), "amazon.com");
    assert_eq!(b::host("not a url"), "");
}

#[test]
fn payment_pages_are_spotted() {
    let url = |u: &str| Signals { url: u.into(), ..Signals::default() };
    assert!(b::payment_page(&url("https://shop.example/checkout/step-2")));
    assert!(b::payment_page(&url("https://shop.example/payment?id=4")));
    assert!(b::payment_page(&url("https://shop.example/cart/pay")));
    assert!(b::payment_page(&Signals { url: "https://news.example/a".into(), pay_fields: true, ..Signals::default() }));
    assert!(!b::payment_page(&url("https://news.example/paying-for-college")));
    assert!(!b::payment_page(&url("https://payments.example/")), "only the path counts, not the host");
    assert!(!b::payment_page(&url("https://shop.example/search?q=shoes")));
}

#[test]
fn money_always_asks_even_when_the_button_says_something_else() {
    let args = Args { target: "12".into(), ..Args::default() };
    let disguised = Signals {
        url: "https://mail.example/inbox".into(),
        element_text: "reply-btn".into(),
        form_text: "/orders/pay Place order".into(),
        ..Signals::default()
    };
    assert!(b::money_risk("browser_click", &disguised));
    let what = b::approval("browser_click", &args, Some("Reply"), false, "mail.example", &disguised).unwrap();
    assert!(what.contains("payment page"));
    assert_eq!(guess_category(&format!("{} {what}", b::risk_text(Some("Reply"), &disguised))), "purchase");
    assert!(b::money_risk(
        "browser_click",
        &Signals { element_text: "Continue checkout-submit".into(), ..Signals::default() }
    ));
    let pay = Signals { url: "https://shop.example/checkout".into(), ..Signals::default() };
    let a =
        Args { text: "x".into(), key: "Tab".into(), option: "Visa".into(), entry: "Shop".into(), ..Args::default() };
    for t in ["browser_type", "browser_select", "browser_press", "browser_fill_login"] {
        assert!(b::approval(t, &a, None, false, "shop.example", &pay).is_some(), "{t}");
    }
    assert!(!b::money_risk("browser_read", &pay) && !b::money_risk("browser_scroll", &pay));
    let ordinary = Signals { url: "https://news.example/a".into(), form_text: "Search".into(), ..Signals::default() };
    assert!(b::approval("browser_click", &args, Some("Next page"), false, "news.example", &ordinary).is_none());
}

#[test]
fn the_strongest_risk_decides_the_kind() {
    assert_eq!(
        guess_category(&b::risk_text(
            Some("Send"),
            &Signals { form_text: "Delete account".into(), ..Signals::default() }
        )),
        "delete"
    );
    assert_eq!(
        guess_category(&b::risk_text(Some("Send"), &Signals { pay_fields: true, ..Signals::default() })),
        "purchase"
    );
}

#[test]
fn money_words_fold_case_as_the_phone_does() {
    // BrowserRules.kt runs on Android's regex, where IGNORE_CASE is Unicode-aware (developer.android.com, Pattern:
    // "Case-insensitive matching is Unicode-aware on Android"): ſ is an s and the Kelvin sign a k there, so a page whose
    // button says "Purchaſe" or "Boo\u{212A} now" still asks on the 0.11 phone. The Rust rule must not ask less.
    assert!(b::risky(Some("Purcha\u{17F}e")));
    assert!(b::risky(Some("\u{17F}end it")));
    let s = |element_text: &str, url: &str| Signals {
        url: url.into(),
        element_text: element_text.into(),
        ..Signals::default()
    };
    assert!(b::money_risk("browser_click", &s("Boo\u{212A} now", "https://shop.example/p")));
    assert!(b::money_risk("browser_click", &s("PURCHA\u{17F}E", "https://shop.example/p")));
    assert!(b::payment_page(&s("", "https://shop.example/\u{17F}ubscribe")));
    // and plain words are unchanged
    assert!(b::risky(Some("Buy now")) && !b::risky(Some("Read more")));
    assert!(!b::money_risk("browser_click", &s("Next page", "https://shop.example/p")));
}

#[test]
fn submit_reads_as_the_phone_reads_it() {
    // BotBrowser.kt types and submits when args.optBoolean("submit") is true, and Android's org.json reads the string
    // "true" (any case) as true; the model often sends booleans as strings. The approval must read it the same way,
    // or "type and submit" goes without the OK the 0.11 rule asked for.
    let ask = |submit: Value| {
        atlas_rules::dispatch::call(
            "browser.approval",
            &json!({ "tool": "browser_type", "args": { "text": "hello", "submit": submit }, "label": null, "inForm": true,
                "site": "example.com", "signals": { "url": "https://example.com/contact" } }),
        )
        .unwrap()
    };
    for yes in [json!(true), json!("true"), json!("TRUE"), json!("True")] {
        assert_eq!(ask(yes.clone()), json!("Type “hello” and submit on example.com"), "submit {yes}");
    }
    for no in [json!(false), json!("false"), json!(null), json!("no")] {
        assert_eq!(ask(no.clone()), Value::Null, "submit {no}");
    }
}
