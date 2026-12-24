"""Atlas Hearing: speech written down on this laptop's graphics card, with Qwen3-ASR (Apache-2.0).

The twin of Atlas Voice (desktop/voice-server/server.py): started by Atlas inside its own Python environment, it loads
the model once and writes down each recording it is sent. Nothing leaves the laptop.

Listens on 127.0.0.1 only and answers only requests carrying the token Atlas passed at start.

  POST /hear    {"audio": "<base64 WAV>", "hint": "Atlas, Anjy, Stoa", "language": "en" | "en-GB" | "auto" | null}
                ->  {"text": "...", "language": "en", "unsure": false, "scored": true, "confidence": -0.08,
                     "weakest": -1.9, "seconds": 3.2, "ms": 410}
                ->  422 {"error": "language not supported", "language": "yo"}   (send this one to a cloud model)
  GET  /health  ->  {"ready": true, "model": ..., "device": ..., "scoring": true, "languages": ["en", ...]}

What the answer's fields mean:
  text        what was said ("" when nobody spoke)
  language    the language heard, as a two- or three-letter code, or null
  confidence  the model's own average log-probability of the words it wrote (0 is certain; more negative is less
              sure), or null when it could not be measured
  weakest     the lowest log-probability of any one piece of the transcript: the single word it was least sure of
  scored      whether `confidence` was measured. When false, `unsure` rests on the text alone, and anything this
              transcript would approve should be treated as unsure by the caller
  unsure      the transcript may be wrong: low confidence, text that repeats itself, more words than the time allows,
              or the hint echoed back
"""
import argparse, base64, hmac, io, json, math, os, sys, threading, time, wave, zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import numpy as np

RATE = 16000
MAX_BODY = 40_000_000          # about ten minutes of 16 kHz speech, base64
MAX_SECONDS = 600              # longer recordings are cut by the caller (Atlas's "ten minutes at once")
MAX_HINT = 2000
QUIET = 0.003                  # peak loudness below this is silence: the model isn't asked
# A transcript scored below this is "unsure". The same line Atlas draws for Whisper's avg_logprob (Speech.heardFrom);
# Qwen3-ASR's own scale has NOT been tuned on real recordings yet (tools/hearlab reports the numbers to tune it with).
UNSURE_BELOW = -0.7

# The languages Qwen3-ASR knows, by the codes Atlas uses. Anything else (Hausa, Yoruba, Igbo...) is answered 422.
LANGUAGES = {
    "zh": "Chinese", "en": "English", "yue": "Cantonese", "ar": "Arabic", "de": "German", "fr": "French",
    "es": "Spanish", "pt": "Portuguese", "id": "Indonesian", "it": "Italian", "ko": "Korean", "ru": "Russian",
    "th": "Thai", "vi": "Vietnamese", "ja": "Japanese", "tr": "Turkish", "hi": "Hindi", "ms": "Malay", "nl": "Dutch",
    "sv": "Swedish", "da": "Danish", "fi": "Finnish", "pl": "Polish", "cs": "Czech", "fil": "Filipino",
    "tl": "Filipino", "fa": "Persian", "el": "Greek", "ro": "Romanian", "hu": "Hungarian", "mk": "Macedonian",
}
CODES = {name: code for code, name in LANGUAGES.items() if code != "tl"}

state = {"ready": False, "error": None, "model": None, "device": None, "scoring": None, "scoring_error": None}
lock = threading.Lock()   # one recording at a time: the card has one model in memory


# ---------------------------------------------------------------------------------------------- pure logic (tested)

class Unsupported(Exception):
    """A language Qwen3-ASR doesn't know: the caller should use a cloud model."""


def language_name(code):
    """ "en-GB" / "EN" / "English" -> "English"; "auto" / "" / None -> None (let the model decide). Else Unsupported."""
    c = (code or "").strip()
    if not c or c.lower() in ("auto", "any"):
        return None
    if c.capitalize() in CODES:
        return c.capitalize()
    base = c.lower().replace("_", "-").split("-")[0]
    if base in LANGUAGES:
        return LANGUAGES[base]
    raise Unsupported(c)


def language_code(names):
    """ "English" -> "en"; "Chinese,English" (mixed speech) -> "zh"; "" -> None."""
    first = (names or "").split(",")[0].strip()
    return CODES.get(first)


