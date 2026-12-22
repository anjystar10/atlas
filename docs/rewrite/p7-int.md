# Desktop integrations for the native app (R10, branch `rewrite-p7-int`)

Board item R10: tray, hotkeys, start with the system, notifications, screen control (UI Automation), the installer and
the updater, side-by-side install next to the Electron app. Brief: `docs/process/REWRITE-SWARM.md` (p7),
ARCHITECTURE.md §1, §2, §4.5, §7; ROADMAP.md §2 and M7; the shell's contract `docs/rewrite/phase-7.md`.

R10 owns `rust/crates/atlas-win/src/platform/` (seeded by p7 with `hotkey.rs` and `system.rs`), the installer config
`rust/crates/atlas-win/installer/` and the workflow `.github/workflows/atlas-win-int.yml`.

## Requests from R10 (to p7, the shell's owner)

Answered by p7 in `0cf5115`: the shell calls six hooks, and `src/platform/shell_hooks.rs` implements them (installer
hooks and identity, one copy at a time, notifications, the "This PC" lines, the version).

Still open:

0. **The gate (R10-R11, HIGH): without these calls Atlas's real window is not protected.** `platform/gate.rs` knows
   when input may be a bot's; the shell has to ask it (`src/no_hooks.rs` needs the same functions, returning `false`):
   - **event-loop passes**, or draining isn't noticed: where the backend is selected, always add
     `.with_winit_custom_application_handler(h)`; `h.new_events` calls `crate::hooks::round_began()`,
     `h.about_to_wait` calls `crate::hooks::round_ended()`, both return `EventResult::Propagate`;
   - **keys**: in `on_winit_window_event`, for `KeyboardInput` and `Ime`, return `PreventDefault` when
     `crate::hooks::drop_key(is_escape)`. Let `ModifiersChanged` and all mouse events through (Stop must work);
   - **controls**: refuse with a notice when `crate::hooks::locked()`, first thing in the callback, for everything
     that approves, turns something risky on or widens (Approve, Approve all, autonomy level, standing limits, resume
     trading, "Let … Control This PC", adding a connection, Install update), **and for sending a chat or terminal
     line** (a typed "yes" is consent). The check must be in the callback itself: Slint runs accessibility presses
     without a window event. **Never** for Stop, Deny, Cancel, Stop All Trading, or anything that narrows;
   - **Stop** also calls `crate::hooks::stop_screen_control()`.

1. **Updater UI** (Me → About, and the brain's "update Atlas"): `platform::update::Updater::default()` on a worker
   thread: `check()` → `download(&release, progress)` → on your tap of Install, `install(&ready)`; on
   `Applied::QuitNow` quit the event loop (the installer waits for that). Check at start and every 12 hours with a
   real deadline timer (`atlas_rules::updates::check_due`), as `selfwire.js` does; never install without the tap.
2. **Tray tooltip** "Atlas Native" while both apps are installed (`AtlasTray.tooltip` in `ui/app.slint`), so the two
   tray icons can be told apart.

R10 changed two shell files, as the only way to add its own code: `lib.rs`'s inline `platform` module became
`pub mod platform;`, and `Cargo.toml` got R10's own dependency tables.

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
  text), press / set text / focus on a control as it was shown (reading, number, name, role; re-checked live), and SendInput click / type (any
  Unicode) / keys / scroll. Linux X11: XTEST click / type (spare-keycode trick for characters not on the keyboard) /
  keys / scroll. Never Atlas's own windows or hotkey, on either OS: only you answer Atlas. Linux reading: not yet (AT-SPI is the equivalent); Wayland input: no.
- `platform/hotkey.rs` (taken over from p7, unchanged design): the message now names the Electron Atlas when it holds
  Ctrl+Shift+Space.

### The updater: same channel, stricter checks

