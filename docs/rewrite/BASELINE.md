# Baseline: Atlas 0.11.4 before the rewrite

What today's apps cost, measured so the rewrite can prove (or fail to prove) that it is better. Every number says
where it came from. Taken 2026-12-01 against `main` = `cb812d0` (Atlas 0.11.4, the current release on both devices).

**Read the caveats.** None of these numbers come from the user's own devices. The Windows numbers are a Linux +
Xvfb proxy with software rendering; the Android numbers are CI emulators that run the arm64-only APK through ARM
translation. They are good for *comparing* old and new builds measured the same way, not as absolute truths. The
rewrite repeats each measurement with the same scripts; the real phone and laptop confirm at the end of each phase.

## 1. Windows app (Electron), Linux proxy

**How:** `docs/rewrite/baseline/electron-baseline.sh` starts `desktop/` with Electron 33.4.11 on Xvfb (1920×1080,
Mesa software GL), a fresh profile (no keys, no sync link, no chats), as in a first launch. A `NODE_OPTIONS=--require`
probe (`startup-probe.cjs`, no change to the app) records when Electron is ready and when each window is shown and
loaded. After 30 s it sums RSS and PSS (`/proc/<pid>/smaps_rollup`) over the whole process tree and measures CPU over
the next 30 s (`/proc/<pid>/stat`), then per process over 10 s. Machine: 2 vCPU Xeon @ 2.3 GHz, 8 GB RAM, no GPU.
4 runs with the window shown, 2 with `--hidden` (the start-with-Windows mode: tray and floating orb only).

### Startup (ms from process launch)

| Mark | run 1 | run 2 | run 3 | run 4 | median |
|---|---|---|---|---|---|
| Electron `ready` | 299 | 252 | 299 | 285 | **292** |
| main window shown | 789 | 608 | 730 | 728 | **729** |
| main window loaded (`did-finish-load`) | 1074 | 842 | 939 | 987 | **963** |
| floating orb window loaded | 1476 | 1117 | 1239 | 1263 | **1251** |

Hidden start (`--hidden`): main window loaded at 878 / 941 ms, orb window shown at 940 / 1005 ms.

These are first-launch numbers on a fast Linux file system without antivirus; on Windows, Defender's scan of a
~250 MB Electron install and slower process creation usually make them longer.

### Idle, 30 s after start

| | processes | PSS | RSS | CPU (one core = 100 %) |
|---|---|---|---|---|
| window shown (4 runs) | 7 | **395–400 MB** | 809–810 MB | **67–73 %** |
| `--hidden` (2 runs) | 7 | **371–372 MB** | 763–764 MB | **10.4–11.2 %** |

Per process (run 4 shown / hidden run 2):

| Process | PSS shown | CPU shown | PSS hidden | CPU hidden |
|---|---|---|---|---|
| main (Node: mail, MCP, trading, IPC) | 131 MB | 0.0 % | 131 MB | 0.0 % |
| renderer: HUD / main window | 121 MB | 42.7 % | 111 MB | 1.3 % |
| renderer: floating orb | 58 MB | 7.8 % | 57 MB | 6.6 % |
| GPU process | 44 MB | 20.5 % | 33 MB | 2.4 % |
| utility (network service) | 23 MB | 0.0 % | 23 MB | 0.0 % |
| two zygotes | 28 MB | 0.0 % | 28 MB | 0.0 % |

What this says: the app never goes idle. With nothing happening (no key, no chat) the HUD keeps animating, and the
floating orb animates even when the main window is hidden. On this machine the GPU process does its work in software,
so on the laptop's NVIDIA GPU its 20 % will mostly move to the GPU; the renderers' JavaScript animation loops (43 % +
8 %) stay on the CPU. RAM is spread over 7 processes, the largest being the Node main process (131 MB) before any
feature is used.

### Sizes

| | Size | Source |
|---|---|---|
| Installer `Atlas-Setup.exe` (NSIS, x64) | **86.2 MB** (86,165,081 bytes) | release `desktop`, `latest.json` 0.11.4, built from `cb812d0` |
| Electron 33.4.11 runtime alone, unpacked (Linux build) | 263 MB | `desktop/node_modules/electron/dist` |

## 2. Android app

### Memory: deep rig artefacts (existing)

**Source:** branch `deep-results`, commit `798acb9`, "Deep test results for deep/rig at ae0d1ed (run 45688693330)":
the 0.11.4 app (versionCode 25) on `google_apis` x86_64 emulators (320×640, 160 dpi), **running the arm64-only APK
through `libndk_translation.so`**. `dumpsys meminfo com.anjy.atlas` at the points the rig chose.

| Run | Moment | TOTAL PSS | TOTAL RSS |
|---|---|---|---|
| crawl, API 34 (Android 14) | first start | 73.1 MB | 188.0 MB |
| | before the crawl (after scenarios) | 82.7 MB | 196.4 MB |
| | end of crawl | 63.3 MB | 176.1 MB |
| | final | 59.6 MB | 172.7 MB |
| crawl, API 35 (Android 15) | first start | 76.8 MB | 205.2 MB |
| | before the crawl | 87.5 MB | 215.1 MB |
| | end of crawl | 74.0 MB | 203.3 MB |
| | final | 69.8 MB | 199.4 MB |
| monkey, API 34 | before / after 101 events / after 303 / final | 71.2 / 79.0 / 76.1 / 71.8 MB | 185.3 / 209.4 / 207.8 / 203.8 MB |
| monkey, API 35 | before / after 101 events / after 303 / final | 77.0 / 88.5 / 87.8 / 86.0 MB | 203.9 / 241.8 / 241.7 / 240.1 MB |

