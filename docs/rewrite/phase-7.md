# Phase 7: the native desktop app shell (Slint + Skia, Windows x64 and Linux)

Branch `rewrite-p7` (GitHub refuses `rewrite/p7`: a branch named `rewrite` already exists, and a ref can't be both a
branch and a folder). Brief: `docs/process/REWRITE-SWARM.md` section p7; ARCHITECTURE.md §4; ROADMAP.md M7.

## What was built

Work in progress (see "Not done / Next").

- `rust/crates/atlas-win`: the app (`atlas` binary) and a library with everything testable without a window.
  - `ui/*.slint`: theme (the palettes of `tools/themes.json`, glass, type), widgets (glass panes, pill buttons, chips,
    fields, switches, sidebar entries with the Electron app's SVG icons), the orb and the HUD core (gyroscope rings as
    ellipses worked out from their tilt angles), the classic window (sidebar, Atlas / Log / Bots / Me pages), the HUD
    (toolbar, cards, core, meters, terminal), the tray icon with the Electron app's menu.
  - `src/orb.rs`: a line-by-line CPU port of `desktop/renderer/orb.frag`, rendering frames the UI cross-fades.
  - `src/services.rs`: the traits every screen talks to (chat, bots, voice, link, log, terminal commands).
- Reference screenshots of today's Electron app, taken here with its own `test/hud.shots.js` (to compare against).

## Screens: the contract between the shell and the screens (read this if you build a screen)

**Ownership** (BOARD.md on `swarm-board`). R5 (this branch, `rewrite-p7`) owns `rust/crates/atlas-win` **except**
`ui/screens/` and `src/screens/`, where the shell writes nothing. R7 (`rewrite-ui-a`, Antigravity) owns the chat,
log, me and terminal screens; R8 (`rewrite-ui-b`) owns bots, trade, link, projects and email. R10 later takes
`src/platform/` (phase 7 seeds it with the global hotkey and start-with-the-system; R10 adds toasts, UI Automation,
the installer and the updater).

**Screens plug in by existing.** You add your files; you never edit the shell's. `build.rs` looks at which screen
files exist and generates the glue in `OUT_DIR`: a page whose `ui/screens/<id>.slint` exists shows that screen; a
page without one shows the shell's placeholder (`ui/shell/placeholder.slint`: the page's title and "being built",
plus what the shell owns on that page: the live orb on chat; the look settings, "This PC" and About on me). The same
goes for Rust: every `src/screens/*.rs` is compiled in and attached; none is required. So the app builds and runs
with any subset of screens, and two builders never touch the same file.

