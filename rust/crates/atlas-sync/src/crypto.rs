//! # The link-code crypto: byte for byte what Atlas 0.12 writes
//!
//! The phone and the PC share one private code, `ATLS-XXXX-XXXX-XXXX-XXXX-XXXX`. Everything that goes through the
//! cloud (sync records, Device Link messages, presence) is encrypted with a key made from it, on the device, before it
//! leaves; the cloud only ever holds scrambled text and a hash.
//!
//! | What | How (identical in `Sync.kt`, `desktop/renderer/sync.js` and here) |
//! |---|---|
//! | key | SHA-256 of `"atlas-key:" + code` (32 bytes → AES-256) |
//! | owner (the cloud's row label) | lowercase hex SHA-256 of `"atlas-owner:" + code` |
//! | payload | base64 (standard, padded) of `iv ‖ ciphertext ‖ tag`, iv = 12 random bytes, tag = 16 bytes |
//! | text inside | the record's JSON as UTF-8 |
//!
//! AES-GCM is *authenticated*: a payload made with another code, or changed by one bit, fails to open instead of
//! opening as garbage. [`decrypt`] may fail on any input, never panic (fuzzed by the property tests below).
//!
//! The key exists only while a call runs: [`LinkKey`] holds it in ring's key type and the code in a
//! [`Secret`](atlas_core::Secret); neither prints.

use atlas_core::Secret;
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, STANDARD_PAD_INDIFFERENT};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};

/// Why a payload couldn't be opened or sealed. Never carries the payload or the key.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CryptoError {
    /// Not base64, or too short to hold an IV and a tag.
    #[error("not an Atlas payload")]
    Malformed,
    /// The tag didn't match: another code, or the payload was changed.
    #[error("the payload doesn't open with this code")]
    WrongKey,
    /// The system's random source failed (no IV can be made safely).
    #[error("no randomness available")]
    NoRandomness,
}

/// The tag GCM appends.
const TAG_LEN: usize = 16;

/// The owner hash the cloud files a link's rows under.
pub fn owner(code: &Secret<String>) -> String {
    hex(digest(&SHA256, format!("atlas-owner:{}", code.expose_secret()).as_bytes()).as_ref())
}

/// The AES-256-GCM key of a link code, ready to seal and open payloads.
pub struct LinkKey {
    key: LessSafeKey,
}

impl std::fmt::Debug for LinkKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LinkKey([redacted])")
    }
}

impl LinkKey {
    /// The key for `code` (the normalized `ATLS-…` form, exactly as both apps store it).
    pub fn new(code: &Secret<String>) -> Self {
        let raw = digest(&SHA256, format!("atlas-key:{}", code.expose_secret()).as_bytes());
        // 32 bytes is AES-256's key length, so this can't fail; ring still returns a Result, and a failure here
        // would be a broken build, not bad input
        let unbound = UnboundKey::new(&AES_256_GCM, raw.as_ref()).unwrap_or_else(|_| unreachable_key());
        LinkKey { key: LessSafeKey::new(unbound) }
    }

    /// `plain` sealed with a fresh random IV: base64(iv ‖ ciphertext ‖ tag).
    pub fn encrypt(&self, plain: &str) -> Result<String, CryptoError> {
        let mut iv = [0u8; NONCE_LEN];
        SystemRandom::new().fill(&mut iv).map_err(|_| CryptoError::NoRandomness)?;
        Ok(self.encrypt_with_iv(plain, iv))
    }

    /// The same with a given IV. Only for test vectors: reusing an IV with the same key breaks GCM.
    #[doc(hidden)]
    pub fn encrypt_with_iv(&self, plain: &str, iv: [u8; NONCE_LEN]) -> String {
        let mut body = plain.as_bytes().to_vec();
        // seal only fails for inputs longer than GCM allows (64 GB): not reachable from a String in memory here
        if self.key.seal_in_place_append_tag(Nonce::assume_unique_for_key(iv), Aad::empty(), &mut body).is_err() {
            return String::new();
        }
        let mut all = Vec::with_capacity(NONCE_LEN + body.len());
        all.extend_from_slice(&iv);
        all.extend_from_slice(&body);
        STANDARD.encode(&all)
    }

