//! # Installing and updating Atlas Native
//!
//! **The installer** is Velopack's (ARCHITECTURE §4.5): a per-user install in `%LOCALAPPDATA%\AtlasNative` (no admin
//! prompt), a Start-menu entry "Atlas Native", an entry in Settings → Apps to uninstall it. Its config and CI job are
//! `rust/crates/atlas-win/installer/` and `.github/workflows/atlas-win-int.yml`. On Linux the same build is an
//! AppImage (one file you run).
//!
//! **The updater** follows today's PC app (`desktop/selfhost.js`, `renderer/selfwire.js`), on the same release
//! channel (the GitHub release `desktop`), with its checks made stricter:
//!
//! 1. **Check**: fetch `latest-native-<os>.json` (description and signature in one file); refuse unless the signature is Atlas's release key
//!    ([`super::verify`]); read it with the shared rules (`atlas-rules::updates`, the same code both apps use);
//!    offer it only if it is newer than what's installed.
//! 2. **Download** (when you ask, or when the shell decides to fetch it in the background): stream the package into
//!    the install's own `packages` folder while hashing it; refuse and delete it unless the SHA-256 matches the
//!    signed one exactly (a missing hash is a refusal: today's `if (sha256 && …)` hole is closed).
//! 3. **Install, only after you tap Install**: open the package so no other program can change it, hash it
//!    *again through that same open file*, and only then hand it to Velopack's `Update.exe apply`, which waits for
//!    Atlas to close, swaps the app folder and starts the new version. The file stays locked by Atlas until Atlas
//!    exits; see "What isn't covered" below.
//!
//! Unlike Velopack's own Rust library, nothing is installed at start-up just because a newer package is lying in
//! the `packages` folder, and a package already on disk is re-hashed rather than trusted.
//!
//! **What isn't covered:** after Atlas exits, `Update.exe` opens the package; a program running as you could swap
//! the file in that moment. Such a program could also simply replace `atlas.exe` in your own install folder, which
//! no per-user installer can prevent; the checks here are against anything coming *through the network*.
//!
//! **Installer hooks**: Velopack runs `atlas.exe --veloapp-install <version>` (and `-updated`, `-obsolete`,
//! `-uninstall`) and waits for it to exit. [`run_installer_hook`] does the hook's work and returns at once, before
//! any window exists: register the notification identity after installing or updating; on uninstalling, remove the
//! start-with-Windows entry and that registration. Your settings and data (`%APPDATA%\Atlas Native`) are kept:
//! rolling back means reinstalling, never repairing data (ROADMAP §2 rule 10).
//!
//! Every call here blocks on the network or the disk: run it on a worker thread, never the UI thread.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Duration;

use serde_json::json;

use super::verify::{self, Refusal, Release};
use super::{identity, notify, system};

/// Velopack's hook arguments (its `HOOK_CLI_*` constants).
const HOOKS: [&str; 4] = ["--veloapp-install", "--veloapp-updated", "--veloapp-obsolete", "--veloapp-uninstall"];

/// Runs an installer hook if `args` (the command line without the program) is one, and returns the exit code.
#[must_use]
pub fn run_installer_hook(args: &[String]) -> Option<ExitCode> {
    let hook = args.first()?.to_ascii_lowercase();
    if !HOOKS.contains(&hook.as_str()) {
        return None;
    }
    match hook.as_str() {
        "--veloapp-install" | "--veloapp-updated" => notify::register(),
        "--veloapp-uninstall" => {
            system::forget_start_with_system();
            notify::unregister();
        }
        _ => {}
    }
    Some(ExitCode::SUCCESS)
}

/// This build's version: the release workflow passes the version it packs (`ATLAS_VERSION`), so the app and its
/// package agree; a developer build says the crate's version.
#[must_use]
pub fn app_version() -> &'static str {
    option_env!("ATLAS_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

/// Where updates come from: the release channel, or (only in a test build, set at compile time) a local server.
fn base() -> &'static str {
    option_env!("ATLAS_UPDATE_TEST_BASE").unwrap_or(identity::RELEASE_BASE)
}

/// Downloads must start with this.
fn allowed_prefix() -> &'static str {
    option_env!("ATLAS_UPDATE_TEST_BASE").unwrap_or(identity::RELEASE_PREFIX)
}

// ------------------------------------------------------------------ fetching