| | Today's PC app (`selfhost.js`) | Atlas Native |
|---|---|---|
| Channel | GitHub release `desktop`, `latest.json` | the same release, `latest-native-win.json` / `-linux.json` |
| Address rule | `https://github.com/anjystar10/atlas/releases/download/` | the same |
| SHA-256 | checked only if present (`if (sha256 && …)`) | required; missing or malformed = refused |
| Signature | **none** (the PC app never had one; only the phone's updater does) | the description is signed by Atlas's release key (in CI only), names its OS and channel; refused without it |
| Bytes installed | the file is run from `%APPDATA%` after the check | re-hashed through a handle that denies writers, held until Atlas exits |
| Consent | Install / Not now dialog | the shell's Install tap; nothing at start-up, never automatic |
| Installer | NSIS, one-click per user | Velopack per user (`%LOCALAPPDATA%\AtlasNative`), `Update.exe apply` |

## Proof

- `Desktop integrations` workflow: unit tests on both OSes; hotkey, single instance, notifications, autostart, own-window
  refusal and the gate in a real session on each; the Windows installer end to end; the Linux AppImage.
- R10-R11's swap test (`nothing_lands_when_atlas_comes_up…`): Atlas's window and another program's change places every
  0.7 ms while a bot clicks and types. Locally 39 and 45 events physically reached Atlas's window; 0 were accepted.
  With draining switched off it accepted 12 of 49, with any event-loop pass counted 21 of 42, so the test can fail.
  Its window is a plain X11 one that asks the gate as the shell must; the Slint window isn't covered until request 0.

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
  `Update.exe apply --package … --waitPid … --root … --packageDir …`, the library's own arguments (pinned to vpk
  1.2.161: the vpk version in CI and these arguments are tested
  together end to end).
- 2026-12-21: **HTTP for the updater is ureq 3 with rustls on ring and the OS certificate store**, behind a small
  `Fetch` trait, until p7 merges atlas-core's one HTTP client (then the trait gets that implementation).
- 2026-12-21: **Toasts directly on WinRT** (`windows` 0.62, already in the tree), not `tauri-winrt-notification`: that
  crate drops each `ToastNotification` right after showing it, and Windows only delivers a click to a toast someone
  still holds (the reason the Electron app keeps a set of live notifications).
- 2026-12-21: **UI Automation directly on `windows` 0.62**, not the `uiautomation` crate (which needs `windows` 0.101:
  a second copy of the Windows bindings).
- 2026-12-21: **Linux notifications on zbus**, which the tray (ksni) already brings; no `notify-rust`.

- 2026-12-22: **The AppUserModelID is `velopack.AtlasNative`**: vpk stamps it on the shortcuts and has no option for
  another; the taskbar and toasts must match it.
- 2026-12-22: **Description and signature are one published file**, so a check during a release never meets a new
  description beside an old signature. Packages are uploaded before the description.
- 2026-12-22: **After the first release**, commit the public key the release job prints as
  `installer/release-key.spki.b64`; the keystore is then opened only in the signing step. The release jobs use the
  GitHub environment `release`: it only gates anything once required reviewers are added in the repository settings.

- 2026-12-22: **A gate on the receiving side** (R10-R11): a check before input can't exclude that Atlas's window comes
  up right after it, so approvals, widening, chat lines and the hotkey are locked while Atlas makes input and until
  the UI thread has done a whole pass afterwards. Hard limits: 3 s per hold, 5 s for draining. Stop, Deny and Cancel
  never ask. On Windows, input made by any program can't approve (so a remote-desktop tool that injects input can use
  Atlas, but not approve in it).
- **What remains**: (1) the *Electron* Atlas can't be locked from here. It is refused as a target right before every
  single event, but if its window comes up in the microseconds between, that one event can land in it; its own fix is
  R16. (2) On X11, if Atlas's UI thread hangs for more than 5 s with a bot's input still unread, the
  lock has ended by the time it is read. (3) `run_command` can make input by itself, outside this module.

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
