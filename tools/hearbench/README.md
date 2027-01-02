# Hearing on the phone: which engine?

Compares engines that could run on the phone with the one on the laptop, on public Nigerian English ([OpenSLR SLR70](https://www.openslr.org/70/),
CC BY-SA 4.0). **His own recordings are never used here.** `hearbench.py` explains its
steps; `.github/workflows/hear-bench.yml` runs them when `GO` in this folder changes.

What it can't say: how a real yes or no is heard (the set has none), how fast his phone is (CI's processor is another one), and how well anything
hears *him*. The set is read aloud in a quiet room; the second half of the test puts four other voices behind it.

An engine that gives no score (Moonshine, Whisper and the small Qwen here) can't say when it's unsure. For one that does (Parakeet), the bar is set on
half of the speakers so that at most 5% of what it's sure of is wrong, and judged on the other half.
