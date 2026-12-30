# R34: Atlas starts talking sooner (the PC)

King Anjy, 2026-12-30: "voice replies are delayed". The wait he notices is **before Atlas starts talking**.

## Shared with the phone

`tools/voice-stream.json` (written by `tools/make-voice-stream-fixtures.mjs`): what may already be said or shown of an
answer that is still being written, what happens at a tool call or when the AI drops out, and a key split over chunks.
The rules are in `desktop/renderer/instep.js` (`settled`, `showable`, `Script`) and `keyecho.js` (`maskSoFar`).

- A sentence is said once nothing that may still come can change how it reads. A question waits for the whole answer.
- While something waits for his OK, nothing is said early at all: the finished reply is said whole.
- If the finished answer isn't the one he was hearing: "Let me start again." and then all of it.

## Not done / Next

1. Reading the AI's answer as it streams (`brain.js`), and the first piece spoken early (`voice.js`): first checkpoint.
2. No gaps, words in step with the voice, timing line in Me.
3. Windows' voice removed; Daniel is the backup voice.
