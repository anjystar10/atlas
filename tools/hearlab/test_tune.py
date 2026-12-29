"""python -m pytest tools/hearlab/test_tune.py     (no graphics card and no model needed)"""
import json, re, sys, wave
from pathlib import Path

import pytest

np = pytest.importorskip("numpy")
sys.path.insert(0, str(Path(__file__).resolve().parent / "tune"))
import accents, common, crowd, go, guard, judge, merge, prepare, train      # noqa: E402

LINES = guard.record.read_lines(guard.LAB / "train_lines.tsv")
FIFTY = guard.record.read_lines(guard.LAB / "fifty.tsv")


def save(path, x, rate=16000):
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate)
        w.writeframes((np.clip(x, -1, 1) * 32767).astype("<i2").tobytes())
    return path


def babble(seed, seconds=3.0, rate=16000):
    """Something shaped like speech: tones that come and go, different for every seed."""
    r = np.random.default_rng(seed); t = np.arange(int(seconds * rate)) / rate
    x = sum(r.uniform(.2, 1) * np.sin(2 * np.pi * r.uniform(90, 1500) * t + r.uniform(0, 6)) for _ in range(12))
    x *= np.interp(t, np.linspace(0, seconds, 24), r.uniform(0, 1, 24))
    return 0.3 * x / np.abs(x).max()


def test_the_training_lines():
    assert len(LINES) == 300 and len({tuple(guard.words(t)) for t in LINES.values()}) == 300
    assert max(len(t.split()) for t in LINES.values()) <= 30          # under 15 s at an easy pace
    first = " ".join(list(LINES.values())[:100])
    for name in ("Atlas", "Anjy", "Stoa", "Claude", "Supabase", "Hugging Face", "twin"):
        assert len(re.findall(name, first, re.I)) >= 3, name
    assert not set(LINES) & set(FIFTY)
    guard.check_lines(LINES)


@pytest.mark.parametrize("line", list(FIFTY.values()))
def test_every_test_line_is_refused(line):
    for text in (line, line.upper().replace(",", ""), "  " + line.rstrip(".?") + " "):
        with pytest.raises(guard.Leak):
            guard.check_lines({"t999": text})


@pytest.mark.parametrize("line", ["Buy 2 contracts at 21,450, with a stop at 21400", "The room number is 407 on the third floor.",
                                  "Remind me to call Tobi at five fifteen this evening please", "Set a timer for 25 minutes",
                                  "Hey Atlas set a reminder for 6 30 tomorrow morning"])
def test_a_test_line_written_another_way_is_refused(line):
    assert guard.same_line(line)


def test_other_lines_are_let_through():
    for line in ("Yeah.", "Set a timer for ten hours and wake Kemi.", "Yes please, go ahead.", "Stop the music."):
        assert guard.same_line(line) is None


def test_a_test_recording_is_refused(tmp_path):
    tests, clips = tmp_path / "test", tmp_path / "train"; tests.mkdir(); clips.mkdir()
    x = babble(1); pad = np.zeros(8000)
    save(tests / "yes.wav", np.concatenate([pad, x, pad]))
    save(tests / "no.wav", babble(2))
    fine = [save(clips / f"t{i:03d}.wav", babble(i)) for i in range(10, 16)]
    assert guard.check_audio(fine, [tests, tmp_path / "missing"]) == 2
    copies = {"same": np.concatenate([pad, x, pad]), "trimmed": x[4000:-6000], "louder": 2 * x,
              "noisy": x + np.random.default_rng(0).normal(0, .01, len(x))}
    for name, y in copies.items():
        with pytest.raises(guard.Leak):
            guard.check_audio([save(clips / f"{name}.wav", y)], [tests])
    with pytest.raises(guard.Leak):
        guard.check_audio([tests / "yes.wav"], [tests])


# ---- prepare

def takes(folder, lines, **odd):
    folder.mkdir(parents=True, exist_ok=True)
    for n, i in enumerate(lines):
        x = np.concatenate([np.zeros(6000), odd.get(i, babble(500 + n)), np.zeros(6000)])
        save(folder / f"{i}.wav", x)


