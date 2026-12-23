# Report: R13, settings files are never written over after a read error (in progress)

Branch `fix-settings-files`, from `main` 4081e30. Tests came first (`179b019`, meant to fail).

- **PC: done.** `desktop/settingsfile.js` (new), `trading.js`, `tradecore.js`, `renderer/trade.js`; `sealedfile.js` only had its
  "keep a copy aside" part moved into `asideCopies` so both use it. Tests: `desktop/test/settingsfile.test.mjs`.
- **Phone: tests only** (`SettingsFilesTest.kt`). The Compile check is red until the fix is in.

## Not done / Next

1. Phone, the same design as the PC: a `SettingsFile.kt` (unread: write nothing and try again at each use; damaged: keep the
   bytes in `unopened/` first), used by `Trading.kt` and `Connections.kt`. While `trading.json` can't be read: no accounts,
   trading stopped, no order, and a stop is kept in `trading-stop.json` until it can go into the settings.
2. `FilesDisk.read`: `exists()` also says no on an I/O error; check the folder's list before calling a file missing.
3. `TradingUi.kt`: no "Turn Trading Back On" while the settings can't be read.
4. In `SettingsFilesTest`, give new accounts the stand-in broker before `buy()`, so no test can reach a real exchange.
5. PC: one more test, that `setLimits`, `setStanding`, `remove` and `resume` can't write over an unread file.
6. This report in full, with changelog notes.
