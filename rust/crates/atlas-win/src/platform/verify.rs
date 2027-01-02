//! # Checking an update before anything runs it
//!
//! Two independent checks, both required, both failing closed:
//!
//! 1. **The release description is signed with Atlas's own key.** CI writes `latest-native-<os>.json` (version,
//!    notes, the package's address, size and SHA-256), then signs it with the release key, which exists only as
//!    CI's encrypted copy (ROADMAP §2 rule 5; the same key that signs the phone's APK). The app carries only the
//!    *public* half, put in at build time ([`release_key`]). The signature covers the description's exact bytes,
//!    after a fixed prefix ([`DOMAIN`]) so a signature made for this can never be mistaken for one made for
//!    anything else with the same key (an APK, another file).
//!    Description and signature travel in one file (`{"description": "<its exact text>", "sig": "<base64>"}`,
//!    [`open_envelope`]), so replacing a release can never leave a new description next to an old signature. The
//!    description names its OS and channel, and one made for another is refused.
//! 2. **The package's SHA-256 matches the signed description**, computed over the exact bytes that are then
//!    installed. A missing or malformed hash is a refusal, not a skipped check (today's `selfhost.js` skips the
//!    check when `sha256` is empty, and `parse_latest` turns a malformed hash into an empty one; that hole is
//!    closed here).
//!
//! So a changed package fails (2); a changed description (another package, another hash) fails (1); a description
//! made by anyone without the key fails (1). HTTPS (with the OS's own certificate store) is a third layer, not the
//! one this relies on.
//!
//! Key formats: the public key is a DER `SubjectPublicKeyInfo` (what `openssl pkey -pubout -outform DER` writes),
//! RSA (PKCS#1 v1.5 with SHA-256, 2048–8192 bits), ECDSA P-256 with SHA-256, or Ed25519, so whatever key the
//! keystore holds works. Verification is `ring`'s (ARCHITECTURE §2.2: the one crypto library).

use std::fmt::Write as _;

use ring::signature;
use serde_json::Value;

use super::identity;

/// What is signed: this prefix, then the description's bytes exactly as published.
pub const DOMAIN: &[u8] = b"atlas-pc-update-v1\n";

/// The largest package accepted (today's Electron installer is 86 MB; the native one is far smaller).
pub const MAX_PACKAGE: u64 = 400 * 1024 * 1024;

/// Why an update was refused, in words for you.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// This build has no release key to check against (a developer build).
    NoKey,
    /// The signature is missing, malformed or doesn't match.
    BadSignature,
    /// The description isn't usable (no version, no hash, an address outside Atlas's releases…); the text says what.
    BadDescription(String),
    /// The package's bytes don't match the signed SHA-256.
    HashMismatch,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoKey => f.write_str(
                "This copy of Atlas wasn't built with Atlas's release key, so it can't check updates and won't install \
                 any. Install new versions from the release page.",
            ),
            Self::BadSignature => f.write_str(
                "The update information isn't signed with Atlas's own key, so it was ignored and nothing was installed.",
            ),
            Self::BadDescription(why) => write!(f, "The update information isn't usable ({why}), so nothing was installed."),
            Self::HashMismatch => f.write_str(
                "The download did not match what was published, so it was thrown away. Try again in a bit.",
            ),
        }
    }
}

/// The release public key this build carries (base64 DER SubjectPublicKeyInfo, given to the build as
/// `ATLAS_UPDATE_KEY` by the release workflow). `None` in a developer build: then nothing is ever installed.
#[must_use]
pub fn release_key() -> Option<Vec<u8>> {
    option_env!("ATLAS_UPDATE_KEY").and_then(|b| base64_decode(b.trim()))
}

