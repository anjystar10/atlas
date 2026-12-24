"""python -m pytest tools/hearlab/test_tune.py     (no graphics card and no model needed)"""
import re, sys, wave
from pathlib import Path

import pytest

np = pytest.importorskip("numpy")
sys.path.insert(0, str(Path(__file__).resolve().parent / "tune"))
import guard                                                # noqa: E402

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
