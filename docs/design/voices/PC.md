# Voices on the PC (branch `voices-pc`)

Extra, free voices King Anjy can hear, download, choose and delete. **His own voice is settled: the one Atlas has now** (2026-12-24). They run on this PC, with no key, and no internet once downloaded.

## The shared list: `tools/voices.json` (both devices read it)

- `format`: 1. New fields may be added; the ones below keep their names and meaning.
- `default`: kept for the phone, which reads it. The PC no longer uses it: no voice here is recommended over his own.
- `parts`: things several voices share. `platforms` says who needs the part: skip a part that doesn't name your platform.
- `voices`: `id` (also a safe folder name), `name`, `accent`, `gender`, `language`, `engine` (`kokoro`), `about`,
  `grade` (Kokoro's own), `sampleRate`, `needs` (ids in `parts`), `files`, `licence`, `credit`.
- `files`: `path` (the name to save under), `url` (a fixed revision), `size` in bytes, `sha256`.
- `sample`: a short clip that comes with the app, in `tools/voice-samples/` (WebM/Opus, mono): `path`, `size`, `sha256`. Made with
  this engine from the voice itself, saying the same line, so he hears a voice before downloading it, with no internet.
- A Kokoro voice file is 510 x 256 little-endian float32 (one style row per phoneme count).

## How it works (`desktop/voices/`)

| File | Job |
|---|---|
| `say.js` | Written text to spoken words (numbers, times, money, dates), then into pieces of the written text: a short first one, each next one ready in time, never cut where it changes a word |
| `g2p.js` | Words to sounds: Misaki's dictionaries, endings, words said by use ("to record", "a record"), his list of names |
| `engine.js` | Kokoro on ONNX Runtime (two files of it), pauses between pieces |
| `line.js` | The pieces waiting to be made; a stop is obeyed before the next one |
| `worker.js` | A process of its own: checks every file against the list again, loads one voice, makes one piece at a time, refuses words it has no sounds for |
| `shelf.js` | Downloads: resume, checksum, disk space, never in the program folder; a part appears only when all of it is right |
| `index.js` | The manager: one download at a time, one voice loaded, closed two minutes after it goes quiet; 20 s limits for loading and for each piece; waits for the process to end before deleting |
| `../renderer/voicesui.js` | The section in Me |

## Decisions (2026-12-24)

- **No espeak-ng** (GPL-3). Kokoro's own Misaki dictionaries (Apache-2.0) are ported to JavaScript, with Peter Reid's small network
  (Apache-2.0) for unknown words.
- **ONNX Runtime 1.31.1, only its DLL and Node binding** (32 MB, signed by Microsoft), downloaded with the first voice. 1.20 also
  demands DirectML (18 MB); 1.16 can't read the model; 1.24 was three times slower with it.
- **The memory arena stays on:** twice as fast for about 250 MB more, and the process is closed when quiet.
- **Nothing in the section looks better than his own voice** (2026-12-24): no highlighted button, George isn't first, and the text says these
  are extras. The short list is what's here, then the best by Kokoro's own grades. Stop Using goes back without deleting.
- **His own voice always comes back** (R21-R11, R21-R14). The downloaded voice in use has a setting of its own (`voiceDevice`), and nothing
  about downloaded voices ever changes his settings (`voiceEngine`, `voiceLocalOff`, `voiceNatural`). Stop Using, Delete, another service, or
  turning Natural Voice off just empty that one. So going back is right by itself, also after returning to 0.12.5.
- **One rule for every range of sums** (`pair` in `say.js`), tested on a grid of dashes, spaces, scales, signs and currencies (R21-R15).
- **Long texts are cut up gently:** other work runs between two pieces (at most about 35 ms without a break, measured).
- **Downloading isn't choosing.** A downloaded voice never speaks unless he pressed Use on it, not even when all his own voices fail: then
  Daniel does, the backup voice (R34, 2026-12-30; he took the place of Windows' voice). Atlas's AI can't choose one either. The chip "On This PC" shows once he has used one.
- **"Anjy" is said AN-jee** (like Angie), in the list he can edit. The unknown-word network guessed the same.
- **No Piper voices for now** (R21-R6): every one was trained on a real person's recordings, two on a base built from a named reader.
  This is the default unless King Anjy says otherwise. Their engine code came out too; it worked, and is in this branch's history
  (`e8893d91`).
- **When this voice can't go on** (it hangs, crashes, or the words are in another alphabet), the next voice says the reply from that
  very piece, as it was written. After a hang or a crash it's left alone for five minutes, or until he presses Use.
- **The phone says the same:** both devices are tested against `tools/voice-say.json`. Change that file together with `say.js`.
- **unpkg can't resume**, and jsDelivr refuses the package for its size. A stopped 32 MB engine file starts again; the rest carries on.

## Measurements (his laptop, i7-12700H, 4 threads, other agents running)

| What | Result |
|---|---|
| First sound, voice ready | 0.3 to 0.7 s; 1.2 to 1.4 s when the first clause is one long number |
| First sound, voice not loaded | 2.1 to 2.4 s (it's loaded while he talks or Atlas thinks, so this is rarely heard) |
| Kokoro speed | 3.3 to 4.5 times faster than speech |
| Waiting between pieces in a 24 s reply | about 0.2 s in all |
| Going quiet when interrupted | 0.2 ms; the next words after 0.4 to 0.6 s, or up to 2.7 s when a long piece was being made |
| Memory | about 490 MB at the peak in the voice process; none once closed |
| Processor | 4 of 20 threads while making speech, about a quarter of the speaking time |
| Installer | about 0.5 MB more, nearly all of it samples |

## Not done / Next

- `npm run test:voices` runs the real engine by hand (no window, no sound); CI doesn't, since the files are 134 MB.
- Not run in the app: the whole 134 MB first download in one go, a file damaged after it arrived, a really full disk, a real crash.
- A long piece being made can't be cut short, so the words after an interruption can wait for it.
- The larger versions of Kokoro haven't been compared. Only English is read properly.
