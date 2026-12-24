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

## Checked, and where

- PC: `test/erase.test.mjs`, and `test/erase.e2e.mjs` in the real app on Windows (Compile check, run 51594475316).
- Phone: `EraseRulesTest` (same run); Android 14 in an emulator, pressed from outside and cut off after each of the six steps (run 51594475264).
- Pictures of each step, dark and light: `pictures/`.

## Not verified

- A yes from Windows Hello itself: needs his face, finger or PIN. The tests use a stand-in for the yes. The real prompt was only
  called where there is no Hello (CI: "DeviceNotPresent", refused); on the laptop only "is it available" was asked (it is).
- The phone's fingerprint (the PIN was used), Android 13, an OPPO phone, and Android's own file picker for the copy.
- The installed PC app: Start With Windows being turned off, and Windows' own Save dialog.
- Two real devices linked through the real cloud: the PC's real sync code was tested against a stand-in cloud.

## Not done / Next

1. A review. 2. Loading a saved copy back in (left out on purpose: the page says it can't yet).
3. When voices, hearing or settings-file branches merge: run both list tests; they fail if a store is missing.
