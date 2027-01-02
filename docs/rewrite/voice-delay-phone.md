# R35: Atlas starts talking sooner (the phone)

King Anjy, 2026-12-30: "voice replies are delayed, I want you to sync it to perfection". The wait he notices is **before
Atlas starts talking**. The PC's half is R34 (`fix-voice-delay`, `docs/rewrite/voice-delay.md`); the rules both follow are
in `tools/voice-stream.json`, which that branch owns.

## What was built

- **The answer is read as it's written** (`Sse.kt`, `Providers.kt`, `Gemini.kt`): Gemini, every OpenAI-style service and
  Claude. A service that can't stream answers whole, as before. Bots still ask for whole answers. An answer that breaks
  off is a failure that is tried again.
- **What may already be said or shown** (`InStep.kt`, `Pauses.kt`, `Writing.kt`): whole sentences only, never a question before
  the whole answer is known, never half a key, link, tool call or id. While something waits for his OK, nothing is said early.
- **The voice** (`SpeakStream.kt`, `SpeechOut.kt`, `Voice.Reply`): the first sentence goes to the voice at once, Gemini's and
  ElevenLabs' sound is played while it's still being made, and the pieces go into one open sound line, so nothing has to
  start between them. The next piece is asked for while about 4 to 9 s are left to hear.
- **The finish** (`AudioFinish.Live`): the same steps on sound that is still arriving. Only the overall loudness is followed as
  it goes instead of known beforehand.
- **Words in step** (`InStep.Script.written`, `Msg.shown`): screens show the reply as far as the voice has got. If no sound comes for
  2.5 s, the words are shown without it. The saved chat always holds the whole reply.
- **Times** (`VoiceTimes.kt`): eight numbers for the last reply, on this phone only; one line in Me, Voice.
- **Daniel** is the backup voice. Android's own voice (TextToSpeech) is out of the app.
- **The laptop's voice**: the Device Link stays open for the whole reply, and its answer is looked out for before the
  question is sent (a quick answer could be missed, and was then waited for for 15 s).

- **Thinking models** (`Thinking.kt`): for a spoken question OpenRouter (`reasoning.effort: none`) and NVIDIA's own address
  (`enable_thinking: false`) are asked for no thinking. Refused: asked once more without, and remembered for a day only when the
  refusal names the setting, or after three failures in a row. A model known to think has its first words held back once, until it's
  known how its thinking arrives; one that isn't known to think, and leaves thinking in the text with only its end marked, could still
  show it once.
- **Nothing is called done before it is** (`Claims.kt`, R34-R13): a sentence that says something was sent, saved or found waits for the
  end of its turn, on screen too. If a tool call follows, it isn't said, and the `say` tool refuses it. So on screen an answer
  now comes sentence by sentence; code, tables and lists still come line by line. Money and orders are caught however it's put
  ("Payment made.", "Trade executed."), and a "no" or "to" in another part of the sentence doesn't let it through (R34-R16). It's
  a list of patterns, in English only: the instruction to the AI stands in front of it, and neither is a guarantee.
- **What he asked** (`Asks.kt`, R34-R16): no list of ways to say "done" is ever complete. So when his message asks for something to be done
  (send, pay, buy, close, book, delete, set, "yes", "do it"), or a tool that can change something was called in this reply, nothing is
  said or shown before each turn is over, but for a first "On it." Before a tool only what Atlas is about to do is said ("I'll send it now.").
  In doubt it's an action. Questions, prices and explanations start early; there only the word list and the instruction stand guard, so a
  claim nobody asked for, in words the list doesn't know, can still be heard. Rows of a table are never said early.
- **A yes** answers only what a finished reply asked (`Situation.heard`, R34-R2).

## Decisions (2026-12-30)

- If the finished reply isn't the one being heard: what isn't playing yet is dropped, the sentence ends, then "Let me start again."
  and the final reply. So the last thing heard is what is on the screen.
- Words before a tool call are said the first time in a request. With Gemini, later ones that weren't asked for yet are only
  shown (0.12.6 said none of them), because its speech model allows few requests.
- Gemini waits up to 0.25 s after the first sentence, in case the whole reply is there by then: most short replies stay one request.
- If streaming speech is refused (400), the same request is made in one go before his designed voice is judged, so a
  streaming problem can never be remembered as "voice refused".
