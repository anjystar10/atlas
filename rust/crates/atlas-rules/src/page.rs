//! # What a step on a website sends
//!
//! Before Atlas presses "Send" on a page, in the chat or in a bot's job, he is shown all that Atlas itself typed there in this task, field by
//! field, with the button and the address, and told that other things on the page aren't shown. **No value is ever read off the page:** a
//! code, a recovery phrase or a password standing there would land in the chat, in the sync and with the AI (ONE-S6 to S10).
//!
//! The app keeps the record of what was typed, in memory, one for each task, and hands it over; [`typed`] adds to it. What went into a field
//! for a password, a code or a card is in the record, so that a change is noticed, and never in the words. Without a record, or when it grew
//! too long to be kept whole, the words say so, and a yes in the chat doesn't count ([`crate::yes::closing`]).

use crate::js::{self, js_re};
use serde_json::{Value, json};

/// The most fields a record holds, and the most text in them (UTF-16 units).
const MOST: (usize, usize) = (200, 20_000);
/// Begins the words when they can't be vouched for.
pub(crate) const NOT_SURE: &str =
    "Atlas can't show all that will be sent: it doesn't know for sure what it typed here.";

js_re!(HUMP, r"([a-z])([A-Z])", "g");
js_re!(
    SECRET,
    r"(^|[^a-z])(pass(word|code|phrase|wd)?s?|pwd|pin|otp|cvv|cvc|cvn|csc|cc[ _-]?(num(ber)?|name|exp|csc|type|given|family|additional)[a-z-]*|codes?|(verification|security|access|login|auth)code|recovery|seed|mnemonic|secrets?|tokens?|(api|private|secret|access)?keys?|iban|cards?|card(number|num|no|holder)|ccnum(ber)?|account[^a-z]*(number|num|no)|sort[^a-z]*code|expir(y|es|ation))([^a-z]|$)",
    "i"
);
js_re!(DIGITS, r"^[\d\s-]{13,25}$");
js_re!(SHORT, r"^\s*\d{4,8}\s*$");

/// The digits of a payment card, and nothing else.
fn card(value: &str) -> bool {
    let d: Vec<u32> = value.chars().filter_map(|c| c.to_digit(10)).collect();
    js::test(&DIGITS, value)
        && (13..=19).contains(&d.len())
        && d.iter().rev().enumerate().map(|(i, d)| if i % 2 == 0 { *d } else { d * 2 / 10 + d * 2 % 10 }).sum::<u32>()
            % 10
            == 0
}

