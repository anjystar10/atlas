//! # The one HTTP client (ARCHITECTURE §2.2)
//!
//! Every network call the core makes (sync, Device Link, model providers, exchanges) goes through [`client`]: one
//! `reqwest` client per process, made on first use, with a connection pool. A follow-up chat turn or a sync soon after
//! another reuses the open connection and skips DNS, TCP and the TLS handshake: one to three round trips (100–600 ms
//! on mobile data) and the radio time that goes with them.
//!
//! - **TLS is rustls with the `ring` provider**: memory-safe, no OpenSSL to ship, and `ring` cross-compiles for
//!   Android with only the NDK's clang. The sync crypto uses the same `ring`, so the app carries one crypto library.
//! - **Whose certificates are trusted: the OS's.** On Windows, macOS and Linux desktops that's
//!   `rustls-platform-verifier` (the OS store, with its revocation checks).
//! - **Trust on Android.** The platform verifier needs a JNI handle and an Android `Context` before its first use,
//!   and panics without them; the core is loaded through JNA, which hands it neither. So on Android the core reads the
//!   OS's own CA files instead: `/apex/com.android.conscrypt/cacerts` (Android 14+, updated through Google Play) and,
//!   if that is missing, `/system/etc/security/cacerts` (Android 13). Same roots the phone's Kotlin code trusts, no
//!   frozen CA list in the binary, no Kotlin glue. (What it doesn't get: CAs the user installed by hand, which
//!   Android's apps don't trust by default either.)
//! - **HTTP/2** when the server offers it, HTTP/1.1 otherwise.
//! - **No overall client timeout; use per-read idle timeouts (P2-R1)**: a model's streamed reply can legitimately take
//!   minutes, while a stalled server must fail promptly. Use [`send_idle`], [`next_chunk_idle`], and [`read_text_idle`]
//!   with the same per-read idle timeouts 0.12 used (model providers 120 s, sync 30 s, trading 15 s, link 15 s). Avoid
//!   a total `RequestBuilder::timeout` on streams or large uploads.
//! - **The client never logs a header or a body.** [`check`] turns a failed response into a [`Failure`] without
//!   reading the body into any message. Model providers that must classify 4xx bodies (e.g. Gemini 400
//!   `API_KEY_INVALID`) read a capped, scrubbed copy via [`read_error_body_scrubbed`].
//!
//! Other crates use `atlas_core::http::reqwest` (re-exported) so there is one version, and never `Client::new()`:
//! without the ring provider installed that would panic. ([`client`] installs it as the process default anyway, as a
//! safety net.)

use std::sync::{Arc, OnceLock};
use std::time::Duration;

pub use reqwest;
use reqwest::header::{HeaderMap, RETRY_AFTER};

use crate::{Failure, Kind};

/// How long an idle pooled connection is kept for reuse.
pub const POOL_IDLE: Duration = Duration::from_secs(90);
/// How long to wait for a TCP + TLS connection before calling it offline.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

/// The process's HTTP client, built on first use. Cloning a `reqwest::Client` is cheap (it's a handle to one pool).
pub fn client() -> Result<&'static reqwest::Client, Failure> {
    if let Some(c) = CLIENT.get() {
        return Ok(c);
    }
    let built = build()?;
    // two first callers racing: one wins, the other's client is dropped unused (no connection made yet)
    let _ = CLIENT.set(built);
    CLIENT.get().ok_or_else(|| Failure::bug("HTTP client missing after build"))
}

