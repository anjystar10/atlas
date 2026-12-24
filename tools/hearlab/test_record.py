"""python -m pytest tools/hearlab/test_record.py     (the recorder, the fifty lines, and score.py's comparison)"""
import array, http.client, io, json, math, os, sys, threading, wave

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import record, score

FIFTY = record.read_lines(record.HERE / "fifty.tsv")


def tone(seconds=1.5, amp=6000, pad=0.4, rate=16000, channels=1):
    n, p = int(seconds * rate), int(pad * rate)
    s = array.array("h", [0] * p + [int(amp * math.sin(i * 0.2)) for i in range(n)] + [0] * p)
    b = io.BytesIO()
    with wave.open(b, "wb") as w:
        w.setnchannels(channels); w.setsampwidth(2); w.setframerate(rate); w.writeframes(s.tobytes())
    return b.getvalue()


@pytest.fixture
def srv(tmp_path):
    s = record.make_server(FIFTY, tmp_path / "takes")
    threading.Thread(target=s.serve_forever, daemon=True).start()
    yield s
    s.shutdown(); s.server_close()


def ask(s, method, path, body=None, token=None, **headers):
    host = f"127.0.0.1:{s.server_address[1]}"
    h = {"Host": host}
    if method == "POST":
        h["Origin"] = f"http://{host}"
    h.update({k.replace("_", "-"): v for k, v in headers.items()})
    c = http.client.HTTPConnection("127.0.0.1", s.server_address[1], timeout=10)
    c.request(method, f"/{s.token if token is None else token}/{path}", body, {k: v for k, v in h.items() if v is not None})
    r = c.getresponse(); data = r.read(); c.close()
    return r.status, data


def files(s):
    return sorted(os.listdir(s.takes.folder))


def test_fifty_lines():
    rows = [r for r in (record.HERE / "fifty.tsv").read_text(encoding="utf-8").splitlines() if r.strip()]
    assert len(rows) == len(FIFTY) == 50
    twelve = record.read_lines(record.HERE / "lines.tsv")
    assert len(twelve) == 12 and all(FIFTY[i] == t for i, t in twelve.items())
    sizes = [len(t.split()) for t in FIFTY.values()]
    assert sum(n >= 25 for n in sizes) == 3 and sum(n <= 2 for n in sizes) == 5
    assert score.refs(record.HERE / "fifty.tsv") == FIFTY and score.refs() == twelve


def test_saves_plays_and_resumes(srv):
    state = json.loads(ask(srv, "GET", "state")[1])
    assert not any(l["done"] for l in state["lines"])
    assert ask(srv, "POST", "take/reminder", tone()) == (200, b'{"warnings": []}')
    assert ask(srv, "GET", "take/reminder?v=1") == (200, tone())
    assert files(srv) == ["reminder.wav"]
    (srv.takes.folder / "stoa.wav").write_bytes(b"half a file")
    again = record.make_server(FIFTY, srv.takes.folder)      # closed, and started again another day
    lines = again.takes.state()["lines"]; again.server_close()
    assert [l["id"] for l in lines if l["done"]] == ["reminder"]
    assert next(l["id"] for l in lines if not l["done"]) == "stoa"


def test_redo_replaces_only_that_take(srv):
    ask(srv, "POST", "take/yes", tone(1)); ask(srv, "POST", "take/no", tone(1))
    assert ask(srv, "POST", "take/yes", tone(2))[0] == 200
    assert files(srv) == ["no.wav", "yes.wav"]
    assert (srv.takes.folder / "yes.wav").read_bytes() == tone(2)
    assert (srv.takes.folder / "no.wav").read_bytes() == tone(1)


def test_a_failed_redo_keeps_the_old_take(srv, monkeypatch):
    ask(srv, "POST", "take/yes", tone(1))
    assert ask(srv, "POST", "take/yes", b"rubbish")[0] == 400
    def full(*a):
        raise OSError(28, "No space left on device")
    with monkeypatch.context() as m:
        m.setattr(record.os, "replace", full)
        assert ask(srv, "POST", "take/yes", tone(2))[0] == 500
    assert files(srv) == ["yes.wav"] and (srv.takes.folder / "yes.wav").read_bytes() == tone(1)


