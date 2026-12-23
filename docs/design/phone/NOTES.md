# The new look on the phone (0.12.5): working notes

Branch `ui-mind-phone`, made from `ui-mind` at `eb5f8af`. The approved design is `docs/design/ui-pitch/index.html` (the
`ph` screens); the PC half is `desktop/renderer/mind.js`, `minddata.js`, `homelist.js`.

## How to see it

`gh workflow run deep.yml --ref ui-mind-phone -f minutes=0` builds the APK and runs `tools/deep/look.py` on four
emulators: pictures of every screen in dark and light (artifacts `deep-crawl-api34`, `-api35`), and what Atlas costs at
rest (`deep-monkey-*`, `cost.md`). It publishes nothing to his devices.

## Not done / Next

- [x] The rig, and the "before" numbers with the old orb
- [ ] The Atlas Mind in place of the orb
- [ ] Home, with Chat separate
- [ ] Onest
- [ ] Pictures looked at and fixed
