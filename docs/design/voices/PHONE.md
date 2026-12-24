# Voices on the phone (branch `voices-phone`)

Free voices King Anjy can hear, download, choose and delete, speaking on the phone itself: no key, and no internet once downloaded.
George (Kokoro `bm_george`) is the suggested one. Nothing here is approved for release.

## How it's made

| File | What it does |
|---|---|
| `VoicesUi.kt` | Me → Voices: Hear, Download, Use, Delete, which one is in use |
| `LocalVoice.kt` | Which voice is used, downloads, the line to the voice's process, resting after a failure |
| `VoiceStore.kt` | Reads `tools/voices.json` (packed into the app), keeps the files, fetches and checks them |
| `VoiceService.kt` | The engine, in its own process `:voice` |
| `VoiceRules.kt` | Plain rules: pieces, too slow, too little memory, trimming |
| `VoiceNumbers.kt`, `VoicePhonemes.kt`, `VoiceGuess.kt` | Written text → words → sounds |

`Voice.kt` treats it as one more voice, first in line when the user pressed Use, so stopping, audio focus and headphones are the same code.

## Decisions (2026-12-24)

- **ONNX Runtime 1.22.0 from Maven (MIT), not sherpa-onnx's Android library.** sherpa-onnx's library with speech in it links espeak-ng,
  which is GPL-3: Atlas would have to be GPL-3 too. Its two arm64 libraries are also a little bigger (20.3 MB
  unpacked, by `rewrite-p5`'s measurement, against 18.3 MB). 1.22.0 is the smallest recent
  version (6.6 MB packed; 1.32.0 is 13.7 MB). The build stops if the Maven file's SHA-256 changes (`checkOnnx`).
- **Sounds without espeak-ng**, the same way as the PC: misaki's dictionaries (Apache-2.0) and, for unknown words, Peter Reid's small
  model (Apache-2.0), whose arithmetic is written out in `VoiceGuess.kt`. Names Atlas must say right are in `VoicePhonemes.NAMES`.
- **Its own process.** A crash or a lack of memory there can't close Atlas, and ending it frees everything.
- **Piper voices too:** they are about half the size and much lighter to run, for a phone that finds Kokoro too slow.

- **The list and the samples are the PC side's files**, unchanged. A voice's sample ("Hear") is in the app (0.5 MB for all sixteen), so it
  plays before anything is downloaded and never costs data.
- **English only.** These voices read other languages as if they were English, so a reply after a question in another language, or in
  another script, goes to the voices he had before.

## What it does on the phone

- **Downloads** start only from a press. Size first; on mobile data it asks. Stopped or cut off, it goes on from there; four tries that
  bring nothing end it with a sentence. Each file is hashed whole on the phone and only then gets its name. 200 MB stays free.
- **The AI can't start, stop or delete one:** nothing outside `VoicesUi.kt` calls those functions (a test reads the source), its touches
  never reach Atlas's screens (`OwnScreen`), and its file tools can't leave a job's folder (`OwnFiles`).
- **Speaking:** the first clause alone (16 to 90 letters), then a sentence or two at a time, each made while the last one plays. The voice
  loads when he starts talking, not when the answer is ready. Stopping reaches down into the engine.
- **When it can't:** too slow (a piece takes over twice as long to make as to say, or two in a row take longer), 8 s without a first
  sound, too hot (Android's "severe"), short of memory, or it stopped. Another voice says the rest, a short message says why, Me → Voices
  shows it, and it's tried again after 10 minutes.
- **Battery and heat:** 2 to 4 threads that sleep while waiting. The process ends 60 s after the last word, or as the screen goes off,
  unless Atlas is speaking. A bot's voice memo made with the screen off uses another voice, or is left out if there is none.
- **Who gets it:** Kokoro voices need a phone with 4 GB (Android calls it 3.5 or more), Piper voices 3 GB, and a 64-bit processor. Others
  read why, and see no Download.

## What King Anjy should measure (his phone, not an emulator)

1. Me → Voices → Download George on Wi-Fi: does it finish, and how long did it take?
2. Press Use, ask a few questions aloud, then read the line on the card: "Last time, 4.0 s of speech took 1.5 s to make." The second number
   must be clearly smaller. Also after ten minutes of talking, when the phone is warm.
3. Is there a gap between sentences? How long from the end of his question to the first word?
4. Interrupt it, take a call, unplug headphones, let an alarm ring while it speaks.
5. A day with it on: Android's battery page for Atlas, against a day before.
6. How George says his name and the names he uses. "Teach It Names" fixes one: `Anjy = AN-jee`.

## Not done / Next

- `tools/voices.json` and `tools/voice-samples/` are the PC side's, copied unchanged from `origin/voices-pc`; copy them again before DONE.
- First emulator run with the real voices, pictures, measurements, APK growth.
