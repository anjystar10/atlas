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
