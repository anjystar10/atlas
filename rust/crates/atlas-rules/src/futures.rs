//! # Which futures contract is meant, and what it is worth
//!
//! The prop firm's system doesn't say what a contract is priced in, and its search gives back whatever is like the words it got. Here are the
//! three answers that money hangs on: which contract a short name means ([`pick`]), whether it is surely worth dollars ([`contract`], LIVE-R7),
//! and prices in 32nds of a point, as Treasuries are quoted ([`on_step`], [`in_thirty_seconds`]). The sources of the list, with their date, stand in
//! `docs/rewrite/futures-dollars.md`; the cases all three places are held to in `tools/futures-fixtures.json`.

use crate::js::{self, js_re};
use crate::trade::number_of;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The contracts he can trade whose figures were confirmed: the name a trader uses; the code in ProjectX's contract id where its documentation
/// gives it, else `-`; what one point of the price is worth in dollars; and the step or steps the price moves in.
const CONTRACTS: &str = "\
ES EP 50 0.25, MES MES 5 0.25, NQ ENQ 20 0.25, MNQ MNQ 2 0.25, RTY RTY 50 0.1, M2K M2K 5 0.1, EMD EMD 100 0.1, YM - 5 1, \
MYM - 0.5 1, NKD NKD 5 5, MBT MBT 0.1 5, MET GMET 0.1 0.5, 6A DA6 100000 0.00005, M6A M6A 10000 0.0001, 6B BP6 62500 0.0001, \
M6B M6B 6250 0.0001, 6C CA6 100000 0.00005, 6E EU6 125000 0.00005, M6E M6E 12500 0.0001, E7 EEU 62500 0.0001, \
6J JY6 12500000 0.0000005, 6S SF6 125000 0.00005, 6M MX6 500000 0.00001, 6N NE6 100000 0.00005, HE HE 400 0.025, LE GLE 400 0.025, \
GF GF 500 0.025, CL - 1000 0.01, MCL - 100 0.01, QM NQM 500 0.025, NG - 10000 0.001, MNG - 1000 0.001, QG NQG 2500 0.005, \
RB - 42000 0.0001, HO - 42000 0.0001, GC - 100 0.1, MGC - 10 0.1, SI - 5000 0.005, SIL - 1000 0.005 0.01, HG - 25000 0.0005, \
MHG - 2500 0.0005, PL - 50 0.1, ZC - 50 0.25, ZW - 50 0.25, ZS - 50 0.25, ZM - 100 0.1, ZL - 600 0.01 0.005, ZT - 2000 0.00390625, \
ZF - 1000 0.0078125, ZN - 1000 0.015625, TN - 1000 0.015625, ZB - 1000 0.03125, UB - 1000 0.03125, SR3 SR3 2500 0.005 0.0025";
/// Those quoted in 32nds of a point.
const THIRTY_SECONDS: [&str; 6] = ["ZT", "ZF", "ZN", "TN", "ZB", "UB"];
js_re!(CONTRACT_ID, r"^CON\.F\.US\.([A-Z0-9]+)\.([FGHJKMNQUVXZ])([0-9]{2})$");
js_re!(NAMED, r"^([A-Z0-9]+?)([FGHJKMNQUVXZ])([0-9]{1,2})$");

/// Is this contract surely worth dollars, and is it quoted in 32nds? The broker's own name, step (`tick`) and worth of a step (`value`) must be those
/// of one contract on the list, and its id must be a US one of the same month. Where the id's code is documented it must be that one; where it
/// isn't, it must not be another contract's. Everything else is refused.
pub fn contract(id: &str, name: &str, tick: f64, value: f64) -> (bool, bool) {
    let part = |m: &[Option<&str>], i: usize| m.get(i).copied().flatten().unwrap_or_default().to_owned();
    let upper = js::upper(name);
    let (Some(i), Some(n)) = (js::exec(&CONTRACT_ID, id), js::exec(&NAMED, &upper)) else { return (false, false) };
    let (code, root) = (part(&i, 1), part(&n, 1));
    let same_month = part(&i, 2) == part(&n, 2) && part(&i, 3).ends_with(&part(&n, 3));
    let near = |a: f64, b: f64| (a - b).abs() <= b * 1e-6;
    let rows = || CONTRACTS.split(", ").map(|l| l.split(' ').collect::<Vec<_>>());
    let known = rows().any(|r| r[1] == code);
    let fits = rows().filter(|r| r[0] == root).any(|r| {
        let worth: f64 = r[2].parse().unwrap_or(f64::NAN);
        let step = r[3..]
            .iter()
            .filter_map(|t| t.parse::<f64>().ok())
            .any(|t| near(tick, t) || near(value, t * worth) || worth > 0.0);
        step && if r[1] == "-" { !known } else { r[1] == code }
    });
    let dollars = same_month && fits;
    (dollars, dollars && THIRTY_SECONDS.contains(&root.as_str()))
}