@pytest.fixture
def lab(tmp_path, monkeypatch):
    monkeypatch.setattr(common, "RUNS", tmp_path / "runs"); monkeypatch.setattr(common, "TEST_CLIPS", tmp_path / "test")
    monkeypatch.setattr(common, "GENERAL", tmp_path / "general")

    def run(*more):
        monkeypatch.setattr(sys, "argv", ["prepare.py", "x", "--clips", str(tmp_path / "clips"), "--no-listen", "--least", "10", *more])
        prepare.main()
        r = tmp_path / "runs" / "x"
        return common.read_json(r / "report.json"), common.read_jsonl(r / "train.jsonl"), common.read_jsonl(r / "held.jsonl")
    return run


def test_prepare(tmp_path, lab):
    ids = list(LINES)[:24]
    takes(tmp_path / "clips", ids, t003=np.zeros(30000), t004=babble(4, 20.0))
    report, rows, held = lab()
    assert set(report["left_out"]) == {"t003", "t004"} and report["used"] == 22
    assert not {r["line"] for r in rows} & {r["line"] for r in held} and len(held) == 2
    assert {r["kind"] for r in rows} == {"as-is", "speed", "noise", "none"} and {r["kind"] for r in held} == {"as-is"}
    assert all(Path(r["audio"]).is_file() for r in rows + held)
    assert next(r for r in rows if r["line"] == "t001")["text"] == "language English<asr_text>" + LINES["t001"]
    assert all(r["text"].endswith("<asr_text>") for r in rows if r["kind"] == "none")


def test_prepare_refuses_the_test_set(tmp_path, lab):
    takes(tmp_path / "clips", list(LINES)[:20]); takes(tmp_path / "test", ["yes"], yes=babble(505))
    with pytest.raises(guard.Leak, match="t006.wav"):
        lab()
    (tmp_path / "mine.tsv").write_text("a1\tYes, go ahead and approve it.\n", encoding="utf-8")
    with pytest.raises(guard.Leak, match="fifty:yes"):
        lab("--lines", str(tmp_path / "mine.tsv"))
    assert not (tmp_path / "runs").exists()


def test_too_few_recordings(tmp_path, lab):
    takes(tmp_path / "clips", list(LINES)[:5])
    with pytest.raises(SystemExit, match="Only 5"):
        lab()


def test_never_in_a_repo(tmp_path):
    with pytest.raises(SystemExit, match="git repository"):
        common.private(guard.HERE / "runs")


def test_a_wrong_take_is_left_out():
    tests = guard.test_lines()
    assert "test line" in prepare.wrong_take("Can you hear me clearly?", "Set a timer for 25 minutes.", tests)
    assert "something else" in prepare.wrong_take("Turn the brightness down to forty percent.", "Who won the match last night?", tests)
    assert prepare.wrong_take("Ask Claude why the last build failed.", "Ask cloud why the last bill failed", tests) is None
    assert prepare.wrong_take("Nope, leave it as it is.", "No, leave it as it is.", tests) is None


def test_the_base_models_own_writing_is_kept_when_it_is_right():
    pytest.importorskip("whisper_normalizer"); norm = prepare.score.normaliser()
    line = "Remind me at half past four to charge my earbuds."
    assert prepare.written(line, "Remind me at 4:30 to charge my earbuds.", norm) == "Remind me at 4:30 to charge my earbuds."
    assert prepare.written(line, "Remind me at 4:30 to charge my airbags.", norm) == line == prepare.written(line, None, norm)
    assert prepare.written("Don't open it.", "Do open it.", norm) == "Don't open it."


# ---- train

def test_every_pass_has_every_line_once_and_repeats_after_a_restart():
    rows = [{"line": i, "kind": k} for i in "abcdef" for k in ("as-is", "speed", "noise")]
    one = train.order(rows, 0, 7)
    assert sorted(r["line"] for r in one) == list("abcdef") and one == train.order(rows, 0, 7) != train.order(rows, 1, 7)


def test_what_learns():
    for n in ("thinker.audio_tower.layers.3.self_attn.out_proj", "thinker.model.layers.27.self_attn.o_proj"):
        assert re.fullmatch(train.WHERE, n)
    for n in ("thinker.lm_head", "thinker.model.layers.2.mlp.up_proj", "thinker.audio_tower.proj1", "thinker.model.embed_tokens"):
        assert not re.fullmatch(train.WHERE, n)


