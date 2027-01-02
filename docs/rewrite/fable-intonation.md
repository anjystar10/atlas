# R37: why Fable sounds flat, and samples to choose from by ear

King Anjy, 2026-12-30: "the voices don't seem to understand intonation". After hearing the new phone copy: "flat".
**Nothing in the app changes on this branch.** The samples are made in GitHub Actions (`.github/workflows/fable-lab.yml`,
`tools/fablelab/`) and are in `Downloads\Fable tone test`. The voice in A, B and C is Kokoro's stock voice `bm_fable`.

## Why it sounds flat

**The voice gives every line nearly the same tune, whatever it means.** Its middle pitch, today, in Hz:

| | question | good news | bad news | contrast | list | story |
|---|---|---|---|---|---|---|
| A, today on the PC | 119 | 116 | 115 | 117 | 114 | 119 |
| today on the phone | 120 | 116 | 115 | 122 | 113 | 114 |
| full-size model, nothing else changed | 126 | 120 | 119 | 126 | 118 | 120 |
| B | 131 | 142 | 103 | 137 | 118 | 116 |
| C | 136 | 147 | 105 | 140 | 124 | 122 |
| D | 162 | 159 | 141 | 143 | 140 | 129 |

The pitch does move (about 14 semitones in each line), but good and bad news move alike, and "before breakfast?" falls at the
end like a statement. Kokoro gets only sounds, punctuation and one fixed style row. Nothing tells it what a line means.

What was checked, and how much it matters:

| Suspect | Found |
|---|---|
| Question marks, commas, stress marks lost | No, in these lines: all reach the model. (A dash becomes a comma in `plainSpoken`; asterisks for emphasis are dropped.) |
| Small model against full-size | Almost the same tune: 14.5 and 14.9 semitones, question still falls |
| The style row for the length | The PC takes the row one too far (`engine.js` uses n, Kokoro's own code n - 1; the phone is right). No difference seen. Rows for longer texts made it flatter |
| Speed (0.95 on the PC, 1 on the phone) | Only the pace |
| The finish flattening loudness | Hardly: loudness spread 6.5 dB with it, 6.8 with a lighter one |
| Pieces read one by one | A little: **1.1 s of near-silence between two sentences, where 0.34 s was meant.** The model breathes out quietly and `finishPiece`'s limit is too low to cut it |
| The phone reads differently | Same sounds and stress marks for all six lines. It differs in pace, pauses, and the full finish where the PC uses half. Measured, it is as flat |

## The versions

Same six invented lines in every file, in this order: question, good news, bad news, contrast, list, story.

- **A - today**: the PC's own code on `fix-voice-delay`, unchanged.
- **A (phone) - today on the phone**: sounds from the phone's own Kotlin (`dbfffffc`), its pauses, pace and finish. Run on the PC engine, not on a phone.
- **B - livelier, same small model**: plain rules decide what a line is (yes-or-no question, good news, bad news, contrast, list, telling)
  and give it a tune. A few sums put into the model file (`patch.py`) let Atlas set the pitch and length of each sound; the network's
  weights stay as they are. Also half-second pauses between sentences and a lighter finish.
- **C - livelier, full-size model**: B with the 326 MB model.
- **D - a different voice (Teddy)**: Phonon 31M by Gradium, one of its stock British men. **Not Fable.** No rules added: it picks the tune itself.
  Of its seven British men Teddy moved most; the computer's voice comparison put him second closest to Fable (0.70, where 1 is the same voice).

## Size, memory, speed, licence

Times from one GitHub Windows machine (4 processors, 4 threads), middle of 5 tries, averaged over the six lines. His laptop will differ.

| | Download | Peak memory | First sound | Licence |
|---|---|---|---|---|
| A | 92 MB model (134 MB with the engine and dictionaries) | 467 MB | 1.13 s | Apache-2.0 (model), MIT (engine) |
| B | nothing more, if Atlas changes the file itself | as A (396 to 468 MB over runs) | 1.11 s, as A | as A |
| C | 326 MB model (about 367 MB in all) | 570 to 687 MB | **1.46 s: 16 to 29% slower than A** over the runs | Apache-2.0 |
| D | 64.5 MB model, 0.3 MB voice, 8.6 MB Python runtime | 303 MB | **0.025 s**: it sends sound while still making it | Apache-2.0 (model and voices), MIT or Apache-2.0 (runtime) |

Bad news in B starts about 6% later than in A, since it's spoken more slowly. D's time is its first 0.08 s of sound; a player will wait for
a little more. All six whole lines took 0.4 to 0.9 s each.

Licences read on: huggingface.co/hexgrad/Kokoro-82M, huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX,
huggingface.co/gradium/phonon-31m-en, huggingface.co/gradium/phonon-voices, pypi.org/project/ptts.
Looked at and left: Phonon 40M (not for commercial use), Kitten TTS 2 Mini (Apache-2.0, but no British voice named), Piper (ruled out in R21-R6).

## Proof

Final run: https://github.com/anjystar10/atlas/actions/runs/53238802067 (artifacts `samples`, `measured`, `made`).

- All five files: -22.3 LUFS, highest peak 0.794 of 1, no clipped sample, right length, sound in every line, silence after every line.
- A speech recogniser (Whisper small.en) got every word of B and C. It wrote "10km" for "ten kilometres" in A, the phone's and D.
- A, B and C are the same voice by the computer's comparison (0.96 to 0.99 to A).
- A naturalness guess (UTMOS) is level for all: 4.33 to 4.40. C's good-news line is the lowest Kokoro line, 4.04.

**Nobody has listened yet.** None of these numbers says which sounds better.

## Not known

- Whether B's tune sounds natural or put on. The rules know English only and six kinds of line.
- C's question: one measure says it rises at the end, another that it falls. B's rises in both.
- Where Phonon's stock voices come from: its page calls them "catalogue voices" and doesn't say whose recordings are behind them.
- D makes each line a little differently every time.
- Speed, memory and battery on his laptop and phone.

## Recommendation

Listen to A, B and D first. B keeps Fable and costs no speed. C adds little over B for a bigger download and a slower start: not worth it
unless his ear says otherwise. If B still sounds put on, D is the stronger road: it follows meaning by itself, is smaller and starts far
sooner, but it is another person's voice, so only he can decide that.

## Not done / Next

1. He picks by ear. Nothing is wired into the app before that.
2. If B: the rules into `desktop/voices/` and `VoicePhonemes.kt` with shared fixtures, and the model file changed on the device after its
   checksum is right (no Python there). Let the AI mark a line's mood, instead of guessing from words.
3. Whatever he picks: cut the 1.1 s gap between sentences, and the style row, on the PC. The phone has the same gap.
4. If D: ask Gradium where the voices come from, then try the runtime on the laptop and the phone.
