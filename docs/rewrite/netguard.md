# No test reaches the internet (branch `atlas-netguard`, from `atlas-one` `90a64e78`)

On 2027-01-02 at 06:18:32 UTC a CI test of `atlas-fast` wrote 377 made-up rows to the live sync cloud. The test had replaced Node's `fetch`, and the app had just been given a second way to the network, which went
around it. None of King Anjy's own data was touched. A stand-in guards one door; this guards the wall.

| Where | The lowest place | When it's on |
|---|---|---|
| PC, Node | every socket of the process (`desktop/netguard.js`) | `ATLAS_DATA`, a GitHub machine, `ATLAS_GUARD=on` |
| PC, Electron | Chromium's name lookup: pages, the bots' browser, `net.fetch` | the same |
| Rust, all devices | name lookup in the one HTTP client, and addresses written as numbers before they're sent (`atlas-core/src/http.rs`) | a GitHub machine, `ATLAS_GUARD=on`; on a phone only when a test calls `net_only_this_machine` |
| Phone, Kotlin unit tests | Java's requests go to a door that opens to nobody and notes who was asked for (`app/build.gradle.kts`) | always |
| Phone, emulator checks (Files, Hand, Erase, Touch) | the same through `ProxySelector`, and Rust's own (`NoInternet.kt`) | always; the HTTPS check has its own servers and is left out |

**Loud:** each refusal is printed; a real address also fails the run. Only GitHub's update file is expected: refused, without failing. So is the sync cloud in the phone's erase check, which links with a
made-up code on purpose; its first run showed that only the emulator's switched-off network had stood in the way there.

**Never in his installed app.** On the PC the packed app ignores a lone `CI` or `ATLAS_GUARD`: it takes made-up data, or all of GitHub's marks with its work folder really there. On the phone nothing in the app calls it, and
Rust looks at no variable there. Tests: `netguard.test.mjs`, `the_guard_needs_all_of_githubs_marks_or_its_own`, `NoInternetTest`.

**Not covered:** other programs a test starts (PowerShell, Python, `gh`), and raw sockets in Kotlin. IMAP in Kotlin unit tests is one of those.
