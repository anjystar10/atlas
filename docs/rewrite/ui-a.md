# Desktop screens A: Chat, Log, Me, and the terminal's content (R7, branch `rewrite-ui-a`)

The native PC app's first four screens, plugged into the phase-7 shell (`rewrite-p7`) through the screen contract in
`docs/rewrite/phase-7.md` "Screens". Owner: R7 (Claude, reassigned from Antigravity on 21 December 2026).

Owns only: `rust/crates/atlas-win/ui/screens/{chat,log,me,terminal}*`, `rust/crates/atlas-win/src/screens/{chat,log,me,terminal}*`
and this file. The visual reference is the Electron app (`desktop/renderer/`: `app.js` renderAtlas / renderLog /
renderMe, `style.css`, `hud.css` `.tl-*`).

## What was built

Work in progress (see "Not done / Next").

## Proof

Not yet.

## Measurements

Not yet. Targets: streaming a reply never drops a frame (frame times measured while streaming); 0 % CPU when hidden.

## Decisions (dated)

## New concepts (for CONCEPTS.md)

## Changelog notes

## Requests from R7 (to p7, the shell)

## Not done / Next

1. Build the four screens from p7's drafts (`docs/rewrite/phase-7/drafts/`), matched to the Electron look.
