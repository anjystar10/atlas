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

## After the first review (R22-R1 to R22-R8)

- **R1:** a sound with under 0.7 s of voice is never better than "no score", so a cough written down as "Okay" approves
  nothing. The word stays; a short "yes" still counts.
- **R2:** a piece with under 150 ms of voice isn't sent, and each piece is tidied by its own voiced time.
- **R3:** Escape and leaving the HUD cancel; Cancel is looked at before every piece, engine and second request.
- **R4:** Delete on a kept recording must have been seen for 0.7 s, on both devices, and the AI's touches can't press it.
- **R5:** each guard was removed in turn on the PC, and a test failed each time. On the phone the deciding is in
  `HearWrite.kt`, without Android, so `HearingTest` really runs it.
- **R6:** unsure when only the second engine heard a yes, "always", "all" or a level; a no only the first heard is kept.
- **R7:** a yes with a refusal or a doubt beside it is no yes, typed too ("yes but not that one", "ok abeg no", "okay
  leave it", "oya leave am", "alright forget it", "yes, maybe"): `crew.js`, `Crew.kt` and the Rust `consent.rs`, held
  together by `tools/bots2-fixtures.json`. The same words typed to a bot that asks for more budget stop it.
- **R8:** trying again sends only the pieces still missing. When Atlas opened the microphone itself, a pause of a second
  ends it after three minutes, and half a second after four. What was said while Atlas worked never pushes out a
  recording that waits for him. On the phone an alarm deletes after 30 minutes, also while it sleeps.

## After the second review (R22-R9)

A yes that refuses a part is no yes, in the same three copies: any refusing word after "but" or "though" ("yes but skip
that one"), "except", "apart from" and "later", and a part of the sentence that starts by leaving something out,
whoever it names ("yes, leave the rest", "yes, forget Bob", "send it and not to Bob"). Atlas asks again; a tap still
counts. "Not a problem", "leave a message" and "and don't forget to cc John" stay a yes. The cost: "yes, skip the
intro" or "okay, talk later" is asked again too. Still a yes: "only the first one", which names no refusal.

**R22-R11:** a no counts on any line he typed, not only the first ("Yes!", then "Actually no"); quoted lines and code
don't count, and a yes still counts on the first line only. So a yes with an email pasted under it that holds a "no" is
asked again. **R22-R10:** "everyone but Bob", "to Anna not Bob", "without", "excluding", "instead", "unless", "skip"
anywhere, "leave Bob out", "I won't include Bob", "make you no send", "comot", "in a bit", and "yes, tomorrow" on its own
("yes, book it for tomorrow" stays a yes). To a bot that asks for more budget these newer words mean stop only beside a yes; R22-R9's always do.
Still a yes: "sure, why not", "I don't mind", "not a problem". The cost: "yes, send it without asking me" is asked again.

`pc-bar.png`: the real bar and styles; the page behind it is a stand-in. `phone-sheet.png`: the real sheet, on an emulator.

## Known limits

- The phone's own recogniser decides for itself when to stop, so long talk needs a speech service's key. It gives no
  sound to keep either.
- Leaving the screen or pressing Cancel while words are being written down still drops them.
- An unsure *request* ("send Tunde fifty") is not blocked by code: the AI is told to check, and whatever always asks
  still asks. Standing permissions he gave earlier still apply to it.
- A television with no pause of half a second at all can still hold the microphone for ten minutes, as can one that is on
  while he starts the talk himself.
- After the phone restarts there is no alarm: an old recording goes when Atlas next starts (it can't be opened before).
- With an engine that gives no score, "always", "approve all" and a bolder autonomy level need a tap or typing.
- An unsure OpenAI result doesn't ask a second engine, because step 2 mustn't change which engine is used.

## Not done / Next
- Nothing left in steps 1 and 2. Steps 3 to 9 aren't started.
- To check on his devices: a real microphone, real services and their scores, and the look of the bar and the sheet.
