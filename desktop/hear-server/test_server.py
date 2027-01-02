"""Tests for the hearing server's own logic, with a stand-in for the model (the real one runs in hear-lab.yml).

  python -m pytest desktop/hear-server/test_server.py -q
"""
import base64, io, json, math, os, socket, subprocess, sys, threading, time, urllib.error, urllib.request, wave

import numpy as np
import pytest

import server


def wav(seconds=1.0, rate=16000, level=0.3, channels=1):
    n = int(seconds * rate)
    tone = (np.sin(np.arange(n) * 2 * np.pi * 220 / rate) * level * 32767).astype("<i2")
    if channels > 1:
        tone = np.repeat(tone, channels)
    out = io.BytesIO()
    with wave.open(out, "wb") as w:
        w.setnchannels(channels); w.setsampwidth(2); w.setframerate(rate); w.writeframes(tone.tobytes())
    return out.getvalue()


def b64(data):
    return base64.b64encode(data).decode()


class Result:
    def __init__(self, text, language):
        self.text, self.language = text, language


class FakeModel:
    """Says what it was told to, and remembers what it was asked."""
    def __init__(self, text="hello there", language="English"):
        self.text, self.language, self.calls = text, language, []

    def transcribe(self, audio, context="", language=None):
        self.calls.append({"samples": len(audio[0]), "rate": audio[1], "context": context, "language": language})
        return [Result(self.text, language or self.language)]


@pytest.fixture
def model():
    m = FakeModel()
    server.state.update(_m=m, ready=True, error=None, scoring=False, scoring_error=None, model="fake", device="cpu")
    yield m
    server.state.update(ready=False)
    server.state.pop("_m", None)


# ------------------------------------------------------------------------------------------------- languages

def test_language_codes_become_the_names_the_model_takes():
    assert server.language_name("en") == "English"
    assert server.language_name("en-GB") == "English"
    assert server.language_name("EN_ng") == "English"
    assert server.language_name("fr") == "French"
    assert server.language_name("English") == "English"
    assert server.language_name("yue") == "Cantonese"


def test_auto_and_empty_let_the_model_decide():
    for v in (None, "", "auto", "Any", "  "):
        assert server.language_name(v) is None


@pytest.mark.parametrize("code", ["ha", "yo", "ig", "sw", "xx-YY"])
def test_languages_the_model_does_not_know_are_refused(code):
    with pytest.raises(server.Unsupported):
        server.language_name(code)


def test_language_heard_comes_back_as_a_code():
    assert server.language_code("English") == "en"
    assert server.language_code("Chinese,English") == "zh"
    assert server.language_code("Filipino") == "fil"
    assert server.language_code("") is None
    assert server.language_code("Klingon") is None


def test_every_language_name_is_one_the_package_lists():
    # the 30 names in qwen_asr.inference.utils.SUPPORTED_LANGUAGES (0.0.6)
    package = {"Chinese", "English", "Cantonese", "Arabic", "German", "French", "Spanish", "Portuguese", "Indonesian",
               "Italian", "Korean", "Russian", "Thai", "Vietnamese", "Japanese", "Turkish", "Hindi", "Malay", "Dutch",
               "Swedish", "Danish", "Finnish", "Polish", "Czech", "Filipino", "Persian", "Greek", "Romanian",
               "Hungarian", "Macedonian"}
    assert set(server.LANGUAGES.values()) == package


# ------------------------------------------------------------------------------------------------- sound

def test_a_wav_is_read_as_mono_float():
    pcm, rate = server.read_wav(wav(0.5, 16000))
    assert rate == 16000 and len(pcm) == 8000 and pcm.dtype == np.float32
    assert 0.25 < float(np.abs(pcm).max()) < 0.35


def test_stereo_is_mixed_down():
    pcm, rate = server.read_wav(wav(0.5, 44100, channels=2))
    assert rate == 44100 and len(pcm) == 22050


@pytest.mark.parametrize("data", [b"", b"not a wav at all", b"RIFF\x00\x00\x00\x00WAVE"])
def test_what_is_not_a_wav_is_refused(data):
    with pytest.raises(ValueError):
        server.read_wav(data)


# ------------------------------------------------------------------------------------------------- unsure