/// HTTP GET, as the updater needs it. The shell's real one is [`Web`]; tests use a fake. (Wave 2 can back this with
/// atlas-core's one HTTP client.)
pub trait Fetch: Send + Sync {
    /// Writes the body of `url` into `sink`; fails on a non-2xx answer or a body over `max` bytes. Returns the size.
    fn get_to(&self, url: &str, max: u64, sink: &mut dyn Write) -> Result<u64, String>;
}

fn get_small(fetch: &dyn Fetch, url: &str, max: u64) -> Result<Vec<u8>, String> {
    let mut v = Vec::new();
    fetch.get_to(url, max, &mut v)?;
    Ok(v)
}

/// HTTPS with rustls (the `ring` provider, as atlas-core uses) and the OS's own certificate store; your proxy
/// settings (`HTTPS_PROXY`) are honoured. Plain HTTP only to this machine, only in a test build.
///
/// Two limits keep a dead connection from holding an update check forever (REVIEW.md R10-R3): small files must
/// arrive within 20 seconds, as in today's app; a package may take as long as it needs on a slow line, but a
/// minute without a single byte means the download has stalled.
pub struct Web {
    agent: ureq::Agent,
    small: Duration,
    idle: Duration,
}

/// Files up to this size get the total limit; larger ones (packages) the no-bytes limit.
const SMALL: u64 = 64 * 1024;

impl Default for Web {
    fn default() -> Self {
        let https_only = option_env!("ATLAS_UPDATE_TEST_BASE").is_none();
        Self::with(https_only, Duration::from_secs(20), Duration::from_secs(60))
    }
}

impl Web {
    fn with(https_only: bool, small: Duration, idle: Duration) -> Self {
        let tls = ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(ring_provider()))
            .build();
        let config = ureq::Agent::config_builder()
            .tls_config(tls)
            .https_only(https_only)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .max_redirects(6)
            .user_agent("atlas-native-updater")
            .build();
        Self { agent: ureq::Agent::new_with_config(config), small, idle }
    }
}

/// What the fetching thread reports.
enum Part {
    Bytes(Vec<u8>),
    End(Result<(), String>),
}

/// Fetches `url` and hands its pieces to `tx`; stops when nobody listens any more.
fn fetch_parts(agent: &ureq::Agent, url: &str, max: u64, total: Duration, tx: &SyncSender<Part>) -> Result<(), String> {
    let mut resp = agent.get(url).config().timeout_global(Some(total)).build().call().map_err(|e| {
        if let ureq::Error::StatusCode(code) = e {
            format!("the server said {code}")
        } else {
            format!("no connection ({e})")
        }
    })?;
    let mut body = resp.body_mut().with_config().limit(max).reader();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = body.read(&mut buf).map_err(|e| format!("the download broke off ({e})"))?;
        if n == 0 || tx.send(Part::Bytes(buf[..n].to_vec())).is_err() {
            return Ok(());
        }
    }
}

impl Fetch for Web {
    fn get_to(&self, url: &str, max: u64, sink: &mut dyn Write) -> Result<u64, String> {
        // The fetch runs on its own thread for as long as it lasts, because a blocked read can't be told to give up
        // after a quiet minute; this side can. An abandoned fetch ends by itself (its own limit, or the next send).
        let total = if max <= SMALL { self.small } else { Duration::from_secs(6 * 3600) };
        let (tx, rx) = sync_channel(4);
        let (agent, url) = (self.agent.clone(), url.to_owned());
        std::thread::Builder::new()
            .name("atlas-update-fetch".into())
            .spawn(move || {
                let end = fetch_parts(&agent, &url, max, total, &tx);
                let _ = tx.send(Part::End(end));
            })
            .map_err(|e| format!("couldn't start the download ({e})"))?;
        // connecting and waiting for the answer have their own limits, so the first piece gets those on top
        let mut wait = self.idle + Duration::from_secs(80);
        let mut done = 0;
        loop {
            match rx.recv_timeout(wait) {
                Ok(Part::Bytes(b)) => {
                    sink.write_all(&b).map_err(|e| format!("couldn't save it ({e})"))?;
                    done += b.len() as u64;
                    wait = self.idle;
                }
                Ok(Part::End(r)) => return r.map(|()| done),
                Err(_) => return Err("the download stalled".into()),
            }
        }
    }
}

