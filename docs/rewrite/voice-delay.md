# R34: Atlas starts talking sooner (the PC)

King Anjy, 2026-12-30: "voice replies are delayed". The wait he notices is **before Atlas starts talking**.

## Shared with the phone

`tools/voice-stream.json` (written by `tools/make-voice-stream-fixtures.mjs`): what may already be said or shown of an
answer that is still being written, what happens at a tool call or when the AI drops out, and a key split over chunks.
The rules are in `desktop/renderer/instep.js` (`settled`, `showable`, `Script`) and `keyecho.js` (`maskSoFar`).

- A sentence is said once nothing that may still come can change how it reads. A question waits for the whole answer.
- While something waits for his OK, nothing is said early at all: the finished reply is said whole.
- If the finished answer isn't the one he was hearing: "Let me start again." and then all of it.

- A piece ends where a sentence ends, so the voice gets the tune right (King Anjy, 2026-12-30). Only a first sentence of
  more than 200 characters is cut, at a strong pause, never in a question, choice, condition, contrast, quotation or list
  (`renderer/pauses.js`). An opener under 25 characters ("Sure.") waits up to 0.4 s for the next sentence.
- "?", "!" and "…" reach every voice as written ("..." used to become one full stop).

## Simulated (`desktop/test/voicesim.mjs`: made-up delays, real `brain.js` and `voice.js`)

`node test/voicesim.report.mjs`; with `VOICE_SIM_ROOT=<an older renderer folder>` for what it was before.

## Not done / Next

1. Words on screen in step with the voice; the HUD's terminal; the timing line in Me. (Done: streaming, the early first
   piece, pieces made ahead, times kept in the `voiceTimes` pref.)
2. A check of streaming and the sound card in the real Electron (`test/page.e2e.js`).
3. Windows' voice removed; Daniel is the backup voice.
