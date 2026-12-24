# How Atlas hears: steps 1 and 2 (board item R22)

Branch `hearing`, from `v125` (0.12.5). Not approved for release. Shared cases: `tools/hearing-fixtures.json`, run by
`desktop/test/hearing.test.mjs` and `HearingTest.kt`.

## What was wrong, and what it does now

| Before (0.12.5) | Now |
|---|---|
| "Okay at last we can…" became "Okay Atlas, we can…"; "alas" too | Real words are only read as the name after "hey", "hi" or "yo" and before a request ("hey at last what's the time"). Non-words ("atlus") always are |
| After the wake word, "Less than fifty dollars" lost "Less" | Dropped only when a request follows ("less, set a reminder") |
| A short "Okay" was thrown away | Kept, unless the engine itself was unsure of it |
| An unsure yes counted | It approves nothing, wherever a yes is decided: `answer_approval`, approve all, always, autonomy level, budget, a bot's question. Atlas asks again and names the request |
| A bot's budget question answered through the `bots` tool was never checked for a yes at all | It goes through the same checks |
| The phone's own recogniser never said how sure it was, so an older value was used | Its score is read; words it was cut off in are unsure |
| Recording stopped at 60 s | 10 minutes, in overlapping pieces; he's told a minute before and at the end |
| All services failing lost the recording | Tried again after 2 s and 5 s, then kept 30 minutes: Try Again or Delete |
| "Listening…" before the microphone was open | Only with the first sound that arrives |
| Cancel on the PC still sent the sound | It sends nothing |

## What counts as unsure

- **Whisper (Groq, OpenAI's `whisper-1`):** any part with an average log-probability under -0.7, probably no speech, or
  repeating itself. By the worst part, not the average.
- **OpenAI's newer models:** `include[]=logprobs` gives a score for each word; any word under -0.7. If an account refuses
  that field, the request is sent again without it and the result counts as "no score".
- **Gemini:** a bad `avgLogprobs` counts as unsure. A good one doesn't count as sure: it scores the text it wrote, not
  its hearing, and not every model gives it.
- **The phone's recogniser:** under 0.5 unsure, 0.8 and up sure, otherwise no score.
- **No score:** only a short plain yes counts ("yes", "yes, go ahead", "approve it").
- **Two engines** (Whisper was unsure, so the next one listened): a yes only one of them heard is unsure.
- **A kept recording** is always unsure: a yes said earlier never approves what is asked now.
- Spoken words that aren't exactly the ones just heard are unsure too, so a future caller that forgets to say fails safe.

## Known limits

- The phone's own recogniser decides for itself when to stop, so long talk needs a speech service's key. It gives no
  sound to keep either.
- Leaving the screen or pressing Cancel while words are being written down still drops them.
- An unsure *request* ("send Tunde fifty") is not blocked by code: the AI is told to check, and whatever always asks
  still asks. Standing permissions he gave earlier still apply to it.
- With an engine that gives no score, "always", "approve all" and a bolder autonomy level need a tap or typing.
- An unsure OpenAI result doesn't ask a second engine, because step 2 mustn't change which engine is used.

## Not done / Next
- Nothing left in steps 1 and 2. Steps 3 to 9 aren't started.
- No emulator run (0.12.5's release had the runners). To check on his devices: a real microphone, real services, the
  look of the bar (PC) and the sheet (phone).