/// rustls's `ring` provider, as atlas-core's HTTP client builds it (rewrite-p2 `http.rs`): rustls 0.23.48 marks it
/// deprecated for lacking post-quantum key exchange (aws-lc-rs has it), but ARCHITECTURE D4 chose ring (it builds
/// with a plain C compiler everywhere, Android included). Switching is this function and one Cargo feature.
#[allow(deprecated)]
fn ring_provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

// ------------------------------------------------------------------ where Atlas is installed

/// How this copy was installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Installed {
    /// Windows, by the Velopack installer: `<root>\current\atlas.exe`, `<root>\Update.exe`, `<root>\packages`.
    Velopack {
        /// `%LOCALAPPDATA%\AtlasNative`.
        root: PathBuf,
        /// The installed version (from the package's own manifest, `current\sq.version`).
        version: String,
    },
    /// Linux, running from an AppImage file.
    AppImage {
        /// The AppImage file.
        file: PathBuf,
        /// This build's version.
        version: String,
    },
}

impl Installed {
    /// Finds out how this copy was installed. An error (in words) for a copy that wasn't, e.g. a developer build:
    /// it never updates itself.
    pub fn detect() -> Result<Self, String> {
        if cfg!(windows) {
            let exe = std::env::current_exe().map_err(|e| format!("Couldn't find Atlas's own file ({e})"))?;
            Self::velopack_at(exe.parent().ok_or("Atlas's file has no folder")?)
        } else {
            std::env::var_os("APPIMAGE")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute() && p.is_file())
                .map(|file| Self::AppImage { file, version: app_version().to_owned() })
                .ok_or_else(|| NOT_INSTALLED.into())
        }
    }

    /// A Velopack install whose app folder (`current`) is `dir`.
    pub fn velopack_at(dir: &Path) -> Result<Self, String> {
        let root = dir.parent().ok_or(NOT_INSTALLED)?.to_path_buf();
        let manifest = std::fs::read_to_string(dir.join("sq.version")).map_err(|_| NOT_INSTALLED.to_owned())?;
        if xml_tag(&manifest, "id").as_deref() != Some(identity::PACKAGE_ID) || !root.join("Update.exe").is_file() {
            return Err(NOT_INSTALLED.into());
        }
        let version = xml_tag(&manifest, "version").ok_or(NOT_INSTALLED)?;
        Ok(Self::Velopack { root, version })
    }

    /// The installed version.
    #[must_use]
    pub fn version(&self) -> &str {
        match self {
            Self::Velopack { version, .. } | Self::AppImage { version, .. } => version,
        }
    }

    /// Where a downloaded package waits (the installer's `packages` folder; next to the AppImage, same drive).
    fn download_path(&self, release: &Release) -> PathBuf {
        match self {
            Self::Velopack { root, .. } => root.join("packages").join(&release.file_name),
            Self::AppImage { file, .. } => {
                let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                file.with_file_name(format!(".{name}.update"))
            }
        }
    }
}

const NOT_INSTALLED: &str =
    "This copy of Atlas wasn't installed by its installer (a developer build?), so it doesn't update itself";

/// The text inside the first `<tag>…</tag>` (enough for Velopack's small manifest).
fn xml_tag(xml: &str, tag: &str) -> Option<String> {
    let start = xml.find(&format!("<{tag}>"))? + tag.len() + 2;
    let end = start + xml[start..].find(&format!("</{tag}>"))?;
    Some(xml[start..end].trim().to_owned()).filter(|s| !s.is_empty())
}

// ------------------------------------------------------------------ check, download, install

/// What a check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check {
    /// Nothing newer. (installed, newest published)
    UpToDate(String, String),
    /// A newer, signed release.
    Available(Release),
}

/// A package downloaded and verified, waiting for you to say Install.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    /// The release it is.
    pub release: Release,
    /// The package on disk.
    pub file: PathBuf,
}

/// What installing did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Applied {
    /// The installer is waiting for Atlas to close: quit now; it starts the new version.
    QuitNow,
    /// The new version is in place and starts the next time Atlas starts (Linux).
    OnNextStart,
}

/// The updater: how this copy is installed, how to fetch, which key to trust.
pub struct Updater {
    installed: Result<Installed, String>,
    fetch: Box<dyn Fetch>,
    key: Option<Vec<u8>>,
}

