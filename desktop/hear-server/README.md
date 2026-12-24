# Atlas Hearing

`server.py` writes down speech on this laptop with Qwen3-ASR (Apache-2.0), the twin of Atlas Voice next door. It is a
standalone engine: nothing in the app calls it yet. Built on 2026-12-24 for board item R22; King Anjy decided local
Qwen3-ASR goes first, with the cloud speech models as backup.

## What it does

- `POST /hear` takes a WAV (base64 in JSON), the names hint Atlas already builds (`Hear.hint()`), and a language code.
  It answers with the text, the language heard, a confidence score and whether the transcript may be wrong.
- `GET /health` says whether the model is loaded and which languages it knows.
- 127.0.0.1 only, and every request needs the token given at start, like Atlas Voice.
- A language Qwen3-ASR does not know (Hausa, Yoruba, Igbo and others) gets a 422, so the caller sends that recording to
  a cloud model instead.
- Silence is answered as empty without asking the model.

The full request and reply are at the top of `server.py`.

## The confidence score

Qwen3-ASR's package returns only text. This server runs the same steps itself and keeps what the package throws away:
the model's own log-probability for each word piece it wrote. `confidence` is their average (0 is certain, more
negative is less sure). `unsure` is true below -0.7, the same line Atlas draws for Whisper.

**That -0.7 has not been tuned for this model.** `tools/hearlab` reports the scores so it can be.

If a different version of the package breaks the scoring, the server still hears, answers `"scored": false`, and
`/health` shows why. A caller should treat an unscored transcript as unsure for anything it would approve.

## Running it

It needs its own Python environment. `qwen-asr` pins a `transformers` version of its own, so it must not share one
with Atlas Voice's `qwen-tts`.

```
py -3.12 -m venv hear-venv
hear-venv\Scripts\python -m pip install torch==2.6.0 torchaudio==2.6.0 --index-url https://download.pytorch.org/whl/cu124
hear-venv\Scripts\python -m pip install qwen-asr==0.0.6 -c desktop\hear-server\constraints.txt
hear-venv\Scripts\python desktop\hear-server\server.py --model Qwen/Qwen3-ASR-1.7B --port 47900 --token <a random token>
```

The first start downloads the model. `--device cpu` forces the processor.

**Which model:** `Qwen/Qwen3-ASR-1.7B` is the accurate one, roughly 4 GB of weights (estimated from its size, not
measured on a card). His laptop's card has 6 GB, so it cannot hold this and Atlas Voice's 1.7B model together: run
the voice on the processor (George), or use `Qwen/Qwen3-ASR-0.6B`.

## What has and has not been tested

- The server's own logic: `python -m pytest desktop/hear-server/test_server.py` (36 tests, a stand-in model).
- The real models, both sizes, on GitHub's CPU machines against spoken clips: `.github/workflows/hear-lab.yml`,
  results on the `hear-lab-results` branch.
- **Not tested:** Windows, an NVIDIA card, its speed and memory there, and King Anjy's own voice.

## Wiring it into Atlas (not done here)

1. Start it the way `desktop/atlasvoice.js` starts Atlas Voice: own environment, random port and token, one-click
   install sized to the card.
2. PC: put it first in `ears()` in `desktop/renderer/voice.js` when `/health` says ready; on 422, 5xx or a timeout go
   on to the cloud engines.
3. Phone: a `laptop` entry first in `Hear.ORDER`, over the Device Link the way `LaptopVoice.kt` asks for speech, with
   the same rest-after-failure rule.
4. Map `unsure` and `scored` onto `Speech.Transcript.unsure` so R22's "an unsure hearing approves nothing" covers it.
5. Change ROADMAP M4's line "Cloud speech recognition stays first" (his decision of 2026-12-24).
