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
//! - **HTTPS only, as the phone's `network_security_config.xml`** (P3-R1): [`client`] refuses plain `http://` outright;
//!   [`request`] / [`post`] / [`get`] allow the policy's one exception, `http://127.0.0.1` (the phone talking to itself: the emulator rig
//!   and local stand-ins), and refuses every other host by name. [`send_idle`] checks the same rule whichever client
//!   built the request. Redirects stay within the same origin (scheme, host, port) or fail, so a key header is never
//!   carried to another host or down to plain HTTP.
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

/// The same for [`post_quick`]: below Device Link's 9 s limit for a call, so a connection that hangs is seen as "never
/// connected" and not as "sent, no answer" (P2-R17).
pub const QUICK_CONNECT_TIMEOUT: Duration = Duration::from_secs(7);

static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
static QUICK: OnceLock<reqwest::Client> = OnceLock::new();
static LOOPBACK: OnceLock<reqwest::Client> = OnceLock::new();

/// Set by [`only_this_machine`].
static ONLY_HERE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// From now on, and for as long as the process lives, no request leaves this machine: for tests on a phone, where a stand-in put in the place of
/// Kotlin's network code says nothing to Rust's (board R42: a PC test went around its stand-in and reached the real sync cloud). In a CI run
/// it's on by itself. There is no way to turn it off again.
pub fn only_this_machine() {
    ONLY_HERE.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Is this a test run that must not reach the internet? In an app that is given to anybody, on any device, only [`only_this_machine`] can say so, and nothing in the
/// apps calls it. A build for tests (`debug_assertions`) also holds on a CI machine and with `ATLAS_GUARD=on` (Gradle's unit tests); `ATLAS_GUARD=off` is for
/// a job that must download.
fn guarded() -> bool {
    static RUN: OnceLock<bool> = OnceLock::new();
    ONLY_HERE.load(std::sync::atomic::Ordering::SeqCst)
        || *RUN
            .get_or_init(|| test_run(cfg!(debug_assertions) && !cfg!(target_os = "android"), |k| std::env::var(k).ok()))
}

fn test_run(for_tests: bool, var: impl Fn(&str) -> Option<String>) -> bool {
    let is = |k: &str, v: &str| var(k).is_some_and(|x| x.eq_ignore_ascii_case(v));
    for_tests && !is("ATLAS_GUARD", "off") && (is("CI", "true") || is("ATLAS_GUARD", "on"))
}

fn here(host: &str) -> bool {
    let h = host.trim_matches(['[', ']']);
    h.eq_ignore_ascii_case("localhost") || h.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// An address somebody could really have: not one of those set aside for tests (RFC 2606, RFC 5737).
fn real(host: &str) -> bool {
    let h = host.trim_matches(['[', ']']).to_ascii_lowercase();
    let set_aside = ["invalid", "test", "example"].iter().any(|x| h == *x || h.ends_with(&format!(".{x}")));
    !set_aside && !["192.0.2.", "198.51.100.", "203.0.113."].iter().any(|x| h.starts_with(x))
}

/// Who was asked for and refused, in order.
static REFUSED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The addresses a test run asked for and didn't get, for the test to answer for (on a phone there is no file to read them from).
pub fn refused_so_far() -> Vec<String> {
    REFUSED.lock().map(|l| l.clone()).unwrap_or_default()
}

/// Said aloud, and a real address is noted in the file `ATLAS_GUARD_LOG` names: CI fails when it holds anything.
#[allow(clippy::print_stderr)]
fn refused(host: &str) {
    eprintln!("[netguard] REFUSED {host}");
    if let Ok(mut l) = REFUSED.lock() {
        l.push(host.to_owned());
    }
    tracing::error!(target: "atlas::http", host, "a test tried to reach the internet: refused");
    if let Some(f) = std::env::var_os("ATLAS_GUARD_LOG").filter(|_| real(host)) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
            let _ = writeln!(f, "{host}");
        }
    }
}

/// Name lookup, the lowest place every request with a name passes, whoever built it: in a guarded run only this machine has a name.
struct Names;
impl reqwest::dns::Resolve for Names {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_owned();
        Box::pin(async move {
            if guarded() && !here(&host) {
                refused(&host);
                return Err(Box::<dyn std::error::Error + Send + Sync>::from("a test may not reach the internet"));
            }
            let found = tokio::task::spawn_blocking(move || {
                use std::net::ToSocketAddrs;
                (host.as_str(), 0_u16).to_socket_addrs().map(Iterator::collect::<Vec<_>>)
            });
            let addrs: reqwest::dns::Addrs = Box::new(found.await??.into_iter());
            Ok(addrs)
        })
    }
}