/// Which of the contracts the prop firm's search found (`list`: `[{id, name, description, activeContract}]`) is the one he means: `{at}`, its place, or
/// `{error}`, the words for him. A full name (NQZ6) is that contract; a root (NQ) is the active one of that very root, in any month, never one that
/// only begins with it (SI is never SIL). When none or more than one product fits, nothing is taken.
pub fn pick(asked: &str, list: &[Value]) -> Value {
    let word = |c: &Value, k: &str| c.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
    let s = js::upper(js::trim(asked));
    let code = |c: &Value| word(c, "id").split('.').nth(3).unwrap_or_default().to_owned();
    let root = |c: &Value| {
        let name = js::upper(&word(c, "name"));
        js::exec(&NAMED, &name).and_then(|m| m.get(1).copied().flatten().map(str::to_owned))
    };
    let whole: Vec<usize> =
        (0..list.len()).filter(|i| js::upper(&word(&list[*i], "name")) == s && !s.is_empty()).collect();
    let by_root = (0..list.len()).filter(|i| {
        list[*i].get("activeContract") == Some(&Value::Bool(true)) && root(&list[*i]).is_some_and(|r| r.starts_with(&s))
    });
    let fits: Vec<usize> = if whole.is_empty() { by_root.collect() } else { whole };
    let products: BTreeSet<String> = fits.iter().map(|i| code(&list[*i])).collect();
    if let (Some(at), 1) = (fits.first(), products.len()) {
        return json!({ "at": at });
    }
    let shown = if fits.is_empty() { (0..list.len()).collect() } else { fits };
    let mut names: Vec<String> = Vec::new();
    for c in shown.iter().map(|i| &list[*i]) {
        let d = word(c, "description");
        let line = if d.is_empty() { word(c, "name") } else { format!("{} ({d})", word(c, "name")) };
        if !word(c, "name").is_empty() && !names.contains(&line) && names.len() < 10 {
            names.push(line);
        }
    }
    let why = if names.is_empty() {
        format!("No contract called {s} found. Try the root (NQ, ES, GC, MNQ) or the full name (NQZ6).")
    } else {
        format!(
            "{s} isn't the name of one contract, so nothing was done. These were found: {}. Say which one, by its name.",
            names.join("; ")
        )
    };
    json!({ "error": why })
}

/// Is `p` a whole number of steps of `tick`?
pub(crate) fn on_step(p: f64, tick: f64) -> bool {
    tick > 0.0 && p > 0.0
}
pub(crate) fn not_a_step(sym: &str, p: &str, tick: &str) -> String {
    format!(
        "{sym} is quoted in 32nds of a point, and {p} isn't one of its prices. Written as a decimal, 110'16 is 110.5. Give the price as a decimal that fits its step of {tick}."
    )
}

/// A price as Treasuries are quoted: 110.515625 is 110'16.5.
fn quoted(p: f64) -> String {
    let n = (p - p.floor()) * 32.0;
    let rest = js::num_str(n - n.floor());
    format!("{}'{:0>2}{}", js::num_str(p.floor()), js::num_str(n.floor()), rest.strip_prefix('0').unwrap_or_default())
}
/// The prices of a checked order once more in 32nds, for the sentence he allows; empty when it names none.
pub(crate) fn in_thirty_seconds(o: &Value) -> String {
    let parts: Vec<String> =
        [("price", "limit"), ("stop", "stop"), ("stopLoss", "stop loss"), ("takeProfit", "take profit")]
            .iter()
            .filter(|(k, _)| o.get(*k).is_some_and(|v| !v.is_null()))
            .map(|(k, w)| (number_of(o.get(*k)), w))
            .filter(|(p, _)| p.is_finite())
            .map(|(p, w)| format!("{w} {}", quoted(p)))
            .collect();
    if parts.is_empty() { String::new() } else { format!(" In 32nds: {}.", parts.join(", ")) }
}