**Page ids.** `chat`, `log`, `bots`, `me` (the sidebar's Atlas, Log, Bots, Me), and `trade`, `link`, `projects`,
`email` (opened from a screen with `Shell.navigate("trade")`…). The sidebar lights a sub-page's parent: trade, link
and email under Me; projects under Bots. Another id works too: add `ui/screens/<id>.slint` and navigate to it.
`terminal` is the content of the HUD's terminal pane.

**Slint: `ui/screens/<id>.slint`.**

- Export a component `<Id>Screen` (`ChatScreen`, `LogScreen`, `MeScreen`, `BotsScreen`, `TradeScreen`,
  `LinkScreen`, `ProjectsScreen`, `EmailScreen`; `my-page` → `MyPageScreen`). The shell sizes it to the page area
  (right of the 232 px sidebar, below the 36 px title strip) and shows it while `Shell.page` is its id. It sets
  nothing else on it.
- Export a global `<Id>Data` with everything the screen shows and the callbacks it reports, plus any structs it
  uses (`export struct …`). The build script re-exports every `export global` and `export struct` of your file, so
  Rust reaches them as `ui.global::<ChatData>()`. Keep each `export global` / `export struct` on one line's start.
- The terminal file exports `TerminalContent` instead (it draws `Term.lines` inside the shell's pane).
- Import the shell from `@shell/…` (library path) or `../shell/…`:
  - `theme.slint`: `Theme` (palette, glass, type scale), `Hud` (HUD colours), `Motion` (`Motion.t` seconds,
    `Motion.live`, `Motion.reduce`);
  - `widgets.slint`: `Glass`, `Btn`, `RoundBtn`, `Chip`, `Switch`, `Field`, `Title`, `Sub`, `Eyebrow`, `Icons`,
    `NavItem`;
  - `kit.slint`: `Page` (scrolling centred column, 780 px), `PageHead`, `Section`, `SettingRow`, `ThemePicker`,
    `LookSettings` (the shell's settings: start with the system, light look, colours, HUD, less motion),
    `SystemCard` (what works on this OS), `AboutAtlas` (version and **"Made with Slint", which the Me screen must
    show**: the licence requires it);
  - `orb.slint`: `Orb` (`Orb { width: 210px; height: 210px; }` is the live orb; it reads `OrbFrames`);
  - `globals.slint`: `Shell` (`page`, `navigate`, `toast`, `hud`, `system-name`, `version`, the shell's settings
    and their callbacks, `capabilities`), `OrbFrames`, `Term`;
  - `types.slint`: shared structs (`ChatLine`, `HudCard`, `TermLine`, `BotRow`, `LogRow`, `Swatch`, `Capability`).
- Drafts: `docs/rewrite/phase-7/drafts/*.slint` are the shell's first versions of all nine screens (built from the
  kit, written against the Electron look). They aren't compiled; copy what helps.

**Rust: `src/screens/<id>.rs`.**

- Export `pub fn screen() -> Box<dyn crate::shell::Screen>`. The build script declares the module and lists it in
  `crate::screens::all()`; the shell attaches every screen there.
- The trait (`src/shell.rs`):

  ```rust
  pub trait Screen {
      /// The page id ("chat", "log", …, or "terminal").
      fn id(&self) -> &'static str;
      /// Once, after the window exists: connect the `<Id>Data` callbacks to the services.
      fn attach(&self, ui: &AppWindow, ctx: &Ctx);
      /// On the UI thread, for every event (and `Event::All` once after attach): re-read what changed.
      fn refresh(&self, ui: &AppWindow, ctx: &Ctx, event: &Event);
  }
  pub struct Ctx { pub services: Services }
  ```
- `Services` (`src/services.rs`, the shell's) bundles the traits screens talk to: `Chat`, `Bots`, `Voice`, `Link`,
  `Log`, `Commands`, `Trade`, `Projects`, `Mail`. They're backed by `src/mock.rs` now; wave 2 implements them on the
  real crates without touching a screen. Calls return at once; results come back as `Event`s, which the shell moves
  to the UI thread and passes to every screen's `refresh`. Nothing in a screen may block on a service.
- Need a method a trait doesn't have? Ask R5 through `main`. Until it lands, define a trait and a mock in your own
  file.

**Rules for every screen.** Never flatter than the Electron app (`desktop/renderer/` is the reference; screenshots
of it are in `docs/rewrite/phase-7/electron/`). A screen decides nothing: rules live in the crates and the screen
shows their answers (the Trade screen only displays; `atlas-trade` decides). Anything animated reads `Motion.t`, or
runs a `Timer` with `running: Motion.live && …`, so a hidden window costs no CPU. No screen owns a window, a tray,
a hotkey or a thread.

**The terminal.** The shell owns the pane (Ctrl+`, FULL/HALF, CLOSE, Esc, the `atlas ▸` input), routes what you
type (a line starting with `/` goes to `Commands::run`, anything else to `Chat::send`) and keeps `Term.lines`. The
terminal screen (`TerminalContent`) only draws the lines.

## Proof

Not yet.

## Measurements

Not yet. Targets: < 80 MB RAM, 0 % CPU hidden, first frame < 300 ms (BASELINE.md: Electron ~395 MB, 10–11 % hidden,
~0.7 s to show its window).

## Decisions (dated)

- 2026-12-13: branch `rewrite-p7` instead of `rewrite/p7` (see above); `rust.yml`'s `rewrite*` filter still matches.
- 2026-12-13: the orb is the real shader ported to Rust and rendered into a few frames at start-up, cross-faded by the
  UI, instead of a gradient ball (the phase-0 spike's) or a GPU underlay (which a headless Skia-software screenshot
  can't show). One port, the exact look, a picture blend per frame.
- 2026-12-13: the global hotkey on Linux is our own X11 key grab with x11rb, woken only by the X server; the
  `global-hotkey` crate polls every 50 ms on X11, which breaks "0 % CPU when hidden". Windows uses `global-hotkey`
  (RegisterHotKey, served by the window's own message loop).
- 2026-12-13: atlas-win doesn't depend on the other atlas-* crates in this wave (p2 is writing atlas-core's
  foundation); screens use traits with mocks.

## New concepts (for CONCEPTS.md)

To write: retained-mode UI (Slint) vs a browser engine; pre-rendered frames and cross-fading; partial redraws and why
a hidden window must request no frames; global hotkeys (RegisterHotKey vs an X11 key grab).

## Changelog notes

Not yet.

## Not done / Next

1. Make the UI compile (first error: `orb.slint` `Ring` re-declares `col`), then `src/app.rs` (controller: services →
   window, events via `slint::invoke_from_event_loop`), `src/mock.rs`, `src/theme.rs` (palettes from
   `tools/themes.json`), `src/hudpaths.rs` (tick ring paths), `src/hotkey.rs` (Windows: global-hotkey; Linux: x11rb
   grab), tray wiring, hide-to-tray, `--hidden`.
2. Screenshot mode (`atlas --screenshots <dir>`, `Window::take_snapshot`) mirroring `desktop/test/hud.shots.js`
   (idle core, cards, reply, terminal) plus the classic pages; measurement mode (first frame, RAM, hidden CPU).
3. CI workflow `.github/workflows/atlas-win.yml` (Linux + Windows build/test, Xvfb screenshots, measurements);
   exclude atlas-win from `rust.yml`'s workspace runs (it needs Slint's system libraries and is built by its own job).
4. Read REVIEW.md (branch `rewrite/review` or its replacement) before each checkpoint.
