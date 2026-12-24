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

Not started.

## Not done / Next

1. Get the PC's CI green, look at the pictures. 2. The phone.
