# Erase Atlas: notes for whoever builds or reviews it

Asked for by King Anjy on 2026-12-23; the design is the item "Erase Atlas" in `docs/ROADMAP.md`. Branch `erase-atlas`, from `v125`.

## What Erase means (King Anjy, 2026-12-24)

> "it shouldn't delete stuff like the model, the speech model, and all. But things like your Bybit accounts, your training [trading]
> accounts, and all those stuff should be deleted. Your personal information, everything should be gone."

1. **What is his goes:** everything the first version erased, and whatever learned from him, also inside a folder that stays: a hearing
   model or add-on tuned on his voice, taught words, his pace and voice level, kept recordings, the voice he picked, his trades' history.
2. **What Atlas needs to work stays**, so nothing is downloaded or set up again. PC: `atlas-hearing`, `atlas-voice`, `voices`. Phone:
   `files/models`, `files/vosk-*`, `no_backup/voices`. Inside them a file stays only when it is known to be a download or install of
   Atlas's (`desktop/erasekeep.js`, `EraseRules.needed`). The engines' `config.json` is written again with only `installed` and the plain model.
3. **What nobody classified counts as his and goes.** Every line of both lists says which it is; tests fail when a store is missing.
4. **Coins on Bybit don't stop it.** Open orders, positions at a prop firm and bots at work do: nobody would be watching them.
5. **Atlas Projects in Documents** has its own box, off, like Atlas Bot. `Atlas Bot/Trading/trading-log.csv` goes without a box: it is his
   trades' history.

A tuned model is told from the plain one by another folder name, `atlas-tune.json` or an add-on in it, or a file changed after the
downloader's own note about it. If the plain model itself was written over, it goes, and hearing asks to be set up.

**His voice outside Atlas's folder (R23-R11)** has a box that is ticked at first, "Recordings of your voice, and hearing models trained on it":
`Atlas voice test` and `Atlas voice training` in Documents, and the attempts in `atlas-hear-tune/runs` in his user folder. Those aren't Atlas's
folders, so there a file goes only when `desktop/erasevoice.js` knows it as one the tuning tools made; the rest stays and is named. An attempt
trained only on public speakers stays, but not what it wrote down of his test lines. `Atlas voice clips` holds Atlas's designed voices and stays.

Not looked into: what pip installed inside an engine's Python (`venv/Lib`; R23-R12). R23-R13 (a debt on Bybit isn't seen) waits too.

## PC

| Part | File |
|---|---|
| What is erased, in which step; what stays | `desktop/eraselist.js`; inside the folders that stay, `desktop/erasekeep.js` |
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

## After the second review (R23-R8 to R23-R10)

- **R8.** Linking notes when it began. A device last seen before that may be this one from before an erase, so it isn't counted.
- **R9** (the PC's sync can delete reminders everywhere if Atlas closes while taking them in) isn't fixed here: it belongs to
  `fix-state-file`. **Erase must not ship before it**, because linking again after an erase is the longest such moment.
- **R10.** Things too big for the cloud, the year of an old date, and `sync-state.json.reset`.

This branch contains `v126-trial` up to `60a8421f`, so the tests run on the real hearing and voices code.

"Save a copy" failed once in a PC test run (6e597631): the press did arrive. Chromium had a passing file (`….tmp`) in the made-up folder at
that moment, and the check that such a folder holds nothing unknown refused it. That check runs only on folders named by ATLAS_DATA;
those names are known now.

## Checked, and where

- PC: `test/erase.test.mjs`, and `test/erase.e2e.mjs` in the real app on Windows (Compile check 51677990259).
- The PC's guards: `test/erase.guards.mjs` takes 71 away one at a time, in CI in six parts (Erase guards).
- Phone: `EraseRulesTest` (same run); Android 14 in an emulator without a network, pressed from outside and cut off after each of the six
  steps, with a model, the wake word's files and a voice that still work afterwards (Erase on device 51677277890, on `25721aca`; the
  phone's code hasn't changed since).
- These suites start programs, so they run in CI, not on his laptop.

## Not verified

- A yes from Windows Hello itself (it needs him), and a fingerprint on the phone (the PIN was used).
- The real engines after an erase: their own code was run on a folder laid out as they leave it, with a stand-in for the program. Nobody
  looked at how the folder on his laptop is laid out; a file in it that isn't recognised would be deleted.
- The installed PC app: starting again by itself, Start With Windows and the Save dialog.
- Android 13, a real phone, Android's file picker, two real devices through the real cloud, a real trading account.

## Not done / Next

1. A review of the new list. 2. R23-R9 in the PC's sync, first. 3. Loading a saved copy back in (left out on purpose).
4. When a branch adds a store, both list tests fail until the lists say whose it is.
