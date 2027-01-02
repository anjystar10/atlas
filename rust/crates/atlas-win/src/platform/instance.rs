//! # One Atlas at a time: a second start brings the first one forward
//!
//! As in the Electron app (`app.requestSingleInstanceLock` + `second-instance` → show the window): the first copy
//! of Atlas Native that starts in your session owns a small local channel; a later start finds it, says "show" down
//! it (unless it was started `--hidden`, e.g. by start-with-Windows while Atlas was already running) and exits
//! before making any window.
//!
//! - **Windows**: a named pipe, `\\.\pipe\com.anjy.atlas.native-<user>-<session>`. Creating it with
//!   `FILE_FLAG_FIRST_PIPE_INSTANCE` is the lock (the OS refuses a second creator atomically), so there is no
//!   separate mutex to keep in step. Local clients only (`PIPE_REJECT_REMOTE_CLIENTS`); the default security lets
//!   other users only read, and this pipe only receives, so they can't send it anything.
//! - **Linux**: a Unix socket in `$XDG_RUNTIME_DIR` (private to you, removed at log-out). A socket left by a crash
//!   is noticed (nobody answers) and replaced.
//!
//! Two things keep another program from getting in the way: before believing "Atlas is already running", a second
//! start checks that the program at the other end of the Windows pipe really is Atlas (else it runs anyway and says
//! so), and a client that connects and says nothing is dropped after two seconds, so it can't hold the channel.
//!
//! The listener is a thread asleep in the kernel (`ConnectNamedPipe` / `accept`) until someone connects: no
//! polling, nothing while idle.
//!
//! **What may come down the channel:** exactly one word, `show`, and anything else is dropped. Any local program
//! can connect, so the channel must never carry anything that approves, sends or changes something (REVIEW.md R10:
//! "no outside path to an approval"); it can only ask for the window, which you then see.

use std::io::Write;

/// What a later start asked the running copy to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Bring the window forward (a second launch from the Start menu, a shortcut, the installer's "run").
    Show,
}

/// Who we are, after [`claim`].
pub enum Claim {
    /// The first copy: keep the guard for as long as the app runs.
    First(Guard),
    /// Another copy is running; it was told (or, for `--hidden`, deliberately not told). Exit now.
    AlreadyRunning,
    /// Another copy is running but doesn't answer (it hangs, or runs as administrator). Exit, and tell the person who
    /// started this one: two Atlases at once could do the same thing twice (REVIEW.md R10-R12).
    NoAnswer,
    /// The channel couldn't be set up (unusual: no runtime folder, a permission problem). Run anyway; a second
    /// start then just opens a second window instead of reaching this one.
    Unchecked(String),
}

/// Keeps the channel open; the listener thread stops serving when the process ends.
pub struct Guard {
    _inner: imp::Listener,
}

/// The longest message accepted: anything past this is not a request we know.
const MAX: usize = 16;

/// Parses what a later start sent. Only the exact word counts.
fn parse(bytes: &[u8]) -> Option<Request> {
    (bytes.strip_suffix(b"\n").unwrap_or(bytes) == b"show").then_some(Request::Show)
}

/// Becomes the one running copy, or tells the running one. `show`: whether this start should bring the window
/// forward (false for `--hidden`). `on_request` runs on the listener thread for every valid request; hand it to the
/// UI thread (`slint::invoke_from_event_loop`).
pub fn claim(show: bool, on_request: impl Fn(Request) + Send + 'static) -> Claim {
    match imp::listen() {
        Ok(Some(listener)) => {
            let spawned = listener.serve(move |said| {
                if said.len() <= MAX
                    && let Some(r) = parse(said)
                {
                    on_request(r);
                }
            });
            spawned.map_or_else(Claim::Unchecked, |l| Claim::First(Guard { _inner: l }))
        }
        // connecting also checks who is there; for `--hidden` nothing is said
        Ok(None) => match imp::connect() {
            Ok(mut c) => {
                if show {
                    // best effort: if the other copy is just closing, there's nothing to bring forward anyway
                    let _ = c.write_all(b"show\n");
                }
                Claim::AlreadyRunning
            }
            Err(_) if imp::another_copy_runs() => Claim::NoAnswer,
            Err(e) => Claim::Unchecked(e),
        },
        Err(e) => Claim::Unchecked(e),
    }
}