fn build() -> Result<reqwest::Client, Failure> {
    // the safety net from the module docs; an Err only means a provider was already installed
    let _ = ring_provider().install_default();
    reqwest::Client::builder()
        .tls_backend_preconfigured(tls_config()?)
        .pool_idle_timeout(POOL_IDLE)
        .connect_timeout(CONNECT_TIMEOUT)
        .tcp_keepalive(Duration::from_secs(60))
        .user_agent(concat!("Atlas/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| Failure::bug(&format!("couldn't build the HTTP client ({})", e.without_url())))
}

/// rustls's `ring` provider. rustls 0.23.48 marks it deprecated because it has no post-quantum key exchange
/// (X25519MLKEM768, which aws-lc-rs has). ARCHITECTURE D4 chose ring because it cross-compiles for Android with only
/// the NDK's clang; aws-lc-rs needs CMake and more of the toolchain. Switching later is this function and one Cargo
/// feature (decision logged in docs/rewrite/phase-2.md).
#[allow(deprecated)]
fn ring_provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// rustls with ring and the OS's trust (see the module docs).
pub fn tls_config() -> Result<rustls::ClientConfig, Failure> {
    let provider = Arc::new(ring_provider());
    let builder = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| Failure::bug(&format!("TLS versions: {e}")))?;
    #[cfg(target_os = "android")]
    let mut config = {
        let _ = provider;
        let roots = android_roots();
        if roots.is_empty() {
            return Err(Failure::bug("no CA certificates found on this phone"));
        }
        builder.with_root_certificates(roots).with_no_client_auth()
    };
    #[cfg(not(target_os = "android"))]
    let mut config = {
        let verifier = rustls_platform_verifier::Verifier::new(provider)
            .map_err(|e| Failure::bug(&format!("OS certificate verifier: {e}")))?;
        builder.dangerous().with_custom_certificate_verifier(Arc::new(verifier)).with_no_client_auth()
    };
    // reqwest leaves ALPN alone for a preconfigured config; offer HTTP/2 first
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(config)
}

#[cfg(target_os = "android")]
fn android_roots() -> rustls::RootCertStore {
    use std::path::Path;
    // the APEX copy is the one Google Play updates (Android 14+); the system copy is Android 13's
    for dir in ["/apex/com.android.conscrypt/cacerts", "/system/etc/security/cacerts"] {
        let roots = roots_from_dir(Path::new(dir));
        if !roots.is_empty() {
            return roots;
        }
    }
    rustls::RootCertStore::empty()
}

/// Every PEM certificate in the files of `dir` (Android's CA files are PEM after a text dump of the certificate).
/// Files that aren't readable or parsable are skipped; the caller checks that something was found.
#[cfg(any(target_os = "android", test))]
fn roots_from_dir(dir: &std::path::Path) -> rustls::RootCertStore {
    use rustls_pki_types::CertificateDer;
    use rustls_pki_types::pem::PemObject;

    let mut roots = rustls::RootCertStore::empty();
    let Ok(entries) = std::fs::read_dir(dir) else { return roots };
    for entry in entries.flatten() {
        let Ok(bytes) = std::fs::read(entry.path()) else { continue };
        let certs = CertificateDer::pem_slice_iter(&bytes).filter_map(Result::ok);
        let _ = roots.add_parsable_certificates(certs);
    }
    roots
}

/// The Retry-After header as a duration (seconds form; the HTTP-date form is rare from APIs and is ignored).
pub fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let v = headers.get(RETRY_AFTER)?.to_str().ok()?.trim();
    let secs: f64 = v.parse().ok()?;
    (secs.is_finite() && secs >= 0.0).then(|| Duration::from_secs_f64(secs.min(86_400.0)))
}

/// Sends `req`, timing out if response headers do not arrive within `idle` (P2-R1).
pub async fn send_idle(
    req: reqwest::RequestBuilder,
    idle: Duration,
    service: &str,
) -> Result<reqwest::Response, Failure> {
    tokio::time::timeout(idle, req.send())
        .await
        .map_err(|_| Failure::new(Kind::TimedOut).service(service))?
        .map_err(|e| Failure::from_reqwest(&e).service(service))
}

/// Reads the next response chunk, timing out if the server stays silent for `idle` (P2-R1).
pub async fn next_chunk_idle(
    resp: &mut reqwest::Response,
    idle: Duration,
    service: &str,
) -> Result<Option<Vec<u8>>, Failure> {
    let chunk = tokio::time::timeout(idle, resp.chunk())
        .await
        .map_err(|_| Failure::new(Kind::TimedOut).service(service))?
        .map_err(|e| Failure::from_reqwest(&e).service(service))?;
    Ok(chunk.map(|b| b.to_vec()))
}

