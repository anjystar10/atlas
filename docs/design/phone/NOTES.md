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

## Decisions (23 December 2026)

- **The Log is a page off Home**, not a tab: the approved phone design has four tabs (Home, Chat, Bots, Me).
- **Talking opens the pitch's HUD** instead of a pop-up card. Closing it leaves the conversation in Chat.
- **Onest as three fixed files** (400, 500, 600) made from the PC's variable font: a weight that is its own file is the
  same on every Android version and in the PDFs Atlas writes.

## Not done / Next

- [x] The rig, and the "before" numbers with the old orb (deep run 51407100152)
- [x] Written: the Mind, Home, Chat, Bots, talking, Onest, tests. First CI run decides what's left to fix
- [ ] Pictures looked at and fixed; the "after" numbers
- [ ] `app/src/main/assets/page.html` still names Newsreader and Geist: a test keeps it the same as the PC's copy
  (`desktop/renderer/templates/page.html`), so both must change together, on the PC's branch
