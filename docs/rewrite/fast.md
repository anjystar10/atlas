# R42: the shortest wait before Atlas's first word (branch `atlas-fast`)

King Anjy, 2027-01-02: "improve latency to the absolute max". Branch from `atlas-one` `111c97c8` with `atlas-one-pc` `f6435d44` joined in.
His case: NVIDIA Nemotron 3 Ultra on NVIDIA's own address, the voice Fable on the device, an OPPO phone and a Windows laptop, in Lagos.

## What was slow

| Part | Before | Why |
|---|---|---|
| The line to NVIDIA | a new one for nearly every question on the PC: 0.4 to 0.5 s (measured from his laptop: 635 to 749 ms on a new line, 248 on an open one) | Node's own fetch lets a line go four seconds after an answer, and an answer that ends with `[DONE]` closed it at once. It speaks only HTTP/1.1 |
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
     details: it comes back with its description, and the model calls it properly. Either way the price is one more round to the service, and only then.
   - **Never left out:** honesty, accuracy, what must wait for his OK, never delete, no passwords, whose words count, `answer_approval`, reminders, memory, the web search.
2. **What stays the same comes first.** Instructions and tools are the same letter for letter between requests. The time, the brief and the Log stand in front of his words in
   the last message, in a block marked as the app's own. Quoted text inside it can't open or close the block. His yes is still judged by the app's own code from what he typed or said,
   which never sees this block.
   - In the middle of a request only what changed is told again, behind the last tool's result; something that no longer waits is said too.
   - Earlier messages drop out sixteen at a time, not one by one (40 to 55 go along; it was 48).
3. **The line is opened while he speaks or types.** On the PC Electron's own network code (Chrome's) makes the calls: lines stay open for minutes, HTTP/2, and `preconnect` opens one **without
   any request**. On the phone Android's line is opened with a bare `HEAD /`: no key, no path, nothing of his words. It isn't tied to his account; whether NVIDIA counts such a thing anywhere isn't documented.
   At most once in half a minute, and only when he begins to speak or type: nothing runs to keep a line alive.
4. **Gathering runs side by side,** the bots' file list is read while he speaks and never waited for longer than 0.15 s. What waits for his OK is always read afresh.
5. **Tools that only read run side by side** (searching, reading pages, the Log, the calendar). Anything that acts, every trading and email tool, and every connection's tool runs alone.

## What the services document (read on 2027-01-02)

| Service | Remembers the beginning of a request? | What Atlas does |
|---|---|---|
| **NVIDIA's own address** | **Nothing documented.** The answer's own counts don't say either. Only for servers you run yourself is there a switch ([NIM](https://archive.docs.nvidia.com/nim/large-language-models/1.13.0/kv-cache-reuse.html)) | counts on nothing: sends less. The steady order costs nothing and helps if it does |
| Claude | yes, marked with `cache_control` ([docs](https://platform.claude.com/docs/en/build-with-claude/prompt-caching.md)) | marks the end of the instructions and of the chat so far |
| Gemini, OpenAI, Groq (gpt-oss), Cerebras, DeepSeek, xAI, Fireworks, Mistral, Z.AI, OpenRouter | yes, by itself | the steady order; the field each names for finding the same machine again (`prompt_cache_key`, OpenRouter `session_id`) with a random word of this run |
| Cohere, OVHcloud, SambaNova, one he added | no, or not for every model | nothing |

For a service that remembers, what was sent isn't taken out again for five minutes: a shorter list would be a new one to it.

## The end of speech (PC, with the laptop's own hearing)

Atlas waits 1.3 s of silence before he counts as finished, later 1.1 to 2.8 s by his own pace, 2.2 to 4.5 s with "Give Me Time to Finish". The sound alone can't say more.
Now, in that silence, the laptop's own hearing writes down what he said so far (nothing leaves the laptop). If that is a **whole question**, the wait ends at 0.9 s, or at his usual pause plus
0.25 s once his pace is known (never under 0.7 s).

- It stays as it was for: a request to do something, a yes or a no, fewer than four words, a sentence that ends on "and" or "the", two questions in a row, "Give Me Time to Finish", a microphone Atlas opened by itself, and **whenever something waits for his OK**.
- The early words are used only for this. What counts is written down afresh from the whole recording, so a soft "not that one" in the pause isn't lost (the reason `fix-early-hearing` was held back, R34-R12).
- **The phone and cloud hearing keep their wait.** His words would have to be sent out before he has finished, and he said no to that.

## Answers without the AI

The time, the date, the day, the year, and on the phone "set a timer for ten minutes", when that is all he said and nothing waits for his OK. The timer goes through the same door as when the AI
starts one; if it doesn't work, the AI gets the request. Everything else goes to the AI, his settings too: they're being rebuilt on `self-settings`.

## Quick Answers: a smaller model for simple questions (built, **off**)

A switch in Me, Brain on both devices. On, a short question of general knowledge goes to `nvidia/nemotron-3-super-120b-a12b` instead of Ultra: the same service, the same key. Rust decides (`smaller`):
never while something waits for his OK, never anything about him, money, trading, messages, health, law or today, never a follow-up, never anything that calls for a tool. The smaller model runs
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

## Measurements

See "Numbers" below; each from CI, with the commit.

## Not done / Next

1. **Nothing here ran against the real NVIDIA.** Its own share (the time from the last byte of the request to the first word) can't be known from here: Me, Voice shows it as "the service's first sign".
2. Whether NVIDIA's own address remembers the beginning of a request isn't documented. Two questions in a row in Me, Voice would show it.
3. The phone's engine for AI calls (Rust) speaks HTTP/2, the Kotlin one only HTTP/1.1: the switch "New Engine for Thinking" is his. The line is opened ahead in whichever one is on.
4. Hearing and voice services in the cloud get the kept-open line on the PC, but it isn't opened ahead for them.
5. The bots still send everything: their wait isn't one he sits through.