/// Reads the entire response body as lossy UTF-8, enforcing `idle` per chunk read and `max_bytes` total (P2-R1).
pub async fn read_text_idle(
    mut resp: reqwest::Response,
    idle: Duration,
    max_bytes: usize,
    service: &str,
) -> Result<String, Failure> {
    let mut buf = Vec::new();
    while let Some(chunk) = next_chunk_idle(&mut resp, idle, service).await? {
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err(Failure::new(Kind::TooBig).service(service));
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// Reads up to `max_bytes` of an error response body with `idle` per chunk and scrubs key-shaped strings before
/// returning it (P2-R2). Never place the returned string verbatim inside a [`Failure`]; use it only to classify
/// 4xx errors (such as Gemini 400 `API_KEY_INVALID`) or extract retry hints. Returns an empty string on read error.
pub async fn read_error_body_scrubbed(
    resp: reqwest::Response,
    idle: Duration,
    max_bytes: usize,
    service: &str,
) -> String {
    read_text_idle(resp, idle, max_bytes, service)
        .await
        .map_or_else(|_| String::new(), |text| crate::scrub::scrub(&text).into_owned())
}

/// `resp` if its status is a success; otherwise the [`Failure`] it means, naming `service`. The body of a failed
/// response is dropped unread: it can echo keys or the user's data, and the status says what the app needs.
///
/// Model providers must classify 4xx responses themselves (for example Gemini signals a bad key with HTTP 400
/// `API_KEY_INVALID`), reading a capped, scrubbed body via [`read_error_body_scrubbed`] (never into [`Failure`]).
pub fn check(resp: reqwest::Response, service: &str) -> Result<reqwest::Response, Failure> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let f = Failure::from_status(status.as_u16(), retry_after(resp.headers())).service(service);
    tracing::info!(target: "atlas::http", status = status.as_u16(), service, "request refused");
    Err(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, rt};

    #[test]
    fn retry_after_seconds() {
        let mut h = HeaderMap::new();
        assert_eq!(retry_after(&h), None);
        h.insert(RETRY_AFTER, "7".parse().unwrap());
        assert_eq!(retry_after(&h), Some(Duration::from_secs(7)));
        h.insert(RETRY_AFTER, "Wed, 21 Oct 2015 07:28:00 GMT".parse().unwrap());
        assert_eq!(retry_after(&h), None);
    }

    #[test]
    fn reads_pem_roots_from_a_directory() {
        // the Linux box's CA directory stands in for Android's (same PEM-per-file layout)
        let roots = roots_from_dir(std::path::Path::new("/etc/ssl/certs"));
        if std::path::Path::new("/etc/ssl/certs").exists() {
            assert!(roots.len() > 20, "{}", roots.len());
        }
        let dir = std::env::temp_dir().join(format!("atlas-roots-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("junk.0"), b"not a certificate").unwrap();
        assert!(roots_from_dir(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn one_client_and_statuses_become_failures() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        assert!(std::ptr::eq(client().unwrap(), client().unwrap()), "one client per process");
        let got = rt::block_on(async {
            // a one-shot local server that answers 429 with Retry-After and a body that echoes a key
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.map_err(|_| Failure::bug("bind"))?;
            let addr = listener.local_addr().map_err(|_| Failure::bug("addr"))?;
            tokio::spawn(async move {
                if let Ok((mut s, _)) = listener.accept().await {
                    let mut buf = [0u8; 1024];
                    let _ = s.read(&mut buf).await;
                    let body = "{\"error\":\"bad key AIzaSyECHO\"}";
                    let resp = format!(
                        "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 12\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = s.write_all(resp.as_bytes()).await;
                }
            });
            let resp = client()?
                .get(format!("http://{addr}/rpc?key=AIzaSySECRET"))
                .send()
                .await
                .map_err(|e| Failure::from_reqwest(&e))?;
            Ok(check(resp, "sync").map(|_| ()))
        })
        .unwrap();
        let f = got.unwrap_err();
        assert_eq!(f.kind, Kind::RateLimited);
        assert_eq!(f.retry_after, Some(Duration::from_secs(12)));
        assert_eq!(f.words(), "sync is busy (too many requests). Try again in 12 s.");
    }

    #[test]
    fn unreachable_is_offline() {
        let f = rt::block_on(async {
            // port 9 on localhost: nothing listens, the connection is refused at once
            let r = client()?.get("http://127.0.0.1:9/").send().await;
            Ok(r.map(|_| ()).map_err(|e| Failure::from_reqwest(&e)))
        })
        .unwrap()
        .unwrap_err();
        assert_eq!(f.kind, Kind::Offline);
    }

    #[test]
    fn tls_config_builds_with_the_os_store() {
        let c = tls_config().unwrap();
        assert_eq!(c.alpn_protocols[0], b"h2");
    }

    #[test]
    fn idle_timeout_catches_stalled_chunked_body() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let f = rt::block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.map_err(|_| Failure::bug("bind"))?;
            let addr = listener.local_addr().map_err(|_| Failure::bug("addr"))?;
            tokio::spawn(async move {
                if let Ok((mut s, _)) = listener.accept().await {
                    let mut buf = [0u8; 1024];
                    let _ = s.read(&mut buf).await;
                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n").await;
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
            });
            let resp =
                send_idle(client()?.get(format!("http://{addr}/stream")), Duration::from_secs(2), "stream").await?;
            Ok(read_text_idle(resp, Duration::from_millis(120), 1024, "stream").await)
        })
        .unwrap()
        .unwrap_err();
        assert_eq!(f.kind, Kind::TimedOut);
        assert_eq!(f.service, "stream");
    }
}
