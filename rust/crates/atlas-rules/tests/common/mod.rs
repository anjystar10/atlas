//! Shared by the fixture tests: reading `tools/*.json`, comparing JSON the way JavaScript's `assert.deepEqual` does,
//! and reporting every differing case at once.

#![allow(dead_code, clippy::print_stdout)]

use serde_json::Value;
use std::path::Path;

/// `tools/<name>`, parsed.
pub fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The list `fx[key]`.
pub fn cases<'a>(fx: &'a Value, key: &str) -> &'a [Value] {
    fx[key].as_array().unwrap_or_else(|| panic!("fixture has no {key:?} list"))
}

/// Deep equality with numbers compared by value (1 == 1.0), as JSON.stringify would print them.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

/// Collects the cases that differ, then fails once listing all of them.
#[derive(Default)]
pub struct Report {
    pub total: usize,
    pub failures: Vec<String>,
}

impl Report {
    pub fn check(&mut self, ok: bool, what: impl FnOnce() -> String) {
        self.total += 1;
        if !ok {
            self.failures.push(what());
        }
    }
    pub fn eq(&mut self, label: &str, want: &Value, got: &Value) {
        self.check(same(want, got), || format!("  {label}: want {want}, got {got}"));
    }
    pub fn done(self, rule: &str) {
        assert!(self.total > 0, "{rule}: no cases found");
        let n = self.failures.len();
        let shown = self.failures.iter().take(60).cloned().collect::<Vec<_>>().join("\n");
        assert!(n == 0, "{rule}: {n} of {} cases differ:\n{shown}", self.total);
        println!("{rule}: {} cases agree", self.total);
    }
}

pub fn s(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

pub fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_owned()).collect()).unwrap_or_default()
}
