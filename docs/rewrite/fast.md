# R42: the shortest wait before Atlas's first word (branch `atlas-fast`)

King Anjy, 2027-01-02: "improve latency to the absolute max". Branch from `atlas-one` `111c97c8` with `atlas-one-pc` `f6435d44` joined in.
His case: NVIDIA Nemotron 3 Ultra on NVIDIA's own address, the voice Fable on the device, an OPPO phone and a Windows laptop, in Lagos.

**What can be promised: on the PC, after a pause, about 0.4 s sooner, probably more.** That part is the network's and was measured. Everything else below is either assumed, and says so, or not measured at all.

## What was slow

| Part | Before | Why |
|---|---|---|
| The line to NVIDIA, PC | a new one for nearly every question: 0.4 to 0.55 s. Measured from his laptop without a key: 635 to 854 ms on a new line, 248 to 285 on an open one | Node's fetch lets a line go after four seconds unless the service names another time, and NVIDIA names none. An answer that ends with `[DONE]` closed it at once. Only HTTP/1.1 |
| The line to NVIDIA, phone | **was already used again** between questions close together (one line for three questions, on the emulator). NVIDIA lets a quiet line go after 30 to 75 s, so the first question after a pause paid for a new one | nothing opened it ahead |
| The size | every question took all tools and all instructions along | nothing chose |
| Nothing could be remembered by a service | the time, the brief and the Log stood in the middle of the instructions | in Nemotron's own template the tool list stands *after* the instructions, so a changed minute made all of it new |
| Gathering | one thing after the other, files read in the request's way | |
| Reading tools | one after the other | |

## What was built

**Rust decides, once** (`rust/crates/atlas-rules/src/fast.rs`, reached by both apps through the one entry they already use): which tools and parts of the
instructions go along, how what was left out comes back, how the facts of the moment are marked, which service is documented to remember, which tools may
run side by side, when a line is opened ahead, and the sentence in Me, Voice. Kotlin (`Fast.kt`) and JavaScript (`renderer/fast.js`) gather facts and make the calls.
**If Rust can't answer, everything is sent in the old order**: there is no second copy of these rules.

1. **Less is sent.** Every tool belongs to a group (trading, email, this device, the other one, bots, files …). His words pick the groups, generously. Everything goes when
   something waits for his OK, when nothing says what a request is about, in a language these words don't cover, or when he points at something unseen ("do it again").
   - **Left out wrongly?** One small tool, `more_tools`, names what was left out and brings it with the next step. A tool the model calls although it was left out is *not run* on guessed
     details: it comes back with its description, and the model calls it properly. Either way the price is one more round to the service, and only then. All calls of a turn are held against what
     was left out when that turn was sent, so a second call doesn't run because the first one brought its group (FAST-R2).
   - **Never left out:** honesty, accuracy, what must wait for his OK, never delete, no passwords, whose words count, `answer_approval`, reminders, memory, the web search.
2. **What stays the same comes first.** Instructions and tools are the same letter for letter between requests. The time, the brief and the Log stand in front of his words in
   the last message, in a block marked as the app's own. **Only facts stand there**: every rule about them (what asks him first, how a request is shown, what
   the last update changed about his yes) stands in the instructions, in the part that always goes (`BRIEF_RULES`, `Situation.RULES`; `tools/fast-fixtures.json` lists the sentences, and a test on each device fails when one
   lands in the block: FAST-R1). Saved memories stay in the block, named there as his own wishes. Quoted text inside it can't open or close the block, and neither can a page, an email or a file outside of it (FAST-R5). His yes is still judged by the app's own code from what he typed or said,
   which never sees this block.
   - In the middle of a request only what changed is told again, behind the last tool's result; something that no longer waits is said too.
   - Earlier messages drop out sixteen at a time, not one by one (40 to 55 go along; it was 48).