def test_a_plain_confident_sentence_is_sure():
    assert server.judge("set a reminder for six", 2.0, -0.1) is False


def test_low_confidence_is_unsure():
    assert server.judge("set a reminder for six", 2.0, -1.4) is True


def test_nothing_heard_is_not_unsure():
    assert server.judge("", 2.0, None) is False
    assert server.judge("   ", 2.0, -3.0) is False


def test_text_that_repeats_itself_is_unsure():
    assert server.judge("thank you " * 40, 30.0, -0.1) is True


def test_more_words_than_the_time_allows_is_unsure():
    assert server.judge("one two three four five six seven eight nine ten", 1.0, -0.1) is True
    assert server.judge("one two three four five six seven eight nine ten", 4.0, -0.1) is False


def test_the_hint_echoed_back_is_unsure():
    assert server.judge("Atlas, Anjy, Stoa.", 2.0, -0.1, "Atlas, Anjy, Stoa") is True
    assert server.judge("Open Stoa", 2.0, -0.1, "Atlas, Anjy, Stoa") is False


def test_a_transcript_made_only_of_hint_words_is_unsure():
    hint = "Atlas, Anjy, Stoa, Claude, Supabase, Hugging Face, twin"
    assert server.judge("Atlas, Anjy, Stoa, Claude, Supabase, Hugging Face, twin.", 3.0, -0.01, hint) is True   # as measured
    assert server.judge("Atlas Stoa", 2.0, -0.01, hint) is True
    assert server.judge("Atlas", 1.0, -0.01, hint) is False              # calling its name is real speech
    assert server.judge("Atlas, open Stoa", 2.0, -0.01, hint) is False   # "open" is not from the hint
    assert server.judge("Atlas Stoa", 2.0, -0.01, "") is False           # no hint, nothing to echo


def test_weakest_is_the_least_sure_piece():
    assert server.weakest([-0.1, -2.5, -0.3]) == -2.5
    assert server.weakest([]) is None
    assert server.weakest([float("nan"), -0.4]) == -0.4
    a = server.answer("yes do it", "English", 1.5, -0.2, 12, "", -1.7)
    assert a["weakest"] == -1.7 and a["confidence"] == -0.2


def test_without_a_score_the_text_alone_decides_and_the_answer_says_so():
    a = server.answer("yes do it", "English", 1.5, None, 12)
    assert a["unsure"] is False and a["scored"] is False and a["confidence"] is None


def test_mean_logprob():
    assert server.mean_logprob([-0.2, -0.4]) == pytest.approx(-0.3)
    assert server.mean_logprob([]) is None
    assert server.mean_logprob([-0.2, float("nan")]) is None
    assert server.mean_logprob([-0.2, float("-inf")]) is None


# ------------------------------------------------------------------------------------------------- one request

def test_a_recording_is_written_down_with_the_hint_and_language(model):
    code, body = server.hear({"audio": b64(wav(2.0)), "hint": "Atlas, Anjy, Stoa", "language": "en-GB"})
    assert code == 200
    assert body["text"] == "hello there" and body["language"] == "en"
    assert body["scored"] is False and body["confidence"] is None and body["unsure"] is True   # no score: never trusted
    assert body["seconds"] == 2.0
    assert model.calls == [{"samples": 32000, "rate": 16000, "context": "Atlas, Anjy, Stoa", "language": "English"}]


def test_other_sample_rates_are_brought_to_16k(model):
    pytest.importorskip("librosa")
    code, _ = server.hear({"audio": b64(wav(1.0, 48000))})
    assert code == 200 and model.calls[0]["samples"] == 16000 and model.calls[0]["language"] is None


def test_silence_is_answered_without_asking_the_model(model):
    code, body = server.hear({"audio": b64(wav(2.0, level=0.0))})
    assert code == 200 and body["text"] == "" and body["language"] is None and body["unsure"] is False
    assert model.calls == []


def test_an_unknown_language_is_422_so_the_caller_goes_to_the_cloud(model):
    code, body = server.hear({"audio": b64(wav(1.0)), "language": "yo"})
    assert code == 422 and body == {"error": "language not supported", "language": "yo"}
    assert model.calls == []


