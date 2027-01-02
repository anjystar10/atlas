# No test reaches the internet (branch `atlas-netguard`, from `atlas-one`)

On 2027-01-02 at 06:18:32 UTC a CI test of `atlas-fast` wrote 377 made-up rows to the live sync cloud. The test had replaced Node's `fetch`, and the app had just been given a second way to the network, which went
around it. None of King Anjy's own data was touched. A stand-in guards one door; this is the wall, in two layers.

## 1. The machine (covers what no code can: helper programs, raw sockets, web pages, anything new)

| Where | How | Sure of it |
|---|---|---|
| Linux jobs (`check.yml`'s Kotlin tests, `rust.yml`'s tests on Linux, two-device sync) | after everything is fetched, the tests run in a network of their own that holds only this machine: `tools/ci/offline.sh` | it first tries to get out, and stops if it can |
| Windows jobs (`check.yml`, `real-hand.yml`) | after the downloads, Windows' firewall shuts out Node, Electron, Atlas, Python, PowerShell, curl, git and gh: `tools/ci/offline.ps1` | the same, with Node |
| Emulator: Files, Hand, Erase | airplane mode: `tools/ci/offline-emulator.sh` | Android must say it has no network |
| Emulator: smoke and deep | also a firewall rule on Atlas's own user id, since these turn airplane mode off again | the rule is read back |

## 2. The code (names who was asked for, and fails the run)

| Where | The lowest place | When it holds |
|---|---|---|
| PC, Node | every socket of the process (`desktop/netguard.js`) | run from source: `ATLAS_DATA`, `ATLAS_GUARD=on`, or CI |
| PC, Electron | Chromium is sent to a door on this machine that notes who was asked for and says no; behind it, no name but this machine's is found | the same |
| Rust | name lookup in the one HTTP client, and addresses written as numbers (`atlas-core/src/http.rs`); it keeps a list | builds for tests: CI or `ATLAS_GUARD=on`; any other build only when a test calls `net_only_this_machine` |
| Phone, Kotlin unit tests | Java's requests go to a door that notes who was asked for (`app/build.gradle.kts`) | always |
| Phone, emulator checks | the same through `ProxySelector`, with Rust's list added, asked once at the very end (`NoInternet.kt`) | always; the HTTPS check has its own servers and is left out |

Each refusal is printed; a real address also fails the run, in every workflow with tests. Expected, and refused without failing: GitHub's update file, and the sync cloud in the phone's erase check, which links with a made-up code on purpose.
`netguard.test.mjs` reads `package.json` and the workflows: a test step without the guard fails it, and so does a packed app started without made-up data.

## His installed apps

- **PC:** no variable turns it on. Only a folder that carries the file `MADE-UP-DATA` does, and then Atlas opens that folder, never his, and the page says "Test mode: made-up data, no internet". `ATLAS_DATA` naming any other folder, or his own, and
  Atlas doesn't start: a Windows message says why, that his data is safe, and what to remove. The test copy carries a solid amber bar, and "TEST" on the orb.
- **Phone:** Rust looks at no variable there, and nothing in the app calls the switch (`NoInternetTest`).
- **Any build of Rust for release** ignores the variables.

## The smoke test no longer links

`tools/smoke.sh` pressed "Link a New Device" on purpose and waited for the live project, after every phone build. In the twelve runs the reviewer read the button was missed each time. That step is gone; the two-device tests cover it
against a stand-in. The deep test asked the real Gemini once with a made-up key; now that request finds no network.

## Scripts that could hurt a real device

`offline-emulator.sh`, `smoke.sh` and `deep.sh` first ask `tools/ci/only-emulator.sh`: the name adb gives the device and what Android says of its hardware must both say emulator. `offline.ps1` needs six signs of a machine GitHub lends for one
job before it touches the firewall.

## Hey Atlas in the smoke test

Atlas is cut off there, so its wake word model can't be downloaded in the app. The script fetches the same file on the CI machine first, checks it against `HotwordFiles.MODEL_SHA256` and puts it in place. The run fails if the model isn't ready, the switch
isn't found, or the engine never starts. **What is no longer tried:** the app's own download of the model.

## The voices on the emulator

`VoicesOnDevice` downloads George and eleven more. The CI machine now fetches those very files first (`tools/ci/voice-shelf.py`, each checked against `tools/voices.json`) and hands them to the phone on its own 127.0.0.1. Checking, stopping,
going on and putting away are still the app's own code. **What is no longer walked:** the app's https way to the real server, redirects included.

## Left open

- Windows jobs other than the two above (`rust.yml`, `atlas-win*`, `desktop.yml`) have the guard in the code only. `atlas-win`'s updater has its own HTTP client, which neither layer knows there; its tests use this machine only.
- `test/browser.e2e.js` opens one real page (example.com) when `ATLAS_NET` is set, which only a person does; otherwise it is behind the guard like the rest.
