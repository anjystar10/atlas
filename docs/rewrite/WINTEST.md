# R14: Real Windows 11 Test of `atlas-win` (`rewrite-p7` and `rewrite-ui-b`)

Owner: Google Antigravity (`rewrite-wintest`, report-only — zero product code modified).
Base branch: `origin/main` (`0912527`).
Tested: 2026-12-22 ~04:00–04:25 CET against `origin/rewrite-p7` at `c1cb9f4` and `origin/rewrite-ui-b` at `ca9a241` (before `rewrite-p7` advanced to `905261c` / `dc164df` fixing covered windows while leaving `P7-R2` GPU RAM open, and before `rewrite-ui-b` advanced to `7c972b1`).

## 1. Safety & Isolation

- Every test run passed `--ephemeral` with isolated scratch directories for `APPDATA` and `LOCALAPPDATA` (`wintest-data-{p7,ui-b}`, `wintest-local-{p7,ui-b}`).
- The installed Atlas app and its data folders were never touched.
- The installer, autostart (`Start With Windows`), and updater were never run.
- Branches were built in detached git worktrees without modifying any product files.

## 2. Test Machine & Toolchain

| Item | Value |
|---|---|
| OS | Microsoft Windows 11 Home `10.0.26300` (Build 26300) |
| CPU | 12th Gen Intel Core i7-12700H (14 cores, 20 logical processors) |
| RAM | 16 GB (`16,471,260 KB` visible) |
| Integrated GPU | Intel(R) Iris(R) Xe Graphics (driver `31.0.101.3413`, `1920x1080 @ 144 Hz`) |
| Discrete GPU | NVIDIA GeForce RTX 3060 Laptop GPU (driver `32.0.16.2101`) |
| C++ Build Tools | Visual Studio 2022 Build Tools `17.14.47`, Windows SDK `10.0.26100.0` |
| Rust Toolchain | `1.97.0-x86_64-pc-windows-msvc` (`rustc 1.97.0`, `cargo 1.97.0`) |

> **Setup note:** `atlas-win` uses `slint =1.19.1` (`skia-bindings 0.157.0`), which only provides Windows prebuilt binaries for `x86_64-pc-windows-msvc` (not `x86_64-pc-windows-gnu`). Visual Studio 2022 Build Tools (`VC.Tools.x86.x64`) + `1.97.0-x86_64-pc-windows-msvc` were required to build cleanly.

## 3. Build & Unit Test Results

| Branch | Commit | Release Build | Warnings | Binary Size | `cargo test -p atlas-win --locked` | `--screenshots` (GPU / SW) |
|---|---|---|---|---:|---|---|
| `rewrite-p7` | `c1cb9f4` | `PASS` (`772.1 s`, cold) | 0 | `24,887,808` B (23.7 MB) | `20 passed; 0 failed` (`0.70 s`) | `15/15` / `15/15` (`exit 0`) |
| `rewrite-ui-b` | `ca9a241` | `PASS` (`804.6 s`, shared target dir) | 0 | `35,334,656` B (33.7 MB, `+10.0 MB` vs `p7`) | **`65 passed; 2 failed`** (`0.70 s`) | `15/15` / `15/15` (`exit 0`) |

### `rewrite-ui-b` unit test failures (Windows CRLF checkout)

Both failures in `rust/crates/atlas-win/src/screens/projects.rs` are caused by hardcoded `\n` matching against `include_str!` files checked out with `\r\n` on Windows:

1. `screens::projects::tests::the_screenshot_hook_is_debug_only_in_every_screen` (`projects.rs:167`):
   `src.matches("#[cfg(debug_assertions)]\nfn scene(ui: &AppWindow) {").count()` returned `0` (expected `1`) on `bots.rs`.
2. `screens::projects::tests::consent_controls_have_no_accessible_invoke` (`projects.rs:199`):
   `bots.contains("TapBtn {\n            text: \"Allow Once\";")` returned `false` (line 194 also splits on `"\n}\n"`).

## 4. Measurements vs Targets

