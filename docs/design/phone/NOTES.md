# The new look on the phone (0.12.5): working notes

Branch `ui-mind-phone`, made from `ui-mind` at `eb5f8af`. The approved design is `docs/design/ui-pitch/index.html` (the
`ph` screens); the PC half is `desktop/renderer/mind.js`, `minddata.js`, `homelist.js`.

## How to see it

`gh workflow run deep.yml --ref ui-mind-phone -f minutes=0` builds the APK and runs `tools/deep/look.py` on four
emulators: pictures of every screen in dark and light (artifacts `deep-crawl-api34`, `-api35`), and what Atlas costs at
rest (`deep-monkey-*`, `cost.md`). It publishes nothing to his devices.

## How it is made

| File (`app/src/main/java/com/anjy/atlas/`) | What it does |
|---|---|
| `MindData.kt` | Which real things make up each cluster (the PC's `minddata.js`) |
| `MindShape.kt` | The points and lines, the same as the PC's for the same lists |
| `MindMotion.kt` | How it looks in each state, how it turns, how often it draws |
| `MindView.kt` | The view: the chip or the picture, names, touch |
| `MindGl.kt`, `MindShaders.kt` | Drawing on the graphics chip (`OrbGl`'s thread, life and checks) |
| `MindStill.kt` | One still picture, for a phone whose chip can't draw it |
| `Mind.kt` | Gathers what it shows, only while one is on screen |
| `HomeList.kt` | What Home puts first (the PC's `homelist.js`), and what a tap on Allow may do |
| `HomeUi.kt` | Home, Bots, the bar at the bottom, the PC job page |
| `TalkUi.kt` | Talking to Atlas: the pitch's HUD on the phone |
| `AllowTap.kt` | When a tap on Allow counts (R20-R1) |

## Decisions (23 December 2026)

- **The Log is a page off Home**, not a tab: the approved phone design has four tabs (Home, Chat, Bots, Me).
- **Talking opens the pitch's HUD** instead of a pop-up card. Closing it leaves the conversation in Chat.
- **Onest as three fixed files** (400, 500, 600) made from the PC's variable font: a weight that is its own file is the
  same on every Android version and in the PDFs Atlas writes.
- **Left alone for 8 seconds, the Mind is calm**: it moves at a third of its pace and is drawn 6 times a second, so each
  frame still moves it as little as a lively one does. A touch, a voice or something to do wakes it at once.
- **A job's page, alarms, focus and the assist panel stay dark in light mode**, as before. The pitch doesn't show them.

## Allow (R20-R1)

An Allow counts only when that button, for that request, has been in that place on screen for 700 ms before the finger came
down, and never as the second tap of two. Judged where the tap is handled. Time under a pop-up or out of sight doesn't
count. It covers Home, talking, a bot's chat, the job page, pop-ups (connections, live orders, deletions), the floating
panel, a laptop's request in Me, and two quick presses in the notification shade. Deny and Stop are never held up. A tap
that came too soon says so. `TapsOnDevice.kt` does it with real touches in `files-on-device.yml`; run 51436459999 is the
same test on the code before the fix.

## PDFs

Onest's calt swaps letters for shapes a PDF can't turn back: "Six laptops" read "Six lap ops", "21:30" read "21 30" (run
51427770909, Android 13 and 14). `DocPdf.kt` turns it off; `tools/deep/pdf_words.py` reads a real PDF back in CI.

## Not done / Next

- [x] The rig, the "before" numbers with the old orb (deep run 51407100152), the look, the tests
- [ ] Final pictures and the last "after" numbers (deep run 51436732439)
- [ ] Not tried on a real phone: how it looks and what it costs on a real graphics chip, the feel of the 700 ms
- `app/src/main/assets/page.html` changes on `ui-mind`, with the PC's copy; it comes in when the branches are joined