impl Default for Updater {
    /// This copy, the network, this build's release key.
    fn default() -> Self {
        Self::new(Installed::detect(), Box::new(Web::default()), verify::release_key())
    }
}

impl Updater {
    /// An updater over a given install, fetcher and key (tests; the shell uses [`Updater::default`]).
    #[must_use]
    pub fn new(installed: Result<Installed, String>, fetch: Box<dyn Fetch>, key: Option<Vec<u8>>) -> Self {
        Self { installed, fetch, key }
    }

    fn installed(&self) -> Result<&Installed, String> {
        self.installed.as_ref().map_err(Clone::clone)
    }

    /// Fetches and checks the release description. Errors are in words for you.
    pub fn check(&self) -> Result<Check, String> {
        let installed = self.installed()?;
        let name = identity::latest_name();
        let words = |e: String| format!("Couldn't check for updates: {e}.");
        let file = get_small(self.fetch.as_ref(), &format!("{}{name}", base()), SMALL).map_err(words)?;
        let key = self.key.as_deref().ok_or_else(|| Refusal::NoKey.to_string())?;
        let (description, signature) = verify::open_envelope(&file).map_err(|r| r.to_string())?;
        verify::check_signature(key, &description, &signature).map_err(|r| r.to_string())?;
        let release = verify::parse_release(&description, allowed_prefix()).map_err(|r| r.to_string())?;
        let newer = atlas_rules::updates::is_newer(
            &json!({ "version": release.version, "versionCode": 0 }),
            &json!({ "version": installed.version(), "versionCode": 0 }),
        );
        Ok(if newer {
            Check::Available(release)
        } else {
            Check::UpToDate(installed.version().to_owned(), release.version)
        })
    }

    /// Downloads the package and checks its SHA-256 while it streams in. `progress(done, total)` is called as bytes
    /// arrive. A package already on disk is hashed again, not trusted.
    pub fn download(&self, release: &Release, progress: &mut dyn FnMut(u64, u64)) -> Result<Ready, String> {
        let installed = self.installed()?;
        if !release.url.starts_with(allowed_prefix()) {
            return Err(Refusal::BadDescription("the download isn't one of Atlas's own releases".into()).to_string());
        }
        let file = installed.download_path(release);
        let dir = file.parent().ok_or("No folder to download into")?;
        std::fs::create_dir_all(dir).map_err(|e| format!("Couldn't make the download folder ({e})"))?;
        if file.is_file() {
            let same = std::fs::File::open(&file)
                .and_then(verify::sha256_of)
                .is_ok_and(|h| verify::check_hash(&h, release).is_ok());
            if same {
                return Ok(Ready { release: release.clone(), file });
            }
            let _ = std::fs::remove_file(&file);
        }
        let partial = file.with_extension("partial");
        if let Err(e) = self.fetch_checked(release, &partial, progress) {
            let _ = std::fs::remove_file(&partial);
            return Err(e);
        }
        std::fs::rename(&partial, &file).map_err(|e| format!("Couldn't save the download ({e})"))?;
        Ok(Ready { release: release.clone(), file })
    }

    /// Streams the package into `partial`, hashing as it goes; Ok only if the size and SHA-256 match exactly.
    fn fetch_checked(
        &self,
        release: &Release,
        partial: &Path,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), String> {
        let out = std::fs::File::create(partial).map_err(|e| format!("Couldn't save the download ({e})"))?;
        let mut sink = HashingWriter {
            out: std::io::BufWriter::new(out),
            hash: verify::Hasher::default(),
            done: 0,
            total: release.size,
            progress,
        };
        let n = self
            .fetch
            .get_to(&release.url, release.size, &mut sink)
            .map_err(|e| format!("The download failed: {e}."))?;
        let HashingWriter { out, hash, .. } = sink;
        let out = out.into_inner().map_err(|e| format!("Couldn't save the download ({})", e.error()))?;
        out.sync_all().map_err(|e| format!("Couldn't save the download ({e})"))?;
        drop(out);
        if n != release.size {
            return Err(Refusal::HashMismatch.to_string());
        }
        verify::check_hash(&hash.hex(), release).map_err(|r| r.to_string())
    }