@pytest.mark.parametrize("path", ["take/../escape", "take/..%2fescape", "take/..\\escape", "take/C:evil", "take/yes/../../x",
                                  "take/unknown", "take/", "../record.py", "take/yes.wav", "take/%79es", "record.py"])
def test_path_traversal(srv, path):
    assert ask(srv, "POST", path, tone())[0] == 404
    assert ask(srv, "GET", path)[0] == 404
    assert files(srv) == [] and os.listdir(srv.takes.folder.parent) == ["takes"]


@pytest.mark.parametrize("token", ["", "wrong", "%00", "take"])
def test_bad_token(srv, token):
    for method, path in (("GET", ""), ("GET", "state"), ("POST", "take/yes")):
        assert ask(srv, method, path, tone() if method == "POST" else None, token=token)[0] == 403
    assert files(srv) == []


@pytest.mark.parametrize("headers", [{"Host": "evil.example"}, {"Host": "localhost:1"}, {"Host": "127.0.0.1"},
                                     {"Origin": "https://evil.example"}, {"Origin": "null"}])
def test_foreign_host_or_origin(srv, headers):
    assert ask(srv, "POST", "take/yes", tone(), **headers)[0] == 403
    assert ask(srv, "GET", "state", **headers)[0] == 403
    assert files(srv) == []


def test_a_write_needs_an_origin(srv):
    assert ask(srv, "POST", "take/yes", tone(), Origin=None)[0] == 403


def test_oversize_is_refused_before_it_is_read(srv):
    assert ask(srv, "POST", "take/yes", None, Content_Length=str(record.MAX_BODY + 1))[0] == 413
    assert ask(srv, "POST", "take/yes", None, Content_Length="-1")[0] == 411
    assert files(srv) == []


@pytest.mark.parametrize("body", [b"", b"hello", b"RIFF1234WAVE", tone(rate=44100), tone(channels=2), tone()[:-100], tone(0.01, pad=0)])
def test_not_a_usable_wav(srv, body):
    assert ask(srv, "POST", "take/yes", body)[0] == 400
    assert files(srv) == []


def test_never_inside_a_repo(tmp_path):
    (tmp_path / ".git").write_text("gitdir: elsewhere")
    with pytest.raises(ValueError):
        record.make_server(FIFTY, tmp_path / "a" / "b")
    with pytest.raises(ValueError):
        record.make_server(FIFTY, record.HERE / "takes")
    assert not (tmp_path / "a").exists() and not (record.HERE / "takes").exists()


def test_only_this_laptop(srv):
    assert srv.server_address[0] == "127.0.0.1"


@pytest.mark.parametrize("clip,word", [(tone(amp=0), "couldn't hear"), (tone(amp=60), "couldn't hear"), (tone(amp=32767), "too loud"),
                                       (tone(pad=0), "start may be cut off"), (tone(pad=0), "end may be cut off"),
                                       (tone(0.15), "very short")])
def test_warns(clip, word):
    assert word in " ".join(record.warnings_for(record.pcm_of(clip), "Yes, go ahead and approve it."))


def test_page_loads_nothing_from_outside(srv):
    status, page = ask(srv, "GET", "")
    assert status == 200 and b"NONCE" not in page and b"http" not in page
    assert ask(srv, "GET", "onest.ttf")[0] == 200


# ---- score.py compare

def result(tag, heard, errors=None, failed=()):
    pytest.importorskip("whisper_normalizer"); jiwer = pytest.importorskip("jiwer")
    norm, names, rows = score.normaliser(), ["Atlas", "Stoa", "Claude", "Supabase", "Anjy", "Hugging Face", "twin"], []
    for i, said in FIFTY.items():
        h = heard.get(i, said); m = jiwer.process_words(norm(said), norm(h)); wn = score.names_in(said, names)
        rows.append({"clip": i, "kind": "speech", "said": said, "heard": h, "words": len(norm(said).split()),
                     "errors": m.substitutions + m.deletions + m.insertions, "names": len(wn),
                     "names_missed": [n for n in wn if n not in score.names_in(h, wn)], "error": "429" if i in failed else None})
    return {"summary": {"tag": tag}, "rows": rows}


