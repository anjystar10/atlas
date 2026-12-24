# Voices on the phone (branch `voices-phone`)

Free voices King Anjy can hear, download, choose and delete, speaking on the phone itself: no key, and no internet once downloaded.
**Atlas's present voice stays the main one** (King Anjy, 2026-12-24): an update never switches it. A voice here speaks only after he presses
Use, and Stop Using gives the old one back. Kokoro's Heart, Bella and Nicole stay in the list. No voice is put forward: the section is closed until he
opens it, his own downloads come first, the rest by name, and the list's `default` isn't used. Nothing here is approved for release.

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

- **ONNX Runtime 1.31.1 from Maven (MIT), the PC's version, not sherpa-onnx's Android library.** sherpa-onnx's library with speech in it
  links espeak-ng, which is GPL-3: Atlas would have to be GPL-3 too. The version decides the speed. George on a real ARM processor
  (Neoverse N2 server, 4 threads, no arena), time to make speech as a share of its length:

  | 1.20.1 | 1.22.0 | 1.23.2 | 1.24.3 | 1.27.0 | 1.28 to 1.30 | **1.31.1** | 1.32.0 |
  |---|---|---|---|---|---|---|---|
  | 0.46 | 0.69 | 0.69 | 0.72 | 0.75 | 0.95 (another machine) | **0.16** | 0.16 |

  1.22.0 would have been 6.3 MB smaller and too slow. The Maven file is pinned by SHA-256 (`checkOnnx` stops the build); its SHA-1 is the
  one Maven publishes. Only arm64 goes into his APK; x86_64 is for the emulator builds.
- **The memory arena stays off** (the PC keeps it on): on ARM it was only about 10 % faster and took 200 MB more (630 against 420 MB).
- **Sounds without espeak-ng**, the same way as the PC: misaki's dictionaries (Apache-2.0) and, for unknown words, Peter Reid's small
  model (Apache-2.0), whose arithmetic is written out in `VoiceGuess.kt`. Names Atlas must say right are in `VoicePhonemes.NAMES`.
- **Its own process.** A crash or a lack of memory there can't close Atlas, and ending it frees everything.
- **Only Kokoro voices.** The four Piper voices worked here too and were 15 times faster, but each was trained on a real person's recordings, so
  they left the list (R21-R6), and their code left the phone.
- **The list and the samples are the PC side's files**, unchanged. A voice's sample ("Hear") is in the app (0.5 MB for all twelve), so it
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
  sound, 20 s without loading or a later piece (the frozen process is then ended), too hot (Android's "severe"), short of memory, or it stopped. Another voice says the rest, a short message says why, Me → Voices
  shows it, and it's tried again after 10 minutes.
- **Battery and heat:** 2 to 4 threads that sleep while waiting. The process ends 60 s after the last word, or as the screen goes off,
  unless Atlas is speaking. A bot's voice memo made with the screen off uses another voice, or is left out if there is none.
- **Who gets it:** a phone with 4 GB (Android calls it 3.5 or more) and a 64-bit processor. Others
  read why, and see no Download.

## What King Anjy should measure (his phone, not an emulator)

1. Me → Voices → Download George on Wi-Fi: does it finish, and how long did it take?
2. Press Use, ask a few questions aloud, then read the line on the card: "Last time, 4.0 s of speech took 1.5 s to make." The second number
   must be clearly smaller. Also after ten minutes of talking, when the phone is warm.
3. Is there a gap between sentences? How long from the end of his question to the first word?
4. Interrupt it, take a call, unplug headphones, let an alarm ring while it speaks.
5. A day with it on: Android's battery page for Atlas, against a day before.
6. How George says his name and the names he uses. "Teach It Names" fixes one: `Anjy = AN-jee`.

## Measurements (2026-12-24)

| What | Result | Where |
|---|---|---|
| APK, arm64 only, against 0.12.5 | 43.9 MB against 29.2 MB: **14.7 MB more** (13.9 MB is ONNX Runtime, 0.4 MB the samples) | both built the same way in CI |
| George's download | 102 MB; another voice after him 0.5 MB | the list |
| Making speech, as a share of its length | 0.16 | ARM server processor, 4 threads |
| The same | 1.1 to 1.5 | emulator, 2 cores: slower than speech, so it says nothing about his phone |
| Loading the voice | 0.5 to 0.7 s | ARM server processor |
| Memory at the peak | about 420 MB | ARM server processor |
| Memory between pieces | 165 to 206 MB; none once put away | emulator |
| Going quiet when interrupted | 26 ms, and the engine drops the piece within about 15 ms | emulator |
| A frozen engine | given up on after 20 s, its process ended, the phone's voice said the same piece | emulator |
| Put away | 58 s after the last word, or as the screen goes off | emulator |

A speech recogniser (Whisper small) wrote down George's test sentences from the emulator's sound files without a mistake, "Chidinma" and "£1,250.50"
included, and all twelve voices' line. Those files came from an earlier build, with ONNX Runtime 1.22.0; the later ones weren't listened to. It shows the words are clear, not that he will like the voice.

**A smaller engine, later:** a build of the same version with only the operations Kokoro needs, optimised for size, came out at 14.0 MB unpacked
and 5.1 MB packed against 13.9 MB: the APK would grow by about 6 MB instead of 15. Its speed and sound haven't been measured (optimising for size can
cost speed), and Atlas would then build the engine itself for each version.

