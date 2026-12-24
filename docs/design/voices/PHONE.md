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

## Not done / Next

- `tools/voices.json` and `tools/voice-samples/` are the PC side's, copied unchanged from `origin/voices-pc`; copy them again before DONE.
- First emulator run with the real voices, pictures, measurements, APK growth.