Targets from `BOARD.md` R14 & `ci/check.py`: **RAM `< 80 MB`**, **CPU hidden `0%`**, **CPU covered `0%`**, **first frame `< 300 ms`**.

### 4.1 `rewrite-p7` (`c1cb9f4`) — `measure-windows.ps1` + renderer comparison

| Mode | Renderer | Priv WS shown (MB) | Total WS shown (MB) | Priv WS hidden/cov (MB) | Total WS hidden/cov (MB) | CPU shown (%) | CPU hidden/cov (%) | First frame `since_main` (ms) | First frame `since_launch` (ms) | Threads |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hud` | GPU (D3D12, Iris Xe) | 18.6 | **661.4** | 17.5 | **1,199.3** | 32.5 | 0.0 | **2,973.6** | **4,417.8** | 13 |
| `hud-demo` | GPU (D3D12, Iris Xe) | 33.7 | **661.4** | 33.4 | **934.8** | 38.6 | 0.0 | **1,581.0** | **1,647.9** | 13 |
| `hud-covered` | GPU (D3D12, Iris Xe) | 33.3 | **653.3** | 33.8 | **925.0** | 9.5 | 0.0 | **958.9** | **993.9** | 13 |
| `classic` | GPU (D3D12, Iris Xe) | 18.0 | **181.6** | 33.0 | **181.6** | 4.7 | 0.0 | **1,449.5** | **1,594.8** | 13 |
| `classic-demo` | GPU (D3D12, Iris Xe) | 33.4 | **171.8** | 33.5 | **171.8** | 3.9 | 0.0 | **1,215.5** | **1,315.9** | 13 |
| `classic-covered` | GPU (D3D12, Iris Xe) | 33.3 | **171.6** | 32.8 | **171.6** | 3.0 | **2.7** | **915.3** | **989.5** | 13 |
| `hud-sw` | `winit-skia-software` | 19.7 | 30.5 | 20.2 | 30.5 | 0.0 | 0.0 | **259.4** | 347.4 | 8 |
| `classic-sw` | `winit-skia-software` | 20.7 | 33.2 | 21.1 | 33.2 | 7.0 | 0.0 | **189.3** | **217.2** | 8 |

`check.py` on the 6 GPU runs exited `1`:
- `windows classic`: first frame `1595 ms` (target `< 300 ms`)
- `windows classic-covered`: `2.66 %` CPU while hidden/covered (target `0 %`)
- `windows classic-demo`: first frame `1316 ms` (target `< 300 ms`)
- `windows hud`: first frame `4418 ms` (target `< 300 ms`)
- `windows hud-demo`: first frame `1648 ms` (target `< 300 ms`)

### 4.2 `rewrite-p7` warm first-frame (3× each, GPU default)

| Mode | Run 1 (`main` / `launch` ms) | Run 2 (`main` / `launch` ms) | Run 3 (`main` / `launch` ms) | Median (`main` / `launch` ms) |
|---|---|---|---|---|
| `hud` | `835.3` / `868.2` | `856.4` / `878.8` | `864.6` / `906.8` | **`856.4` / `878.8`** |
| `classic` | `784.8` / `827.6` | `811.5` / `834.9` | `764.6` / `785.6` | **`784.8` / `827.6`** |

### 4.3 `rewrite-p7` memory timeline (GPU vs software, `--hud --hide-after 10`)

**GPU (D3D12, Intel Iris Xe):**
```text
t=2s   ws=379.2MB  priv_ws=20.2MB  commit=371.5MB  cpu_ms=1688  handles=376  threads=14
t=6s   ws=905.4MB  priv_ws=19.7MB  commit=890.5MB  cpu_ms=2609  handles=377  threads=14
t=10s  ws=907.4MB  priv_ws=19.9MB  commit=892.4MB  cpu_ms=2609  handles=377  threads=14
t=14s  ws=907.4MB  priv_ws=19.9MB  commit=892.4MB  cpu_ms=2609  handles=377  threads=14
t=18s  ws=907.4MB  priv_ws=20.5MB  commit=892.4MB  cpu_ms=2609  handles=377  threads=14
t=22s  ws=907.4MB  priv_ws=20.0MB  commit=892.4MB  cpu_ms=2609  handles=377  threads=14
t=26s  ws=907.4MB  priv_ws=19.5MB  commit=892.3MB  cpu_ms=2609  handles=376  threads=13
```
**Software (`winit-skia-software`):**
```text
t=2s   ws=34.1MB  priv_ws=22.0MB  commit=10.9MB  cpu_ms=3141
t=6s   ws=34.1MB  priv_ws=22.2MB  commit=11.0MB  cpu_ms=7438
t=10s  ws=34.1MB  priv_ws=21.8MB  commit=11.0MB  cpu_ms=7438
t=14s  ws=34.1MB  priv_ws=21.4MB  commit=11.0MB  cpu_ms=7438
```

**GPU Process Memory & loaded modules (`rewrite-p7 --hud` at `t=5s`):**
- Loaded graphics DLLs: `dxgi.dll, opengl32.dll, D3DCOMPILER_47.dll, d3d12.dll, D3D12Core.dll, igd12umd64.dll, igd12um64xel.dll, igdgmm64.dll, igc64.dll, D3DSCache.dll, USERENV.dll, igd12dxva64.dll, igdinfo64.dll, nvspcap64.dll, nvppex.dll`
- Intel Iris Xe (`luid_0x00000000_0x00013b32`): **`total committed = 587.6 MB`** (`local = 587.6 MB`, `shared = 587.6 MB`)
- NVIDIA RTX 3060 (`luid_0x00000000_0x00013e6f`): `total committed = 0 MB`

### 4.4 `rewrite-ui-b` (`ca9a241`) — `measure-windows.ps1` + renderer comparison

> **Counter note:** In `rewrite-ui-b` GPU runs, `measure-windows.ps1`'s `Get-Counter "\Process($($p.ProcessName))\Working Set - Private"` returned empty/failed and fell back to `PrivateMemorySize64` (committed memory, hence `priv_ws > ws` on `hud` and `hud-covered`). That accidentally exposed the massive D3D12 commit that `Working Set - Private` hid on `p7`.

| Mode | Renderer | `private_ws` col (MB)* | Total WS shown (MB) | `private_ws` hidden/cov (MB)* | Total WS hidden/cov (MB) | CPU shown (%) | CPU hidden/cov (%) | First frame `since_main` (ms) | First frame `since_launch` (ms) | Threads |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hud` | GPU (D3D12, Iris Xe) | **862.4** | **666.7** | **1,131.6** | **1,199.5** | 22.3 | 0.0 | **1,793.0** | **3,390.1** | 13 |
| `hud-covered` | GPU (D3D12, Iris Xe) | **859.3** | **658.9** | **1,130.3** | **1,175.7** | 23.1 | **47.5** | **560.1** | **603.9** | 13 |
| `classic` | GPU (D3D12, Iris Xe) | **120.3** | **186.2** | **120.3** | **186.3** | 6.7 | 0.0 | **664.9** | **727.9** | 13 |
| `classic-covered` | GPU (D3D12, Iris Xe) | **118.5** | **165.7** | **118.6** | **165.7** | 7.3 | **9.1** | **708.0** | **782.1** | 13 |
| `bots` | GPU (D3D12, Iris Xe) | **187.6** | **255.0** | **187.6** | **255.1** | 9.1 | 0.0 | **859.3** | **914.9** | 13 |
| `trade` | GPU (D3D12, Iris Xe) | **180.5** | **239.5** | **180.5** | **239.5** | 4.4 | 0.0 | **823.2** | **876.8** | 13 |
| `hud-sw` | `winit-skia-software` | 10.1 | 40.8 | 10.1 | 40.8 | 36.1 | 0.0 | **214.8** | **256.3** | 8 |
| `classic-sw` | `winit-skia-software` | 9.7 | 33.5 | 9.7 | 33.5 | 11.6 | 0.0 | **159.4** | **191.3** | 8 |