- Kept models ("refuses not to think", "puts its thinking in the text") are remembered by address and model name only.
- Daniel never rests after a slow piece: nobody is left to speak for him.
- Daniel in memory: loaded when he talks to Atlas and Daniel is the only voice left, or for ten minutes after another voice
  failed; put away after 60 s of silence. Loaded and speaking he takes up to about 420 MB (R21's figure).

- A piece ends where a sentence ends. Only a finished first sentence over 75 letters is cut, for voices that send a piece whole, at a
  strong pause, never in a question, choice, condition, contrast, quotation or list. The phone's own voices take at most 300
  letters (a question 900) at once; past their engine's limit of sounds it's cut between two words.

- **A yes counts only for what reached him** (R35-R1): a reply that asks for his OK is on the screen whole at once, and a yes answers it only
  if its asking part was in front of him (the chat, the talking screen, the small sheet, the floating panel, or uncut in the caption), or
  was said to its end, and nothing newer stands below it: not a bot's report, nor the PC's own question. Otherwise Atlas asks again.
  In the chat, a request that doesn't fit above the keyboard counts once every part of it was on the screen, in any order, as he scrolled
  (R35-R9). What lies behind the "Ask Atlas" bar isn't on the screen. How fast he scrolled isn't judged. If the message is laid out anew
  (the phone is turned), he has to look again. On the floating panel, the talking screen and the small sheet it still has to be in view at
  once, or said to its end.
- **What he adds while Atlas works** (R35-R2) stays in the chat and goes once: by itself when the voice is done with the reply or was
  silenced (if he's just opened the microphone, with what he says), and after Stop only with his next message. Stop starts nothing.
  They stay the same chat message when they're sent, so the PC gets no second copy; two or more become the last of them (R35-R10).
- A tool call that was cut short is refused and asked for again, from Claude and the OpenAI-style services (R35-R8).

## Proof

`InStepTest`, `SpeakStreamTest`, `SseTest`, `AudioFinishTest`, `VoiceFixTest`, `VoicesTest`; on Android itself
`SpeakOnDevice` and `ConversationOnDevice` (the real conversation and its voice, with a pretend Gemini on the phone; `files-on-device.yml`).
The last one fails on `2b681245` in 7 of its checks: branch `fix-voice-delay-phone-red2`; its checks for R35-R9 to R11 on `0cd54068`: branch `fix-voice-delay-phone-red3`. The same tests on 0.12.6's behaviour fail: branch `fix-voice-delay-phone-red`.

## Measurements

**Simulated** (`SpeakStreamTest`, printed by `check.yml`): a pretend AI that thinks for 0.9 s and writes 400 letters a second, and a
pretend voice service that needs 0.5 s to begin and makes speech 4 times faster than it plays. The same for both columns.

| Part of the wait, short reply (152 letters) | 0.12.6 | Now, Gemini | Now, laptop's voice |
|---|---|---|---|
| Making sure he has finished (`Speech.Pace`) | 1.1 to 2.8 s | the same, on purpose | the same |
| Writing his words down | not touched | the same | the same |
| The AI's first words | 0.90 s | 0.90 s | 0.90 s |
| Something can be said (0.12.6: the whole answer) | +0.35 s | +0.10 s | +0.10 s |
| The voice's first sound arrives | +2.93 s | +0.77 s (0.25 s of it waiting for the rest) | +1.32 s |
| Playback starts | +0.06 s | +0.05 s | 0 s |
| **First sound after his words are written down** | **4.24 s** | **1.82 s** | **2.32 s** |

A long reply (about 1,000 letters): first sound 6.36 s before, 1.72 s now (laptop 3.00 s). Longest gap 3.47 s before, 0 s now.

**A voice on the phone** (Fable, George, Daniel: one engine). By R21's measurement on a phone-class processor: speech made 6 times faster
than it plays, 0.6 s to load. Short reply, first sound: 1.84 s before and 1.59 s now when it's loaded; 2.44 s before and 1.59 s now
when it isn't, because it now loads while the AI thinks (before, only when the microphone opened). His phone's own speed isn't known.
On the emulator (2 cores, about 6 times slower than that processor), real engine, first sentence "The meeting is at nine.", from asking to
the first sound: 4.0 to 6.7 s with loading, 2.9 to 3.3 s loaded; 187 to 194 MB in memory after a piece. The first piece is now a whole sentence, so
the voice gets its tune right: with a long first sentence that costs time (each 10 letters are about 0.1 s on that processor).
It stays loaded for 60 s after the last word, or until the screen goes off; 165 to 206 MB between pieces, about 420 MB at the peak (R21).

By the length of the first sentence (the same voice, loaded; ms to the first sound, simulated):

| letters | 37 | 62 | 80 | 116 | 161 | 198 |
|---|---|---|---|---|---|---|
| 0.12.6 (cut at the first comma) | 1581 | 1958 | 1919 | 1968 | 3305 | 3766 |
| now (whole sentences) | 1382 | 1758 | 2008 | 1770 | 2356 | 3566 |

116 and 161 have a strong pause to cut at; the others are said whole.

**A thinking model:** all of its thinking comes on top of every column above. For spoken questions it's now asked not to think
(OpenRouter, NVIDIA). How long his took hasn't been measured: Me, Voice now shows it.

**On an emulator (Android 13 and 14), the real sound line** with a pretend voice: first sound 0.4 to 0.9 s, no gap between
pieces, Stop within 2 ms, and the reply lasts as long as it should at 0.86 speed.

**Requests:** a reply that is whole within 0.25 s of its first sentence is one request, as before. Otherwise one more at most than 0.12.6
for short and long replies alike (short 1 → 2, long 2 → 2 in the simulation), plus one for the first words before a tool.

**The words on screen** in the simulation: at most 0.4 s ahead of the voice and 0.16 s behind it.

## Not in R35: writing his words down during the wait

It moved to a branch of its own (R34-R12: a quiet "not that one" after a pause was dropped on the PC). On the phone the laptop's
hearing is reached through the Device Link, so each pause would send the recording through the cloud relay again.

## Changelog notes

- When you ask a question, Atlas starts talking with the first sentence of its answer, while the rest is still being written.
- When you ask it to do something, it waits until that turn is over before it says how it went.
- The words appear on screen as they're said.
- Voices say whole sentences, so questions and lists sound right.
- Android's computer voice is gone: Daniel is the backup, a free download in Me, Voices.
- A thinking AI answers spoken questions without thinking first, where its service allows that.
- Me, Voice shows how long the last reply took to start, part by part.

## Not done / Next

1. Nothing here was heard by a person, and no real service was called: first replies on his phone should be looked at in
   Me, Voice ("Last reply: …").
2. Added words that Atlas hadn't read when the app was closed stay in the chat but aren't sent any more (R35-R10). The waiting list is
   only in memory. Keeping it on disk isn't small: it would have to be sure, after a crash, that they hadn't gone out already.
3. Added words that Atlas had read for a step that was then stopped or failed aren't sent again (R35-R10), on purpose: it may already have
   acted on them, and sending them again could do it twice. They stay in the chat, and he can say them again.
4. The deletion noted for the PC when two or more added messages become one hasn't been tried against a real sync.