def test_bad_audio_is_400(model):
    assert server.hear({"audio": "!!!not base64 wav!!!"})[0] == 400
    assert server.hear({})[0] == 400
    assert model.calls == []


def test_a_recording_over_a_minute_is_413(model):
    code, body = server.hear({"audio": b64(wav(61, 8000))})
    assert code == 413 and "too long" in body["error"]


def test_a_long_hint_is_cut(model):
    server.hear({"audio": b64(wav(1.0)), "hint": "x" * 5000})
    assert len(model.calls[0]["context"]) == server.MAX_HINT


def test_when_scoring_breaks_it_still_hears_and_says_it_is_unscored(model):
    server.state["scoring"] = None           # as at start: try scoring first
    code, body = server.hear({"audio": b64(wav(1.0))})   # FakeModel has no processor: scoring raises
    assert code == 200 and body["text"] == "hello there" and body["scored"] is False
    assert server.state["scoring"] is False and server.state["scoring_error"]


# ------------------------------------------------------------------------------------------------- over HTTP

@pytest.fixture
def http(model):
    server.Handler.token = "secret-token"
    srv = server.Server(("127.0.0.1", 0), server.Handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{srv.server_address[1]}"
    srv.shutdown(); srv.server_close()
    server.Handler.token = ""


def call(url, body=None, token="secret-token"):
    req = urllib.request.Request(url, data=None if body is None else json.dumps(body).encode(),
                                 headers={"X-Atlas-Token": token, "Content-Type": "application/json"} if token else {})
    try:
        with urllib.request.urlopen(req, timeout=10) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def test_without_the_token_nothing_is_answered(http):
    assert call(http + "/health", token="")[0] == 403
    assert call(http + "/health", token="wrong")[0] == 403
    assert call(http + "/hear", {"audio": b64(wav(1.0))}, token="wrong")[0] == 403


def test_an_empty_token_never_opens_the_server(http):
    server.Handler.token = ""
    assert call(http + "/health", token="")[0] == 403


def test_health_lists_the_languages_and_hides_the_model_object(http):
    code, body = call(http + "/health")
    assert code == 200 and body["ready"] is True and "en" in body["languages"] and "yo" not in body["languages"]
    assert not any(k.startswith("_") for k in body)


def test_hear_over_http(http):
    code, body = call(http + "/hear", {"audio": b64(wav(1.5)), "hint": "Atlas", "language": "en"})
    assert code == 200 and body["text"] == "hello there" and body["language"] == "en"


def test_while_loading_it_answers_503(http):
    server.state["ready"] = False
    assert call(http + "/hear", {"audio": b64(wav(1.0))})[0] == 503


def test_a_body_that_is_not_json_is_400(http):
    req = urllib.request.Request(http + "/hear", data=b"\xff\xfe not json", headers={"X-Atlas-Token": "secret-token"})
    with pytest.raises(urllib.error.HTTPError) as e:
        urllib.request.urlopen(req, timeout=10)
    assert e.value.code == 400


# ------------------------------------------------------------------------------------------------- review R28

def test_a_model_that_loops_is_unsure_even_after_the_package_tidies_it():
    assert server.looped("Yes. " * 200, "Yes. Yes.") is True
    assert server.looped("language English<asr_text>" + "Yes. " * 200, "Yes. Yes.") is True
    assert server.looped("language English<asr_text>Yes, do it.", "Yes, do it.") is False
    assert server.looped("No, don't send it yet.", "No, don't send it yet.") is False
    assert server.looped("yes " * 21, "yes") is True


def test_doubt_from_the_model_reaches_the_answer(model, monkeypatch):
    for doubt, conf, want in [(True, -0.01, True), (False, -0.01, False), (False, None, True), (False, -1.5, True)]:
        monkeypatch.setattr(server, "transcribe", lambda *a, d=doubt, c=conf: ("Yes. Yes.", "English", c, c, d))
        assert server.hear({"audio": b64(wav(2.0))})[1]["unsure"] is want
    monkeypatch.setattr(server, "transcribe", lambda *a: ("", "", None, None, True))
    assert server.hear({"audio": b64(wav(2.0))})[1]["unsure"] is False      # nothing heard is not a doubtful hearing


def test_word_scores_leave_out_the_language_tag_and_special_pieces():
    ids, pieces = [1, 2, 3, 4, 9], ["language", "English", "<asr_text>", "yes", "<end>"]
    assert server.word_scores(ids, pieces, [-9, -9, -9, -0.2, -9], {9}) == [-0.2]
    assert server.word_scores([4, 9], ["yes", "<end>"], [-0.2, -9], {9}) == [-0.2]
    with pytest.raises(TypeError):
        server.word_scores([1, 2], ["a", "b"], [-0.1], set())


def test_the_limit_grows_with_the_recording():
    assert server.token_limit(1, 1024) < 100 and server.token_limit(55, 1024) > 800 and server.token_limit(60, 512) == 512


def test_an_out_of_memory_error_is_said_and_scoring_stays_on(model, monkeypatch):
    server.state["scoring"] = True
    def boom(*a): raise RuntimeError("CUDA out of memory. Tried to allocate")
    monkeypatch.setattr(server, "scored", boom)
    assert server.hear({"audio": b64(wav(1.0))})[0] == 507
    assert server.state["scoring"] is True and model.calls == []
    assert not server.lock.locked()


def test_one_runs_one_waits_and_the_rest_are_told_busy(model, monkeypatch):
    running, most, go, begun = [0], [0], threading.Event(), threading.Event()
    def held(*a):
        running[0] += 1; most[0] = max(most[0], running[0]); begun.set(); go.wait(30); running[0] -= 1
        return "hi", "English", -0.1, -0.1, False
    monkeypatch.setattr(server, "transcribe", held)
    ask = lambda: server.hear({"audio": b64(wav(1.0))})[0]
    codes = []
    first = threading.Thread(target=lambda: codes.append(ask())); first.start(); assert begun.wait(30)
    second = threading.Thread(target=lambda: codes.append(ask())); second.start()
    until = time.time() + 30
    while server.room._value and time.time() < until:       # until the second one has taken the place to wait in
        time.sleep(0.01)
    assert [ask() for _ in range(4)] == [503] * 4 and most[0] == 1
    go.set(); first.join(30); second.join(30)
    assert codes == [200, 200] and most[0] == 1
    assert ask() == 200                                     # and it is free again


def written(monkeypatch, steps=400, step=0.01):
    """A model that writes a word every 10 ms and looks at the deadline between two words, as the real one does (scored, Late)."""
    log = []
    def t(wav_, hint, name, deadline):
        kind = "early" if callable(deadline) else "real"
        log.append((kind, "start", time.monotonic()))
        for _ in range(steps if kind == "early" else 10):
            time.sleep(step)
            if server.over(deadline):
                log.append((kind, "stopped", time.monotonic())); raise server.TookTooLong()
        log.append((kind, "done", time.monotonic()))
        return "hi", "English", -0.1, -0.1, False
    monkeypatch.setattr(server, "transcribe", t)
    return log


def test_an_early_listen_never_keeps_a_real_recording_out(http, monkeypatch):
    """FAST-R3, over the real server: early listens that nobody needs any more, then the recording that counts. It's never told "busy", and doesn't wait for them."""
    log = written(monkeypatch)
    ask = lambda **more: call(http + "/hear", {"audio": b64(wav(1.0)), "language": "en", **more})
    got = []
    early = [threading.Thread(target=lambda: got.append(ask(early=True))) for _ in range(4)]
    for e in early: e.start()
    until = time.time() + 10
    while not log and time.time() < until: time.sleep(0.005)
    began = time.monotonic(); code, body = ask(); took = time.monotonic() - began
    for e in early: e.join(30)
    assert code == 200 and body["text"] == "hi"
    assert sorted(c for c, _ in got) == [503, 503, 503, 504]     # one was let in, and gave way; the others found the card taken
    assert ("early", "stopped") in [x[:2] for x in log] and ("early", "done") not in [x[:2] for x in log]
    assert took < 2.0                                            # (an early one would have gone on for 4 s)
    # both places are still there for real ones, and nothing is held
    assert server.room._value == server.ROOM and not server.lock.locked() and ask()[0] == 200


def test_an_early_listen_only_takes_a_card_with_nothing_to_do(model, monkeypatch):
    log = written(monkeypatch, steps=5)
    early = {"audio": b64(wav(1.0)), "language": "en", "early": True}
    assert server.hear(early)[0] == 200
    with server.room:                                            # a real one has come, and hasn't got the card yet
        assert server.hear(early)[0] == 503
    server.state["scoring"] = False                              # without scores it couldn't be stopped halfway
    assert server.hear(early)[0] == 503
    server.state["scoring"] = True
    for odd in ["yes", 1, None]:                                 # only a plain true is an early one
        n = len(log); server.hear({**early, "early": odd}); assert log[n][0] == "real"


def test_a_caller_that_stopped_waiting_does_not_hold_the_model(model, monkeypatch):
    seen = []
    def t(wav_, hint, name, deadline): seen.append(deadline - time.monotonic()); raise server.TookTooLong()
    monkeypatch.setattr(server, "transcribe", t)
    assert server.hear({"audio": b64(wav(1.0)), "wait_ms": 3000})[0] == 504
    assert 0 < seen[0] <= 3.001 and not server.lock.locked()   # (now + 3 - now can come out a hair over 3)


def test_odd_requests_are_400_not_500(model):
    for bad in [{"language": 5}, {"language": ["en"]}, {"audio": 5}, {"wait_ms": "soon"}]:
        assert server.hear({"audio": b64(wav(1.0)), **bad})[0] == 400
    assert model.calls == []


def test_the_hint_with_an_and_in_it_is_still_the_hint():
    assert server.judge("Atlas, Anjy, Stoa, and Claude.", 3.0, -0.01, "Atlas, Anjy, Stoa, Claude") is True


def test_it_listens_on_this_laptop_only_and_no_second_program_shares_its_port():
    srv = server.Server(("127.0.0.1", 0), server.Handler)
    try:
        assert srv.server_address[0] == "127.0.0.1"
        with pytest.raises(OSError):
            server.Server(srv.server_address, server.Handler)
        s = socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        if sys.platform == "win32":
            with pytest.raises(OSError):
                s.bind(srv.server_address)
        s.close()
    finally:
        srv.server_close()
    src = open(server.__file__, encoding="utf-8").read()
    assert src.count("Server((") == 1 and 'Server(("127.0.0.1", args.port), Handler)' in src


def test_a_token_that_only_starts_right_is_refused(http):
    for t in ("sec", "secret-toke", "secret-token2", "SECRET-TOKEN"):
        assert call(http + "/health", token=t)[0] == 403


def test_too_large_a_body_is_refused_without_being_read(http):
    req = urllib.request.Request(http + "/hear", data=b"x", headers={"X-Atlas-Token": "secret-token", "Content-Length": str(server.MAX_BODY + 1)})
    with pytest.raises(urllib.error.HTTPError) as e:
        urllib.request.urlopen(req, timeout=10)
    assert e.value.code == 413


def test_nothing_he_says_is_printed(http, capfd):
    server.state["_m"].text = "my secret words"
    call(http + "/hear", {"audio": b64(wav(1.0)), "hint": "Zanzibar"})
    out = "".join(capfd.readouterr())
    assert "secret words" not in out and "Zanzibar" not in out


def start_real(*args, env=None):
    p = subprocess.Popen([sys.executable, server.__file__, "--model", "nothing/here", "--port", "0", *args], stdin=subprocess.PIPE,
                         stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env={**os.environ, "HF_HUB_OFFLINE": "1", **(env or {})})
    return p


def test_it_stops_when_atlas_is_gone(tmp_path):
    p = start_real("--until-stdin-closes", env={"ATLAS_HEAR_TOKEN": "t" * 20, "PYTHONPATH": stand_ins(tmp_path)})
    assert p.stdout.readline().startswith(b"listening ")
    assert any(line.startswith(b"ready ") for line in iter(p.stdout.readline, b""))
    time.sleep(0.5)
    assert p.poll() is None                       # it stays while Atlas is there
    p.stdin.close()
    assert p.wait(timeout=20) == 0


def test_a_library_may_look_at_standard_input_while_it_loads(tmp_path):
    path = stand_ins(tmp_path)
    # what scipy's Fortran library does with standard input while it loads (measured: this call hangs, fstat doesn't)
    look = "import ctypes, sys\nif sys.platform == 'win32': ctypes.CDLL('msvcrt')._lseek(0, 0, 1)\n"
    (tmp_path / "qwen_asr.py").write_text("import time; time.sleep(0.5)\n" + look + (tmp_path / "qwen_asr.py").read_text())
    p = start_real("--until-stdin-closes", env={"ATLAS_HEAR_TOKEN": "t" * 20, "PYTHONPATH": path})
    lines = []
    t = threading.Thread(target=lambda: lines.extend(iter(p.stdout.readline, b"")), daemon=True); t.start()
    until = time.time() + 15
    while time.time() < until and not any(x.startswith(b"ready ") for x in lines):
        time.sleep(0.1)
    try:
        assert any(x.startswith(b"ready ") for x in lines), "it hung while loading"
        p.stdin.close()
        assert p.wait(timeout=10) == 0
    finally:
        p.kill()


def test_without_the_graphics_card_it_refuses_instead_of_filling_the_memory(tmp_path):
    p = start_real("--until-stdin-closes", env={"ATLAS_HEAR_TOKEN": "t" * 20, "PYTHONPATH": stand_ins(tmp_path, cuda=False)})
    out = p.stdout.read()
    assert b"graphics card can't be used" in out and p.wait(timeout=20) == 3


def test_the_pinned_model_is_the_one_loaded(tmp_path):
    p = start_real("--until-stdin-closes", "--model", "Qwen/Qwen3-ASR-1.7B", env={"ATLAS_HEAR_TOKEN": "t" * 20, "PYTHONPATH": stand_ins(tmp_path)})
    p.stdout.readline(); p.stdout.readline(); p.stdin.close(); p.wait(timeout=20)
    assert (tmp_path / "asked.txt").read_text() == "Qwen/Qwen3-ASR-1.7B " + server.REVISIONS["Qwen/Qwen3-ASR-1.7B"]


def stand_ins(d, cuda=True):
    """Made-up torch, huggingface_hub and qwen_asr, so the real server process starts here without a model."""
    (d / "torch.py").write_text(f"""
import contextlib, numpy as np
class cuda:
    is_available = staticmethod(lambda: {cuda})
    empty_cache = staticmethod(lambda: None)
bfloat16 = float32 = bool = None
""")
    (d / "huggingface_hub.py").write_text(f"def snapshot_download(m, revision=None):\n    open(r'{d / 'asked.txt'}', 'w').write(f'{{m}} {{revision}}')\n    return m\n")
    (d / "qwen_asr.py").write_text("""
class R: text, language = 'hi', 'English'
class Qwen3ASRModel:
    @classmethod
    def from_pretrained(cls, *a, **k): return cls()
    def transcribe(self, **k): return [R()]
""")
    return str(d)


class T(np.ndarray):
    """Enough of a torch tensor for scored()."""
    def float(self): return self
    def to(self, *a): return self


def tensor(x):
    return np.asarray(x).view(T)


@pytest.fixture
def real_steps(monkeypatch):
    """scored() itself, against a made-up model that writes the pieces it is given with the scores it is given."""
    import contextlib, types
    torch = types.ModuleType("torch")
    torch.log_softmax = lambda s, dim: tensor(np.asarray(s) - np.log(np.exp(np.asarray(s)).sum()))
    torch.stack = lambda xs: np.array([float(x) for x in xs])
    torch.full = lambda shape, v, dtype=None, device=None: np.full(shape, v)
    torch.bool, torch.inference_mode = bool, contextlib.nullcontext
    tr = types.ModuleType("transformers")
    tr.LogitsProcessor = tr.StoppingCriteria = object
    tr.LogitsProcessorList = tr.StoppingCriteriaList = list
    q, qi, qu = (types.ModuleType(n) for n in ("qwen_asr", "qwen_asr.inference", "qwen_asr.inference.utils"))
    qu.parse_asr_output = lambda raw, user_language=None: (user_language or "English", "Yes. Yes." if raw.count("Yes.") > 20 else raw.split("<asr_text>")[-1])
    for n, m in {"torch": torch, "transformers": tr, "qwen_asr": q, "qwen_asr.inference": qi, "qwen_asr.inference.utils": qu}.items():
        monkeypatch.setitem(sys.modules, n, m)
    words = {1: "language", 2: "English", 3: "<asr_text>", 4: "Yes.", 5: "do", 9: "<end>"}

    class Inputs(dict):
        def to(self, *a): return self

    class Model:
        device, dtype, asked = None, None, {}

        def generate(self, **k):
            self.asked = k
            ids = []
            for i, p in self.writes:
                row = np.full(10, -30.0); row[i] = np.log(p); row[0] = np.log(1 - p + 1e-9)
                k["logits_processor"][0](tensor([ids]), tensor([row]))
                ids.append(i)
                if len(ids) >= k["max_new_tokens"] or k["stopping_criteria"][0](np.array([ids]), None).any():
                    break
            return types.SimpleNamespace(sequences=np.array([[7, 7, *ids]]))

    class Whole:
        max_new_tokens = 1024
        model = Model()
        processor = types.SimpleNamespace(tokenizer=types.SimpleNamespace(all_special_ids=[9], convert_ids_to_tokens=lambda ids: [words[i] for i in ids]),
                                          batch_decode=lambda s, **k: [" ".join(words[int(i)] for i in s[0] if int(i) != 9)])
        def _build_text_prompt(self, context, force_language): return context

    m = Whole()
    call_ = lambda **k: Inputs(input_ids=np.zeros((1, 2), dtype=int))
    m.processor = type("P", (), {"tokenizer": m.processor.tokenizer, "batch_decode": staticmethod(m.processor.batch_decode), "__call__": lambda self, **k: call_(**k)})()
    return m


def test_scored_reads_the_words_scores_and_not_the_language_tag(real_steps):
    real_steps.model.writes = [(1, 0.55), (2, 0.55), (3, 0.55), (4, 0.9), (5, 0.8), (9, 0.6)]
    text, names, conf, low, doubt = server.scored(real_steps, np.zeros(16000), "", None)
    assert text.strip() == "Yes. do" and doubt is False
    assert conf == pytest.approx((np.log(0.9) + np.log(0.8)) / 2, abs=1e-3) and low == pytest.approx(np.log(0.8), abs=1e-3)
    assert real_steps.model.asked["do_sample"] is False


def test_scored_says_when_it_looped_or_was_cut_off(real_steps):
    real_steps.model.writes = [(4, 0.99)] * 40 + [(9, 0.99)]
    assert server.scored(real_steps, np.zeros(16000 * 20), "", "English")[4] is True          # looped
    real_steps.model.writes = [(4, 0.99), (5, 0.99)]
    assert server.scored(real_steps, np.zeros(16000), "", "English")[4] is True               # never finished


def test_scored_stops_when_the_caller_has_given_up(real_steps):
    real_steps.model.writes = [(4, 0.99), (9, 0.99)]
    with pytest.raises(server.TookTooLong):
        server.scored(real_steps, np.zeros(16000), "", "English", time.monotonic() - 1)


def test_a_silent_connection_is_closed(http, monkeypatch):
    assert server.Handler.timeout == 30
    monkeypatch.setattr(server.Handler, "timeout", 0.5)
    s = socket.create_connection(("127.0.0.1", int(http.rsplit(":", 1)[1])), timeout=5)
    assert s.recv(10) == b""
    s.close()


def test_a_language_it_worked_out_itself_is_doubtful_unless_it_is_english(model, monkeypatch):
    for names, asked, want in [("Portuguese", None, True), ("", "auto", True), ("English", None, False), ("Portuguese", "pt", False)]:
        monkeypatch.setattr(server, "transcribe", lambda *a, n=names: ("bawo ni", n, -0.01, -0.01, False))
        assert server.hear({"audio": b64(wav(1.0)), "language": asked})[1]["unsure"] is want


def test_it_will_not_start_without_a_token():
    p = start_real(); p.stdin.close()
    assert p.wait(timeout=20) == 1


def test_the_models_are_pinned():
    assert set(server.REVISIONS) == {"Qwen/Qwen3-ASR-1.7B", "Qwen/Qwen3-ASR-0.6B"} and all(len(r) == 40 for r in server.REVISIONS.values())