*Values above `ws` are `PrivateMemorySize64` (committed) due to `Get-Counter` fallback in `measure-windows.ps1`.

`check.py` exited `1` (8 failures across GPU `bots`, `classic`, `classic-covered`, `hud`, `hud-covered`, `trade`; both `classic-sw` and `hud-sw` passed RAM `< 80 MB`, CPU hidden `0%`, and first frame `< 300 ms`).

### 4.5 `rewrite-ui-b` warm first-frame & GPU memory counters

| Mode | Run 1 (`main` / `launch` ms) | Run 2 (`main` / `launch` ms) | Run 3 (`main` / `launch` ms) | Median (`main` / `launch` ms) | GPU committed @ `t=5s` (Iris Xe / RTX 3060) |
|---|---|---|---|---|---|
| `hud` | `739.9` / `818.2` | `694.2` / `781.6` | `671.6` / `751.2` | **`694.2` / `781.6`** | **`583.2 MB`** / `0 MB` (`ws=637.6 → 639.9 MB`) |
| `bots` | `810.7` / `896.3` | `831.1` / `923.6` | `885.4` / `932.6` | **`831.1` / `923.6`** | **`186.9 MB`** / `0 MB` (`ws=234.9 → 233.2 MB`) |

## 5. What Breaks / Findings by Owner