3. **The line is opened while he speaks or types,** with a bare `HEAD /`: no key, no path, nothing of his words. NVIDIA's load balancer answers that itself (404 from `awselb`), so it never reaches the AI service and can't
   count to his 40 a minute. At most once in half a minute, when he begins and at a pause in a long talk: nothing runs to keep a line alive. On the PC the calls to the AI now go through Electron's own network
   code (Chrome's): lines stay open for minutes and speak HTTP/2, which NVIDIA offers. **Only the AI's calls**: sync, the Device Link and everything else stay on Node's.
4. **Gathering runs side by side,** the bots' file list is read while he speaks and never waited for longer than 0.15 s. What waits for his OK is always read afresh.
5. **Tools that only read run side by side** (searching, reading pages, the Log). The calendar and the contacts run alone: the first time they ask for Android's permission, and only one question can wait (FAST-R6). Anything that acts, every trading and email tool, and every connection's tool runs alone.

## What the services document (read on 2027-01-02)

| Service | Remembers the beginning of a request? | What Atlas does |
|---|---|---|
| **NVIDIA's own address** | **Nothing documented.** The answer's own counts don't say either. Only for servers you run yourself is there a switch ([NIM](https://archive.docs.nvidia.com/nim/large-language-models/1.13.0/kv-cache-reuse.html)) | counts on nothing: sends less. The steady order costs nothing and helps if it does |
| Claude | yes, marked with `cache_control` ([docs](https://platform.claude.com/docs/en/build-with-claude/prompt-caching.md)). It keeps a processed form of the instructions and the chat in memory for five minutes, each use starting the time again; the text itself isn't stored | marks the end of the instructions and of the chat so far. **Costs:** writing it is 1.25 times the normal price, reading it a tenth. One question by itself costs a little more, a second within five minutes much less |
| Gemini, OpenAI, Groq (gpt-oss), Cerebras, DeepSeek, xAI, Fireworks, Mistral, Z.AI, OpenRouter | yes, by itself | the steady order; the field each names for finding the same machine again (`prompt_cache_key`, OpenRouter `session_id`) with a random word of this run |
| Cohere, OVHcloud, SambaNova, one he added | no, or not for every model | nothing |

Cerebras remembers by itself and says that the field may be left out ([docs](https://inference-docs.cerebras.ai/capabilities/prompt-caching), read on 2027-01-02); whether every model and account takes it isn't said there, so Atlas doesn't send it. A question never
fails over a field that is only a hint (FAST-R8).

For a service that remembers, what was sent isn't taken out again for five minutes: a shorter list would be a new one to it.

## What the line trusts, and what opening it tells (FAST-R7, FAST-R8)

- **Opening the line tells the service one thing:** that somebody at this address has begun to type or talk, also when he then sends nothing. No words, no key, no account.
- **Chrome's network code would trust more than Node's did**: Windows' own proxy setting, and every certificate authority in Windows' list, where some antivirus programs and companies put their own so that they can read what goes over secure lines.
  Decided: **the new line takes neither.** No proxy, and only authorities that are publicly known. What it refuses goes to Node, which decides as it always did, and for ten minutes that service isn't tried here again. A CI job on Windows plants such an
  authority and a dead proxy setting and checks this (`tools/fastbench/trust.js`). The price: behind a company's proxy Atlas reaches no AI service, as before.
- **A line that is gone.** If the service dropped it while he was quiet, Chrome notices at the next question and opens another; the question is answered once (bench, `gone.dropped`). When the PC wakes from sleep Atlas lets go of every line, because a dead one may not show it
  (`gone.slept` tests the letting go; a real sleep was not tried). If a line breaks in the middle of an answer, he is told the same as before, never one of Chrome's own error names.

## The end of speech (PC, with the laptop's own hearing)

Atlas waits 1.3 s of silence before he counts as finished, later 1.1 to 2.8 s by his own pace, 2.2 to 4.5 s with "Give Me Time to Finish". The sound alone can't say more.
Now, in that silence, the laptop's own hearing writes down what he said so far (nothing leaves the laptop). If that is a **whole question**, the wait ends at 0.9 s, or at his usual pause plus
0.25 s once his pace is known (never under 0.7 s).

- It stays as it was for: a request to do something, a yes or a no, fewer than four words, a sentence that ends on "and" or "the", two questions in a row, "Give Me Time to Finish", a microphone Atlas opened by itself, and **whenever something waits for his OK**.
- **Early listening can't get in the way of his recording (FAST-R3).** Never more than one is unfinished. The laptop's hearing lets it use the graphics card only while that has nothing else to do, and breaks it off at the next word when a real recording comes. If it
  fails, nothing changes: no rest for the laptop's hearing, no cloud, only the usual wait. And when the hearing is busy with a real recording (the phone's are written down here too), Atlas asks it again for up to 15 s instead of sending his words to the cloud at once.
- The early words are used only for this. What counts is written down afresh from the whole recording, so a soft "not that one" in the pause isn't lost (the reason `fix-early-hearing` was held back, R34-R12).
- **The phone and cloud hearing keep their wait.** His words would have to be sent out before he has finished, and he said no to that.

## Answers without the AI

The time, the date, the day, the year, and on the phone "set a timer for ten minutes", when that is all he said and nothing waits for his OK. The timer goes through the same door as when the AI
starts one; if it doesn't work, the AI gets the request. Everything else goes to the AI, his settings too: they're being rebuilt on `self-settings`.

## Quick Answers: a smaller model for simple questions (built, **off**)

A switch in Me, Brain on both devices. On, a short question of general knowledge goes to `nvidia/nemotron-3-super-120b-a12b` instead of Ultra: the same service, the same key. Rust decides (`smaller`):
never while something waits for his OK, never a follow-up, never anything that calls for a tool, and not when a word points to him, money, trading, messages, health, law or today. **That last part is a list of words and can miss one** (it has the common medicines, illnesses and poisons since
FAST-R4), so the switch promises "most questions", and says to leave it off for anything that matters. The smaller model runs
no tool: when it reaches for one, or fails, Ultra answers.

| | Ultra (now) | Super |
|---|---|---|
| General knowledge (MMLU-Pro) | 86.8 | 83.7 |
| Following instructions (IFBench) | 81.7 | 72.6 (perhaps not the same version of the test) |
| Words per second at other hosts (Artificial Analysis) | 159 tokens | 214 tokens |
| Time to its first word at NVIDIA | not published | not published |

**The risk in plain words:** about three more wrong answers in a hundred on hard knowledge questions, and it follows the style instructions less surely. NVIDIA publishes no scores for either *without* thinking, which is how
spoken questions are asked. **Recommendation: leave it off** until Me, Voice shows that the service's first sign is the largest part of his wait. Then try it for a day.

## The first sound (looked at, left as it is)

- Sending half of an unfinished sentence to the voice would save 0.2 to 1.5 s, but a sentence not yet whole may still turn into a question or into "I've sent it". The rules of R34 (nothing called done before it is) forbid it.
- The short waits that remain (0.4 s after a very short opener on the PC, 0.25 s with Gemini's voice on the phone) keep the tune whole and save requests.
- Fable on 8 processor threads for the first piece may help; it has to be measured on his laptop when he isn't using it.

## Numbers

### The network part, PC (bench `tools/fastbench`, real Electron, commit `47ad066b`)

A stand-in for the service behind a network of 190 ms there and back, like his. He is quiet for 8 s between questions. The stand-in's own time is **made up**: 300 ms, and 1 ms for every 10 tokens it reads. Milliseconds to
the first word:

| question | before | only the line kept ready | only less sent | now |
|---|---|---|---|---|
| "What's the capital of Peru?" | 1828 | 1446 | 1382 | **1002** |
| "Any new mail from Tunde?" | 1825 | 1446 | 1493 | **1114** |
| "How are my trades doing?" (no account set up) | 1824 | 1445 | 1380 | **1002** |
| "Sort that thing out for me" (in doubt: everything goes) | 1824 | 1445 | 1883 | **1503** |

- **The line: 0.38 s** in the bench. That part is the network's and real; from his laptop it was 0.39 to 0.58 s.
- **Less sent: 0.33 to 0.45 s** in the bench, all of it from the made-up reading speed. If NVIDIA reads 50 tokens a millisecond, it is a tenth of a second.
- **Slower:** "in doubt" sends 560 tokens more than before (the marks, `About the block…`, and the rules that FAST-R1 put back into the instructions): 59 ms here, and the kept line more than makes up for it. Those rules cost every other question about 0.04 s in this bench; they stay. A wrong leave-out costs one whole round: about a second.
- A line opened ahead is the one the question uses: 1001 ms against 1382, one line for both.
- A line that the service dropped, or that was let go after sleep: 1381 and 1382 ms, answered once, one new line.

What is sent, in tokens of Nemotron 3 Ultra (its own tokenizer), with 8 reminders, 15 memories and 12 earlier exchanges:

| question | | tools | instructions | tool list | history | his words and the facts | all |
|---|---|---|---|---|---|---|---|
| any, before | | 47 | 3479 (facts among them) | 6667 | 498 | 7 | **10,651** |
| plain | now | 10 | 2041 | 1618 | 498 | 1442 | **5,599** |
| mail | now | 20 | 2041 | 2943 | 498 | 1442 | **6,924** |
| in doubt | now | 47 | 2536 | 6737 | 498 | 1441 | **11,212** |

### The phone (emulator, Android 13 and 14, commit `06637b0a`)

- Three questions in a row, and two with 20 s between them: **one line, already before this work.** The gain is only for the first question and after a minute's pause.
- A plain question: 6,969 letters of instructions and 4,820 of tools (9), against 11,250 and 14,978 (31 tools, before connections and bots are added).

### Not measured

- **Gathering** (item 5): the phone's check prints its times, but no workflow keeps them, and there is no "before" to hold them against.
- **The end of speech:** the rule and its exceptions are tested, and that the whole recording is written down afresh. The wait itself was not timed in the running app: 1.3 s to 0.9 s is what the rule says.
- **The phone over a network like his:** the bench is the PC's. On the phone only the number of lines and the sizes were measured.

### What is asked of it

Choosing, in Rust: 122 shared cases and more in `tools/fast-fixtures.json`, each checked against what must be sent, what must not, or that everything goes.

## The next largest saving

What is known of the chain for a spoken question, after this work:

| Link | PC | Phone | Where the number is from |
|---|---|---|---|
| Making sure he has finished | 0.9 s for a whole question, else 1.1 to 2.8 s | 1.1 to 2.8 s, **unchanged** | the rules in the code |
| Writing it down | not known | not known | Me, Voice shows it |
| The service until its first word | not known | not known | Me, Voice shows it |
| Fable's first sound after the first sentence | about 0.9 s | about 0.6 s | simulated |

**Of the links whose size is known, the phone's wait is the largest.** The laptop can end it early because it hears by itself; the phone would have to send his words out before he has finished. An engine that hears on the phone
(sherpa-onnx) is written and tested in CI, but not in the app. With it the phone could follow the same rule (`fast.rs silence`): about 0.4 s less at the starting pace, more for somebody who pauses long, and nothing leaves the phone. Cost: a larger app or a
download, memory, and his yes to both.

**On the PC: the writing down itself.** A whole question is written down twice, early to see that it's whole and again at the end. Using the early words saves one whole pass. It was turned down before because a soft "not that one" in the pause could
be lost (R34-R12); where nothing waits for his OK it can't approve anything, but it could still change what he meant. It needs a check that the pause was really silent, and its own review.

**First, one evening of his own numbers.** If "the service's first sign" is over about 1.5 s, NVIDIA is the largest link and none of the above beats it: then it's Quick Answers, or another service, and that is his choice.

## Not done / Next

1. **Nothing here ran against the real NVIDIA.** Its own share (the time from the last byte of the request to the first word) can't be known from here: Me, Voice shows it as "the service's first sign".
2. Whether NVIDIA's own address remembers the beginning of a request isn't documented. Two questions in a row in Me, Voice would show it.
3. The phone's engine for AI calls (Rust) speaks HTTP/2, the Kotlin one only HTTP/1.1: the switch "New Engine for Thinking" is his. The line is opened ahead in whichever one is on.
4. Cloud hearing and cloud voices still use the old lines: since the incident of 2 January only the AI's calls take the new one. His own case (Fable and the laptop's hearing) doesn't need them.
5. The bots still send everything: their wait isn't one he sits through.