/// The process's HTTP client, built on first use. Cloning a `reqwest::Client` is cheap (it's a handle to one pool).
///
/// **HTTPS only** (P3-R1), as the phone's `network_security_config.xml` makes every 0.12 call: a plain `http://`
/// request, or a redirect to one, fails before anything is sent. Redirects are followed only within the same origin
/// (scheme, host and port), so a key header can never be carried to another host. For the policy's one exception, the
/// phone talking to itself on `127.0.0.1` (the emulator rig, local stand-ins), use [`request`] (or [`post`] / [`get`]),
/// which also works for HTTPS and is the preferred way to build any request.
pub fn client() -> Result<&'static reqwest::Client, Failure> {
    if let Some(c) = CLIENT.get() {
        return Ok(c);
    }
    let built = build(true, CONNECT_TIMEOUT)?;
    // two first callers racing: one wins, the other's client is dropped unused (no connection made yet)
    let _ = CLIENT.set(built);
    CLIENT.get().ok_or_else(|| Failure::bug("HTTP client missing after build"))
}

/// A request to `url` under the phone's network policy: HTTPS anywhere; plain HTTP only to host `127.0.0.1` exactly
/// (`network_security_config.xml`'s one exception; not `localhost`, not a LAN address). Anything else is refused before
/// a byte is sent, with the host in the words, as 0.12's "Cleartext HTTP traffic to … not permitted".
///
/// It hands back a request already bound to the checked URL, never the client behind it (P2-R11): the loopback
/// client (the only one allowed plain HTTP) can't be reached to send somewhere else.
pub fn request(method: reqwest::Method, url: &str) -> Result<reqwest::RequestBuilder, Failure> {
    let parsed = reqwest::Url::parse(url).map_err(|_| Failure::bug("a request URL that doesn't parse"))?;
    match (parsed.scheme(), parsed.host_str()) {
        ("https", Some(_)) => Ok(client()?.request(method, parsed)),
        ("http", Some(LOOPBACK_HOST)) => {
            if LOOPBACK.get().is_none() {
                let _ = LOOPBACK.set(build(false, CONNECT_TIMEOUT)?);
            }
            let c = LOOPBACK.get().ok_or_else(|| Failure::bug("loopback HTTP client missing after build"))?;
            Ok(c.request(method, parsed))
        }
        (_, host) => Err(cleartext_refused(host.unwrap_or("?"))),
    }
}

/// [`request`] with POST.
pub fn post(url: &str) -> Result<reqwest::RequestBuilder, Failure> {
    request(reqwest::Method::POST, url)
}

/// [`post`] for callers whose whole call is short (Device Link): it gives up on connecting after
/// [`QUICK_CONNECT_TIMEOUT`]. The same rules, and connections of its own (reqwest sets this per client).
pub fn post_quick(url: &str) -> Result<reqwest::RequestBuilder, Failure> {
    if !url.starts_with("https://") {
        return post(url);
    }
    if QUICK.get().is_none() {
        let _ = QUICK.set(build(true, QUICK_CONNECT_TIMEOUT)?);
    }
    let c = QUICK.get().ok_or_else(|| Failure::bug("quick HTTP client missing after build"))?;
    let parsed = reqwest::Url::parse(url).map_err(|_| Failure::bug("a request URL that doesn't parse"))?;
    Ok(c.post(parsed))
}

/// [`request`] with GET.
pub fn get(url: &str) -> Result<reqwest::RequestBuilder, Failure> {
    request(reqwest::Method::GET, url)
}

/// The one host plain HTTP may go to.
pub const LOOPBACK_HOST: &str = "127.0.0.1";

/// The failure for a request the network policy refuses.
pub fn cleartext_refused(host: &str) -> Failure {
    tracing::warn!(target: "atlas::http", host, "cleartext HTTP refused");
    Failure::new(Kind::PermissionDenied(format!("plain HTTP to {host} (Atlas only sends over HTTPS)")))
}