1. **[R5 / `rewrite-p7` — High] D3D12 Skia GPU memory & startup cost on Intel Iris Xe.**
   - Default GPU backend (`d3d12` on Intel Iris Xe `luid 0x13b32`) commits **`583–588 MB`** of GPU memory (`653–1,199 MB` total WS / `859–1,132 MB` commit in HUD; `166–255 MB` total WS in Classic/Bots/Trade) and takes **`694–856 ms` warm (`3,390–4,418 ms` cold)** to render the first frame — failing both `< 80 MB` and `< 300 ms`.
   - `WorkingSet64` and `PrivateMemorySize64` both jump sharply on HUD hide/cover (`661 → 1,199 MB` in `p7`, `667 → 1,200 MB` in `ui-b`), though they plateau rather than growing further once `cpu_ms` freezes (`t=6s..26s`).
   - By contrast, `SLINT_BACKEND=winit-skia-software` uses **`30.5–40.8 MB` total WS / `9.7–11.0 MB` commit**, 8 threads (vs 13), and renders the first frame in **`159–259 ms` (`since_main`)**, passing both `< 80 MB` and `< 300 ms`!
   - Also check `measure-windows.ps1`: `Working Set - Private` alone hides GPU committed memory (`18–34 MB` reported while D3D12 holds `588 MB`), and the fallback silently mixes commit and private WS in the same JSON field.

2. **[R5 / `rewrite-p7` — High] Covered-window detection misses Windows 11 maximized windows (`classic-covered` & `hud-covered`).**
   - `rewrite-p7` `classic-covered`: **`2.66%`** CPU in `measure-windows.ps1` and **`6.25%`** in a direct check where Windows 11 maximized Notepad (`fgPid=34504`, `rect=(0,0,1920,1080)`, `GWL_EXSTYLE=0x110`, `WS_EX_LAYERED=False`, `WS_EX_TRANSPARENT=False`) was verified foreground completely covering `Atlas classic` (`rect=(130,130,1310,950)`).
   - `rewrite-ui-b`: `hud-covered` burned **`47.5%`** CPU and `classic-covered` burned **`9.06%`** CPU!
   - Also note `measure-windows.ps1`: on Windows 11, `Start-Process notepad` launches a stub process that exits immediately (`notepad_has_exited=True`) while spawning UWP `Notepad.exe`, and `Stop-Process -Name notepad` will kill any user-open Notepad.

3. **[R5 / `rewrite-p7` — Medium] Missing glyph (`▯` tofu box) in terminal (`hud-4-terminal.png`).**
   - Embedded `geist_mono.ttf` lacks `▸` (`U+25B8`), so both `you ▯`, `atlas ▯`, and the prompt `atlas ▯ |` render a missing-glyph rectangle on **both** GPU and `winit-skia-software`.