/// Is what goes into this field kept from the words? `label`, `hint` (its name, id and `autocomplete`) and `kind` (its `type`) are the page's.
/// Hiding one too many costs little: he is told.
pub fn hidden(label: &str, hint: &str, kind: &str, value: &str) -> bool {
    let names = js::replace_all(&HUMP, &format!("{label} {hint}"), "$1 $2");
    kind.eq_ignore_ascii_case("password")
        || js::test(&SECRET, &names)
        || card(value)
        || (js::trim(&names).is_empty() && js::test(&SHORT, value))
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// The record with one more field in it. `record`: as it was, `null` for a new one. `f`: `page` (its address), `key` (which field of the page),
/// `label`, `hint`, `kind`, `value`, and `hide` for what the app itself won't show (a saved sign-in). The same field typed in again replaces it.
pub fn typed(record: &Value, f: &Value) -> Value {
    let mut cut = record["cut"] == true;
    let mut fields: Vec<Value> = record["fields"].as_array().cloned().unwrap_or_default();
    let label = match js::trim(s(f, "label")) {
        "" => "A field without a name",
        l => js::take(l, 80),
    };
    let new = json!({
        "page": address(s(f, "page")), "key": s(f, "key"), "label": label, "value": s(f, "value"),
        "hide": f["hide"] == true && hidden(s(f, "label"), s(f, "hint"), s(f, "kind"), s(f, "value"))
    });
    fields.retain(|o| o["page"] != new["page"] || o["key"] != new["key"] || o["label"] != new["label"]);
    fields.push(new);
    while fields.len() > MOST.0 || fields.iter().map(|o| js::len(s(o, "value"))).sum::<usize>() > MOST.1 {
        fields.remove(0);
        cut = true;
    }
    json!({ "fields": fields, "cut": cut })
}

js_re!(PARTS, r"^https?:\/\/(?:[^\/?#]*@)?([^\/?#]*)([^?#]*)", "i");
js_re!(HTTP, r"^https?:", "i");
js_re!(LONG, r"[^\/]{25,}", "g");

/// The address as he is shown it: the site and the path. What follows a `?` or `#`, a sign-in in it, and long parts, which can be keys, are left out.
pub fn address(url: &str) -> String {
    let Some(m) = js::exec(&PARTS, url) else { return "this page".into() };
    let part = |i: usize| m.get(i).copied().flatten().unwrap_or("");
    format!("{}{}", part(1), js::replace_all(&LONG, part(2).trim_end_matches('/'), "…"))
}

/// What he is shown of it. `x`: `record` (`null`: there is none), `earlier` (Atlas typed in this task before it was closed, and no longer knows
/// what), `press` (the button or key), `link` (where it leads, for a link), `page` (the address now), `pay`: money may change hands here, so
/// only the names of the fields are shown, since any of them can be a card's.
pub fn sends(x: &Value) -> String {
    let record = &x["record"];
    let here = address(s(x, "page"));
    let mut out: Vec<String> = Vec::new();
    let mut hid = false;
    let pay = x["pay"] != false;
    let mut on = here.as_str();
    for f in record["fields"].as_array().into_iter().flatten() {
        if js::trim(s(f, "value")).is_empty() {
            continue;
        }
        if s(f, "page") != on {
            on = s(f, "page");
            out.push(format!("On {on}:"));
        }
        let hide = pay || f["hide"] != false;
        hid |= hide;
        out.push(format!("{}: {}", s(f, "label"), if hide { "(hidden)" } else { s(f, "value") }));
    }
    let sure = record["fields"].is_array() || record["cut"] != true || x["earlier"] != true;
    if !out.is_empty() {
        out.insert(0, "What Atlas typed for this:".into());
    } else if sure {
        out.push("Atlas has typed nothing for this.".into());
    }
    if !js::trim(s(x, "press")).is_empty() {
        out.push(format!("It presses: {}", js::take(js::trim(s(x, "press")), 120)));
    }
    if js::test(&HTTP, s(x, "link")) {
        out.push(format!("It opens: {}", address(s(x, "link"))));
    }
    out.push(format!("On the page: {here}"));
    out.push("Other things on the page aren't shown here.".into());
    if hid {
        let why = if pay {
            "What it typed is hidden, because this is a payment page and it could be a card number or a code."
        } else {
            "What went into fields for passwords, codes and cards is hidden."
        };
        out.push(why.into());
    }
    if !sure {
        // first: a card has little room, and it must stand above its button
        out.insert(0, NOT_SURE.into());
    }
    out.join("\n")
}

/// Names the thing a step touches (`id`; `None`: where the keyboard is), in both apps' browsers: `{key, label, hint, kind, link}` as text. Only
/// from what the page calls it, never from what stands in it.
pub fn field_script(id: Option<&str>) -> String {
    FIELD_SCRIPT.replace("$ID", &Value::from(id).to_string())
}
const FIELD_SCRIPT: &str = r#"(function(id){
 function tidy(s){ return String(s||'').replace(/\s+/g,' ').trim().slice(0,120); }
 function attr(x,n){ return (x.getAttribute&&x.getAttribute(n))||''; }
 var e=id==null?document.activeElement:document.querySelector('[data-atlas-id="'+id+'"]'); if(!e||e===document.body) return JSON.stringify({found:false});
 var type=e.tagName=='INPUT'?(e.type||'').toLowerCase():'', button=/^(submit|button|reset)$/.test(type), box=/^(INPUT|TEXTAREA|SELECT)$/.test(e.tagName)||e.isContentEditable;
 var by=attr(e,'aria-labelledby').split(/\s+/).map(function(i){ var x=i&&document.getElementById(i); return x&&!x.isContentEditable?x.textContent:''; }).join(' ');
 var l=attr(e,'aria-label')||tidy(by)||[].map.call(e.labels||[],function(x){ var c=x.cloneNode(true); [].forEach.call(c.querySelectorAll('input,textarea,select,[contenteditable]'),function(y){ y.remove(); }); return c.textContent; }).join(' ');
 if(!l&&button) l=e.value; if(!l&&!box) l=e.innerText;
 l=l||attr(e,'placeholder')||attr(e,'data-placeholder')||attr(e,'title')||attr(e,'alt')||attr(e,'name');
 var at=[].indexOf.call(document.querySelectorAll('input,textarea,select,[contenteditable]'),e);
 return JSON.stringify({found:true,key:at+' '+attr(e,'name')+' '+e.id,label:tidy(l),hint:tidy(attr(e,'autocomplete')+' '+attr(e,'name')+' '+e.id),kind:type,link:e.tagName=='A'?e.href:''});
})($ID)"#;
