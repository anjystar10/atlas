//! # The one async runtime (ARCHITECTURE §2.1)
//!
//! Atlas's work is mostly waiting: for a model's reply, a sync round trip, an exchange. tokio runs all of it as
//! futures on a few threads. There is exactly **one runtime per process**, made the first time anything needs it:
//!
//! | | Workers | Blocking pool | Why |
//! |---|---|---|---|
//! | Phone | 2 | ≤ 8 threads, 10 s keep-alive | I/O-bound work; one CPU-heavy step (encrypting a large attachment) can't freeze every stream |
//! | PC | 4 | ≤ 8 threads, 10 s keep-alive | more cores, more concurrent agents |
//!
//! Idle costs nothing: tokio parks its workers in `epoll_wait` (IOCP on Windows) and has no tick of its own. That
//! stays true only if nothing polls, so **no polling loops anywhere**: every task waits on I/O, a channel, or a timer
//! for a real deadline. On Android the core never holds a wakelock or schedules its own background wake-ups; Kotlin
//! decides *when* Atlas may run (JobScheduler, AlarmManager, foreground services) and calls in.
//!
//! How the FFI layer uses it: a UniFFI `async fn` is polled by Kotlin's coroutines, not by tokio, but reqwest and
//! tokio's timers need tokio's reactor. [`run`] bridges the two: it spawns the work on this runtime and hands back a
//! future that any executor can await. A panic inside becomes a [`Failure`] with a bug id, never a crash.

use std::future::Future;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use tokio::runtime::{Builder, Runtime};

use crate::Failure;

/// How the runtime is shaped. Use [`RuntimeConfig::PHONE`] or [`RuntimeConfig::PC`].
#[derive(Clone, Copy, Debug)]
pub struct RuntimeConfig {
    /// Threads running futures.
    pub workers: usize,
    /// The most threads `spawn_blocking` may use at once (file I/O, SQLite, CPU-heavy steps).
    pub max_blocking: usize,
    /// How long an idle blocking thread waits for more work before it exits.
    pub keep_alive: Duration,
}

impl RuntimeConfig {
    /// The phone: two workers.
    pub const PHONE: RuntimeConfig = RuntimeConfig { workers: 2, max_blocking: 8, keep_alive: Duration::from_secs(10) };
    /// The PC: four workers.
    pub const PC: RuntimeConfig = RuntimeConfig { workers: 4, max_blocking: 8, keep_alive: Duration::from_secs(10) };

    /// The default for the platform this was built for.
    pub const fn for_this_platform() -> RuntimeConfig {
        if cfg!(target_os = "android") { RuntimeConfig::PHONE } else { RuntimeConfig::PC }
    }
}

static RT: OnceLock<Runtime> = OnceLock::new();
static BUILDING: Mutex<()> = Mutex::new(());

/// Makes the process's runtime with `config`, if it doesn't exist yet, and returns it. The first call decides; a later
/// call with another config gets the existing runtime (there is only ever one).
pub fn init(config: RuntimeConfig) -> Result<&'static Runtime, Failure> {
    if let Some(rt) = RT.get() {
        return Ok(rt);
    }
    // one builder at a time, so two first calls racing can't make two runtimes (and drop one inside an async context)
    let _guard = BUILDING.lock().map_err(|_| Failure::bug("runtime init lock poisoned"))?;
    if let Some(rt) = RT.get() {
        return Ok(rt);
    }
    let rt = Builder::new_multi_thread()
        .worker_threads(config.workers)
        .max_blocking_threads(config.max_blocking)
        .thread_keep_alive(config.keep_alive)
        .thread_name("atlas-core")
        .enable_io()
        .enable_time()
        .build()
        .map_err(|e| Failure::bug(&format!("couldn't start the runtime: {e}")))?;
    let _ = RT.set(rt);
    RT.get().ok_or_else(|| Failure::bug("runtime missing after init"))
}

/// The process's runtime, made with the platform's default config on first use.
pub fn runtime() -> Result<&'static Runtime, Failure> {
    init(RuntimeConfig::for_this_platform())
}

/// Runs `work` on the runtime and waits for it from any executor (Kotlin's coroutines through UniFFI, a test, `main`).
/// A panic inside becomes [`Failure::bug`]; nothing unwinds into the caller.
pub async fn run<F, T>(work: F) -> Result<T, Failure>
where
    F: Future<Output = Result<T, Failure>> + Send + 'static,
    T: Send + 'static,
{
    let handle = runtime()?.spawn(work);
    match handle.await {
        Ok(out) => out,
        Err(e) if e.is_panic() => Err(Failure::bug("a core task panicked")),
        Err(_) => Err(Failure::bug("a core task was cancelled")),
    }
}

/// Runs a blocking or CPU-heavy step (SQLite, a large file, encryption of a big attachment) on the blocking pool, so
/// the async workers stay free for streams. A panic inside becomes [`Failure::bug`].
pub async fn blocking<F, T>(work: F) -> Result<T, Failure>
where
    F: FnOnce() -> Result<T, Failure> + Send + 'static,
    T: Send + 'static,
{
    let handle = runtime()?.spawn_blocking(work);
    match handle.await {
        Ok(out) => out,
        Err(e) if e.is_panic() => Err(Failure::bug("a blocking core step panicked")),
        Err(_) => Err(Failure::bug("a blocking core step was cancelled")),
    }
}

/// Runs `work` to completion on the runtime from plain (non-async) code: synchronous FFI calls, tests, `main`.
/// Never call it from inside the runtime (tokio refuses to block a worker; that is a bug and is reported as one).
pub fn block_on<F, T>(work: F) -> Result<T, Failure>
where
    F: Future<Output = Result<T, Failure>> + Send + 'static,
    T: Send + 'static,
{
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err(Failure::bug("block_on called from inside the runtime"));
    }
    runtime()?.block_on(run(work))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;

    #[test]
    fn one_runtime_and_panics_become_bugs() {
        assert!(
            std::ptr::eq(runtime().unwrap(), init(RuntimeConfig::PHONE).unwrap()),
            "there is only ever one runtime"
        );
        assert_eq!(block_on(async { Ok(41 + 1) }).unwrap(), 42);
        let f = block_on(async {
            let v: Vec<u8> = std::hint::black_box(Vec::new());
            #[allow(clippy::indexing_slicing)]
            Ok(v[3]) // out of bounds: panics inside the task
        })
        .unwrap_err();
        assert_eq!(f.kind, Kind::Bug);
        let sum = block_on(blocking(|| Ok((1..=10).sum::<u32>()))).unwrap();
        assert_eq!(sum, 55);
    }

    #[test]
    fn block_on_inside_the_runtime_is_refused() {
        let inner = block_on(async { Ok(block_on(async { Ok(1) })) }).unwrap();
        assert_eq!(inner.unwrap_err().kind, Kind::Bug);
    }
}