4. **[R8 / `rewrite-ui-b` — Medium] Two unit tests fail on Windows CRLF checkouts.**
   - `screens::projects::tests::the_screenshot_hook_is_debug_only_in_every_screen` (`projects.rs:167`) and `consent_controls_have_no_accessible_invoke` (`projects.rs:199`) hardcode `\n` when inspecting `include_str!` files. Normalize `\r\n` -> `\n` before matching.

5. **[R5 / R7 — Info / Gap] Streaming smoothness cannot yet be directly measured.**
   - `ATLAS_MEASURE` only records `first_frame_ms_since_main` and `first_frame_ms_since_launch` — there is no frame-time/p99 hook in `atlas-win`, and `mock.rs` delivers instant replies rather than token-by-token streaming.
   - Observed active CPU while shown: `hud` `22.3–38.6%` (GPU) / `36.1%` (SW); `classic` `3.0–6.7%` (GPU) / `7.0–11.6%` (SW); `bots` (with 66 ms live-dot timer) `9.1%` shown and **`0.0%` hidden** (stops cleanly when hidden).
   - Note: an attempted `CopyFromScreen` capture failed because Windows blocked background `SetForegroundWindow`; those accidental desktop-capture PNGs were deleted immediately. All screenshots below come strictly from `atlas.exe --screenshots` (`Window::take_snapshot()`).

## 6. Screenshot Comparisons (`docs/rewrite/wintest/`)

All native captures were produced by `atlas.exe --screenshots` (`Window::take_snapshot()`). Matching Electron references are copied into `docs/rewrite/wintest/electron/`.

### `rewrite-p7` (`c1cb9f4`)

- **HUD cards (`p7-hud-1-cards.png` vs `electron/p7-hud-1-cards.png`):** Very close overall layout, typography, amber approval card, and orb. Differences: top-right toolbar lacks `DEFAULT CAMERA ▾`; gyroscope rings are softer cyan/purple instead of crisp bright dashed white-cyan; the sidebar/HUD card glows match closely.
- **HUD reply (`p7-hud-2-reply.png` vs `electron/p7-hud-2-reply.png`):** Clean Newsreader reply text, legible spacing.
- **HUD terminal (`p7-hud-4-terminal.png` & `p7-hud-4-terminal-sw.png` vs `electron/p7-hud-4-terminal.png`):** Shows the `▯` missing glyph for `▸` (`U+25B8`) in both GPU and software renders; faint reply text shows dimly behind the terminal backdrop.
- **HUD listening (`p7-hud-5-listening.png`):** Clean ring tick illumination, `MIC -16 dB`, `WHAT'S ON MY CALENDAR`; minor overlap where the dashed ring passes just behind the `L` of `LISTENING`.
- **Classic Chat & Light & Me (`p7-classic-chat.png`, `p7-classic-chat-light.png`, `p7-classic-me.png` vs `electron/p7-classic-atlas.png`):** Expected R7 placeholder card on Chat/Me; crisp light-mode gradient and 4 theme swatches on Me; native sidebar Atlas tile icon has a slightly brighter purple/blue glow than Electron's darker rounded tile.

### `rewrite-ui-b` (`ca9a241`)

- **Trading (`uib-classic-trade.png` vs `electron/uib-me-trading.png`):** Near pixel-for-pixel parity — identical copy, `PAPER`/`LIVE` pills, `Pre-Approve`/`Limits`/`Edit`, `Connect an Account`, and `Stop All Trading`.
- **Bots (`uib-classic-bots.png` vs `electron/uib-bots-home.png`):** Crisp layout with Atlas starred first, working/waiting status dots, stacked `R P` group chat avatar, and compact `New Group`/`New Bot` buttons on the header line. Minor polish: `Projects ›` is slightly clipped at the bottom edge of the 820 px window with no visible scrollbar; `Research Bot` preview truncates tightly next to the `1` badge.
- Note: `atlas-ui-b.exe --screenshots` generated the same 15 scene names (`email`, `link`, `projects` were not included in the release `--screenshots` list because the scene hook is debug-only).
