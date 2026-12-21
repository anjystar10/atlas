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

Ownership (BOARD.md on `swarm-board`): R5 (this branch, `rewrite-p7`) owns `rust/crates/atlas-win` **except**
`ui/screens/` and `src/screens/`. R7 (`rewrite-ui-a`) owns the chat, log, me and terminal screens; R8
(`rewrite-ui-b`) owns bots, trade, link, projects and email. R10 later takes `src/platform/` (tray, hotkey,
toasts, UI Automation, installer). The shell ships a first version of every screen file (a working page built from
the kit, with mock data) so the app runs end to end; from then on those files are the screen owner's.

**Page ids.** `chat`, `log`, `bots`, `me` (the sidebar's Atlas, Log, Bots, Me), and `trade`, `link`, `projects`,
`email` (opened from a screen with `Shell.navigate("trade")`…). The sidebar lights the parent of a sub-page: trade,
link and email under Me; projects under Bots. Plus `terminal`: the content of the HUD's terminal pane.

**Slint side, one file per screen: `ui/screens/<id>.slint`.**

- It exports a component `<Id>Screen` (`ChatScreen`, `LogScreen`, `MeScreen`, `BotsScreen`, `TradeScreen`,
  `LinkScreen`, `ProjectsScreen`, `EmailScreen`) and a global `<Id>Data` (`ChatData`…). The terminal file exports
  `TerminalContent` (it draws `Term.lines` inside the pane) and no global.
- The shell places `<Id>Screen` in the page area (right of the 232 px sidebar, below the 36 px title strip) with
  its `width`/`height` set, and shows it only while `Shell.page` is its id. It sets no other property: everything a
  screen shows comes from its `<Id>Data` global (filled by its Rust file) and the shell's globals.
- `app.slint` (the shell's) imports `<Id>Screen` and re-exports `<Id>Data` so Rust can reach it as
  `ui.global::<ChatData>()`. Structs a screen needs go in its own file, exported, used by its global.
- A screen may import from `../shell/`:
  - `theme.slint`: `Theme` (palette, glass, type scale), `Hud` (HUD colours), `Motion` (the clock: `Motion.t`,
    `Motion.live`, `Motion.reduce`);
  - `widgets.slint`: `Glass`, `Btn`, `RoundBtn`, `Chip`, `Switch`, `Field`, `Title`, `Sub`, `Eyebrow`, `Icons`,
    `NavItem`;
  - `kit.slint`: `Page` (scrolling centred column), `PageHead`, `Section`, `SettingRow`, `ThemePicker`,
    `LookSettings` (the shell-owned settings: start with the system, light look, colours, HUD, less motion),
    `SystemCard` (what works on this OS), `AboutAtlas` (version and **"Made with Slint", which the Me screen must
    keep showing**: the licence requires it);
  - `orb.slint`: `Orb` (reads `OrbFrames` by default: `Orb { width: 210px; height: 210px; }` is the live orb);
  - `globals.slint`: `Shell` (page, `navigate`, `toast`, `hud`, `system-name`, `version`, the shell-owned
    settings and their callbacks, `capabilities`), `OrbFrames`, `Term`;
  - `types.slint`: shared structs (`ChatLine`, `HudCard`, `TermLine`, `BotRow`, `LogRow`, `Swatch`, `Capability`).
- Rules: never flatter than the Electron app (`desktop/renderer/` is the reference; reference screenshots in
  `docs/rewrite/phase-7/electron/`); a screen decides nothing (rules live in the crates; it shows their answers);
  an animation in a screen reads `Motion.t` or runs a `Timer` with `running: Motion.live && …`, so a hidden
  window costs no CPU; no screen owns a window, a tray or a hotkey.

**Rust side, one file per screen: `src/screens/<id>.rs`.**

- `lib.rs` (the shell's) declares the modules; each file exports `pub fn screen() -> Box<dyn crate::shell::Screen>`.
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
- `Services` (`src/services.rs`, the shell's) is the bundle of traits every screen talks to: `Chat`, `Bots`,
  `Voice`, `Link`, `Log`, `Commands`, `Trade`, `Projects`, `Mail`. Today they're backed by `src/mock.rs`; wave 2
  implements them on the real crates (`atlas-brain`, `atlas-agents`, `atlas-sync`, `atlas-voice`, `atlas-core`,
  `atlas-trade`) without touching a screen. Calls return at once; results arrive as `Event`s, which the shell
  moves to the UI thread and passes to every screen's `refresh`. Nothing in a screen may block on a service.
- Need a method a trait doesn't have? Ask R5 (through `main`); meanwhile define a screen-local trait and mock in your
  own file.

**The terminal.** The shell owns the pane (Ctrl+`, FULL/HALF, CLOSE, Esc, the `atlas ▸` input), routes input
(a line starting with `/` goes to `Commands::run`, anything else to `Chat::send`) and keeps `Term.lines` (the chat
and command output). R7's `TerminalContent` draws those lines; R7's `src/screens/terminal.rs` may add commands.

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