/// Splits a published release file into the description's exact bytes and its signature. Nothing is trusted yet.
pub fn open_envelope(file: &[u8]) -> Result<(Vec<u8>, Vec<u8>), Refusal> {
    let v: Value = serde_json::from_slice(file).map_err(|_| Refusal::BadDescription("not JSON".into()))?;
    let part = |k: &str| v.get(k).and_then(Value::as_str).map(|s| s.as_bytes().to_vec());
    // without both parts there is no signature to check
    part("description").zip(part("sig")).ok_or(Refusal::BadSignature)
}

/// Checks `signature` (raw bytes, or base64 text as published in the `.sig` file) over [`DOMAIN`] + `description`
/// with the SubjectPublicKeyInfo `spki`.
pub fn check_signature(spki: &[u8], description: &[u8], signature: &[u8]) -> Result<(), Refusal> {
    let sig = decode_signature(signature).ok_or(Refusal::BadSignature)?;
    let (alg, key) = parse_spki(spki).ok_or(Refusal::BadSignature)?;
    let mut msg = Vec::with_capacity(DOMAIN.len() + description.len());
    msg.extend_from_slice(DOMAIN);
    msg.extend_from_slice(description);
    signature::UnparsedPublicKey::new(alg, key).verify(&msg, &sig).map_err(|_| Refusal::BadSignature)
}

/// The signature file holds base64 (what CI writes); raw bytes are accepted too.
fn decode_signature(bytes: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(bytes).ok().map(str::trim);
    match text.and_then(base64_decode) {
        Some(raw) if !raw.is_empty() => Some(raw),
        _ if !bytes.is_empty() && text.is_none() => Some(bytes.to_vec()),
        _ => None,
    }
}

/// A checked release description: what to download and what it must hash to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// "0.13.0".
    pub version: String,
    /// The package's address (inside [`identity::RELEASE_PREFIX`]).
    pub url: String,
    /// The package's file name (the last part of the address).
    pub file_name: String,
    /// Lowercase hex SHA-256 of the package.
    pub sha256: String,
    /// The package's size in bytes.
    pub size: u64,
    /// What's new, for the "update available" line.
    pub notes: Vec<String>,
}

/// Reads a release description whose signature has been checked. Same reading as both apps' `parse_latest`
/// (`atlas-rules::updates`), plus the rules a native installer needs: a real SHA-256, an address inside Atlas's own
/// releases, a plain file name, a size within limits, a plain version number.
pub fn parse_release(description: &[u8], prefix: &str) -> Result<Release, Refusal> {
    let bad = |why: &str| Refusal::BadDescription(why.to_owned());
    let text = std::str::from_utf8(description).map_err(|_| bad("not text"))?;
    let raw: Value = serde_json::from_str(text).map_err(|_| bad("not JSON"))?;
    // signed for this OS and channel, not merely signed: the Linux file must not pass as the Windows one
    if raw.get("os").and_then(Value::as_str) != Some(identity::OS) {
        return Err(bad("it is for another system"));
    }
    if raw.get("channel").and_then(Value::as_str) != Some(identity::CHANNEL) {
        return Err(bad("it is for another release channel"));
    }
    let url = raw.get("url").and_then(Value::as_str).unwrap_or_default().to_owned();
    // The shared rule only reads https addresses. A test build's local feed (http://127.0.0.1:…, compiled in and
    // never present in a release build) is shown to the rule as https; its real address is checked just below.
    let mut for_rule = raw.clone();
    if prefix.starts_with("http://127.0.0.1:")
        && url.starts_with(prefix)
        && let Some(o) = for_rule.as_object_mut()
    {
        o.insert("url".into(), Value::from("https://127.0.0.1/"));
    }
    let l = atlas_rules::updates::parse_latest(&for_rule).ok_or_else(|| bad("no version or no https address"))?;
    let s = |k: &str| l.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
    let version = s("version");
    // selfhost.js's okVersion: digits and dots only, so it can be part of a file name and compared safely
    let parts: Vec<&str> = version.split('.').collect();
    if !(2..=3).contains(&parts.len())
        || parts.iter().any(|p| p.is_empty() || p.len() > 6 || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(bad("the version isn't a plain number like 1.2.3"));
    }
    let sha256 = s("sha256");
    if sha256.len() != 64 {
        // parse_latest empties a malformed hash; an empty one is a refusal here, never "skip the check"
        return Err(bad("no valid SHA-256"));
    }
    if !url.starts_with(prefix) {
        return Err(bad("the download isn't one of Atlas's own releases"));
    }
    let file_name = url.rsplit('/').next().unwrap_or_default().to_owned();
    let plain = !file_name.is_empty()
        && file_name.len() <= 120
        && !file_name.starts_with('.')
        && file_name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    if !plain || url[prefix.len()..].contains(['?', '#', '\\']) || url.contains("/../") {
        return Err(bad("the file name isn't plain"));
    }
    let size = raw.get("size").and_then(Value::as_u64).unwrap_or(0);
    if size == 0 || size > MAX_PACKAGE {
        return Err(bad("the size is missing or too big"));
    }
    let notes = l
        .get("notes")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default();
    Ok(Release { version, url, file_name, sha256, size, notes })
}