/// Whether a redirect from `prev` to `next` stays in the same origin (scheme, host, port).
fn same_origin(prev: &reqwest::Url, next: &reqwest::Url) -> bool {
    prev.scheme() == next.scheme()
        && prev.host_str() == next.host_str()
        && prev.port_or_known_default() == next.port_or_known_default()
}

fn build(https_only: bool, connect: Duration) -> Result<reqwest::Client, Failure> {
    // the safety net from the module docs; an Err only means a provider was already installed
    let _ = ring_provider().install_default();
    // redirects: at most 10, and never to another origin (a key header would go with it: reqwest strips only
    // Authorization and Cookie), never between http and https
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        let same = attempt.previous().last().is_none_or(|prev| same_origin(prev, attempt.url()));
        if attempt.previous().len() >= 10 {
            attempt.error("too many redirects")
        } else if !same {
            attempt.error("a redirect to another origin (refused: it would carry the request's keys)")
        } else {
            attempt.follow()
        }
    });
    reqwest::Client::builder()
        .tls_backend_preconfigured(tls_config()?)
        .https_only(https_only)
        .redirect(policy)
        .pool_idle_timeout(POOL_IDLE)
        .connect_timeout(connect)
        .tcp_keepalive(Duration::from_secs(60))
        .dns_resolver(std::sync::Arc::new(Names))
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

/// Why a request brought no response, told apart by the one thing a caller with another way to connect needs to know:
/// whether anything was sent (P2-R15).
#[derive(Debug)]
pub enum SendError {
    /// No connection was made, so nothing was sent: the client couldn't be built, the name didn't resolve, nobody
    /// answered, or the server's certificate was refused. Trying another way can't do the same thing twice.
    NotSent(Failure),
    /// The request, or part of it, may have reached the server.
    Sent(Failure),
}

impl From<SendError> for Failure {
    fn from(e: SendError) -> Failure {
        match e {
            SendError::NotSent(f) | SendError::Sent(f) => f,
        }
    }
}

/// Sends `req`, timing out if response headers do not arrive within `idle` (P2-R1).
pub async fn send_idle(
    req: reqwest::RequestBuilder,
    idle: Duration,
    service: &str,
) -> Result<reqwest::Response, Failure> {
    try_send_idle(req, idle, service).await.map_err(Failure::from)
}

/// [`send_idle`], saying whether anything was sent when it fails.
pub async fn try_send_idle(
    req: reqwest::RequestBuilder,
    idle: Duration,
    service: &str,
) -> Result<reqwest::Response, SendError> {
    // the network policy, whichever client built `req` (P3-R1): HTTPS, or HTTP to 127.0.0.1 only
    let (c, built) = req.build_split();
    let request = built.map_err(|e| {
        SendError::NotSent(Failure::bug(&format!("a request that doesn't build ({})", e.without_url())))
    })?;
    let url = request.url();
    if !(url.scheme() == "https" || (url.scheme() == "http" && url.host_str() == Some(LOOPBACK_HOST))) {
        return Err(SendError::NotSent(cleartext_refused(url.host_str().unwrap_or("?")).service(service)));
    }
    // an address written as numbers never passes [`Names`]
    let number = |h: &str| h.trim_matches(['[', ']']).parse::<std::net::IpAddr>().is_ok();
    if let Some(host) = url.host_str().filter(|h| number(h) && guarded() && !here(h)) {
        refused(host);
        return Err(SendError::NotSent(Failure::new(Kind::Offline).service(service)));
    }
    match tokio::time::timeout(idle, c.execute(request)).await {
        Ok(Ok(resp)) => Ok(resp),
        Ok(Err(e)) => {
            let f = Failure::from_reqwest(&e).service(service);
            // reqwest says "connect" for everything up to and including the TLS handshake
            if e.is_connect() {
                tracing::warn!(target: "atlas::http", why = connect_fault(&e), service, "no connection was made");
                Err(SendError::NotSent(f))
            } else {
                Err(SendError::Sent(f))
            }
        }
        Err(_) => Err(SendError::Sent(Failure::new(Kind::TimedOut).service(service))),
    }
}

