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

His own case (Fable, a downloaded voice; a short answer; the voice loaded). Milliseconds from his words being written down:

| | first AI text | first sentence | voice's first sound |
|---|---|---|---|
| before, brain thinks for 6 s | 7252 | 7252 | 8163 |
| now (a spoken request asks for no thinking) | 712 | 856 | 1767 |
| before, brain doesn't think | 1252 | 1252 | 2163 |

The voice not loaded: 2411 now. It loads while he talks, stays two minutes after it was last needed, and takes about
490 MB at its peak (measured on his laptop for `docs/design/voices/PC.md`).

## Thinking models (`renderer/thinking.js`)

- A spoken request asks for no thinking, only where the service documents how: OpenRouter (`reasoning.effort: "none"`) and
  NVIDIA's own address (`chat_template_kwargs.enable_thinking: false`, Nemotron models). Any other address gets nothing.
- Refused (400 or 422), or an empty answer: asked once more without it, and that model is remembered (`alwaysThinks`).
- Typed chat keeps its thinking. Thinking is never shown or said; Me times it by itself when the service sends it.
- Not known: whether Nemotron 3 Ultra picks tools worse without thinking, and whether every OpenRouter host obeys.
  NVIDIA's model card says that with tools, the SGLang server needs thinking on to read both correctly.

## Daniel, the backup voice

King Anjy, 2026-12-30: "delete the normal computer sounding voice in atlas and replace it with Daniel".

- Windows' own voice is gone. When his own voices can't speak, or Natural Voice is off, Daniel (`kokoro-bm_daniel`) does.
  Every other downloaded voice still speaks only while he uses it (R21-R14).
- Daniel is a download he presses himself: Me, Voice, Backup Voice, and one offer when he's first needed. Without him, or
  in a language he can't say, the answer stays on the screen with one line saying why, and listening carries on.
- Memory: about half a gigabyte while loaded, gone two minutes after he was last needed. He is loaded early only when he
  is the one who'll speak, when his own voice failed in the last ten minutes, or when it hasn't come after 2.5 seconds.
- An alarm rings by itself; it never used a voice.

## Proposal (not built): start writing down before the wait is over

The wait that makes sure he has finished (1.1 to 2.8 s, longer with Give Me Time to Finish) is now the largest part he can
feel. It shouldn't be shortened. But his words could be written down *during* it, from about 0.6 s of quiet, and thrown
away if he goes on. That hides the writing down (about 0.5 to 1.5 s) completely. Cost: one more hearing for every long
pause; free with the laptop's own hearing, a request with a cloud one, so for the laptop's hearing only.

## Changelog notes

- Atlas starts talking with the first sentence of the answer, while the rest is still being written.
- The words appear on screen as they're said.
- Voices say whole sentences, so questions and lists sound right.
- Windows' computer voice is gone: Daniel is the backup, a free download in Me, Voice.
- A spoken question no longer waits for a thinking model to think first.
- Me, Voice shows how long the last reply took to start, part by part.

## Not done / Next

1. Hear it on his laptop: real delays, real loudness between pieces, the words' pace on screen.
2. Read a real streamed answer from each service once (the formats are from their documentation, tested with stand-ins).
3. A second speech engine in place of OpenAI's `gpt-4o-mini-tts` (shut down 2027-01-06) is its own job.