    /// Installs a downloaded package. Call this only from your own tap on Install. On Windows the answer is
    /// [`Applied::QuitNow`]: quit the app; the installer waits for that, swaps the app and starts the new version.
    pub fn install(&self, ready: &Ready) -> Result<Applied, String> {
        let installed = self.installed()?;
        // the exact bytes that will be installed, hashed through a handle no one else can write through
        let file = imp::open_locked(&ready.file).map_err(|e| format!("The update isn't there any more ({e})"))?;
        let hash = verify::sha256_of(&file).map_err(|e| format!("Couldn't read the update ({e})"))?;
        if let Err(r) = verify::check_hash(&hash, &ready.release) {
            drop(file);
            let _ = std::fs::remove_file(&ready.file);
            return Err(r.to_string());
        }
        match installed {
            Installed::Velopack { root, .. } => {
                imp::apply_velopack(root, &ready.file)?;
                imp::hold_until_exit(file);
                Ok(Applied::QuitNow)
            }
            Installed::AppImage { file: appimage, .. } => {
                drop(file);
                imp::replace_appimage(&ready.file, appimage)?;
                Ok(Applied::OnNextStart)
            }
        }
    }
}

/// Writes to the file and the hash at once, refusing more bytes than the release declared.
struct HashingWriter<'a, W: Write> {
    out: W,
    hash: verify::Hasher,
    done: u64,
    total: u64,
    progress: &'a mut dyn FnMut(u64, u64),
}

impl<W: Write> Write for HashingWriter<'_, W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.out.write(buf)?;
        self.done += n as u64;
        if self.done > self.total {
            return Err(std::io::Error::other("more bytes than the release declared"));
        }
        self.hash.update(&buf[..n]);
        (self.progress)(self.done, self.total);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.out.flush()
    }
}

#[cfg(windows)]
mod imp {
    use std::fs::File;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::sync::Mutex;

    /// FILE_SHARE_READ only: while Atlas holds the package, others may read it (the installer) but not write,
    /// rename or delete it.
    const SHARE_READ: u32 = 0x0000_0001;
    /// No console window for the installer's process.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn open_locked(path: &Path) -> std::io::Result<File> {
        std::fs::OpenOptions::new().read(true).share_mode(SHARE_READ).open(path)
    }

    static HELD: Mutex<Option<File>> = Mutex::new(None);

    /// Keeps the package locked until Atlas exits (the installer waits for that before it reads it).
    pub fn hold_until_exit(file: File) {
        if let Ok(mut held) = HELD.lock() {
            *held = Some(file);
        }
    }

    /// `Update.exe apply`: wait for this process to exit, apply the package, start the new version.
    pub fn apply_velopack(root: &Path, package: &Path) -> Result<(), String> {
        let packages = package.parent().ok_or("The update has no folder")?;
        std::process::Command::new(root.join("Update.exe"))
            .arg("apply")
            .arg("--package")
            .arg(package)
            .arg("--waitPid")
            .arg(std::process::id().to_string())
            .arg("--root")
            .arg(root)
            .arg("--packageDir")
            .arg(packages)
            .current_dir(root)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(drop)
            .map_err(|e| format!("The installer didn't start ({e})"))
    }

    pub fn replace_appimage(_new: &Path, _appimage: &Path) -> Result<(), String> {
        Err("Not on Windows".into())
    }
}

#[cfg(not(windows))]
mod imp {
    use std::fs::File;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    /// Linux has no share modes; the file sits in a folder only you can write (your AppImage's), and is renamed
    /// into place right after it is hashed.
    pub fn open_locked(path: &Path) -> std::io::Result<File> {
        File::open(path)
    }

    pub fn hold_until_exit(file: File) {
        drop(file);
    }

    pub fn apply_velopack(_root: &Path, _package: &Path) -> Result<(), String> {
        Err("Not on Linux".into())
    }

