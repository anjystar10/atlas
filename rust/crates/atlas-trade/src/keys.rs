//! # An exchange's credentials inside Rust (`docs/rewrite/phase-6.md`, "how the exchange secret crosses")
//!
//! In this wave nothing creates one on the phone: the shadow needs no secret. The type exists so the decision is
//! code, not prose, and so the network transport ([`crate::net`]) can be tested end to end:
//!
//! - the secret arrives as **bytes** (from the phone's Keystore-decrypted file through a typed UniFFI constructor,
//!   or from DPAPI on the PC), never inside a JSON string;
//! - it lives in a [`Secret`]: printed as `[redacted]`, not serialisable, zeroed when dropped;
//! - it leaves only through [`Keys::sign`] (Bybit's HMAC) and [`Keys::sign_in_body`] (ProjectX's sign-in, which
//!   must carry the key: the protocol), whose result is itself a `Secret`.

use atlas_core::Secret;

/// One account's credentials. See the module docs.
pub struct Keys {
    /// Bybit: the API key (sent as a header). ProjectX: the user name.
    id: Secret<String>,
    /// Bybit: the API secret (the HMAC key). ProjectX: the API key.
    secret: Secret<Vec<u8>>,
}

impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Keys([redacted])")
    }
}

impl Keys {
    /// Credentials from their bytes. The caller zeroes its own copy straight after.
    pub fn new(id: String, secret: Vec<u8>) -> Keys {
        Keys { id: Secret::new(id), secret: Secret::new(secret) }
    }

    /// Bybit's `X-BAPI-API-KEY` (or ProjectX's user name). Every call is a deliberate use.
    pub fn id(&self) -> &str {
        self.id.expose_secret()
    }

    /// Bybit's signature: HMAC-SHA256 of `payload` with the secret, as lower-case hex (`TradeRules.hmacHex`).
    pub fn sign(&self, payload: &str) -> String {
        atlas_rules::trade::hmac_sha256_hex(self.secret.expose_secret(), payload.as_bytes())
    }

    /// ProjectX's sign-in body, `{"userName":…,"apiKey":…}`, built straight into bytes that are zeroed when dropped.
    /// `None` when the key isn't UTF-8 text.
    pub fn sign_in_body(&self) -> Option<Secret<Vec<u8>>> {
        let key = std::str::from_utf8(self.secret.expose_secret()).ok()?;
        let user = serde_json::to_string(self.id.expose_secret()).ok()?;
        let key = serde_json::to_string(key).ok()?;
        let mut body = Vec::with_capacity(user.len() + key.len() + 24);
        body.extend_from_slice(b"{\"userName\":");
        body.extend_from_slice(user.as_bytes());
        body.extend_from_slice(b",\"apiKey\":");
        body.extend_from_slice(key.as_bytes());
        body.push(b'}');
        // the two quoted copies above are dropped here; their bytes aren't zeroed (serde makes plain Strings), so
        // they are kept to this one short scope
        Some(Secret::new(body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_prints_and_signs_like_kotlin() {
        let k = Keys::new("k1".into(), b"s1".to_vec());
        assert_eq!(format!("{k:?}"), "Keys([redacted])");
        // TradingBrokersTest's stand-in checks the same HMAC from Kotlin's TradeRules.hmacHex
        let payload = atlas_rules::trade::bybit_payload("1700000000000", "k1", "5000", "accountType=UNIFIED");
        assert_eq!(k.sign(&payload), atlas_rules::trade::hmac_sha256_hex(b"s1", payload.as_bytes()));
        let body = k.sign_in_body().unwrap();
        assert_eq!(format!("{body:?}"), "[redacted]");
        let v: serde_json::Value = serde_json::from_slice(body.expose_secret()).unwrap();
        assert_eq!(v, serde_json::json!({ "userName": "k1", "apiKey": "s1" }));
    }
}