/// Checks the signature, then reads the description. The order matters: nothing in an unsigned description is
/// looked at beyond its bytes.
pub fn checked_release(spki: Option<&[u8]>, description: &[u8], signature: &[u8]) -> Result<Release, Refusal> {
    let spki = spki.ok_or(Refusal::NoKey)?;
    check_signature(spki, description, signature)?;
    parse_release(description, identity::RELEASE_PREFIX)
}

/// SHA-256 as lowercase hex, while the bytes stream past (the download hashes as it writes).
pub struct Hasher(ring::digest::Context);

impl Default for Hasher {
    fn default() -> Self {
        Self(ring::digest::Context::new(&ring::digest::SHA256))
    }
}

impl Hasher {
    /// Adds bytes.
    pub fn update(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }
    /// The hex digest.
    #[must_use]
    pub fn hex(self) -> String {
        self.0.finish().as_ref().iter().fold(String::with_capacity(64), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
    }
}

/// Hashes everything `r` yields.
pub fn sha256_of(mut r: impl std::io::Read) -> std::io::Result<String> {
    let mut h = Hasher::default();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            return Ok(h.hex());
        }
        h.update(&buf[..n]);
    }
}

/// Compares a computed digest with the signed one.
pub fn check_hash(computed: &str, release: &Release) -> Result<(), Refusal> {
    if release.sha256.len() == 64 && computed.eq_ignore_ascii_case(&release.sha256) {
        Ok(())
    } else {
        Err(Refusal::HashMismatch)
    }
}

// ---- a few lines of DER and base64, so no parsing crate is needed for one structure

const OID_RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];
const OID_EC: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
const OID_P256: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];
const OID_ED25519: &[u8] = &[0x2b, 0x65, 0x70];

/// One DER element: (tag, contents, what follows).
fn der(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = input.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (len, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        let n = usize::from(first & 0x7f);
        if n == 0 || n > 4 || rest.len() < n {
            return None;
        }
        let len = rest[..n].iter().fold(0usize, |a, &b| (a << 8) | usize::from(b));
        (len, &rest[n..])
    };
    (rest.len() >= len).then(|| (tag, &rest[..len], &rest[len..]))
}

/// The verification algorithm and key bytes from a SubjectPublicKeyInfo.
fn parse_spki(spki: &[u8]) -> Option<(&'static dyn signature::VerificationAlgorithm, &[u8])> {
    let (0x30, body, b"") = der(spki)? else { return None };
    let (0x30, alg, rest) = der(body)? else { return None };
    let (0x03, bits, b"") = der(rest)? else { return None };
    let (0x00, key) = bits.split_first().map(|(u, k)| (*u, k))? else { return None };
    let (0x06, oid, params) = der(alg)? else { return None };
    let algorithm: &'static dyn signature::VerificationAlgorithm = match oid {
        OID_RSA => &signature::RSA_PKCS1_2048_8192_SHA256,
        OID_EC if matches!(der(params)?, (0x06, OID_P256, b"")) => &signature::ECDSA_P256_SHA256_ASN1,
        OID_ED25519 if params.is_empty() => &signature::ED25519,
        _ => return None,
    };
    Some((algorithm, key))
}