    /// The new AppImage replaces the old one in one step (a rename on the same drive): a crash leaves one or the
    /// other, never half of each. The running copy keeps its own (now unlinked) file until it exits.
    pub fn replace_appimage(new: &Path, appimage: &Path) -> Result<(), String> {
        std::fs::set_permissions(new, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Couldn't make the update runnable ({e})"))?;
        std::fs::rename(new, appimage).map_err(|e| format!("Couldn't put the update in place ({e})"))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use ring::rand::SystemRandom;
    use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};

    use super::*;

    /// A fake network: url → body, and a count of fetches.
    struct Fake(HashMap<String, Vec<u8>>, Mutex<u32>);
    impl Fetch for Fake {
        fn get_to(&self, url: &str, max: u64, sink: &mut dyn Write) -> Result<u64, String> {
            *self.1.lock().unwrap() += 1;
            let body = self.0.get(url).ok_or("the server said 404")?;
            if body.len() as u64 > max {
                // what ureq's limit does: stop at the limit with an error
                let _ = sink.write_all(&body[..usize::try_from(max).unwrap()]);
                return Err("too big".into());
            }
            sink.write_all(body).map_err(|e| e.to_string())?;
            Ok(body.len() as u64)
        }
    }

    struct Signer(EcdsaKeyPair, SystemRandom);
    impl Signer {
        fn new() -> Self {
            let rng = SystemRandom::new();
            let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
            Self(EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng).unwrap(), rng)
        }
        fn spki(&self) -> Vec<u8> {
            let mut v = vec![
                0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86,
                0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
            ];
            v.extend_from_slice(self.0.public_key().as_ref());
            v
        }
        fn sign(&self, d: &[u8]) -> Vec<u8> {
            let mut m = verify::DOMAIN.to_vec();
            m.extend_from_slice(d);
            self.0.sign(&self.1, &m).unwrap().as_ref().to_vec()
        }
    }

