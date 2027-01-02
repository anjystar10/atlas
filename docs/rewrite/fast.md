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

## Measurements

See "Numbers" below; each from CI, with the commit.

## Not done / Next

Steps two and three of the board item: the end of speech, the first sound, the quick path through a smaller model (off), answers that need no AI.