def test_not_while_he_records(monkeypatch):
    monkeypatch.setattr(common, "on_mains", lambda: False)
    with pytest.raises(SystemExit, match="on battery"):
        common.card_free_or_stop()
    monkeypatch.setitem(common.__dict__, "_looked", [-99.0])
    assert "battery" in common.card_wanted()
    monkeypatch.setattr(common, "on_mains", lambda: True)
    monkeypatch.setattr(common, "recording_now", lambda: True)
    with pytest.raises(SystemExit, match="recorder is open"):
        common.card_free_or_stop()
    monkeypatch.setattr(common, "recording_now", lambda: False); monkeypatch.setattr(common, "card_used", lambda: 4800)
    with pytest.raises(SystemExit, match="Something else is using"):
        common.card_free_or_stop()


# ---- merge

@pytest.fixture
def small_model(tmp_path):
    torch = pytest.importorskip("torch"); st = pytest.importorskip("safetensors.torch")
    base, add = tmp_path / "base", tmp_path / "best"; base.mkdir(); add.mkdir()
    k = "thinker.model.layers.0.self_attn.q_proj"
    w = {k + ".weight": torch.randn(6, 4, dtype=torch.float32), "thinker.lm_head.weight": torch.randn(5, 4)}
    st.save_file(w, str(base / "model.safetensors")); (base / "config.json").write_text("{}")
    a, b = torch.randn(2, 4), torch.randn(6, 2)
    st.save_file({k + ".lora_A.weight": a, k + ".lora_B.weight": b}, str(add / "adapter.safetensors"))
    (add / "adapter.json").write_text(json.dumps({"rank": 2, "scale": 2.0, "base": str(base)}))
    return base, add, k, w, a, b


def test_merge(tmp_path, small_model):
    import torch
    from safetensors.torch import load_file
    base, add, k, w, a, b = small_model; before = merge.fingerprint(base), (base / "model.safetensors").read_bytes()
    assert merge.merge(base, add, tmp_path / "out") == 1
    index = common.read_json(tmp_path / "out" / "model.safetensors.index.json")["weight_map"]
    got = load_file(str(tmp_path / "out" / index[k + ".weight"]))
    assert torch.allclose(got[k + ".weight"], w[k + ".weight"] + 2 * b @ a, atol=1e-5) and torch.equal(got["thinker.lm_head.weight"], w["thinker.lm_head.weight"])
    assert (merge.fingerprint(base), (base / "model.safetensors").read_bytes()) == before and (tmp_path / "out" / "config.json").exists()


def test_merge_never_touches_the_base(small_model):
    base, add, *_ = small_model
    for out in (base, base / "tuned", base.parent):
        with pytest.raises(SystemExit, match="may not be written over"):
            merge.merge(base, add, out)


# ---- judge

def result(lines, heard=(), quiet=True, failed=()):
    pytest.importorskip("whisper_normalizer"); jiwer = pytest.importorskip("jiwer")
    norm, heard, rows = judge.score.normaliser(), dict(heard), []
    names = common.HINT.split(", ")
    for i, said in lines.items():
        h = heard.get(i, said); m = jiwer.process_words(norm(said), norm(h) or ""); wn = judge.score.names_in(said, names)
        rows.append({"clip": i, "kind": "speech", "said": said, "heard": h, "words": len(norm(said).split()), "errors": m.substitutions + m.deletions + m.insertions,
                     "names_missed": [n for n in wn if n not in judge.score.names_in(h, wn)], "error": "500" if i in failed else None})
    rows.append({"clip": "_noise", "kind": "no speech", "ok": quiet, "error": None})
    return {"rows": rows}


POOR = {i: re.sub(r"\b(the|a|me|my|it|to|on)\b", "uh", FIFTY[i]) for i in ("reminder", "weather", "music", "file_find", "archive", "emails", "ask_error", "hard_auth")}
TWELVE = guard.record.read_lines(guard.LAB / "lines.tsv")


def judged(his_base, his_tuned, gen_base=None, gen_tuned=None):
    norm = judge.score.normaliser()
    return judge.verdict(judge.side(his_base, his_tuned, norm), judge.side(gen_base or result(TWELVE), gen_tuned or result(TWELVE), norm))


def test_it_wins_when_everything_holds():
    assert judged(result(FIFTY, POOR), result(FIFTY)) == (True, [])