    fn b64(bytes: &[u8]) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in bytes.chunks(3) {
            let n = c.iter().enumerate().fold(0u32, |a, (i, &b)| a | (u32::from(b) << (16 - 8 * i)));
            s.extend((0..=c.len()).map(|i| char::from(A[((n >> (18 - 6 * i)) & 63) as usize])));
        }
        s
    }

    /// A server on this machine that sends `parts` with a pause before each, then stays silent.
    fn slow_server(length: usize, parts: usize, pause: Duration) -> String {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/x", server.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut c, _) = server.accept().unwrap();
            let _ = c.read(&mut [0u8; 4096]);
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n");
            for _ in 0..parts {
                std::thread::sleep(pause);
                let _ = c.write_all(b"0123456789");
            }
            std::thread::sleep(Duration::from_secs(30));
        });
        url
    }

    #[test]
    fn a_stalled_server_is_given_up_on_but_a_slow_one_is_not() {
        let web = Web::with(false, Duration::from_secs(1), Duration::from_millis(1500));
        let started = std::time::Instant::now();
        // a small file: a total limit
        assert!(web.get_to(&slow_server(1000, 1, Duration::ZERO), SMALL, &mut Vec::new()).is_err());
        // a package that stops coming: the no-bytes limit
        let e = web.get_to(&slow_server(1000, 1, Duration::ZERO), SMALL + 1, &mut Vec::new()).unwrap_err();
        assert!(e.contains("stalled"), "{e}");
        assert!(started.elapsed() < Duration::from_secs(15));
        // a slow package: longer in all than the limit, never quiet for that long
        let mut got = Vec::new();
        let n = web.get_to(&slow_server(60, 6, Duration::from_millis(500)), SMALL + 1, &mut got);
        assert_eq!((n, got.len()), (Ok(60), 60));
    }

    fn sha(b: &[u8]) -> String {
        verify::sha256_of(b).unwrap()
    }

    /// A temporary install: an AppImage file in its own folder (the Linux shape; the download logic is shared).
    fn temp_install(name: &str) -> (PathBuf, Installed) {
        let dir = std::env::temp_dir().join(format!("atlas-update-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("AtlasNative.AppImage");
        std::fs::write(&file, b"old").unwrap();
        (dir, Installed::AppImage { file, version: "0.13.0".into() })
    }

    fn published(signer: &Signer, version: &str, package: &[u8], declared_sha: &str) -> HashMap<String, Vec<u8>> {
        let url = format!("{}AtlasNative-{version}.AppImage", base());
        let d = format!(
            r#"{{"os":"{}","channel":"desktop","version":"{version}","url":"{url}","sha256":"{declared_sha}","size":{},"notes":["New"]}}"#,
            identity::OS,
            package.len()
        );
        let mut m = HashMap::new();
        let sig = b64(&signer.sign(d.as_bytes()));
        let file = json!({ "description": d, "sig": sig }).to_string();
        m.insert(format!("{}{}", base(), identity::latest_name()), file.into_bytes());
        m.insert(url, package.to_vec());
        m
    }

    #[test]
    fn a_signed_newer_release_downloads_verifies_and_installs() {
        let s = Signer::new();
        let pkg = b"new appimage bytes".to_vec();
        let (dir, inst) = temp_install("ok");
        let u = Updater::new(
            Ok(inst.clone()),
            Box::new(Fake(published(&s, "0.14.0", &pkg, &sha(&pkg)), Mutex::new(0))),
            Some(s.spki()),
        );
        let Check::Available(r) = u.check().unwrap() else { panic!("not offered") };
        let mut seen = 0;
        let ready = u.download(&r, &mut |d, t| {
            assert!(d <= t);
            seen = d;
        });
        let ready = ready.unwrap();
        assert_eq!(seen, pkg.len() as u64);
        assert_eq!(std::fs::read(&ready.file).unwrap(), pkg);
        // an AppImage replaces itself; the Windows installer has its own end-to-end job
        #[cfg(not(windows))]
        {
            assert_eq!(u.install(&ready).unwrap(), Applied::OnNextStart);
            let Installed::AppImage { file, .. } = inst else { unreachable!() };
            assert_eq!(std::fs::read(&file).unwrap(), pkg);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_same_or_an_older_version_is_not_offered() {
        let s = Signer::new();
        for v in ["0.13.0", "0.12.9"] {
            let (dir, inst) = temp_install(&format!("same{v}"));
            let u = Updater::new(
                Ok(inst),
                Box::new(Fake(published(&s, v, b"x", &sha(b"x")), Mutex::new(0))),
                Some(s.spki()),
            );
            assert!(matches!(u.check().unwrap(), Check::UpToDate(..)), "{v} offered");
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn a_tampered_package_is_thrown_away() {
        let s = Signer::new();
        let pkg = b"genuine".to_vec();
        let (dir, inst) = temp_install("tamper");
        let mut net = published(&s, "0.14.0", &pkg, &sha(&pkg));
        let url = format!("{}AtlasNative-0.14.0.AppImage", base());
        net.insert(url, b"evil!!!".to_vec()); // same length, other bytes
        let u = Updater::new(Ok(inst.clone()), Box::new(Fake(net, Mutex::new(0))), Some(s.spki()));
        let Check::Available(r) = u.check().unwrap() else { panic!() };
        let e = u.download(&r, &mut |_, _| {}).unwrap_err();
        assert!(e.contains("did not match"), "{e}");
        let partial = inst.download_path(&r).with_extension("partial");
        assert!(!partial.exists() && !inst.download_path(&r).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_package_changed_after_download_is_not_installed() {
        let s = Signer::new();
        let pkg = b"genuine".to_vec();
        let (dir, inst) = temp_install("swap");
        let u = Updater::new(
            Ok(inst.clone()),
            Box::new(Fake(published(&s, "0.14.0", &pkg, &sha(&pkg)), Mutex::new(0))),
            Some(s.spki()),
        );
        let Check::Available(r) = u.check().unwrap() else { panic!() };
        let ready = u.download(&r, &mut |_, _| {}).unwrap();
        std::fs::write(&ready.file, b"swapped").unwrap();
        assert!(u.install(&ready).unwrap_err().contains("did not match"));
        let Installed::AppImage { file, .. } = inst else { unreachable!() };
        assert_eq!(std::fs::read(&file).unwrap(), b"old");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn unsigned_wrongly_signed_or_hashless_releases_are_refused() {
        let s = Signer::new();
        let other = Signer::new();
        let (dir, inst) = temp_install("refuse");
        // signed by someone else
        let net = published(&other, "0.14.0", b"x", &sha(b"x"));
        let u = Updater::new(Ok(inst.clone()), Box::new(Fake(net, Mutex::new(0))), Some(s.spki()));
        assert!(u.check().unwrap_err().contains("isn't signed with Atlas's own key"));
        // no hash, signed properly
        let net = published(&s, "0.14.0", b"x", "");
        let u = Updater::new(Ok(inst.clone()), Box::new(Fake(net, Mutex::new(0))), Some(s.spki()));
        assert!(u.check().unwrap_err().contains("no valid SHA-256"));
        // no signature
        let mut net = published(&s, "0.14.0", b"x", &sha(b"x"));
        let name = format!("{}{}", base(), identity::latest_name());
        net.insert(name, br#"{"description":"{}"}"#.to_vec());
        let u = Updater::new(Ok(inst.clone()), Box::new(Fake(net, Mutex::new(0))), Some(s.spki()));
        assert!(u.check().unwrap_err().contains("isn't signed"));
        // a build without the release key
        let net = published(&s, "0.14.0", b"x", &sha(b"x"));
        let u = Updater::new(Ok(inst), Box::new(Fake(net, Mutex::new(0))), None);
        assert!(u.check().unwrap_err().contains("release key"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_package_bigger_than_declared_is_cut_off() {
        let s = Signer::new();
        let (dir, inst) = temp_install("big");
        let mut net = published(&s, "0.14.0", b"small", &sha(b"small"));
        net.insert(format!("{}AtlasNative-0.14.0.AppImage", base()), b"small but then much more".to_vec());
        let u = Updater::new(Ok(inst.clone()), Box::new(Fake(net, Mutex::new(0))), Some(s.spki()));
        let Check::Available(r) = u.check().unwrap() else { panic!() };
        assert!(u.download(&r, &mut |_, _| {}).is_err());
        assert!(!inst.download_path(&r).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_copy_that_was_not_installed_never_updates() {
        let u = Updater::new(Err(NOT_INSTALLED.into()), Box::new(Fake(HashMap::new(), Mutex::new(0))), None);
        assert!(u.check().unwrap_err().contains("wasn't installed"));
    }

    #[test]
    fn velopack_installs_are_recognised_by_their_manifest() {
        let root = std::env::temp_dir().join(format!("atlas-velopack-test-{}", std::process::id()));
        let current = root.join("current");
        std::fs::create_dir_all(&current).unwrap();
        assert!(Installed::velopack_at(&current).is_err());
        std::fs::write(root.join("Update.exe"), b"").unwrap();
        std::fs::write(
            current.join("sq.version"),
            "<package><metadata><id>Other</id><version>1.0.0</version></metadata></package>",
        )
        .unwrap();
        assert!(Installed::velopack_at(&current).is_err(), "another app's install");
        std::fs::write(
            current.join("sq.version"),
            "<package><metadata><id>AtlasNative</id><version>0.13.0</version></metadata></package>",
        )
        .unwrap();
        assert_eq!(
            Installed::velopack_at(&current).unwrap(),
            Installed::Velopack { root: root.clone(), version: "0.13.0".into() }
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// End to end on a really installed copy (the installer CI job sets it up): `ATLAS_E2E_ROOT` is the install
    /// (`%LOCALAPPDATA%\AtlasNative`), the feed is the test build's local server, the key the run's own.
    /// `ATLAS_E2E_EXPECT`: `update` (check, download, verify, hand to the installer) or `refuse` (the feed was
    /// tampered with: nothing may be downloaded or installed).
    #[test]
    #[ignore = "end to end on an installed copy; the installer CI job runs it"]
    fn e2e_installed_copy() {
        let root = PathBuf::from(std::env::var("ATLAS_E2E_ROOT").unwrap());
        let installed = Installed::velopack_at(&root.join("current")).unwrap();
        println!("installed: {installed:?}");
        let u = Updater::new(Ok(installed), Box::new(Web::default()), verify::release_key());
        if std::env::var("ATLAS_E2E_EXPECT").as_deref() == Ok("refuse") {
            let refused = u.check().and_then(|c| match c {
                Check::Available(r) => u.download(&r, &mut |_, _| {}).map(|_| ()),
                Check::UpToDate(..) => Err("not offered".into()),
            });
            println!("refused: {refused:?}");
            assert!(refused.is_err(), "a tampered release went through");
        } else {
            let Check::Available(r) = u.check().unwrap() else { panic!("no update offered") };
            println!("offered: {r:?}");
            let ready = u.download(&r, &mut |_, _| {}).unwrap();
            assert_eq!(u.install(&ready).unwrap(), Applied::QuitNow);
            // the installer now waits for this process to exit, then applies the package
        }
    }

    #[test]
    fn only_velopack_hooks_are_hooks() {
        // (the hooks' own work touches the registry on Windows; here only which arguments count)
        assert!(run_installer_hook(&["--hidden".into()]).is_none());
        assert!(run_installer_hook(&[]).is_none());
        assert!(run_installer_hook(&["--veloapp-obsolete".into(), "1.0.0".into()]).is_some());
    }
}
