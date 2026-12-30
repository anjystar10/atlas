# R34: Atlas starts talking sooner (the PC)

King Anjy, 2026-12-30: "voice replies are delayed". The wait he notices is **before Atlas starts talking**.

## Shared with the phone

`tools/voice-stream.json` (written by `tools/make-voice-stream-fixtures.mjs`): what may already be said or shown of an
answer that is still being written, what happens at a tool call or when the AI drops out, and a key split over chunks.
The rules are in `desktop/renderer/instep.js` (`settled`, `showable`, `Script`) and `keyecho.js` (`maskSoFar`).

- A sentence is said once nothing that may still come can change how it reads. A question waits for the whole answer.
- While something waits for his OK, nothing is said early: the finished reply is said whole. If a request comes up in the
  middle of an answer, the whole sentences the voice already had are still said, and nothing more until the reply is
  finished. A question is never said early, whole or in part, whether or not anything waits. And a yes answers nothing
  until a finished reply has put the question to him: not one still being written, stopped or failed.
- If the finished answer isn't the one he was hearing: "Let me start again." and then all of it.

- A piece ends where a sentence ends, so the voice gets the tune right (King Anjy, 2026-12-30). Only a first sentence of
  more than 75 characters is cut (for voices that send nothing until a piece is all made), at a strong pause, and only once
  it's finished; never in a question, choice, condition, contrast, quotation or list
  (`renderer/pauses.js`). An opener under 25 characters ("Sure.") waits up to 0.4 s for the next sentence.
- A question stays whole for a downloaded voice up to 400 spoken characters (cloud voices: 900 written). A longer one is
  still cut inside: the model can't take much more at once (R34-R6).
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

### Nothing is called done before it is (review R34-R13)

Words before a tool call are heard while the tool runs, so "I've sent it" could come before the thing was tried. Three guards:

- **Wording** (`manner`): call the tool first, with nothing before it or only what Atlas is about to do; never say
  something is done, sent, saved, found or true before the result shows it.
- **Code** (`renderer/claims.js`): a sentence that says something was done or found isn't said or shown early. It waits for
  the end of its turn. If a tool call follows, it and what comes after it aren't said at all.