def report(a, b):
    return score.compare(a, b, score.normaliser())


def test_compare_says_who_won():
    bad = {"stoa": "Open store and log today's workout.", "claude": "Ask cloud to review the Rust rewrite, then push it to the hearing branch.",
           "trade": "Buy two contracts at 21,540, with a stop at 21,400.", "dont": "Do place that order.", "weather": "Is it going to train in Lagos?",
           "music": "Open Spotify.", "timer": "Set a time."}
    text = report(result("qwen", {}), result("whisper", bad))
    assert "**qwen won.**" in text
    assert "missed the name Stoa" in text and "wrong number" in text and "yes/no changed" in text and "7 lines they heard differently" in text


def test_compare_is_careful():
    assert "tie" in report(result("a", {}), result("b", {}))
    assert "luck" in report(result("a", {}), result("b", {"weather": "Is it going to train in Lagos this afternoon?"}))
    mixed = report(result("a", {"dont": "Do place that order."}), result("b", {"weather": "Rain?", "music": "Open."}))
    assert "No clear winner: a got fewer words wrong, but did worse on yes/no lines" in mixed
    gone = report(result("a", {}), result("b", {i: "" for i in list(FIFTY)[:9]}, failed=list(FIFTY)[:9]))
    assert "Don't decide yet" in gone and "Compared on 41" in gone


@pytest.mark.parametrize("a,b", [("at quarter past three", "at 3:15"), ("six o'clock, and again at ten past six", "6:00, and again at 6:10"),
                                 ("six thirty tomorrow", "6:30 tomorrow"), ("eighteen thousand five hundred naira", "\u20a618,500"),
                                 ("one point zero eight five", "1.085"), ("four zero seven", "407"),
                                 ("one hundred and fifty dollars", "$150"), ("thirty percent", "30%"), ("Don't", "Don\u2019t"),
                                 ("twenty one thousand four hundred and fifty", "21,450")])
def test_numbers_written_either_way_are_equal(a, b):
    pytest.importorskip("whisper_normalizer")
    norm = score.normaliser()
    assert norm(a) == norm(b)


def test_groq_key_is_never_shown(monkeypatch):
    import urllib.error
    def refuse(req, timeout):
        assert req.get_header("Authorization") == "Bearer sekret"
        raise urllib.error.HTTPError(req.full_url, 401, "no", {}, io.BytesIO(b"bad key sekret"))
    monkeypatch.setattr(score.urllib.request, "urlopen", refuse)
    assert score.hear_groq("sekret", b"", "", "en") == {"text": "", "error": "401 bad key ***"}


def test_groq_waits_when_told_to(monkeypatch):
    import urllib.error
    asked, slept = [], []
    def busy(req, timeout):
        asked.append(1)
        if len(asked) < 3:
            raise urllib.error.HTTPError(req.full_url, 429, "slow", {"Retry-After": "7"}, io.BytesIO(b""))
        return io.BytesIO(b'{"text": " hi "}')
    monkeypatch.setattr(score.urllib.request, "urlopen", busy); monkeypatch.setattr(score.time, "sleep", slept.append)
    assert score.hear_groq("k", b"", "", "en")["text"] == "hi" and slept == [7, 7]


def test_groq_needs_a_clear_yes(tmp_path, monkeypatch):
    pytest.importorskip("jiwer")
    (tmp_path / "yes.wav").write_bytes(tone())
    sent = []
    monkeypatch.setattr(score, "hear_groq", lambda *a: sent.append(1) or {"text": "Yes, go ahead and approve it."})
    monkeypatch.setenv("GROQ_API_KEY", "sekret")
    args = ["score.py", str(tmp_path), str(tmp_path / "results"), "--engine", "groq", "--tag", "w"]
    monkeypatch.setattr(sys, "argv", args)
    with pytest.raises(SystemExit, match="your voice goes to Groq"):
        score.main()
    assert not sent
    monkeypatch.setattr(sys, "argv", args + ["--yes-send-to-groq"])
    score.main()
    assert sent and "sekret" not in (tmp_path / "results" / "w.json").read_text()