Pictures (emulator, dark and light): `pics/phone-dark.jpg`, `pics/phone-light.jpg`.

## Proof

- `VoicesTest` (on the computer, every push): the list, downloads against a server of its own (whole, cut, stopped, damaged, too long, 503, 404, full
  phone, http refused, links), deleting, leftovers, the rules, every row of `tools/voice-say.json`, the sounds, and that an update leaves his voice
  as it was: for every set of voices and every choice (192 cases) the answer is the one 0.12.5 gives.
- `VoicesOnDevice` (Android 13 and 14 emulators, `files-on-device.yml`): the section by real touches, the real download stopped and continued, all
  twelve voices, stopping, a frozen engine, another alphabet, a file that went bad, putting away, Delete.
- **With the protections taken out the tests fail** (branch `voices-phone-red`, never merged). On the computer, three runs: 17, 9 and
  8 tests failed. On the emulators: two downloads at once (they ruined each other's file), a frozen engine not ended, a piece called off (it ran on for
  15 s), not put away when idle or with the screen off, a file that went bad, Delete without asking, a deleted choice remembered, and another voice
  than his own taking over. The two last fixes (R18, mobile data) have
  tests that pass, on the computer and on both emulators (51677281341); their run without the fix (`voices-phone-red` 839e3a9c) was cancelled to free the
  queue, so they haven't been seen to fail. Runs: 51483386472, 51490198794, 51594833608, 51629536205, 51637005556.

## Review R21 (written for the PC), checked here

| Finding | On the phone |
|---|---|
| R1 delete after speaking | The process ends first; shared parts go before the voice's own file, so Delete stays if anything is left. Leftovers of a damaged voice get a button |
| R2 "Stopped" on voices he never pressed | Only a voice's own file counts. No Delete while anything downloads |
| R3 hung engine | 20 s to load, 8 s for the first piece, 20 s for later ones; then it's killed and the next voice says the same piece |
| R4, R9 sums, ranges, conditions | The PC's rules, step by step, held to the same file |
| R11, R14 his own voice is settled | A voice here has a setting of its own (`voice_local`); his others are never touched, so Stop Using, Delete, picking a service or turning Natural Voice off simply empty it, also after going back to 0.12.5. When it fails or is gone his own takes over first; if that is the phone's voice, nothing comes between. It never speaks unless he pressed Use, and the AI's voice setting can't choose it |
| R15 ranges of sums | The PC's one rule for a pair of amounts, and its grid of over 5,000 shapes |
| R12 a long text freezes the app | Only the first 90 letters are weighed for the first cut; words are worked out in the voice's process, piece by piece |
| R18 put away too early to answer | Its open questions are dropped with the process, so the idle check never waits for them |
| R19 mobile data | A download begun on Wi-Fi stops when only mobile data is left, and Continue asks first. The other lows wait for a later release |
| R13 a dash that ends a thought | The PC's rules and rows |
| R5 other alphabets | One word of another alphabet sends the piece to another voice; the section says "English only" |
| R6 Piper | Gone, with its code |
| R7 a test for each protection | See Proof |
| R8 licences and credits | Apache-2.0 and MIT texts in the app; "Who Made These Voices" names everyone with a licence address. |

## Not done / Next

- Nothing has run on a real phone: speed, heat, battery, gaps, calls, headphones, the alarm, and how it sounds to him (see the list above).
- A download goes on only while Atlas is running; if Android closes it, Continue picks it up. It has no notification.
- He may want to hear Kokoro's larger version; it hasn't been tried.
- Temporary branches to delete after review: `voices-phone-red`, `voices-phone-arm`.