/// What kind of thing stopped a connection, for the log (never the error's text: it can name the address).
fn connect_fault(e: &reqwest::Error) -> &'static str {
    let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(e);
    while let Some(c) = cause {
        // rustls's own error travels inside an io::Error
        let inner = c.downcast_ref::<std::io::Error>().and_then(std::io::Error::get_ref);
        let tls = inner.and_then(|i| i.downcast_ref::<rustls::Error>()).or_else(|| c.downcast_ref::<rustls::Error>());
        match tls {
            Some(rustls::Error::InvalidCertificate(_)) => return "the certificate was refused",
            Some(_) => return "TLS",
            None => cause = c.source(),
        }
    }
    if e.is_timeout() { "timed out" } else { "network" }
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

    /// An app that is given to anybody never listens to variables.
    #[test]
    fn only_a_build_for_tests_listens_to_variables() {
        let with = |for_tests: bool, vars: &[(&str, &str)]| {
            test_run(for_tests, |k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| (*v).to_owned()))
        };
        let all = [("CI", "true"), ("GITHUB_ACTIONS", "true"), ("ATLAS_GUARD", "on")];
        assert!(!with(false, &all) && with(true, &all) && with(true, &all[..1]) && with(true, &all[2..]));
        assert!(!with(true, &[]) && !with(true, &[("CI", "true"), ("ATLAS_GUARD", "off")]));
    }

    /// Whatever way a request is built, a guarded run keeps it on this machine, and it's the guard that does: each name is on its list. (A name that merely can't be
    /// found would fail as well, and prove nothing.)
    #[test]
    fn a_test_run_never_leaves_this_machine() {
        only_this_machine();
        let asked = |host: &str| refused_so_far().iter().filter(|h| *h == host).count();
        // through try_send_idle: a name comes to `Names`, an address is stopped before
        for (host, req) in [
            ("one.guard.test", get("https://one.guard.test/rest")),
            ("two.guard.test", post_quick("https://two.guard.test/rest")),
            ("192.0.2.1", get("https://192.0.2.1/")),
        ] {
            let got = crate::rt::block_on(async move { Ok(try_send_idle(req?, Duration::from_secs(5), "test").await) })
                .unwrap();
            assert!(matches!(got, Err(SendError::NotSent(ref f)) if matches!(f.kind, Kind::Offline)), "{got:?}");
            assert!(asked(host) >= 1, "{host}: {:?}", refused_so_far());
        }
        // through the client itself there is only `Names`
        let direct =
            crate::rt::block_on(async { Ok(client()?.get("https://three.guard.test/").send().await.is_err()) })
                .unwrap();
        assert!(direct && asked("three.guard.test") >= 1, "{:?}", refused_so_far());
        assert!(
            real("x.supabase.co")
                && real("example.com")
                && !real("sync.invalid")
                && !real("a.test")
                && !real("192.0.2.1")
        );
        assert!(
            here("127.0.0.1")
                && here("localhost")
                && here("[::1]")
                && !here("localhost.example.com")
                && !here("127.0.0.1.example.com")
        );
    }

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
            let resp = get(&format!("http://{addr}/rpc?key=AIzaSySECRET"))?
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
            let r = get("http://127.0.0.1:9/")?.send().await;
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
            let resp = send_idle(get(&format!("http://{addr}/stream"))?, Duration::from_secs(2), "stream").await?;
            Ok(read_text_idle(resp, Duration::from_millis(120), 1024, "stream").await)
        })
        .unwrap()
        .unwrap_err();
        assert_eq!(f.kind, Kind::TimedOut);
        assert_eq!(f.service, "stream");
    }

    /// A server on 127.0.0.1 that answers every request with `answer` and reports what reached it.
    fn server(answer: String) -> (String, std::sync::mpsc::Receiver<String>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { return };
                let mut b = [0u8; 8192];
                let n = s.read(&mut b).unwrap_or(0);
                let _ = tx.send(String::from_utf8_lossy(&b[..n]).into_owned());
                let _ = s.write_all(answer.as_bytes());
            }
        });
        (format!("127.0.0.1:{port}"), rx)
    }

    #[test]
    fn plain_http_is_refused_before_anything_is_sent_except_to_127_0_0_1() {
        // P3-R1 H1: a custom service at http://localhost or a LAN address got the key in cleartext
        let (addr, seen) = server("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".into());
        let port = addr.rsplit(':').next().unwrap().to_owned();
        for url in [
            format!("http://localhost:{port}/v1"),
            "http://192.168.1.5:1234/v1".into(),
            "http://api.groq.com/openai/v1".into(),
        ] {
            let f = post(&url).unwrap_err();
            assert!(matches!(f.kind, Kind::PermissionDenied(_)), "{url}: {f:?}");
        }
        // the https-only client refuses http itself, whoever builds the request with it
        let p2 = port.clone();
        let r = rt::block_on(async move {
            let req =
                client()?.post(format!("http://localhost:{p2}/v1")).header("x-api-key", "sk-ant-CLEARTEXT-CANARY");
            Ok(send_idle(req, Duration::from_secs(2), "Claude").await.map(|_| ()))
        });
        assert!(matches!(r.unwrap().unwrap_err().kind, Kind::PermissionDenied(_)));
        let r = rt::block_on(async move {
            Ok(client()?.get(format!("http://localhost:{port}/")).send().await.map(|_| ()).is_err())
        });
        assert!(r.unwrap(), "the https-only client sends nothing over http");
        assert!(seen.recv_timeout(Duration::from_millis(300)).is_err(), "nothing reached the server");
        // the one exception still works: the phone talking to itself
        let ok = rt::block_on(async move {
            let req = get(&format!("http://{addr}/"))?;
            Ok(send_idle(req, Duration::from_secs(2), "rig").await?.status().as_u16())
        });
        assert_eq!(ok.unwrap(), 200);
    }

    #[test]
    fn redirects_to_another_host_never_carry_the_key() {
        // P3-R1 H2: a 307/308 from the allowed loopback to another host took x-goog-api-key and the body along
        for code in ["307 Temporary Redirect", "308 Permanent Redirect", "302 Found"] {
            let (other, other_seen) = server("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".into());
            let port = other.rsplit(':').next().unwrap().to_owned();
            let (first, _) = server(format!(
                "HTTP/1.1 {code}\r\nLocation: http://localhost:{port}/elsewhere\r\nContent-Length: 0\r\n\r\n"
            ));
            let r = rt::block_on(async move {
                let req = post(&format!("http://{first}/v1beta/models/x:generateContent"))?
                    .header("x-goog-api-key", "AIzaSyREDIRECT-CANARY")
                    .body("the prompt");
                Ok(send_idle(req, Duration::from_secs(3), "Gemini").await.map(|r| r.status().as_u16()))
            });
            assert!(r.unwrap().is_err(), "{code}: the redirect is refused, not followed");
            assert!(other_seen.recv_timeout(Duration::from_millis(300)).is_err(), "{code}: the other host got nothing");
        }
        // within the same origin a redirect is still followed
        let (addr, _) = server("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".into());
        let same = reqwest::Url::parse(&format!("http://{addr}/a")).unwrap();
        assert!(same_origin(&same, &reqwest::Url::parse(&format!("http://{addr}/b")).unwrap()));
        assert!(!same_origin(&same, &reqwest::Url::parse(&format!("https://{addr}/b")).unwrap()), "a scheme change");
    }

    #[test]
    fn https_never_downgrades_to_http_through_a_redirect() {
        let a = reqwest::Url::parse("https://api.example.com/v1").unwrap();
        let b = reqwest::Url::parse("http://api.example.com/v1").unwrap();
        assert!(!same_origin(&a, &b), "https -> http on the same host is refused by the redirect policy");
        assert!(!same_origin(&a, &reqwest::Url::parse("https://evil.example.com/v1").unwrap()));
        assert!(!same_origin(&a, &reqwest::Url::parse("https://api.example.com:8443/v1").unwrap()));
        assert!(same_origin(&a, &reqwest::Url::parse("https://api.example.com:443/v2").unwrap()));
    }

    #[test]
    fn the_loopback_exception_cant_be_used_for_another_host() {
        // P2-R11: client_for("http://127.0.0.1/") returned the client itself, which then sent .get("http://<any>")
        // in cleartext. Now only a request bound to the checked URL comes back; its URL can't be swapped for another
        // host's, and every send through send_idle checks the URL again.
        let req = get("http://127.0.0.1:9/x").unwrap();
        let (_, built) = req.build_split();
        assert_eq!(built.unwrap().url().as_str(), "http://127.0.0.1:9/x");
        for url in [
            "http://localhost:9/",
            "http://10.0.0.2/",
            "ftp://127.0.0.1/",
            "http://127.0.0.1.evil.com/",
            "http://[::1]/",
        ] {
            assert!(request(reqwest::Method::GET, url).is_err(), "{url}");
        }
        assert!(post("https://api.example.com/v1").is_ok());
    }
}
