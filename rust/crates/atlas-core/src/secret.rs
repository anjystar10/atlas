//! # Secrets are a type, not a convention (ARCHITECTURE §2.5)
//!
//! API keys, broker keys, the sync code, OAuth tokens and vault entries live in a [`Secret`]. Printing one, by
//! accident or in a log line, shows `[redacted]`: its `Debug` and `Display` never print the value, and it has no
//! `Serialize`, so it can't slip into a JSON body or a record either. Getting the value out is an explicit
//! [`Secret::expose_secret`], which a reviewer can search for: every call site is a place where the secret is used on
//! purpose (signing a request, deriving the sync key).
//!
//! When a `Secret` is dropped its bytes are overwritten (`zeroize`), so a freed key doesn't linger in the heap for a
//! crash dump or a later allocation to find. (Copies the program made on purpose with `expose_secret` are the caller's
//! to keep short-lived.)

use std::fmt;

use zeroize::Zeroize;

/// A value that must never be printed, logged or serialized. See the module docs.
pub struct Secret<T: Zeroize>(T);

impl<T: Zeroize> Secret<T> {
    /// Wraps a secret value.
    pub fn new(value: T) -> Self {
        Secret(value)
    }

    /// The value itself. Every call is a deliberate use of the secret; keep what you do with it out of logs.
    pub fn expose_secret(&self) -> &T {
        &self.0
    }
}

impl<T: Zeroize> Drop for Secret<T> {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl<T: Zeroize + Clone> Clone for Secret<T> {
    fn clone(&self) -> Self {
        Secret(self.0.clone())
    }
}

impl<T: Zeroize> fmt::Debug for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

impl<T: Zeroize> fmt::Display for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

impl From<String> for Secret<String> {
    fn from(s: String) -> Self {
        Secret(s)
    }
}

impl From<&str> for Secret<String> {
    fn from(s: &str) -> Self {
        Secret(s.to_owned())
    }
}

impl Secret<String> {
    /// Whether the secret is empty (no key set), without exposing it.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    #[allow(dead_code)]
    struct Config {
        key: Secret<String>,
    }

    #[test]
    fn never_prints_the_value() {
        let s = Secret::from("AIzaSyPLANTED-canary-value-123");
        assert_eq!(format!("{s}"), "[redacted]");
        assert_eq!(format!("{s:?}"), "[redacted]");
        assert_eq!(format!("{:?}", Some(s.clone())), "Some([redacted])");
        assert!(!format!("{:?}", Config { key: s.clone() }).contains("canary"));
        assert_eq!(s.expose_secret(), "AIzaSyPLANTED-canary-value-123");
    }
}
