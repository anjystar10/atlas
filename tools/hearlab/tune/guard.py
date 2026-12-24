"""The fifty test lines must never be trained on. This refuses any training line or recording that matches them.

  python guard.py [LINES.tsv] [--clips DIR] [--test-clips DIR]

A model tested on what it was trained on looks better than it is, so every training step runs these checks and stops:
  text    the same words as a test line (however the numbers and punctuation are written), or nearly the same
  audio   the same recording as a test recording, also when it was trimmed, made louder or saved again

A new take of a test line, saved under a training line's name, has neither: prepare.py catches that by listening.
"""
import argparse, difflib, hashlib, io, re, sys, wave
from pathlib import Path

HERE = Path(__file__).resolve().parent
LAB = HERE.parent
sys.path.insert(0, str(LAB))
import record                                               # noqa: E402  (read_lines: the recorder's own rules for a list)

TEST_LISTS = (LAB / "fifty.tsv", LAB / "lines.tsv")
LIKE = 0.8                                                  # this much of the words the same, in order, is the same line
UNITS = {w: n for n, w in enumerate("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen "
                                    "fifteen sixteen seventeen eighteen nineteen".split())}
TENS = {w: n * 10 for n, w in enumerate("twenty thirty forty fifty sixty seventy eighty ninety".split(), 2)}


class Leak(SystemExit):
    """Something from the test set is in the training set. Nothing may be trained."""


def words(text):
    """Lower case, no punctuation, each number as its digits: "Twenty-one thousand" and "21,000" come out the same."""
    s = re.sub(r"(?<=\d),(?=\d)", "", text.lower().replace("\u2019", "'")).replace("'", "")
    out, total, part = [], None, 0

    def close():
        nonlocal total, part
        if total is not None:
            out.append(str(total + part))
        total, part = None, 0
    prev = None
    for w in re.findall(r"[^\W_]+", s):
        if w in UNITS or w in TENS:
            v = UNITS.get(w, TENS.get(w))
            joins = total is not None and (part % 100 == 0 if prev in ("hundred", "thousand", "and") else prev in TENS and 0 < v < 10)
            if not joins:
                close(); total = 0
            part += v
        elif w == "hundred" and total is not None and part:
            part *= 100
        elif w == "thousand" and total is not None and part:
            total, part = part * 1000, 0
        elif w == "and" and prev in ("hundred", "thousand"):
            pass
        else:
            if prev == "and" and total is not None:
                close(); out.append("and")
            close(); out.append(w)
        prev = w
    close()
    return out


def test_lines():
    return {f"{p.stem}:{i}": t for p in TEST_LISTS for i, t in record.read_lines(p).items()}


def same_line(text, tests=None):
    """The test line this text is, or None. One- and two-word lines count only when they are exactly the same."""
    a = words(text)
    for i, t in (tests or test_lines()).items():
        b = words(t)
        if a == b or (min(len(a), len(b)) > 3 and difflib.SequenceMatcher(None, a, b, autojunk=False).ratio() >= LIKE):
            return i
    return None


def check_lines(lines):
    tests = test_lines()
    bad = [f"  {i}: {t!r} is the test line {hit}" for i, t in lines.items() if (hit := same_line(t, tests))]
    if bad:
        raise Leak("These training lines are in the test set, so nothing was trained:\n" + "\n".join(bad))


def samples(path):
    import numpy as np
    with wave.open(io.BytesIO(Path(path).read_bytes()), "rb") as w:
        if w.getsampwidth() != 2:
            raise ValueError(f"{path}: not 16-bit")
        x = np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(np.float32) / 32768
        x, rate = x.reshape(-1, w.getnchannels()).mean(1), w.getframerate()
    return x, rate


def small(path):
    """The sound at about 4 kHz: enough to recognise a recording."""
    import numpy as np
    x, rate = samples(path)
    n = int(len(x) * 4000 / rate)
    x = x - x.mean() if len(x) else x
    k = max(1, rate // 4000)
    x = np.convolve(x, np.ones(k) / k, "same") if len(x) else x
    return np.interp(np.linspace(0, len(x) - 1, n), np.arange(len(x)), x) if n else x


def alike(a, b):
    """0 to 1: how much of the shorter recording is the very same sound as somewhere in the longer one."""
    import numpy as np
    if len(a) > len(b):
        a, b = b, a
    if len(a) < 400 or not a.any() or not b.any():
        return 0.0
    n = 1 << (len(a) + len(b)).bit_length()
    hits = np.fft.irfft(np.fft.rfft(b, n) * np.conj(np.fft.rfft(a, n)), n)
    power = np.concatenate([[0], np.cumsum(b * b)])
    size = len(b) - len(a) + 1                              # every place the shorter one fits wholly inside the longer
    room = power[len(a):len(a) + size] - power[:size]
    fits = np.sqrt(np.maximum(room, 0.05 * room.max())) * np.sqrt((a * a).sum())
    return float((np.abs(hits[:size]) / fits).max())


def loud_part(x):
    """Without the quiet at both ends, so a trimmed copy still lies inside the original."""
    import numpy as np
    if not len(x):
        return x
    on = np.flatnonzero(np.abs(x) > 0.1 * np.abs(x).max())
    return x[on[0]:on[-1] + 1] if len(on) else x


def test_recordings(folder):
    if Path(folder).is_dir():
        return sorted(p for p in Path(folder).glob("*.wav") if not p.name.startswith("_"))
    return []


def check_audio(clips, folders):
    """clips: the training recordings. folders: where the test recordings are (missing ones are skipped)."""
    tests = [p for f in folders for p in test_recordings(f)]
    clips = [Path(c) for c in clips]
    places = {p.resolve() for p in tests}
    bad = [f"  {c} is a test recording" for c in clips if c.resolve() in places]
    known = [(p, hashlib.sha256(p.read_bytes()).digest(), loud_part(small(p))) for p in tests]
    for c in clips:
        if c.resolve() in places:
            continue
        h, x = hashlib.sha256(c.read_bytes()).digest(), loud_part(small(c))
        for p, ph, px in known:
            if h == ph or alike(x, px) > (0.7 if min(len(x), len(px)) >= 2000 else 0.95):   # under half a second, chance reaches 0.8
                bad.append(f"  {c.name} is the same recording as the test recording {p.name}"); break
    if bad:
        raise Leak("These recordings are in the test set, so nothing was trained:\n" + "\n".join(bad))
    return len(tests)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("lines", nargs="?", default=str(LAB / "train_lines.tsv"))
    ap.add_argument("--clips"); ap.add_argument("--test-clips", action="append")
    a = ap.parse_args()
    lines = record.read_lines(a.lines)
    check_lines(lines)
    print(f"{len(lines)} training lines: none of them is a test line.")
    if a.clips:
        n = check_audio(test_recordings(a.clips), a.test_clips or [Path.home() / "Documents" / "Atlas voice test"])
        print(f"No training recording is a test recording (compared with {n}).")


if __name__ == "__main__":
    main()