@pytest.mark.parametrize("why,make", [
    ("doesn't hear him better", lambda: judged(result(FIFTY), result(FIFTY))),
    ("could be luck", lambda: judged(result(FIFTY, {"music": "Open."}), result(FIFTY))),
    ("worse at general speech", lambda: judged(result(FIFTY, POOR), result(FIFTY), None, result(TWELVE, {"hardword": "Presto is a word."}))),
    ("amount", lambda: judged(result(FIFTY, POOR), result(FIFTY, {"fix_amount": "Buy three contracts on the demo account, no, make it nine."}))),
    ("yes/no", lambda: judged(result(FIFTY, POOR), result(FIFTY, {"dont": "Do place that order."}))),
    ("yes/no", lambda: judged(result(FIFTY, POOR), result(FIFTY, {"weather": "Yes, is it going to rain in Lagos this afternoon?"}))),
    ("misses more names", lambda: judged(result(FIFTY, POOR), result(FIFTY, {"stoa": "Open store and log today's workout."}))),
    ("nobody speaks", lambda: judged(result(FIFTY, POOR), result(FIFTY), None, result(TWELVE, quiet=False))),
    ("requests failed", lambda: judged(result(FIFTY, POOR), result(FIFTY, failed=["wait"]))),
    ("45 are needed", lambda: judged(*(result(dict(list(FIFTY.items())[:44]), p) for p in (POOR, {})))),
])
def test_it_loses(why, make):
    wins, no = make()
    assert not wins and why in " ".join(no)


def test_go_needs_the_test_recordings(tmp_path, monkeypatch):
    monkeypatch.setattr(sys, "argv", ["go.py", "x", "--test-clips", str(tmp_path)])
    monkeypatch.setattr(go.subprocess, "Popen", lambda *a, **k: pytest.fail("nothing may start"))
    with pytest.raises(SystemExit, match="0 of the fifty"):
        go.main()


def test_go_stops_a_step_when_the_recorder_opens(tmp_path, monkeypatch):
    for i in FIFTY:
        (tmp_path / f"{i}.wav").write_bytes(b"")
    (tmp_path / "slow.py").write_text("import time; time.sleep(60)")
    real, started = go.subprocess.Popen, []
    monkeypatch.setattr(go.subprocess, "Popen", lambda cmd, **k: started.append(real([sys.executable, str(tmp_path / "slow.py")])) or started[-1])
    monkeypatch.setattr(common, "RUNS", tmp_path / "runs"); monkeypatch.setattr(common, "recording_now", lambda: True)
    monkeypatch.setattr(sys, "argv", ["go.py", "x", "--test-clips", str(tmp_path)])
    with pytest.raises(SystemExit, match="recorder was opened"):
        go.main()
    assert len(started) == 1 and started[0].poll() is not None


# ---- speech by many people

@pytest.fixture
def norm():
    pytest.importorskip("whisper_normalizer")
    return judge.score.normaliser()


def test_dress_keeps_the_words_and_the_base_models_writing(norm):
    d = lambda said, heard: crowd.dress(said, heard, norm)
    assert d("OKAY REMIND ME AT SIX THIRTY", "Okay, remind me at 6:30.") == "Okay, remind me at 6:30."
    assert d("I WORK IN A VETERINARY CLINIC IN ABUJA", "I work in a military clinic in Abuja.") == "I work in a veterinary clinic in Abuja."
    assert d("Emem looks good", "Imam looks good.") == "Emem looks good."
    assert d("Four boys lurk outside his house.", "For boys look outside.") == "Four boys lurk outside his house."
    assert d("HAVE YOU EATEN THAT BEFORE", "Before, when I was.") == "Have you eaten that before."
    assert d("IT'S A GAMERS KIND OF A MOVIE I THINK", "Mask kind of a movie, I think.") == "It's a gamers kind of a movie, I think."
    for said, heard in (("DO NOT SEND IT TO HIM", "Do send it."), ("TWENTY ONE THOUSAND NAIRA", "Twenty thousand naira.")):
        assert norm(d(said, heard)) == norm(said)


def test_a_wrong_transcript_is_noticed(norm):
    assert crowd.differs("Four boys lurk outside", "Four boys lurk outside.", norm) == 0
    assert crowd.differs("Four boys lurk outside", "The price of gold went up", norm) > 0.5