#[cfg(windows)]
#[allow(unsafe_code)] // Win32 calls (CreateNamedPipeW, ConnectNamedPipe): each `unsafe` block is one call with owned arguments
mod imp {
    use std::fs::File;
    use std::io::Read;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::time::Duration;

    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT, PeekNamedPipe,
    };
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
    use windows::core::HSTRING;

    /// `\\.\pipe\com.anjy.atlas.native-<user>-<session>`: pipe names are machine-wide, so the user and the
    /// Windows session (fast user switching, Remote Desktop) are part of it.
    fn name() -> String {
        let user: String = std::env::var("USERNAME")
            .unwrap_or_default()
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        let mut session = 0u32;
        // SAFETY: plain out-parameter call for this process's own id
        let _ = unsafe { ProcessIdToSessionId(std::process::id(), &raw mut session) };
        format!(r"\\.\pipe\{}-{user}-{session}", super::super::identity::INSTANCE_NAME)
    }

    pub use super::super::process::another_copy_runs;

    pub struct Listener {
        pipe: OwnedHandle,
    }

    /// `Ok(None)`: another copy owns the pipe.
    pub fn listen() -> Result<Option<Listener>, String> {
        let name = HSTRING::from(name());
        // SAFETY: CreateNamedPipeW with a valid name and no security attributes (the default DACL)
        let h = unsafe {
            CreateNamedPipeW(
                &name,
                PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                0,
                64,
                0,
                None,
            )
        };
        if h == INVALID_HANDLE_VALUE || h.is_invalid() {
            let e = windows::core::Error::from_thread();
            // the pipe exists: another copy is running (ACCESS_DENIED is what FIRST_PIPE_INSTANCE reports)
            if e.code() == ERROR_ACCESS_DENIED.to_hresult() || e.code() == ERROR_PIPE_BUSY.to_hresult() {
                return Ok(None);
            }
            return Err(format!("Windows refused the single-instance pipe ({e})"));
        }
        // SAFETY: `h` is a valid handle we own from here on
        Ok(Some(Listener { pipe: unsafe { OwnedHandle::from_raw_handle(h.0) } }))
    }

    impl Listener {
        /// Serves one client at a time on a thread asleep in ConnectNamedPipe.
        pub fn serve(self, handle: impl Fn(&[u8]) + Send + 'static) -> Result<Self, String> {
            let raw = self.pipe.try_clone().map_err(|e| format!("Couldn't share the pipe ({e})"))?;
            std::thread::Builder::new()
                .name("atlas-instance".into())
                .spawn(move || {
                    let mut file = File::from(raw);
                    loop {
                        let h = HANDLE(file.as_raw_handle());
                        // SAFETY: `h` is our pipe handle, alive as long as `file`; blocking call, no OVERLAPPED
                        let ok = match unsafe { ConnectNamedPipe(h, None) } {
                            Ok(()) => true,
                            // it connected just before we asked, or has even written and left already
                            Err(e) => [ERROR_PIPE_CONNECTED, ERROR_NO_DATA].iter().any(|x| e.code() == x.to_hresult()),
                        };
                        if ok {
                            handle(&receive(&mut file, h));
                        }
                        // SAFETY: as above; ends this client's connection so the next start can connect
                        if unsafe { DisconnectNamedPipe(h) }.is_err() && !ok {
                            return; // the pipe is broken: stop rather than spin
                        }
                    }
                })
                .map_err(|e| format!("Couldn't start listening ({e})"))?;
            Ok(self)
        }
    }

    /// What the connected client sends, waiting at most two seconds for it. (A plain read can't time out, so this
    /// looks whether something has arrived; only while a client is connected, never while idle.)
    fn receive(file: &mut File, h: HANDLE) -> Vec<u8> {
        for _ in 0..100 {
            let mut waiting = 0u32;
            // SAFETY: our own pipe handle and an out-parameter that outlives the call
            if unsafe { PeekNamedPipe(h, None, 0, None, Some(&raw mut waiting), None) }.is_err() {
                break; // the client left without a word
            }
            if waiting > 0 {
                let mut buf = [0u8; super::MAX + 1];
                let n = file.read(&mut buf).unwrap_or(0);
                return buf[..n].to_vec();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Vec::new()
    }

    /// Reaches the running copy, making sure it is Atlas: a pipe of this name made by some other program must not
    /// stop Atlas from starting. Also lets it take the foreground, which Windows allows only the program you just
    /// started (this one) to pass on; without that its window would only flash in the taskbar.
    pub fn connect() -> Result<File, String> {
        let mut tries = 0;
        let file = loop {
            match std::fs::OpenOptions::new().write(true).open(name()) {
                Ok(f) => break f,
                // it is serving another client; that takes two seconds at most
                Err(e) if e.raw_os_error() == i32::try_from(ERROR_PIPE_BUSY.0).ok() && tries < 60 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(format!("Atlas seems to be running but doesn't answer ({e})")),
            }
        };
        let mut pid = 0u32;
        // SAFETY: a live pipe handle and an out-parameter that outlives the call
        unsafe { GetNamedPipeServerProcessId(HANDLE(file.as_raw_handle()), &raw mut pid) }
            .map_err(|e| format!("Couldn't tell who answers on Atlas's channel ({e})"))?;
        let there = super::super::process::program_of(pid);
        if there.is_empty() || !there.eq_ignore_ascii_case(&super::super::process::program_of(std::process::id())) {
            return Err(format!("Another program ({there}) holds Atlas's single-instance channel"));
        }
        // SAFETY: plain call; failing only means the other window flashes instead of coming forward
        let _ = unsafe { AllowSetForegroundWindow(pid) };
        Ok(file)
    }
}

#[cfg(unix)]
mod imp {
    use std::io::Read;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;

    /// `$XDG_RUNTIME_DIR/com.anjy.atlas.native.sock` (the runtime folder is yours alone, mode 0700).
    fn path() -> Result<PathBuf, String> {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_dir())
            .ok_or("No private runtime folder (XDG_RUNTIME_DIR) to keep the single-instance socket in")?;
        Ok(dir.join(format!("{}.sock", super::super::identity::INSTANCE_NAME)))
    }

    /// A socket that something listens on is Atlas's: the folder is yours alone, and a dead one refuses.
    pub fn another_copy_runs() -> bool {
        path().is_ok_and(|p| !abandoned(&p))
    }

    /// Left by a crash: nobody listens. A copy that is only too busy to answer gives other errors.
    fn abandoned(path: &std::path::Path) -> bool {
        use std::io::ErrorKind::{ConnectionRefused, NotFound};
        UnixStream::connect(path).is_err_and(|e| matches!(e.kind(), ConnectionRefused | NotFound))
    }

    pub struct Listener {
        listener: UnixListener,
        path: PathBuf,
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    pub fn listen() -> Result<Option<Listener>, String> {
        let path = path()?;
        match UnixListener::bind(&path) {
            Ok(listener) => Ok(Some(Listener { listener, path })),
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                if !abandoned(&path) {
                    return Ok(None); // Atlas is running
                }
                // nobody answers: a socket left by a crash. Replace it once.
                let _ = std::fs::remove_file(&path);
                match UnixListener::bind(&path) {
                    Ok(listener) => Ok(Some(Listener { listener, path })),
                    Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => Ok(None), // another copy won the race
                    Err(e) => Err(format!("Couldn't open the single-instance socket ({e})")),
                }
            }
            Err(e) => Err(format!("Couldn't open the single-instance socket ({e})")),
        }
    }

    impl Listener {
        /// Serves one client at a time on a thread asleep in `accept`.
        pub fn serve(self, handle: impl Fn(&[u8]) + Send + 'static) -> Result<Self, String> {
            let listener = self.listener.try_clone().map_err(|e| format!("Couldn't share the socket ({e})"))?;
            std::thread::Builder::new()
                .name("atlas-instance".into())
                .spawn(move || {
                    for conn in listener.incoming() {
                        match conn {
                            Ok(conn) => {
                                // a client that connects and says nothing can't hold the channel for long
                                let _ = conn.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                                let mut said = Vec::new();
                                // one byte more than any request: longer is junk, and reading stops there
                                if conn.take(super::MAX as u64 + 1).read_to_end(&mut said).is_ok() {
                                    handle(&said);
                                }
                            }
                            // out of file descriptors or similar: wait a moment instead of spinning on the error
                            Err(_) => std::thread::sleep(std::time::Duration::from_secs(1)),
                        }
                    }
                })
                .map_err(|e| format!("Couldn't start listening ({e})"))?;
            Ok(self)
        }
    }

    pub fn connect() -> Result<UnixStream, String> {
        UnixStream::connect(path()?).map_err(|e| format!("Atlas seems to be running but doesn't answer ({e})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_exact_word_is_a_request() {
        assert_eq!(parse(b"show"), Some(Request::Show));
        assert_eq!(parse(b"show\n"), Some(Request::Show));
        for junk in [&b""[..], b"SHOW", b"show\n\n", b"approve", b"show approve", b"show\0", b" show"] {
            assert_eq!(parse(junk), None, "{junk:?}");
        }
    }

    /// Needs a user session: `$XDG_RUNTIME_DIR` on Linux, a desktop session on Windows (CI runs it).
    #[test]
    #[ignore = "needs a user session; CI runs it"]
    fn a_second_start_reaches_the_first_and_nothing_else_does() {
        use std::time::Duration;
        let (tx, rx) = std::sync::mpsc::channel();
        let first = claim(true, move |r| {
            let _ = tx.send(r);
        });
        assert!(matches!(first, Claim::First(_)), "the first claim didn't get the channel");
        assert!(matches!(claim(true, |_| {}), Claim::AlreadyRunning));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(Request::Show));
        // started --hidden while running (start with the system): nothing is sent
        assert!(matches!(claim(false, |_| {}), Claim::AlreadyRunning));
        assert!(rx.recv_timeout(Duration::from_secs(1)).is_err());
        // anything but the one word is dropped
        for junk in [&b"approve everything\n"[..], b"show show", &[b's'; 64]] {
            let mut c = imp::connect().unwrap();
            let _ = c.write_all(junk);
            drop(c);
            assert!(rx.recv_timeout(Duration::from_secs(1)).is_err(), "{junk:?} got through");
        }
        // a client that connects and stays silent is dropped, and the channel is free again
        let silent = imp::connect().unwrap();
        std::thread::sleep(Duration::from_secs(3));
        // and the channel still works after junk
        let mut c = imp::connect().unwrap();
        c.write_all(b"show").unwrap();
        drop(c);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(Request::Show));
        drop(silent);
        drop(first);
    }
}