def read_wav(data):
    """A WAV file's sound as mono float32 in -1..1, and its rate. 16-bit PCM, any rate, any channel count."""
    try:
        with wave.open(io.BytesIO(data), "rb") as w:
            if w.getsampwidth() != 2 or w.getcomptype() != "NONE":
                raise ValueError("expected 16-bit PCM")
            rate, ch = w.getframerate(), w.getnchannels()
            pcm = np.frombuffer(w.readframes(w.getnframes()), dtype="<i2").astype(np.float32) / 32768.0
    except (wave.Error, EOFError) as e:
        raise ValueError(f"not a WAV file ({e})")
    if ch > 1:
        pcm = pcm[: len(pcm) // ch * ch].reshape(-1, ch).mean(axis=1)
    if rate < 8000 or rate > 96000:
        raise ValueError(f"unusual sample rate {rate}")
    return pcm, rate


def repeats(text):
    """How much the text repeats itself: its length over its compressed length (Whisper's compression ratio)."""
    raw = text.encode("utf-8")
    return len(raw) / max(1, len(zlib.compress(raw))) if raw else 0.0


def norm(s):
    return " ".join("".join(c.lower() if c.isalnum() else " " for c in s).split())


def echoes(text, hint):
    """The transcript is the hint handed back: every word of it comes from the hint, and there are at least two.
    (Measured in hear-lab: given noise and a hint, the model writes the hint out, and is CONFIDENT about it, so the
    score does not catch this. One hint word alone is left alone: saying just "Atlas" is real speech.)"""
    said, known = norm(text).split(), set(norm(hint).split())
    return len(said) >= 2 and all(w in known for w in said)


def judge(text, seconds, confidence, hint=""):
    """Whether a transcript may be wrong. See the module note for what each check is."""
    t = text.strip()
    if not t:
        return False                                   # nothing was heard: not a doubtful hearing, an empty one
    if confidence is not None and confidence < UNSURE_BELOW:
        return True
    if repeats(t) > 2.4:
        return True
    words = len(t.split())
    if seconds > 0 and words > 4 and words / seconds > 6.5:   # nobody speaks that fast: invented text
        return True
    if hint.strip() and echoes(t, hint):
        return True
    return False


def weakest(logprobs):
    """The lowest per-token log-probability: the single piece of the transcript the model was least sure of."""
    vals = [float(v) for v in logprobs if not (math.isnan(float(v)) or math.isinf(float(v)))]
    return min(vals) if vals else None


def mean_logprob(logprobs):
    """The average of the per-token log-probabilities, or None when there are none (or one is not a number)."""
    vals = [float(v) for v in logprobs]
    if not vals or any(math.isnan(v) or math.isinf(v) for v in vals):
        return None
    return sum(vals) / len(vals)


def answer(text, names, seconds, confidence, ms, hint="", lowest=None):
    """The reply for one recording."""
    text = (text or "").strip()
    return {"text": text, "language": language_code(names) if text else None,
            "unsure": judge(text, seconds, confidence, hint), "scored": confidence is not None,
            "confidence": None if confidence is None else round(confidence, 4),
            "weakest": None if lowest is None else round(lowest, 4),
            "seconds": round(seconds, 2), "ms": int(ms)}


# ---------------------------------------------------------------------------------------------- the model

def load(args):
    try:
        import torch
        from qwen_asr import Qwen3ASRModel
        cuda = torch.cuda.is_available() and args.device != "cpu"
        device = "cuda:0" if cuda else "cpu"
        m = Qwen3ASRModel.from_pretrained(args.model, device_map=device, dtype=torch.bfloat16 if cuda else torch.float32,
                                          max_inference_batch_size=1, max_new_tokens=args.max_new_tokens)
        state.update(_m=m, model=args.model, device=device)
        # warm up (and find out whether this build lets us read the model's confidence)
        transcribe(np.zeros(RATE, dtype=np.float32) + 0.01 * np.sin(np.arange(RATE) / 20.0).astype(np.float32), "", None)
        state["ready"] = True
        print("ready", args.model, device, "scoring" if state["scoring"] else "not scoring", flush=True)
    except Exception as e:  # reported through /health; Atlas falls back to its other ears
        state["error"] = f"{type(e).__name__}: {e}"
        print("load failed:", state["error"], flush=True)


def scored(m, wav, context, name):
    """One recording written down, with the model's own average log-probability for the words. Same steps as the
    package's transcribe (qwen_asr 0.0.6, _infer_asr_transformers), plus the scores it throws away."""
    import torch
    from qwen_asr.inference.utils import parse_asr_output
    prompt = m._build_text_prompt(context=context, force_language=name)
    inputs = m.processor(text=[prompt], audio=[wav], return_tensors="pt", padding=True)
    inputs = inputs.to(m.model.device).to(m.model.dtype)
    out = m.model.generate(**inputs, max_new_tokens=m.max_new_tokens, output_scores=True)
    start = inputs["input_ids"].shape[1]
    ids = out.sequences[0, start:]
    tok = m.processor.tokenizer
    special = set(getattr(tok, "all_special_ids", []) or []) | {151645, 151643}
    pieces = tok.convert_ids_to_tokens(ids.tolist())
    # when the model names the language itself, it writes "language X<asr_text>" first: score only the words after it
    first = max((i + 1 for i, p in enumerate(pieces) if p == "<asr_text>"), default=0)
    lps = []
    for i, (step, t) in enumerate(zip(out.scores, ids.tolist())):
        if i < first or t in special:
            continue
        lps.append(torch.log_softmax(step[0].float(), dim=-1)[t].item())
    raw = m.processor.batch_decode(out.sequences[:, start:], skip_special_tokens=True, clean_up_tokenization_spaces=False)[0]
    names, text = parse_asr_output(raw, user_language=name)
    return text, names, mean_logprob(lps), weakest(lps)


def transcribe(wav, context, name):
    """(text, language names, confidence or None, weakest or None) for 16 kHz mono float32 sound."""
    m = state["_m"]
    if state["scoring"] is not False:
        try:
            r = scored(m, wav, context, name)
            state["scoring"] = True
            return r
        except Exception as e:   # a different build of the package: still hear, just without the score
            state["scoring"] = False
            state["scoring_error"] = f"{type(e).__name__}: {e}"
            print("scoring unavailable:", state["scoring_error"], flush=True)
    r = m.transcribe(audio=(wav, RATE), context=context, language=name)[0]
    return r.text, r.language, None, None


def hear(req):
    """The whole of one /hear request, after the token check. Returns (status, body)."""
    try:
        name = language_name(req.get("language"))
    except Unsupported as e:
        return 422, {"error": "language not supported", "language": str(e)}
    try:
        pcm, rate = read_wav(base64.b64decode(req.get("audio") or "", validate=False))
    except Exception as e:
        return 400, {"error": f"bad audio: {e}"}
    seconds = len(pcm) / rate
    if seconds > MAX_SECONDS:
        return 413, {"error": f"too long: {seconds:.0f} s (at most {MAX_SECONDS})"}
    hint = str(req.get("hint") or "")[:MAX_HINT]
    if seconds < 0.15 or float(np.abs(pcm).max(initial=0.0)) < QUIET:
        return 200, answer("", "", seconds, None, 0, hint)
    if rate != RATE:
        import librosa
        pcm = librosa.resample(pcm, orig_sr=rate, target_sr=RATE).astype(np.float32)
    t = time.time()
    with lock:
        text, names, conf, low = transcribe(pcm, hint, name)
    return 200, answer(text, names, seconds, conf, (time.time() - t) * 1000, hint, low)


# ---------------------------------------------------------------------------------------------- the server

class Handler(BaseHTTPRequestHandler):
    token = ""

    def log_message(self, *a):
        pass

    def send(self, code, body):
        data = json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def authorised(self):
        if not self.token or not hmac.compare_digest(self.headers.get("X-Atlas-Token", "").encode(), self.token.encode()):
            self.send(403, {"error": "not allowed"})
            return False
        return True

    def do_GET(self):
        if not self.authorised():
            return
        if self.path == "/health":
            pub = {k: v for k, v in state.items() if not k.startswith("_")}
            pub["languages"] = sorted(c for c in LANGUAGES if c != "tl")
            return self.send(200, pub)
        self.send(404, {})

    def do_POST(self):
        if not self.authorised():
            return
        if self.path != "/hear":
            return self.send(404, {})
        if not state["ready"]:
            return self.send(503, {"error": state["error"] or "still loading"})
        try:
            n = int(self.headers.get("Content-Length", "0"))
            if n <= 0 or n > MAX_BODY:
                return self.send(413 if n > MAX_BODY else 400, {"error": "no recording" if n <= 0 else "too large"})
            req = json.loads(self.rfile.read(n))
            if not isinstance(req, dict):
                return self.send(400, {"error": "expected a JSON object"})
        except Exception as e:
            return self.send(400, {"error": f"bad request: {type(e).__name__}"})
        try:
            self.send(*hear(req))
        except Exception as e:
            self.send(500, {"error": f"{type(e).__name__}: {e}"})


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=True)                 # Qwen/Qwen3-ASR-1.7B or Qwen/Qwen3-ASR-0.6B
    ap.add_argument("--port", type=int, required=True)
    ap.add_argument("--token", default="")                    # better: ATLAS_HEAR_TOKEN (a command line can be read by any program)
    ap.add_argument("--until-stdin-closes", action="store_true")   # stop when the program that started this is gone
    ap.add_argument("--device", default="auto", choices=["auto", "cpu"])
    ap.add_argument("--max-new-tokens", type=int, default=1024)
    args = ap.parse_args()
    Handler.token = os.environ.pop("ATLAS_HEAR_TOKEN", "") or args.token
    if not Handler.token:
        sys.exit("a token is needed: ATLAS_HEAR_TOKEN or --token")
    if args.until_stdin_closes:
        threading.Thread(target=lambda: (sys.stdin.buffer.read(), os._exit(0)), daemon=True).start()
    srv = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)   # this laptop only
    threading.Thread(target=load, args=(args,), daemon=True).start()
    print("listening", args.port, flush=True)
    srv.serve_forever()


if __name__ == "__main__":
    sys.exit(main())