/// Standard base64 (with or without padding; whitespace ignored). `None` for anything else.
pub(crate) fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    let mut ended = false;
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                ended = true;
                continue;
            }
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        if ended {
            return None; // data after padding
        }
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((acc >> bits) & 0xff).ok()?);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use ring::rand::SystemRandom;
    use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, Ed25519KeyPair, KeyPair};

    use super::*;
    use crate::platform::identity::OS;

    fn b64(bytes: &[u8]) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk.iter().enumerate().fold(0u32, |a, (i, &b)| a | (u32::from(b) << (16 - 8 * i)));
            for i in 0..4 {
                if i <= chunk.len() {
                    s.push(char::from(A[((n >> (18 - 6 * i)) & 63) as usize]));
                } else {
                    s.push('=');
                }
            }
        }
        s
    }

    fn description(sha: &str) -> Vec<u8> {
        format!(
            r#"{{"os":"{OS}","channel":"desktop","version":"0.13.0","versionCode":0,"url":"https://github.com/anjystar10/atlas/releases/download/desktop/AtlasNative-0.13.0-full.nupkg","sha256":"{sha}","size":1234,"notes":["Faster"],"builtFrom":"abc"}}"#
        )
        .into_bytes()
    }

    const SHA: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

    /// SubjectPublicKeyInfo for a P-256 point / an Ed25519 key (fixed DER prefixes).
    fn spki_p256(point: &[u8]) -> Vec<u8> {
        let mut v = vec![
            0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48,
            0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
        ];
        v.extend_from_slice(point);
        v
    }
    fn spki_ed25519(key: &[u8]) -> Vec<u8> {
        let mut v = vec![0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];
        v.extend_from_slice(key);
        v
    }

    fn signed_with_p256(msg: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
        let kp = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng).unwrap();
        let mut m = DOMAIN.to_vec();
        m.extend_from_slice(msg);
        let sig = kp.sign(&rng, &m).unwrap();
        (spki_p256(kp.public_key().as_ref()), b64(sig.as_ref()).into_bytes())
    }

    #[test]
    fn a_signed_description_is_accepted_with_p256_and_ed25519() {
        let d = description(SHA);
        let (spki, sig) = signed_with_p256(&d);
        let r = checked_release(Some(&spki), &d, &sig).unwrap();
        assert_eq!(r.version, "0.13.0");
        assert_eq!(r.file_name, "AtlasNative-0.13.0-full.nupkg");
        assert_eq!(r.sha256, SHA);

        let kp =
            Ed25519KeyPair::from_pkcs8(Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap().as_ref()).unwrap();
        let mut m = DOMAIN.to_vec();
        m.extend_from_slice(&d);
        let sig = kp.sign(&m);
        assert!(checked_release(Some(&spki_ed25519(kp.public_key().as_ref())), &d, sig.as_ref()).is_ok());
    }

    /// An RSA key made with `openssl genrsa 2048` for this test (its private half was deleted right after signing):
    /// the path the release key most likely takes (the APK keystore's key), with openssl's own signature format.
    #[test]
    fn an_openssl_rsa_signature_is_accepted() {
        let spki = base64_decode(include_str!("testdata/rsa2048.spki.b64")).unwrap();
        let msg = include_bytes!("testdata/rsa2048.msg");
        let sig = include_bytes!("testdata/rsa2048.sig.b64");
        assert_eq!(check_signature(&spki, msg, sig), Ok(()));
        let mut tampered = msg.to_vec();
        tampered[0] ^= 1;
        assert_eq!(check_signature(&spki, &tampered, sig), Err(Refusal::BadSignature));
    }

    #[test]
    fn anything_changed_or_unsigned_is_refused() {
        let d = description(SHA);
        let (spki, sig) = signed_with_p256(&d);
        // one byte of the description changed (e.g. another hash or address)
        let mut changed = d.clone();
        let at = changed.len() - 5;
        changed[at] ^= 1;
        assert_eq!(checked_release(Some(&spki), &changed, &sig), Err(Refusal::BadSignature));
        // signed without the domain prefix (a signature made for another purpose)
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
        let kp = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng).unwrap();
        let bare = kp.sign(&rng, &d).unwrap();
        assert_eq!(
            checked_release(Some(&spki_p256(kp.public_key().as_ref())), &d, bare.as_ref()),
            Err(Refusal::BadSignature)
        );
        // another key's signature, no signature, garbage
        let (_, other) = signed_with_p256(&d);
        assert_eq!(checked_release(Some(&spki), &d, &other), Err(Refusal::BadSignature));
        assert_eq!(checked_release(Some(&spki), &d, b""), Err(Refusal::BadSignature));
        assert_eq!(checked_release(Some(&spki), &d, b"!!!"), Err(Refusal::BadSignature));
        // no key in this build
        assert_eq!(checked_release(None, &d, &sig), Err(Refusal::NoKey));
        // a key that isn't a SubjectPublicKeyInfo
        assert_eq!(checked_release(Some(b"\x30\x03\x02\x01\x01"), &d, &sig), Err(Refusal::BadSignature));
    }

    #[test]
    fn a_description_without_a_real_hash_is_refused_even_when_signed() {
        for sha in ["", "abc", &"g".repeat(64), &"a".repeat(63)] {
            let d = description(sha);
            let (spki, sig) = signed_with_p256(&d);
            assert!(
                matches!(checked_release(Some(&spki), &d, &sig), Err(Refusal::BadDescription(_))),
                "sha {sha:?} was accepted"
            );
        }
    }

    #[test]
    fn only_plain_files_from_atlas_releases() {
        let p = identity::RELEASE_PREFIX;
        let ok = |url: &str, size: u64, version: &str| {
            let d = format!(
                r#"{{"os":"{OS}","channel":"desktop","version":"{version}","url":"{url}","sha256":"{SHA}","size":{size}}}"#
            );
            parse_release(d.as_bytes(), p)
        };
        assert!(ok(&format!("{p}desktop/AtlasNative-1.0.0-full.nupkg"), 10, "1.0.0").is_ok());
        assert!(ok(&format!("{p}desktop/AtlasNative.AppImage"), 10, "1.0").is_ok());
        for bad in [
            "https://evil.example/AtlasNative.nupkg",
            "https://github.com/someone/atlas/releases/download/desktop/x.nupkg",
            "http://github.com/anjystar10/atlas/releases/download/desktop/x.nupkg",
            &format!("{p}desktop/"),
            &format!("{p}desktop/../../x.nupkg"),
            &format!("{p}desktop/x.nupkg?y=1"),
            &format!("{p}desktop/.hidden"),
            &format!("{p}desktop/a b.nupkg"),
        ] {
            assert!(ok(bad, 10, "1.0.0").is_err(), "{bad} was accepted");
        }
        let url = format!("{p}desktop/x.nupkg");
        assert!(ok(&url, 0, "1.0.0").is_err());
        assert!(ok(&url, MAX_PACKAGE + 1, "1.0.0").is_err());
        for v in ["1", "1.2.3.4", "1.2.x", "1..2", "v1.2", "1.2.3-beta", "1.2.3/../x"] {
            assert!(ok(&url, 10, v).is_err(), "version {v} was accepted");
        }
    }

    #[test]
    fn any_json_is_refused_without_panicking() {
        for d in ["[]", "\"x\"", "1", "null", "{}", "{\"url\":5}", "[{\"version\":\"1.0\"}]"] {
            assert!(parse_release(d.as_bytes(), "http://127.0.0.1:8765/").is_err(), "{d}");
            assert!(parse_release(d.as_bytes(), identity::RELEASE_PREFIX).is_err(), "{d}");
        }
    }

    #[test]
    fn only_a_test_builds_local_feed_may_be_plain_http() {
        let d = |url: &str| {
            format!(r#"{{"os":"{OS}","channel":"desktop","version":"1.0.0","url":"{url}","sha256":"{SHA}","size":5}}"#)
        };
        let local = "http://127.0.0.1:8765/";
        assert!(parse_release(d("http://127.0.0.1:8765/AtlasNative-1.0.0-full.nupkg").as_bytes(), local).is_ok());
        // with the release prefix (every real build), plain http is refused whatever the host
        for url in
            ["http://127.0.0.1:8765/x.nupkg", "http://github.com/anjystar10/atlas/releases/download/desktop/x.nupkg"]
        {
            assert!(parse_release(d(url).as_bytes(), identity::RELEASE_PREFIX).is_err(), "{url}");
        }
        // and a local prefix doesn't open other http hosts
        assert!(parse_release(d("http://127.0.0.2:8765/x.nupkg").as_bytes(), local).is_err());
    }

    #[test]
    fn a_description_for_another_system_or_channel_is_refused_even_when_signed() {
        let good = String::from_utf8(description(SHA)).unwrap();
        let other = if OS == "win" { "linux" } else { "win" };
        for changed in [
            good.replace(&format!(r#""os":"{OS}""#), &format!(r#""os":"{other}""#)),
            good.replace(r#""channel":"desktop""#, r#""channel":"desktop-test""#),
            good.replace(&format!(r#""os":"{OS}","#), ""),
        ] {
            assert_ne!(changed, good);
            let (spki, sig) = signed_with_p256(changed.as_bytes());
            let r = checked_release(Some(&spki), changed.as_bytes(), &sig);
            assert!(matches!(r, Err(Refusal::BadDescription(_))), "{r:?}");
        }
    }

    #[test]
    fn an_envelope_gives_back_the_exact_bytes_or_is_refused() {
        let text = "{\n \"notes\": [\"Ẹ ṣé \\\"x\\\"\"]\n}";
        let file = serde_json::json!({ "description": text, "sig": "AAAA" }).to_string();
        assert_eq!(open_envelope(file.as_bytes()), Ok((text.as_bytes().to_vec(), b"AAAA".to_vec())));
        for bad in ["{}", r#"{"description":"x"}"#, r#"{"description":"x","sig":5}"#, "[]", "x"] {
            assert!(open_envelope(bad.as_bytes()).is_err(), "{bad}");
        }
    }

    #[test]
    fn hashes_compare_exactly() {
        assert_eq!(sha256_of(&b"test"[..]).unwrap(), SHA);
        let r = parse_release(&description(SHA), identity::RELEASE_PREFIX).unwrap();
        assert_eq!(check_hash(SHA, &r), Ok(()));
        assert_eq!(check_hash(&SHA.to_uppercase(), &r), Ok(()));
        assert_eq!(check_hash(&SHA.replace('9', "8"), &r), Err(Refusal::HashMismatch));
        assert_eq!(check_hash("", &r), Err(Refusal::HashMismatch));
    }

    #[test]
    fn base64_round_trips_and_rejects_junk() {
        for n in 0..40u8 {
            let v: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37)).collect();
            assert_eq!(base64_decode(&b64(&v)).unwrap(), v);
        }
        assert_eq!(base64_decode("aGk=\n"), Some(b"hi".to_vec()));
        assert_eq!(base64_decode("aGk"), Some(b"hi".to_vec()));
        assert_eq!(base64_decode("a$b"), None);
        assert_eq!(base64_decode("aG=k"), None);
    }
}
