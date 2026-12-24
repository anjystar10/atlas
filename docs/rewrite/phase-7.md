# Phase 7: the native desktop app shell (Slint + Skia, Windows x64 and Linux)

Branch `rewrite-p7` (GitHub refuses `rewrite/p7`: a branch named `rewrite` already exists, and a ref can't be both a
branch and a folder). Brief: `docs/process/REWRITE-SWARM.md` section p7; ARCHITECTURE.md §4; ROADMAP.md M7.

## What was built

`rust/crates/atlas-win`: the `atlas` binary for Windows x64 and Linux, one process drawn by Skia through Slint 1.19.1.

- **The window** (`ui/app.slint`): the classic window (232 px glass sidebar with the Electron app's icons, a 36 px
  title strip, the page area) and the HUD, over the aurora in the theme's colours. On Windows it has no system frame
  (content up to the top, its own minimise / maximise / close, drag strip), as the Electron app; on Linux the window
  manager's frame stays. Ctrl+Alt+H switches HUD and classic, Esc stops what's running, Space talks in the HUD.
- **Theme** (`ui/shell/theme.slint`, `src/theme.rs`): the four themes × night/day straight from `tools/themes.json`
  (the file the phone and Electron are generated from), glass, rims, glow, Newsreader / Geist / Geist Mono embedded.
