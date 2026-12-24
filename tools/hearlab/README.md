# Hearing lab

Scores a hearing engine on recorded lines by word error rate, so engines are compared on the same sentences.

- `lines.tsv`: twelve lines Atlas has to get right: names (Atlas, Stoa, Anjy, Claude), a trading instruction with
  amounts, a yes and a no, slang, a hard word.
- `hint.txt`: the names given to the engine as its hint.
- `make_clips.py`: reads the lines aloud with machine voices, plus a silent clip and a noise clip.
- `fifty.tsv`: fifty lines for King Anjy's own voice, the twelve above among them.
- `record.py` (with its page, `record.html`): records those fifty.
- `score.py`: sends every clip to an engine and reports the errors; `score.py compare` says which of two engines won.
- `test_record.py`: `python -m pytest tools/hearlab` (needs pytest, and the two scoring packages below).

## The test that matters: King Anjy's own voice

The machine voices only prove the engine works. This finds out how well it hears him.

**This repo is public.** Keep the recordings and the results in `Documents\Atlas voice test`, never in here, and never
run his clips through `hear-lab.yml`: that workflow publishes its clips.

### 1. Record

```
python tools/hearlab/record.py
```

A page opens in the browser. Allow the microphone (it asks once each time the recorder is started). Press Space, wait
for "Speak now", say the line, press Space. It plays the take back. Enter goes on, Space redoes it, Esc throws away a
take in progress. Talk the way you'd talk to Atlas, not like a newsreader. Stop whenever you like: the same command
carries on at the first line not yet recorded.

It warns when a take is silent, distorted, cut off or too short. The warnings are guesses from loudness: trust your
ears over them.

The recordings are saved in `Documents\Atlas voice test` as `<id>.wav` (`--out` to change). The recorder needs only
Python, listens on 127.0.0.1 alone, and refuses to save inside a git repository, because this one is public. It opens
the microphone with the same settings as `listen()` in `desktop/renderer/voice.js`. One difference: Atlas trims the
quiet before the first word, and these files keep it.

### 2. Score both engines on the same clips

Start Atlas Hearing (`desktop/hear-server/README.md`), then in PowerShell:

```
pip install jiwer whisper-normalizer
$clips = "$HOME\Documents\Atlas voice test"
python tools/hearlab/score.py $clips "$clips\results" --lines tools/hearlab/fifty.tsv --hint-file tools/hearlab/hint.txt --tag qwen --token <token>
$env:GROQ_API_KEY = [Net.NetworkCredential]::new('', (Read-Host 'Groq key' -AsSecureString)).Password
python tools/hearlab/score.py $clips "$clips\results" --lines tools/hearlab/fifty.tsv --hint-file tools/hearlab/hint.txt --tag whisper --engine groq --yes-send-to-groq
```

**The Groq command sends his voice to Groq**, a company on the internet: every recording in the folder is uploaded.
Without `--yes-send-to-groq` it refuses and sends nothing. The Qwen command keeps everything on the laptop. The key is read only from
`GROQ_API_KEY`, and never printed or saved. When Groq says to slow down, the scorer waits and asks again.

### 3. See who won

```
python tools/hearlab/score.py compare "$clips\results\qwen.json" "$clips\results\whisper.json"
```

It counts words wrong, names missed, lines with a wrong number and yes/no lines whose meaning may have changed, then
lists every line the two heard differently. It says so when the gap could be luck, when one engine wins on words but
does worse on names, amounts or yes/no, or when too many lines are missing.

Qwen3-ASR goes first in Atlas only if it wins. The `--engine groq` path was written from `Hear.kt` and has **not been
run with a real key**.

Several takes of a line are fine if you add them by hand: `reminder.kitchen.wav`, `reminder.quiet.wav`. Times and
naira are written one way before scoring ("quarter past three" is "3:15"), so scores from before 2026-12-24 can differ
slightly.
