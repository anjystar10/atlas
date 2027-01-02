# Atlas steps aside and works on the screen (board R48, branch `pc-step-aside`)

King Anjy, 2027-01-02: "how come atlas can't do things like minimize it's window and do a task for me?" He could click and type in other apps, and rightly never in
his own windows; but nothing moved his own window away, so he looked at the screen, saw himself and was refused.

## What was built

| What happens | Decided in Rust (`atlas-rules/src/screen.rs`) | Done by |
|---|---|---|
| Before the first look, click, key or scroll of a request, Atlas's window goes: minimised, or hidden when it fills the screen. Not while he is writing something in Atlas, and not while an alarm rings: Atlas says so, waits up to a minute, then leaves it | `aside` | `desktop/screentask.js` |
| The orb stays, and the strip with Stop (the one the phone's remote control already has) says what Atlas is doing | | `remote.js` |
| Done, failed, stopped, or something to ask: the window is back at its place, size and page. It takes the keyboard only if it had it and he hasn't used the PC since | `back` | `screentask.js` |
| After each action a fresh picture goes back to the brain. Three tries in a row that change nothing end it | `changed`, `tried` | `screentask.js`, `pc.js` |
| He moves the mouse, clicks or presses a key: Atlas stops at once (typing within about half a second) and asks in his window whether to go on. After a yes it has to look first | `hand` | `screentask.js` |
| Several displays: the one the app in front is on, or the one he names; clicks land on that one, in its own pixels | `pick`, `point` | `pc.js`, `pcguard.js` |
| Other apps' windows: list, front, minimise, maximise, restore, left or right half, close | `may`, `find`, `listed`, `half` | `atlas-node/src/windows.rs` |
| "Minimise yourself", "come back" | `aside`, `back` | `screentask.js` |

`renderer/screentask.js` is the page's half: it holds the chat's tools, asks him, and passes on his answer. One native way for windows: plain Windows calls in Rust, in the
part the app already ships (`atlas_rules.node`). Only the app's main process can reach them; the page gets the rules alone, as before.

## What did not loosen

- Atlas never clicks, types or presses on his own windows: `pcguard.js` and `inputshield.js` still have the last word on every click and key. His window is moved only by the app itself.
- A yes counts as before: his own hand, and all of the question in front of him. That is why the window is back **before** the question is drawn. Any question box of Atlas's brings it back too.
- The 10-second Undo needs Atlas on the screen. While the window is away he is asked instead. (Before, an already minimised Atlas could count down where nobody saw it.)
- Bots: the screen tools they had, working as they did. None of the new tools, and their work moves no window.
- Windows' own security screens, and programs with more rights than Atlas: refused, in plain words.
- Closing asks first, except a folder, the calculator and Windows' settings. What a window calls itself never decides anything, goes into no log and no record, and reaches the brain marked as information.
- Without Rust: the window stays, the window tools say they are missing, the screen tools work as before.

## Decisions (2027-01-02)

- **How his hand is noticed:** Windows says when the last input came and where the pointer is; Atlas compares that with what he did himself. Nothing listens to keys, so nothing can be recorded. Another program that makes
  input counts as his hand too: Atlas then stops once too often, never too rarely.
- **Small movements don't count:** up to 12 pixels, a table that shakes.
- **Copying and saving (Ctrl+C, Ctrl+S) show nothing,** so they don't count as a try that changed nothing.
- **Arranging windows alone doesn't move Atlas away:** nothing is clicked, and "put Notepad on the left" would otherwise end with Atlas on top of it.
- **"Do this, then minimise yourself" ends minimised;** "minimise yourself and do this" ends with the window back.
- **The chat does screen work itself** instead of sending a bot, since only the chat steps aside.

- **The size of a display is Windows' own word** (`monitors` in `windows.rs`). Electron's scaled sizes, multiplied back, gave half the screen when the app was made to run at 200 %: the first version of the
  real-window test had the same mistake and didn't see it, so the test now takes the screen's size from the made-up app.

## New concepts (for CONCEPTS.md)

- **Integrity level:** Windows gives each program a level of trust. One with a lower level can't work the windows of one with a higher level; Atlas asks for both levels and says so instead of trying.
- **Real pixels and scaled ones:** at 150 % an app counts 100 where the screen has 150. Each display can have its own scale, so a place on a picture is turned into real pixels of the display it shows.

## Changelog notes

- Atlas can now get out of the way and do things on your screen: ask, and his window goes, the orb and a strip with Stop stay, and he is back when he's done or needs you.
- Move the mouse or press a key and he stops and asks.
- "Minimise yourself", "come back", "put Spotify on the left", "close Notepad" (he asks first if something could be lost).
- He looks at the right screen when you have two, and stops instead of trying the same thing for ever.

## Proof

- Rules: the tests in `screen.rs`. Steps against a made-up Windows with the real rules: `desktop/test/screentask.test.mjs`.
- The real app on a real desktop, at 100, 150 and 200 %: `desktop/test/step.e2e.js` (workflow "Step aside"), with two made-up apps and a pretend AI. Its pictures are kept with the run.
- `pc-step-aside-red` (never merge): the same real-window test on the code before.

## Not done / Next

1. A review (Claude; approvals and own hand are touched).
2. Not tried anywhere: two real displays, two displays with different scales (only the rules' own cases), a window that runs as administrator, Windows' security screens, his own laptop.
3. The other display is reached through the chat only; the phone's remote control still shows the main one.
4. For pictures first, if he wants it: a Go On button on the strip (today it has only Stop, so the question comes in Atlas's window).
5. Bots that step aside: a decision of his. Today a bot that looks at the screen may still see Atlas.
