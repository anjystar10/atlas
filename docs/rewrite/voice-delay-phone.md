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

## Decisions (2026-12-30)

- If the finished reply isn't the one being heard: what isn't playing yet is dropped, the sentence ends, then "Let me start again."
  and the final reply. So the last thing heard is what is on the screen.
- Words before a tool call are said the first time in a request. With Gemini, later ones that weren't asked for yet are only
  shown (0.12.6 said none of them), because its speech model allows few requests.
- Gemini waits up to 0.25 s after the first sentence, in case the whole reply is there by then: most short replies stay one request.
- If streaming speech is refused (400), the same request is made in one go before his designed voice is judged, so a
  streaming problem can never be remembered as "voice refused".
- Daniel never rests after a slow piece: nobody is left to speak for him.
- Daniel in memory: loaded when he talks to Atlas and Daniel is the only voice left, or for ten minutes after another voice
  failed; put away after 60 s of silence. Loaded and speaking he takes up to about 420 MB (R21's figure).

## Proof

`InStepTest`, `SpeakStreamTest`, `SseTest`, `AudioFinishTest`, `VoiceFixTest`, `VoicesTest`; on Android itself
`SpeakOnDevice` (`files-on-device.yml`). The same tests on 0.12.6's behaviour fail: branch `fix-voice-delay-phone-red`.

## Measurements

See the end of this file once CI has run.

## Not done / Next

1. CI on the final commit; an emulator run.
2. Nothing here was heard by a person, and no real service was called: first replies on his phone should be looked at in
   Me, Voice ("Last reply: …").
