# Hearing lab

Scores a hearing engine on recorded lines by word error rate, so engines are compared on the same sentences.

- `lines.tsv`: twelve lines Atlas has to get right: names (Atlas, Stoa, Anjy, Claude), a trading instruction with
  amounts, a yes and a no, slang, a hard word.
- `hint.txt`: the names given to the engine as its hint.
- `make_clips.py`: reads the lines aloud with machine voices, plus a silent clip and a noise clip.
- `score.py`: sends every clip to an engine and reports the errors.

## The test that matters: King Anjy's own voice

The machine voices only prove the engine works. To find out how well it hears him:

1. Record each line in `lines.tsv` as a WAV named by its id: `reminder.wav`, `stoa.wav`, `trade.wav` and so on. Several
   takes are fine: `reminder.kitchen.wav`, `reminder.quiet.wav`. More lines can be added to `lines.tsv`.
2. Start Atlas Hearing (`desktop/hear-server/README.md`).
3. Score it, then score what Atlas uses today, on the same clips:

```
python tools/hearlab/score.py my-clips out --token <token> --hint-file tools/hearlab/hint.txt --tag qwen
set GROQ_API_KEY=<his Groq key>
python tools/hearlab/score.py my-clips out --engine groq --hint-file tools/hearlab/hint.txt --tag whisper
```

Qwen3-ASR goes first in Atlas only if it wins. The `--engine groq` path was written from `Hear.kt` and has **not been
run with a real key**.

Needs `pip install jiwer whisper-normalizer`.
