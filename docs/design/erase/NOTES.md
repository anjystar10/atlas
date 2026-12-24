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

## After the first review (R23-R1 to R23-R7)

- **R1.** The page syncs first (at most 8 s), then says only what the last sync knew: when another device was there, "if Atlas there is still
  linked", what hasn't gone up, and that only the link code opens the cloud copy. It shows the code. Nobody tells this device when the other
  one is erased or unlinked, so it never promises that it has everything. Words: `linkWords` in `renderer/erase.js` and `EraseRules.kt`,
  kept the same by a test.
- **R2.** `commit()` on both devices: an error after the marker either takes it back, checked, or says that the next start erases, and closes.
- **R3.** A test for each guard. `npm run test:erase-guards` takes 49 of the PC's away one at a time; all are noticed. Slow, so by hand.
- **R4.** The marker is looked at again once a start has the lock, and nothing is erased without one.
- **R5.** A folder Android can't list isn't empty: the marker stays.
- **R6.** Spaces and dashes don't hide a password; a store that can't be opened is named after saving; the page says what can stay.
- **R7.** True words afterwards and when it is stuck, with names; the phone refuses a copy where the box would delete it.
- **Hearing and voices.** `atlas-hearing` and `voices` are on the list. Everything that closes itself when Atlas quits is closed first (for the
  hearing engine: its input). An engine that outlives that is stopped at the start: only a program inside Atlas's data folder, or a
  Python that has files of it loaded.

## Merging into `v126-trial` (tried in a throwaway copy, not pushed)

`desktop/erase.js` and `desktop/test/erase.test.mjs` conflict. Take this branch's side of each, and keep the trial's one line in the test that
asks for `atlasHear && atlasHear.stop()`. All 64 results of `erase.test.mjs` passed there. The phone's half merged by itself; it was not compiled.

## Checked, and where

- PC: `test/erase.test.mjs`, and `test/erase.e2e.mjs` in the real app on Windows, linked with a stand-in cloud (Compile check 51628576397).
- Phone: `EraseRulesTest` (same run); Android 14 in an emulator without a network, pressed from outside and cut off after each of the six
  steps (Erase on device 51628576292). The app code hasn't changed since.
- Pictures of each step, dark and light: `pictures/`.

## Not verified

- A yes from Windows Hello itself (it needs him), and a fingerprint on the phone (the PIN was used).
- The real hearing engine being stopped: a stand-in program in its folder, and a real Python holding a file there, were.
- The installed PC app: starting again by itself, Start With Windows and the Save dialog (their code ran with a stand-in for Electron).
- Android 13, a real phone, Android's file picker, two real devices through the real cloud, a real trading account.
- The message after an error past the marker, on a real screen: the rule is tested, the error had to be made up.

## Not done / Next

1. A second review. 2. Loading a saved copy back in (left out on purpose: the page says it can't yet).
3. When a branch adds a store, both list tests fail until the lists know it.
