# Desktop integrations for the native app (R10, branch `rewrite-p7-int`)

Board item R10: tray, hotkeys, start with the system, notifications, screen control (UI Automation), the installer and
the updater, side-by-side install next to the Electron app. Brief: `docs/process/REWRITE-SWARM.md` (p7),
ARCHITECTURE.md §1, §2, §4.5, §7; ROADMAP.md §2 and M7; the shell's contract `docs/rewrite/phase-7.md`.

R10 owns `rust/crates/atlas-win/src/platform/` (seeded by p7 with `hotkey.rs` and `system.rs`), the installer config
`rust/crates/atlas-win/installer/` and the workflow `.github/workflows/atlas-win-int.yml`.

## Requests from R10 (to p7, the shell's owner)

Hook points the platform code needs in files R10 doesn't own. Each is small; the platform side is ready for it.

1. **`main.rs`, first line of `main()`** (needed by the installer):

   ```rust
   if let Some(code) = atlas_win::platform::startup() { return code; }
   ```

   Velopack runs `atlas.exe --veloapp-install <v>` (and `-updated`, `-obsolete`, `-uninstall`) and waits for it to
   exit; without this line those runs open the full window during an install, and uninstalling leaves the
   start-with-Windows entry behind. It also sets the process's AppUserModelID (`com.anjy.atlas.native`), so the
   taskbar, the Start-menu entry and the toasts belong together.
2. **Single instance, in `App::new` or `main` before the window exists**:

   ```rust
   use atlas_win::platform::instance::{self, Claim, Request};
   let claim = instance::claim(!options.hidden, move |Request::Show| { /* invoke_from_event_loop: show_window */ });
   match claim { Claim::AlreadyRunning => return ExitCode::SUCCESS, Claim::First(g) => keep g alive, Claim::Unchecked(why) => capability note }
   ```

   The Electron app has this (`requestSingleInstanceLock`); without it, a second start opens a second Atlas Native.
   The pipe accepts only the word `show` (nothing that approves or changes anything).
3. **Notifications**: `platform::notify::Toaster::new(on_click)` once in the controller; `Shell.toast` and whatever
   the services want to notify (reminders, bots asking for approval, "update ready") call `toaster.show(title, body,
   tag)`. `on_click(tag)` (on a WinRT/D-Bus thread) → `invoke_from_event_loop` → show the window and, if the tag
   names a page, navigate. Add `toaster.status()` to the "This PC" capabilities.
4. **Capabilities** ("This PC" card): add lines from `platform::screen::Screen::abilities()` (read / input) and
   `platform::notify::Toaster::status()`; on Linux these say plainly what's missing (AT-SPI reading, Wayland input).