    /// The text inside a payload (padding optional, as Java's decoder and `atob` allow). Invalid UTF-8 inside a valid payload is replaced (U+FFFD), as Java's `String(bytes,
    /// UTF_8)` and the PC's `TextDecoder` do.
    pub fn decrypt(&self, payload: &str) -> Result<String, CryptoError> {
        let mut all = STANDARD_PAD_INDIFFERENT.decode(payload.trim_ascii()).map_err(|_| CryptoError::Malformed)?;
        if all.len() < NONCE_LEN + TAG_LEN {
            return Err(CryptoError::Malformed);
        }
        let mut iv = [0u8; NONCE_LEN];
        iv.copy_from_slice(&all[..NONCE_LEN]);
        let plain = self
            .key
            .open_in_place(Nonce::assume_unique_for_key(iv), Aad::empty(), &mut all[NONCE_LEN..])
            .map_err(|_| CryptoError::WrongKey)?;
        Ok(String::from_utf8_lossy(plain).into_owned())
    }
}

#[cold]
fn unreachable_key() -> UnboundKey {
    // a zero key of the right length: never reached (see LinkKey::new), and if it were, nothing encrypted with it
    // would open on the other device, which the vectors in CI would catch at once
    #[allow(clippy::expect_used)] // 32 zero bytes are a valid AES-256 key by construction
    UnboundKey::new(&AES_256_GCM, &[0u8; 32]).expect("32 bytes is an AES-256 key")
}

fn hex(b: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut s = String::with_capacity(b.len() * 2);
    for x in b {
        let _ = write!(s, "{x:02x}");
    }
    s
}

/// Links typed or stored codes to one form: capitals, no spaces, `ATLS-` + five groups of four from the alphabet
/// without look-alikes (`Sync.normalize`). `None` when it isn't a code.
pub fn normalize(code: &str) -> Option<String> {
    const ALPHABET: &str = "ABCDEFGHJKMNPQRSTVWXYZ23456789";
    let c: String = code.to_uppercase().chars().filter(char::is_ascii_alphanumeric).collect();
    let body = c.strip_prefix("ATLS").unwrap_or(&c);
    if body.len() != 20 || !body.chars().all(|ch| ALPHABET.contains(ch)) {
        return None;
    }
    let groups: Vec<&str> = (0..5).map(|i| &body[i * 4..i * 4 + 4]).collect();
    Some(format!("ATLS-{}", groups.join("-")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn round_trip_and_wrong_code() {
        let a = LinkKey::new(&Secret::from("ATLS-ABCD-EFGH-JKMN-PQRS-TV23"));
        let b = LinkKey::new(&Secret::from("ATLS-ABCD-EFGH-JKMN-PQRS-TV24"));
        let p = a.encrypt("{\"id\":\"m1\",\"text\":\"😀 ünï\"}").unwrap();
        assert_eq!(a.decrypt(&p).unwrap(), "{\"id\":\"m1\",\"text\":\"😀 ünï\"}");
        assert_eq!(b.decrypt(&p), Err(CryptoError::WrongKey));
        assert_eq!(a.decrypt("not base64!"), Err(CryptoError::Malformed));
        assert_eq!(a.decrypt("AAAA"), Err(CryptoError::Malformed));
        assert_ne!(a.encrypt("x").unwrap(), a.encrypt("x").unwrap(), "a fresh IV every time");
        assert!(!format!("{a:?}").contains("ABCD"));
    }

    #[test]
    fn normalizes_like_the_phone() {
        assert_eq!(normalize("atls abcd efgh jkmn pqrs tv23").as_deref(), Some("ATLS-ABCD-EFGH-JKMN-PQRS-TV23"));
        assert_eq!(normalize("ABCDEFGHJKMNPQRSTV23").as_deref(), Some("ATLS-ABCD-EFGH-JKMN-PQRS-TV23"));
        assert_eq!(normalize("ATLS-ABCD-EFGH-JKMN-PQRS-TV2O"), None, "O is a look-alike, not in the alphabet");
        assert_eq!(normalize("ATLS-ABCD"), None);
    }

    proptest! {
        #[test]
        fn decrypt_never_panics(s in ".{0,200}") {
            let k = LinkKey::new(&Secret::from("ATLS-ABCD-EFGH-JKMN-PQRS-TV23"));
            let _ = k.decrypt(&s);
        }

        #[test]
        fn decrypt_of_encrypt_is_identity(s in ".{0,300}") {
            let k = LinkKey::new(&Secret::from("ATLS-ABCD-EFGH-JKMN-PQRS-TV23"));
            prop_assert_eq!(k.decrypt(&k.encrypt(&s).unwrap()).unwrap(), s);
        }

        #[test]
        fn a_flipped_bit_never_opens(s in ".{1,100}", at in 0usize..1000) {
            let k = LinkKey::new(&Secret::from("ATLS-ABCD-EFGH-JKMN-PQRS-TV23"));
            let mut raw = STANDARD.decode(k.encrypt(&s).unwrap()).unwrap();
            let i = at % raw.len();
            raw[i] ^= 1;
            prop_assert!(k.decrypt(&STANDARD.encode(&raw)).is_err());
        }
    }
}