Composition at first start (API 35): Java heap 15.3 MB, native heap 18.0 MB, code 16.4 MB, stack 0.9 MB, other
private 10.8 MB, system 15.4 MB; graphics 0 (the emulator's software renderer isn't accounted).

**So:** the main process sits at roughly **60–90 MB PSS** on the emulator. The rig saw a second process,
`com.anjy.atlas:hotword` (Hey Atlas), but did not measure it.

### Cold start: smoke artefacts (existing)

**Source:** branch `smoke-results`, commit `4cb9bdb`, "Smoke results for cb812d0": API 34 x86_64 emulator,
SwiftShader, `am start -W` after `am force-stop`, 19 launches of `MainActivity` (`results/steps.txt`).

| | TotalTime |
|---|---|
| first launch (first run after install) | 3006 ms |
| median of 19 | **1911 ms** |
| fastest / slowest | 1551 / 3160 ms |

### Frame times (existing, not meaningful for the phone)

`gfxinfo` from the same runs reports 47.8 % janky frames (crawl, API 35) and 52.7 % (monkey, API 35), 99th
percentile 93 ms to 2.2 s. These come from software rendering on a 2-core CI VM and say nothing about the OPPO; they
are listed only so nobody mistakes them for a baseline.

### Sizes

| | Size | Source |
|---|---|---|
| APK `Atlas-0.11.4-build18.apk` | **74.8 MB** (74,825,902 bytes) | release `build-18` |
| of which native libraries (compressed in the APK) | 60.1 MB | 16 `.so` files, arm64-v8a |
| native libraries uncompressed (also extracted on install: `useLegacyPackaging`) | 220.5 MB | |
| the same libraries stripped of debug info | 33.6 MB raw, 11.7 MB compressed | `llvm-strip --strip-unneeded` |
| `classes*.dex` | 13.7 MB | |
| largest libraries | `libllama-common.so` 82.4 MB, `libllama.so` 47.0 MB (both "with debug_info, not stripped"), `libvosk.so` 10.0 MB (stripped), 7 × `libggml-cpu-*` 9.4–9.9 MB | |

**So:** about 187 MB of the installed app and ~48 MB of the APK are debug symbols of llama.cpp. Stripping them is
independent of the rewrite (see ARCHITECTURE.md, section 0) and would take the APK to roughly 26 MB.

### What is not measured yet, and what's needed

The deep rig (`.github/workflows/deep.yml` and `tools/deep.sh` on `fix3-rig`, owned by the rig) already takes
`meminfo`. To complete the Android baseline it needs, per emulator run, after the app has been idle with the screen
off for 5 minutes:

```sh
PID=$(adb shell pidof com.anjy.atlas); HPID=$(adb shell pidof com.anjy.atlas:hotword)
adb shell dumpsys meminfo com.anjy.atlas:hotword > "$OUT/meminfo-hotword.txt"        # the wake-word process
adb shell cat /proc/$PID/stat > "$OUT/stat-a.txt"; sleep 60; adb shell cat /proc/$PID/stat > "$OUT/stat-b.txt"   # idle CPU (fields 14+15)
adb shell dumpsys procstats com.anjy.atlas --hours 1 > "$OUT/procstats.txt"            # time in each state, avg PSS
adb shell dumpsys jobscheduler | grep -A3 com.anjy.atlas > "$OUT/jobs.txt"              # background wake-ups
for i in 1 2 3 4 5; do adb shell am force-stop com.anjy.atlas; adb shell am start -W -n com.anjy.atlas/.MainActivity | grep TotalTime; done > "$OUT/cold-start.txt"
```

Battery cannot be measured on an emulator (`batterystats` estimates there are fiction). On the OPPO, over USB:
`adb shell dumpsys batterystats --reset`, a normal day, then `adb shell dumpsys batterystats --charged com.anjy.atlas`
(or `bugreport` + Battery Historian). That is the one baseline only the user's phone can give, and the most important
one for the "battery" target.

An x86_64 build for the CI emulators (ARCHITECTURE.md, D8) would remove the ARM-translation overhead from every
number above; until then old and new builds must be compared under the same translation.

## 3. Shared rules: speed (for the record)

The consent rule, the first one ported, on this sandbox (`cargo bench -p atlas-rules`; node 22 for the JavaScript):

| Input | crew.js (PC, V8) | Rust (`atlas-rules`) |
|---|---|---|
| 4 ordinary messages | 10.2 µs | 4.3 µs |
| 24,000 characters of `"not ok "` | **525 ms** | **0.65 ms** |
| 24,000 characters of `" *a"` | 0.30 ms | 0.46 ms |

The quadratic case is the kind the debug scans keep finding (a 2.3 s freeze in `md.js` on one long line). The Rust
`regex` crate cannot backtrack, so no input can make a rule quadratic in it. Kotlin (`java.util.regex`, also
backtracking) was not measured here.

## 4. Re-measuring

- Windows proxy: `docs/rewrite/baseline/electron-baseline.sh <desktop dir> <label> [--hidden]` (needs Xvfb, `bc`;
  `SETTLE` / `WINDOW` seconds are environment variables). The native app gets the same treatment with
  `docs/rewrite/baseline/measure-window.sh <label> <settle-s> <window-s> -- <binary>`, which is how the phase-0 UI
  spike numbers in ARCHITECTURE.md were taken.
- Android: the deep rig with the additions above; the smoke workflow for cold start.
- Rules: `cargo bench -p atlas-rules`.