- **The orb** (`src/orb.rs`, `ui/shell/orb.slint`): a line-by-line Rust port of `orb.frag`, rendering six calm frames
  (and six busy ones the first time Atlas listens or works) on a background thread after the first frame; the UI
  cross-fades them back and forth, swells with the voice and fades to the busy set with energy. Until the frames
  exist it shows `orb_still.png` breathing (the Electron app's own fallback).
- **The HUD** (`ui/shell/hud.slint`): toolbar, meta line (time in your zone, brain, bots, phone), work cards with
  16 segments and DENY / ALLOW, the holographic core (three gyroscope rings drawn as ellipses from their tilt angles,
  front half bright and back half faint, in three passes of light; the turning tick ring lit by the sound level;
  arcs, beads, specks, the diagonal and the glow), state words, the line under the core, MIC / OUT meters.
- **The terminal pane** (Ctrl+` or TEXT): FULL/HALF, CLOSE, Esc, the `atlas ▸` input; `/…` goes to the commands
  service, anything else to the chat; `/clear` clears.
- **Tray and hotkey**: Slint's `SystemTrayIcon` with the Electron menu (Open, Talk, Stop All Trading, Quit); closing
  hides to the tray; Ctrl+Shift+Space shows the window and listens (Windows: RegisterHotKey; Linux X11: our own key
  grab, no polling; Wayland: said plainly in Me → This Computer). Start with the system (`--hidden`).
- **Screens plug in** (below): the shell builds with any subset; placeholders keep the orb on Atlas and the look
  settings, "This PC" and **About with "Made with Slint"** on Me.
- **Services** (`src/services.rs`): `Chat`, `Bots`, `Voice`, `Link`, `Log`, `Commands`, `Trade`, `Projects`, `Mail`,
  with mocks (`src/mock.rs`) that say plainly they're stand-ins. Events come back through a `Hub` and are applied on
  the UI thread; nothing in the window waits on a service.
- **When things move** (`src/app.rs`): `Motion.live` is true only while the window is shown and not covered (winit's
  `src/covered.rs` on Windows; frames that stop coming on Wayland, not tested on a real compositor yet; X11 can't
  report a covered window, so there it keeps animating until minimised or hidden); the frame timer also stops while
  minimised or when no orb is on screen, and the one-second timer with it. Hidden or covered, nothing is scheduled.
- **Renderer** (`src/renderer.rs`): Direct3D on a real graphics chip; Skia's CPU renderer when Windows only has its
  simulated one (WARP).
- **CI** (`.github/workflows/atlas-win.yml`): Linux and Windows build, clippy, tests, the screenshot suite and the
  numbers (`ci/measure-linux.sh`, `ci/measure-windows.ps1`, checked by `ci/check.py`). `rust.yml` now leaves
  atlas-win to it.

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

**What R7 and R8 asked for** (`ui-a.md`, `ui-b.md`), answered 2026-12-22. In the shell now: `Shell.toast` is drawn,
`Event::Trade`, `Projects`, `Mail` and `Settings` exist, `Page` keeps
its rows at their own height, `Shell.dim` dims the sidebar and title strip while your sheet is open, and
`Screen::scenes()` adds your states to the screenshot suite. `Services` has `trade`, `projects` and `mail` with small
display traits and stand-ins; where your screen needs more, keep your screen-local trait and stand-in: the owner of
the real crate adopts it in wave 2, so it is written once. The same goes for `LogBook`, `MeSettings`, message ids
and attachments. Your kit parts stay in your folders until both branches are merged; then the shared sheet moves to
`ui/shell/kit.slint` in one commit.

**The terminal.** The shell owns the pane (Ctrl+`, FULL/HALF, CLOSE, Esc, the `atlas ▸` input), routes what you
type (a line starting with `/` goes to `Commands::run`, anything else to `Chat::send`) and keeps `Term.lines`. The
terminal screen (`TerminalContent`) only draws the lines.

### The gate: only your own hand approves

Atlas can move the mouse and type. So that a bot can never press Atlas's own ALLOW or type "yes" into its chat, the
shell asks the platform (`hooks::locked()`) whether a press may be a bot's. It asks in **one place**, `src/gate.rs`,
which wraps every service before the window or a screen gets it:

| Asks first (refused while locked, with a notice) | Never asks |
|---|---|
| `Bots::approve(_, _, true)`, `Bots::answer`, `Chat::send`, `Chat::new_chat`, `Commands::run`, `Log::remember`, `Link::start_link`, `Projects::add`, `Mail::add` | `Bots::approve(_, _, false)`, `Chat::stop`, `/stop`, `Trade::stop_all`, all of `Voice`, everything that only reads |

- **Screens:** `ctx.services` asks by itself. For **each service trait of your own**, write one `guarded!` block (see
  its doc comment in `gate.rs`) that marks every method `reads`, `asks`, `yes`, `narrows` or `stops`, and wrap the service
  once where you get it: `let desk = ctx.gate.wrap(desk);` (`wrap_rc` for an `Rc`). A method you leave out doesn't
  compile. `asks if (on) fn set(&self, on: bool)` asks only for the widening half; `=> value` is what a refused
  call returns. Checks inside callbacks (`ctx.gate.open()`) can stay as a second layer.
- **What counts as `yes`:** answering a request or a question with a yes, and giving something away (control, keys, a
  tool, going on after a stop). It gets through only from a press on the one yes button (`YesArea`), so use `YesBtn` for it;
  see `win-next.md`, "The one way to answer". Names that say yes must be marked so, or a test fails.
- **What counts as `asks`:** sending words as him, money and its limits, permissions, keys and accounts,
  linking, turning a bot or a trigger on, resuming, deleting. `narrows`: stopping, denying, pausing, removing a
  permission, how things look. In doubt: `asks`.
- **A test reads your source** (`every_method_of_every_service_has_been_decided_on`): every `pub trait` in
  `src/screens/` needs its block and a `gate.wrap`, or fails. A trait that isn't a service says so on the line above:
  `// gate: not a service, because …`. A method whose name sounds risky (`save…`, `set…`, `confirm…`) but isn't `asks`
  needs a reason too: `// gate: TradeDesk::confirm …`.
- **Stop** (`Chat::stop`, `/stop`, Stop All Trading, Esc) also calls `hooks::stop_screen_control()`.
- **Keys** that may be a bot's are dropped before they reach a text field (`hooks::drop_key`); modifiers and the
  mouse always arrive. The event loop reports its passes (`round_began`, `round_ended`), so the platform knows when
  everything it sent has been read. If that can't be set up, Atlas doesn't start.
- Tests (`gate.rs`): with the gate closed none of the left column reaches a service and each refusal is told; the
  right column always works; and a new service method fails until someone decides on it.
- What it depends on: `locked()` is only as good as R10's `platform/gate.rs`. Until that branch is merged the shell
  uses `no_hooks.rs`. In a developer's build that says "not locked" (there is no screen control to guard against). In
  a **release** build it always says "locked": such an app shows everything and approves nothing. And `build.rs`
  refuses to build at all if `platform/screen.rs` is there without `platform/shell_hooks.rs`.

### Platform hooks: how R10 plugs in

Same idea as the screens. If `src/platform/shell_hooks.rs` exists, `build.rs` makes it `crate::hooks`; otherwise the
shell uses `src/no_hooks.rs`, whose functions do nothing. That file is the contract: export the same functions.

| Function | When the shell calls it | R10's request |
|---|---|---|
| `startup() -> Option<ExitCode>` | first line of `main`; `Some` exits without a window | 1 |
| `claim(hidden, on_show) -> Result<Option<Box<dyn Any>>, ()>` | before the window exists; `Err` means another copy runs, so exit; the guard is held until the app ends. Skipped with `--ephemeral` | 2 |
| `start_notifications(on_click)` | once, after the window is built. A click shows the window and opens the page the tag names; any other tag only shows it | 3 |
| `notify(title, body, tag) -> bool` | for services that want a system notification (none in this wave) | 3 |
| `capabilities() -> Vec<(name, works, note)>` | the "This PC" card | 4 |
| `version() -> String` | About | 7 |
| `locked`, `drop_key(escape)`, `stop_screen_control`, `round_began`, `round_ended` | the gate, above | 0 |

Not done: the updater's UI (request 5) needs `Me → About` controls and is best built once `platform/update.rs` has
landed; the tray says "Atlas Native" (request 6).

## Proof

Pictures, native next to Electron (same states, same sizes; the results wall and the screens' contents are other
items): `phase-7/native/hud-0-idle.jpg`, `hud-1-cards.jpg`, `hud-2-reply.jpg`, `hud-4-terminal.jpg` against the files of
the same names in `phase-7/electron/`; `classic-chat.jpg` against `classic-atlas.jpg`; `classic-me.jpg` against
`classic-me.jpg`. (JPEG since 2026-12-22: the first set was cut to 256
colours, which washed the HUD's gold out to cream; the app's own pixel is `(239, 199, 124)`, Electron's exactly.)
The `-frameless` ones show the window as Windows draws it (rendered on Linux).

What ran, on both systems in CI: clippy without warnings, 25 tests, the screenshot suite, and the measurements below.
Not proven by any run: the gate against real screen control (R10's branch isn't merged), the tray, the hotkey and
closing to the tray on a real desktop, Wayland, and the look on a graphics chip. The Windows pictures are CI artifacts
this session couldn't download, so nobody has looked at them here.

## Measurements

CI, release build, 22 December 2026 (run 51015896991 on `905261c`, all green; every push repeats it and fails when a figure
is missing or over its limit). Neither machine has a graphics chip, so both draw on the CPU.

| | Electron today (BASELINE.md, Linux) | Native, Linux | Native, Windows | Target |
|---|---|---|---|---|
| RAM, HUD shown | 395 MB | 30 MB | 36 MB | < 80 MB |
| RAM, hidden | 371 MB | 30 MB | 33 MB | not above shown |
| CPU, HUD shown (one core; varies by runner) | 67–73 % | 23–44 % | 23–48 % | – |
| CPU, classic window shown | – | 1 % | 1 % | – |
| CPU, hidden | 10–11 % | 0 % | 0 % | 0 % |
| CPU, HUD covered by another window | – | keeps drawing (X11) | 0 % | 0 % |
| First frame after launch | ~729 ms | 75–130 ms | 207–268 ms | < 300 ms |

RAM is PSS on Linux and the whole working set on Windows. The baseline is the Electron app on a different, slower
machine, so compare sizes, not decimals. The orb page's 1 % is the classic window's 15 frames a second;
the HUD redraws its core 30 times a second.

**On a real graphics chip: not measured, and at risk.** That is what the laptop will use. On Windows' simulated chip
(WARP) the HUD took 361 MB after 9 s, 638 MB from 27 s on, and stayed there, hidden included. So it isn't a leak that
grows for ever: it's a cache that fills once (Skia keeps shapes it has drawn, up to a fixed budget, and the rings are
new shapes every frame), and Slint 1.19 offers no way to shrink it. How much of that a real chip keeps in the
laptop's own RAM is unknown. The CPU renderer keeps to a tenth of that memory but may take about a whole core while the
HUD moves (REVIEW.md R14-R1). So both stay: Me → Look has "Draw on the Processor", and the default is unchanged until this
has been run on the laptop (both renderers, three cases, 60 s each; `win-next.md`):

```
powershell -ExecutionPolicy Bypass -File rust\crates\atlas-win\ci\measure-laptop.ps1 <path to atlas.exe>
```

## Decisions (dated)

- 2026-12-13: branch `rewrite-p7` (GitHub refuses `rewrite/p7` next to the existing `rewrite` branch).
- 2026-12-13: the orb is the real shader ported to Rust, rendered into frames at start-up and cross-faded, instead of
  a gradient ball (the phase-0 spike's: flatter) or a GPU underlay (which a headless Skia-software screenshot can't
  show and the CPU fallback can't draw). Cost: ~3 MB per frame set at 210 px; one picture blend per frame on screen.
- 2026-12-13: the Linux hotkey is our own X11 key grab (x11rb, `wait_for_event`); the `global-hotkey` crate's X11
  backend wakes every 50 ms, which breaks "0 % CPU hidden". Windows keeps `global-hotkey` (RegisterHotKey, served by
  the window's message loop).
- 2026-12-13: atlas-win doesn't depend on the other atlas-* crates in this wave; screens use traits with mocks.
- 2026-12-21: screens plug in by existing: `build.rs` discovers `ui/screens/*.slint` and `src/screens/*.rs` and
  generates the glue, with the shell's placeholder for missing pages. Alternatives: a shared registry file (every
  builder edits it: conflicts) or cargo features per screen (a build flag to forget). Cost: a generated root file,
  and a screen's globals must be declared `export global` at a line's start.
- 2026-12-21: the aurora is still (the Electron one drifts 3 % over 40 s): a full-window repaint per frame for an
  invisible movement isn't worth CPU on a machine without a GPU. Glass panes get no backdrop blur either: over the
  smooth aurora it changes nothing visible, and Skia would redo it on every repaint.
- 2026-12-21: `rust.yml` excludes atlas-win (`--exclude atlas-win`); `atlas-win.yml` builds it with its system
  libraries and measures it.

## New concepts (for CONCEPTS.md)

- **Retained-mode UI**: Slint keeps a tree of elements and redraws only what changed, instead of a browser engine
  laying out HTML. Where: the whole PC app.
- **Pre-rendered frames, cross-faded**: run an expensive effect a few times up front, then blend pictures. Where: the
  orb.
- **A hidden window must ask for nothing**: every timer and animation is tied to "can it be seen"; the measurement
  that proves it is CPU time over a window while hidden. Where: `Motion.live`.
- **Global hotkeys**: the OS delivers a key press to an app that isn't focused (RegisterHotKey on Windows, a key grab
  on X11; Wayland forbids it and offers a portal instead).
- **Build-time discovery**: a build script looks at which files exist and generates the code that wires them, so
  independent teams add files without editing a shared one. Where: screens.

## Changelog notes

- For you: "Atlas for the PC is being rebuilt as a native app: one small program instead of a browser engine, the
  same glass, orb and HUD. This first version is the shell: the window, the HUD, the terminal, the tray and Ctrl+Shift+
  Space, with stand-in data; it runs beside the current app."
- Abilities for Atlas: none new (the shell uses mock services; wave 2 connects the real brain, bots and link).

## Not done / Next

1. **The laptop**: the two measurements above; a look at the real window; whether Windows' emoji are in colour; Atlas
   on a second virtual desktop (should stop drawing: `covered.rs`).
2. **After R7, R8 and R10 are merged**: the gate end to end (screen control really pressing at Atlas's window), and
   the updater's controls in Me → About (p7-int request 1).
3. **Linux**: a covered window on X11 keeps drawing (X11 can't say); on Wayland the stop is untested; the hotkey is
   X11 only.
4. Not in any item yet: the results wall, HISTORY / CAMERA / SCREENS (their buttons say so), the camera picker, and
   the floating orb window. Emoji inside ordinary text on Linux may be monochrome (ARCHITECTURE §4.3).
