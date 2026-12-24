# Hearing lab

Scores a hearing engine on recorded lines by word error rate, so engines are compared on the same sentences.

- `lines.tsv`: twelve lines Atlas has to get right: names (Atlas, Stoa, Anjy, Claude), a trading instruction with
  amounts, a yes and a no, slang, a hard word.
- `hint.txt`: the names given to the engine as its hint.
- `make_clips.py`: reads the lines aloud with machine voices, plus a silent clip and a noise clip.
- `fifty.tsv`: fifty lines for King Anjy's own voice, the twelve above among them.
- `record.py` (with its page, `record.html`): records those fifty.
- `score.py`: sends every clip to an engine and reports the errors; `score.py compare` says which of two engines won.
- `train_lines.tsv`: 300 other lines for him to record, to tune the hearing model on his voice (see the end).
- `tune/`: the tuning itself. `test_tune.py`: its tests.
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

## Tuning the hearing model on his voice

Everything here runs on this laptop. The recordings, and any model tuned on them, are never uploaded and never committed:
`.gitignore` blocks them, and the scripts refuse to write inside a git repository.

### 1. Record

First the fifty test lines (above): without them nobody can tell whether tuning helped. Then the training lines, into
their own folder:

```
python tools/hearlab/record.py --lines tools/hearlab/train_lines.tsv --out "$HOME\Documents\Atlas voice training"
```

Roughly 20 minutes for the first 100 lines and 55 for all 300 (an estimate). They are ordered so that 100 is already a
useful set. Say each line exactly as it is written, in your normal voice. Turn "Hey Atlas" off on the phone and the PC
first: many lines are real commands.

### 2. Go

Close the recorder, turn Atlas Hearing off (both don't fit on the card), then:

```
C:\Users\MSI\atlas-hear-tune\venv\Scripts\python.exe tools/hearlab/tune/go.py first
```

`first` is a name for the attempt. It stops by itself if the recorder is opened; the same command carries on. Each step
can be run alone:

| Step | What it does |
|---|---|
| `prepare.py` | Refuses test lines and test recordings, leaves out bad takes (and says which to redo), adds speed and noise copies, a few recordings of nobody speaking, and some lines read by Windows' own voices |
| `train.py` | Trains a small add-on (LoRA) of about 40 MB. Every eighth line is kept apart to tell when to stop |
| `merge.py` | Writes a tuned COPY that `server.py --model FOLDER` loads. The base model is only read |
| `judge.py` | Base against tuned on the fifty lines and on the machine voices, through the real server |

The tuned model wins only if his lines improve by more than luck, and nothing gets worse: general speech, names, amounts,
yes and no, silence. One amount or yes/no line newly wrong is enough to lose. `judge.py` switches nothing over.

### Without his recordings: many Nigerian English speakers

King Anjy's idea (2026-12-24): train on many people who speak like him. Public recordings, no account needed:

| Collection | Trained on | Licence |
|---|---|---|
| [Crowdsourced Nigerian English](https://www.openslr.org/70/), Google | 14 speakers, 4 h, read | CC BY-SA 4.0 |
| [NaijaS2ST](https://huggingface.co/datasets/McGill-NLP/NaijaS2ST), Maltais, Jeon and others, 2026 | 32 speakers, 6 h, read news | CC BY 4.0 |
| [EdAcc](https://groups.inf.ed.ac.uk/edacc/), Sanabria and others, 2023 | 2 Nigerian speakers in conversation, 0.6 h | CC BY-SA 4.0 |
| [LibriSpeech](https://www.openslr.org/12/), Panayotov and others, 2015 | general English, 0.7 h, so it isn't forgotten | CC BY 4.0 |

A tuned model built on these has to credit them if it is ever shared, and should then carry CC BY-SA 4.0 too.

```
$py = "C:\Users\MSI\atlas-hear-tune\venv\Scripts\python.exe"
& $py tools/hearlab/tune/accents.py                      # fetch, about 3 GB; carries on after a stop
& $py tools/hearlab/tune/night.py NAME -- crowd then train --epochs 3 --group 16 --checks 4 then merge then judge
```

(`accents.py` picks its clips from two lists of texts in `speech\meta`, read from the collections' own files with
`accents_meta.py` first.) `night.py` works at low priority, gives the card up when the recorder, Atlas Hearing or anything
else wants it, and carries on afterwards. To pause it by hand, make an empty file `C:\Users\MSI\atlas-hear-tune\PAUSE`.

Speakers are divided, not clips: other Nigerian speakers choose when to stop, and others again are in the final judgement,
with general English by real people. The fifty lines are used only there.

**Then his own lines on top**, if he records them: set `ATLAS_HEAR_BASE` to the tuned model's folder and run `go.py` as above.

### The Python it uses

`C:\Users\MSI\atlas-hear-tune\venv` borrows torch and qwen-asr from Atlas Hearing's environment (a `.pth` file pointing
there) and adds peft and bitsandbytes, so it stops working if that one is deleted. To make it again: a Python 3.12 venv,
`pip install --no-deps peft==0.22.0 bitsandbytes==0.51.0`, and that `.pth` file. `ATLAS_HEAR_BASE` and `ATLAS_HEAR_RUNS`
change where the base model and the attempts are.

### What it was measured on

RTX 3060 Laptop, 6 GB, Qwen3-ASR-1.7B, one 15-second clip at a time, memory in use on the whole card: 5.1 GB in full
precision (used), 4.3 GB in 8-bit, 2.9 GB in 4-bit. The 0.6B model was not measured. The proof runs used machine voices: they show that the steps work,
not that tuning helps him.
