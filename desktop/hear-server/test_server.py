"""Tests for the hearing server's own logic, with a stand-in for the model (the real one runs in hear-lab.yml).

  python -m pytest desktop/hear-server/test_server.py -q
"""
import base64, io, json, threading, urllib.error, urllib.request, wave
from http.server import ThreadingHTTPServer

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
    assert body["scored"] is False and body["confidence"] is None and body["unsure"] is False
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


def test_a_recording_over_ten_minutes_is_413(model):
    code, body = server.hear({"audio": b64(wav(601, 8000))})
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
    srv = ThreadingHTTPServer(("127.0.0.1", 0), server.Handler)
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