On screen, an unfinished sentence isn't shown either, since its end may make it such a claim: answers now appear sentence by
sentence, no longer word by word, when nothing is read aloud. On screen,
lines of code and table rows are never claims, and in a list only a whole statement is ("I've saved it", not "Saved
searches"); what is spoken early stays strict. It knows English only. When in doubt it holds back ("The
meeting was moved to ten" waits too).

- **What he asked** (`renderer/asks.js`, review R34-R16): the first two depend on how Atlas words it, and no list of ways to
  say "done" is ever complete. So if his message asks for something to be done (send, pay, buy, close, book, post, delete,
  set, change, or "yes" and "do it"), or a tool that can change something has run in this reply, nothing is said or shown
  before each turn is over. In doubt it counts as an action.

**Held, in a reply to an action:** everything until its turn is over, but for a first line that says nothing yet ("On it.").
Before a tool call only what Atlas is about to do is said ("I'll send it now."), up to the first comma, dash or "and"; any
other words are dropped. The AI is told so, for typed requests too, and to put warnings and questions in its finished reply.
A warning about deleting or money that he wasn't given comes under the finished reply ("Before I did this: ..."), added after
the approval step, so a yes is never about it.

**Not held:** replies to questions, prices and explanations start early. There only the list and the wording stand guard. So if
Atlas claims something nobody asked for, in words the list doesn't know, before any tool has run, it can still be heard. A
request the rule takes for a plain question is in the same place: money, trade and sending words count anywhere in a question,
but not in "how do I", "did I" and "should I". Sentences about money with a word of an outcome in them
wait in any reply ("Bitcoin closed at $64,000" too), as far as the list knows the words. Table rows are never said early.

First sound for an action, in ms (simulated; the tool answers at once):

| reply, Fable | 0.12.6 | now |
|---|---|---|
| "Done. Your reminder is set for six tomorrow.", quick AI | 1621 | 1621 |
| the same, slow AI | 3749 | 3749 |
| 89-character first sentence with a strong pause, quick AI | 2785 | 2785 |
| 133-character first sentence with nowhere to stop, quick AI | 2879 | 4237 |
| "I'll set that now." before the tool, quick AI | 1681 | 1081 |

With a cloud voice every one of these starts 0.9 to 3.5 s sooner than in 0.12.6. The one that starts later is the choice made
above: a long sentence is said whole.

What still shows late (R34-R18): after a sentence like "I found three flights", the rest of a typed answer appears only once
all of it is written. So does Chinese or Japanese, whose full stop has no space after it, until a new line. And some ways of
saying "done" will always get past a list of patterns; the wording is the first guard.

First sound with Fable in ms, simulated; the first sentences are about the same length:

| answer | ordinary first sentence | one that says it's done |
|---|---|---|
| one or two short sentences, quick AI (80 tokens a second) | 861 | 897 |
| three sentences, quick AI | 1546 | 1792 |
| three sentences, slow AI (17 tokens a second) | 2874 | 4176 |
| about 1,100 characters, quick AI | 1511 | 4589 |
| about 1,100 characters, slow AI | 2779 | 18589 |

So a long answer that opens with "I found three flights" waits until all of it is written. Spoken answers are asked to be
three sentences at most.

### What a longer first sentence costs with Fable (review R34-R3)

Whole sentences sound right but take longer to make. First sound in ms (simulated: voice loaded, brain doesn't think):

| first sentence | 0.12.6 | first version (`83804c64`) | now |
|---|---|---|---|
| 41 characters | 1780 | 1564 | 1564 |
| 81, with a strong pause | 1900 | 1684 | 1684 |
| 128, with a strong pause | 2491 | 3382 | 2311 |
| 177, with a strong pause | 2974 | 4401 | 2770 |
| 240, with a strong pause | 3523 | 3901 | 3307 |
| 85, nowhere to stop | 2698 | 2482 | 2530 |
| 133, nowhere to stop | 2342 | 3483 | 3507 |
| 186, nowhere to stop | 2510 | 4585 | 4633 |
| 258, nowhere to stop | 2726 | 6087 | 6099 |

So a long sentence with nowhere to stop still starts 1 to 3 s later than in 0.12.6, which cut it between two words. For
that, spoken answers are now asked to open with a short, complete, useful sentence (`manner`): under about twelve words is
40 to 70 characters, 1.6 to 2.2 s. Whether his brain does that every time can only be seen in use.

Decided 2026-12-30: the cut at a strong pause is allowed from 75 characters, on both devices (100 made the 81-character
case 2398).

**Next, if he still finds it slow** (he judges the tune by ear first):

1. More of the processor for the first piece only (8 threads, not 4). Free, but the gain has to be measured on his laptop
   when he isn't using it.
2. Cut at an ordinary comma too. The voice reads a comma as "not finished", so the tune may be near enough. By ear.

Later, perhaps: the graphics card. It needs another engine file (about 18 MB) and competes with the laptop's hearing.

## Thinking models (`renderer/thinking.js`)

- A spoken request asks for no thinking, only where the service documents how: OpenRouter (`reasoning.effort: "none"`) and
  NVIDIA's own address (`chat_template_kwargs.enable_thinking: false`, Nemotron models). Any other address gets nothing.
- Refused (400 or 422), or an empty answer: asked once more without it. It's remembered for a day (`mustThink`) when the
  refusal's own message names the setting, or after three failures in a row; one hiccup is not remembered.
- Some hosts leave the thinking in the text with only its end marked. A model known to think has its first words held back
  once, until it's seen how its thinking arrives (`thinkForm`), so that very first answer starts later. A model that isn't
  known to think, and does this, could still show its thinking once.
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

## Writing down before the wait is over: its own branch

`fix-early-hearing` has it. A soft "not that one" after a pause could be dropped and his "yes" counted (R34-R12, high), so
it isn't part of this one.

## Changelog notes

- When you ask a question, Atlas starts talking with the first sentence of the answer, while the rest is still being written.
- When you ask it to do something, it waits until that turn is over before it says how it went.
- The words appear on screen as they're said.
- Voices say whole sentences, so questions and lists sound right.
- Windows' computer voice is gone: Daniel is the backup, a free download in Me, Voice.
- A spoken question no longer waits for a thinking model to think first.
- Me, Voice shows how long the last reply took to start, part by part.

## Not done / Next

1. Hear it on his laptop: real delays, real loudness between pieces, the words' pace on screen.
2. Read a real streamed answer from each service once (the formats are from their documentation, tested with stand-ins).
3. A second speech engine in place of OpenAI's `gpt-4o-mini-tts` (shut down 2027-01-06) is its own job.
