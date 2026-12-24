# Erase Atlas: notes for whoever builds or reviews it

Asked for by King Anjy on 2026-12-23; the design is the item "Erase Atlas" in `docs/ROADMAP.md`. Branch `erase-atlas`, from `v125`.

## PC

| Part | File |
|---|---|
| What is erased, in which step; what stays | `desktop/eraselist.js` |
| The rules: folder checks, erasing at a start, the steps, the copy | `desktop/erase.js` |
| Windows Hello | `desktop/hello.js` |
| The page | `desktop/renderer/erase.js`, `erase.css` |
| Hooks | `main.js` (two marked places), `preload.js` (one line), `renderer/app.js` (last line of Me, one line at start) |

- Nothing is deleted while Atlas runs. The countdown ends by writing `.erasing`; Atlas closes and starts again, and `atStart()` erases
  before Electron opens a file. That is also what finishes an interrupted erase, so there is one path, not two.
- Order: unlink (secrets, sync state), keys, data, everything else in the folder, the ticked bots' files, Start With Windows, the marker.
- **Adding a store?** Add it to `eraselist.js`; `test/erase.test.mjs` fails until you do.
- Windows Hello: Electron has no call for it on Windows. `hello.js` calls Windows' own `UserConsentVerifier` through Windows PowerShell,
  with Atlas's window as its owner. No Hello set up: refused, with how to set up a PIN.
- Test hooks (`ATLAS_HELLO`, `ATLAS_COPY`, `ATLAS_DOCS`) count only in a copy run from source with `ATLAS_DATA` set.

## Phone

| Part | File (`app/src/main/java/com/anjy/atlas/`) |
|---|---|
| The rules, no Android in them: the list, deleting, the order, the steps, the copy | `EraseRules.kt` |
| Android: start-up, Keystore, alarms, jobs, saved pictures, numbers, the copy | `Erase.kt` |
| The page | `EraseActivity.kt` |
| Hooks | `AtlasApp.kt` (first line, and one in onCreate), `MainActivity.kt` (last line of Me), the manifest |
| Tests | `EraseRulesTest.kt` (CI), `EraseOnDevice.kt` + `tools/erase-device.sh` (emulator, `.github/workflows/erase-on-device.yml`) |

- The same design as the PC: the marker (`.erasing` in the data folder), then a restart; `AtlasApp.attachBaseContext` finishes it before
  any store, screen or service exists. The two helper processes stop and wait.
- Files bots made live inside Atlas's own storage on the phone, not in Documents, so they go; the page says so with the number. What
  Atlas saved to Pictures/Atlas and Download/Atlas stays unless he ticks the box.
- **Adding a store?** Add it to `EraseRules.STORES`; `EraseRulesTest` fails until you do.
- The emulator job runs only when its workflow file or `tools/erase-device.sh` changes.

## Not done / Next

1. CI green for both; the emulator run (add `.github/workflows/erase-on-device.yml`, prepared); look at the pictures.
2. Report with the list, the measurements and what isn't verified.