def test_speakers_are_apart():
    for val, test in ((accents.SLR_VAL, accents.SLR_TEST), (accents.NAIJA_VAL, accents.NAIJA_TEST), (accents.EDACC_VAL, accents.EDACC_TEST)):
        assert not val & test and not (val | test) & accents.EDACC_TRAIN


def test_crowd(tmp_path, monkeypatch, norm):
    monkeypatch.setattr(accents, "SPEECH", tmp_path / "speech"); monkeypatch.setattr(common, "RUNS", tmp_path / "runs")
    monkeypatch.setattr(common, "TEST_CLIPS", tmp_path / "none"); monkeypatch.setattr(common, "GENERAL", tmp_path / "none"); (tmp_path / "speech").mkdir()
    shelf = accents.Shelf("slr70"); lines = list(LINES.values())
    for n in range(40):
        who = ["02436", "09697", "a", "b", "c"][n % 5]
        shelf.add(f"x{n}", babble(n), "Set a timer for twenty five minutes." if n == 2 else lines[n % 5 and n], who, accents.side(who, accents.SLR_VAL, accents.SLR_TEST))
    assert len(shelf.have) == 40 and len(accents.Shelf("slr70").have) == 40
    monkeypatch.setattr(crowd, "listen", lambda rows, path: {f"{r['source']}/{r['id']}": "Nothing like it at all" if r["id"] == "x3" else r["said"] for r in rows})
    monkeypatch.setattr(sys, "argv", ["crowd.py", "n"]); crowd.main()
    rows, held = (common.read_jsonl(tmp_path / "runs" / "n" / f"{k}.jsonl") for k in ("train", "held"))
    who = {f"slr70/{r['id']}": r["speaker"][6:] for r in common.read_jsonl(tmp_path / "speech" / "slr70.jsonl")}
    assert {who[r["line"]] for r in rows if r["kind"] != "none"} == {"a", "b", "c"} and {who[r["line"]] for r in held} == {"02436"}
    assert not {"slr70/x2", "slr70/x3"} & {r["line"] for r in rows}            # a test line, and a wrong transcript
    tested = guard.record.read_lines(tmp_path / "speech" / "judge-nigerian" / "lines.tsv")
    assert len(tested) == 8 and not {r["text"].split(">")[1] for r in rows} & set(tested.values())


def test_many_people_verdict():
    s = {"failed": 0, "wrong": [500, 505], "better": 40, "worse": 43, "slips": [9, 9]}
    assert judge.crowd_verdict("x", s) == []
    for bad in ({"wrong": [500, 560]}, {"wrong": [500, 520], "better": 10, "worse": 40}, {"slips": [9, 10]}, {"failed": 1}):
        assert judge.crowd_verdict("x", {**s, **bad})


def test_a_one_word_test_recording(tmp_path):
    """Measured: "Wait." (0.17 s of voice) is up to 0.8 like a piece of any long clip by somebody else."""
    t = np.arange(3200) / 16000; word = 0.3 * np.sin(2 * np.pi * 130 * t) * np.hanning(3200)
    tests = tmp_path / "test"; tests.mkdir(); pad = np.zeros(4000)
    save(tests / "wait.wav", np.concatenate([pad, word, pad]))
    hum = 0.3 * np.sin(2 * np.pi * 127 * np.arange(48000) / 16000) * (1 + 0.5 * np.sin(np.arange(48000) / 700))
    assert guard.check_audio([save(tmp_path / "other.wav", hum)], [tests]) == 1
    with pytest.raises(guard.Leak):
        guard.check_audio([save(tmp_path / "copy.wav", np.concatenate([pad[:3000], 1.5 * word, pad]))], [tests])


@pytest.mark.skipif(sys.platform != "win32", reason="Windows only")
def test_full_speed_is_asked_for_our_own_program():
    pytest.importorskip("psutil"); import subprocess
    p = subprocess.Popen([sys.executable, "-c", "input()"], stdin=subprocess.PIPE)
    try:
        assert common.full_speed() and common.full_speed(p.pid)
    finally:
        p.stdin.close(); p.wait(20)
    assert not common.full_speed(p.pid)                      # gone: no error, just no