5. **Updater UI** (Me → About, and the brain's "update Atlas"): `platform::update::Updater::default()` on a worker
   thread: `check()` → `download(&release, progress)` → on your tap of Install, `install(&ready)`; on
   `Applied::QuitNow` quit the event loop (the installer waits for that). Check at start and every 12 hours with a
   real deadline timer (`atlas_rules::updates::check_due`), as `selfwire.js` does; never install without the tap.
6. **Tray tooltip while both apps are installed**: "Atlas Native" instead of "Atlas" (`AtlasTray.tooltip` in
   `ui/app.slint`), so the two tray icons can be told apart. Optional but kind.
7. **Version**: `Shell.version` can come from `platform::update::app_version()` (the release workflow passes the
   packed version as `ATLAS_VERSION`; a developer build shows the crate's version).

R10 changed two shell files minimally, as the only way to add its own code: `lib.rs`'s inline `pub mod platform {
pub mod hotkey; pub mod system; }` became `pub mod platform;` (the module list now lives in `src/platform/mod.rs`),
and `Cargo.toml` got an "R10" block of its own tables (no shell line changed). Please keep both on merges.

## What was built

Work in progress; see "Not done / Next" for what's left.

- `platform/identity.rs`: every name that keeps Atlas Native apart from the Electron app (install folder, Start-menu
  name, settings folder, AppUserModelID, autostart value, single-instance pipe, release assets), with a test that none
  is the Electron app's.
- `platform/system.rs` (taken over from p7): start with Windows through the registry API (no `reg.exe` process),
  honouring Task Manager's "Disabled" mark both ways; on Linux the autostart entry points at the AppImage file
  (`$APPIMAGE`), not its per-run mount folder, and is escaped as the Desktop Entry spec asks.
- `platform/instance.rs`: one copy per user session (Windows named pipe with `FILE_FLAG_FIRST_PIPE_INSTANCE`; Linux
  socket in `$XDG_RUNTIME_DIR`), second start forwards `show` (or nothing when `--hidden`).
- `platform/notify.rs`: toasts. Windows: WinRT toasts under the app's own AppUserModelID, registered per user so they
  work without a shortcut, last 24 held so clicks arrive. Linux: `org.freedesktop.Notifications` over zbus, one
  signal thread. A click returns the tag and opens Atlas; there are no buttons.
- `platform/update.rs` + `platform/verify.rs`: the updater (below).
- `platform/screen.rs`: screen control. Windows: UI Automation reading of the window in front (roles, names, places,
  text), press / set text / focus by number (re-checked against what was read), and SendInput click / type (any
  Unicode) / keys / scroll. Linux X11: XTEST click / type (spare-keycode trick for characters not on the keyboard) /
  keys / scroll. Linux reading: not yet (AT-SPI is the equivalent); Wayland input: no.
- `platform/hotkey.rs` (taken over from p7, unchanged design): the message now names the Electron Atlas when it holds
  Ctrl+Shift+Space.

### The updater: same channel, stricter checks

| | Today's PC app (`selfhost.js`) | Atlas Native |
|---|---|---|
| Channel | GitHub release `desktop`, `latest.json` | the same release, `latest-native-win.json` / `-linux.json` |
| Address rule | `https://github.com/anjystar10/atlas/releases/download/` | the same |
| SHA-256 | checked only if present (`if (sha256 && …)`) | required; missing or malformed = refused |
| Signature | none (the installer is unsigned) | the description is signed by Atlas's release key (in CI only); refused without it |
| Bytes installed | the file is run from `%APPDATA%` after the check | re-hashed through a handle that denies writers, held until Atlas exits |
| Consent | Install / Not now dialog | the shell's Install tap; nothing at start-up, never automatic |
| Installer | NSIS, one-click per user | Velopack per user (`%LOCALAPPDATA%\AtlasNative`), `Update.exe apply` |

## Proof

Not yet (CI being set up: Linux and Windows jobs, an installer end-to-end job with an ephemeral key).

## Measurements

Not yet. Idle cost by design: no timers; threads (hotkey on X11, instance listener, notification signals, UIA worker)
sleep in the kernel until the OS wakes them.

## Decisions (dated)

- 2026-12-21: **The updater signs the release description, not the package**, with a fixed prefix
  (`atlas-pc-update-v1\n`) so the signature can't be confused with one made for anything else. The package is then
  bound by its SHA-256 inside the signed description. One small file to sign; Velopack's package format untouched.
- 2026-12-21: **The signing key is the release key CI already holds** (`signing/atlas.jks.enc`, decrypted with
  `ATLAS_KEYSTORE_PASSWORD`; the key that signs the APK), so there is no new secret to create and ROADMAP §2 rule 5
  holds as is. The app carries only the public key, given to the release build by the workflow (`ATLAS_UPDATE_KEY`,
  extracted from the keystore in the same CI run). A developer build has no key and never installs an update.
  Alternative if the main session prefers separate keys: a new Ed25519 key with its own secret; the code takes any of
  RSA, ECDSA P-256, Ed25519.
- 2026-12-21: **Velopack's installer and `Update.exe`, but not its Rust library.** The library brings ureq with
  rustls on aws-lc-rs (a CMake/NASM C build, a second crypto library next to ring) and webpki roots instead of the
  OS store; it also applies any newer package found in `packages/` at start-up without asking, and skips verifying a
  package already on disk. The app instead handles the installer's hooks itself (`--veloapp-*`, a few lines) and calls
  `Update.exe apply` with the arguments the library uses (pinned: the vpk version in CI and these arguments are tested
  together end to end).
- 2026-12-21: **HTTP for the updater is ureq 3 with rustls on ring and the OS certificate store**, behind a small
  `Fetch` trait, until p7 merges atlas-core's one HTTP client (then the trait gets that implementation).
- 2026-12-21: **Toasts directly on WinRT** (`windows` 0.62, already in the tree), not `tauri-winrt-notification`: that
  crate drops each `ToastNotification` right after showing it, and Windows only delivers a click to a toast someone
  still holds (the reason the Electron app keeps a set of live notifications).
- 2026-12-21: **UI Automation directly on `windows` 0.62**, not the `uiautomation` crate (which needs `windows` 0.101:
  a second copy of the Windows bindings).
- 2026-12-21: **Linux notifications on zbus**, which the tray (ksni) already brings; no `notify-rust`.

## New concepts (for CONCEPTS.md)

To write: AppUserModelID; per-user installers and Velopack's `current` folder swap; signing a release description vs
signing a binary; share modes and check-then-use races; UI Automation's control view and patterns; XTEST.

## Changelog notes

Not yet.

## Not done / Next

1. Local compile on Linux; first CI run (Windows compiles only there).
2. `.github/workflows/atlas-win-int.yml`: Linux (Xvfb + D-Bus session: hotkey through XTEST, single instance,
   notifications) and Windows (autostart round trip, single instance, toast, UIA + SendInput on Notepad) jobs; the
   installer end-to-end job (pack two versions, install, update through a local signed feed, uninstall, the Electron
   app's names untouched).
3. Installer config (`installer/`): vpk arguments, icon, the release workflow's signing step (manual dispatch on
   `main` only; the main session runs it).
4. Board row and REVIEW.md R10 before each checkpoint.
