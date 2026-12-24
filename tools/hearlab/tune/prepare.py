"""Step 1: turn his recordings of train_lines.tsv into training data.

  python prepare.py NAME [--clips DIR] [--lines FILE] [--no-listen]

  1. refuses everything if a line or a recording belongs to the fifty test lines (guard.py)
  2. leaves out takes that are silent, distorted, cut off or too long, and lists them so he can redo them
  3. has the base model listen to every take, and leaves out the ones where something else was said (a training line that
     isn't what was said teaches mistakes; a take of a TEST line must not be trained on, whatever its file is called)
  4. keeps every eighth line apart, to tell when to stop training: no version of it is trained on
  5. makes a faster or slower and a slightly noisy copy of the rest, and a few recordings of nobody speaking
  6. has Windows' own voices read every third line, so the model keeps hearing other people too

Where the base model already hears a take right, its own way of writing it is what gets trained ("6:30", not "six thirty"):
otherwise the tuned model would change how it writes times and amounts, not only how well it hears.

Writes RUNS/NAME/{train,held}.jsonl in the format of Qwen's own fine-tuning script, plus sound/ and report.json.
"""
import argparse, difflib, hashlib, os, shutil, subprocess, sys, wave

import numpy as np

import common, guard
from common import RATE, record, seeded, stop

sys.path.insert(0, str(guard.LAB))
import score                                                # noqa: E402

LONGEST = 15.0              # seconds. Longer ones need more of the card's 6 GB
HOLD_EVERY = 8
SAID = "language English<asr_text>"                         # what server.py asks for with "language": "en"


def save(path, x):
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE)
        w.writeframes((np.clip(x, -1, 1) * 32767).astype("<i2").tobytes())


def hiss(n, rng):
    """Room-like noise: more low rumble than hiss, loudness 1."""
    f = np.fft.rfft(rng.normal(size=n)); f /= np.maximum(1, np.arange(len(f)) * RATE / n / 200) ** rng.uniform(0.3, 1.0)
    x = np.fft.irfft(f, n)
    return x / max(1e-9, np.sqrt((x * x).mean()))


def faster(x, by):
    return np.interp(np.arange(0, len(x) - 1, by), np.arange(len(x)), x)


def noisy(x, rng, snr):
    loud = np.sqrt(np.mean(np.sort(x * x)[len(x) // 2:]))    # the speech, not the pauses
    return x + hiss(len(x), rng) * loud * 10 ** (-snr / 20)


def hint_for(key):
    """Atlas sends a names hint with every recording, and it changes. So: mostly the usual one, sometimes a part of it in
    another order, sometimes none. The model must not learn to lean on one fixed hint, nor to do without."""
    r = seeded("hint", key); names = [n.strip() for n in common.HINT.split(",")]
    x = r.random()
    if x < 0.55:
        return common.HINT
    if x < 0.85:
        return ", ".join(r.sample(names, r.randint(2, len(names))))
    return ""


def close(said, heard):
    """0 to 1: how much of the line the base model heard."""
    a, b = guard.words(said), guard.words(heard)
    return difflib.SequenceMatcher(None, " ".join(a), " ".join(b), autojunk=False).ratio()


def wrong_take(line, heard, tests):
    """Why a take can't be used, or None. Loose on purpose: what the base model mishears is what training is for."""
    test = guard.same_line(heard, tests)
    if test and len(guard.words(heard)) > 2:
        return f"what was said is the test line {test}"
    if len(guard.words(line)) >= 4 and close(line, heard) < 0.45:
        return f"it sounds like something else was said: {heard!r}"
    return None


def written(line, heard, norm):
    """The text to train on: the base model's own writing when every word of it is right, else the line."""
    return heard.strip() if heard and norm(heard) == norm(line) else line


def other_voices(lines, out):
    """Windows' own voices reading these lines: {id: path}, or {} where there are none."""
    if os.name != "nt" or not lines:
        return {}
    out.mkdir(parents=True); tsv = out / "lines.tsv"
    tsv.write_text("".join(f"{i}\t{t}\n" for i, t in lines.items()), encoding="utf-8")
    r = subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", str(guard.HERE / "others.ps1"),
                        "-Lines", str(tsv), "-Out", str(out)], capture_output=True, text=True, creationflags=subprocess.CREATE_NO_WINDOW)
    if r.returncode:
        print("Windows' own voices can't be used here, so only his voice is trained on.", flush=True)
        return {}
    return {i: out / f"{i}.other.wav" for i in lines if (out / f"{i}.other.wav").is_file()}


def pick(lines, folder):
    """(usable {id: path}, left out {id: why}). A missing take is not a problem: he may stop after any line."""
    good, out = {}, {}
    for i, text in lines.items():
        path = folder / f"{i}.wav"
        if not path.is_file():
            continue
        try:
            pcm = record.pcm_of(path.read_bytes())
        except ValueError as e:
            out[i] = str(e); continue
        bad = [w for w in record.warnings_for(pcm, text) if "very short" not in w]
        if len(pcm) / 2 / RATE > LONGEST:
            bad.append(f"Longer than {LONGEST:.0f} seconds.")
        if bad:
            out[i] = " ".join(bad)
        else:
            good[i] = path
    return good, out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("name"); ap.add_argument("--clips", default=str(common.CLIPS)); ap.add_argument("--lines", default=str(guard.LAB / "train_lines.tsv"))
    ap.add_argument("--test-clips", action="append", help="more folders of test recordings to keep out")
    ap.add_argument("--no-listen", action="store_true", help="skip step 3 (then a wrong take is trained on)")
    ap.add_argument("--least", type=int, default=60, help="refuse to go on with fewer usable takes than this")
    a = ap.parse_args()
    run = common.private(common.RUNS / a.name); folder = common.private(a.clips)
    lines, tests = record.read_lines(a.lines), guard.test_lines()
    guard.check_lines(lines)
    if (run / "state.pt").exists():
        stop(f"{run} already holds a training run. Use another name, or delete that folder.")
    good, out = pick(lines, folder)
    strays = sorted(p.name for p in folder.glob("*.wav") if p.stem not in lines) if folder.is_dir() else []
    compared = guard.check_audio(good.values(), [common.TEST_CLIPS, common.GENERAL, *(a.test_clips or [])])
    if len(good) < a.least:
        stop(f"Only {len(good)} usable recordings in {folder}; at least {a.least} are needed. Record more, then run this again."
             + "".join(f"\n  {i}: {w}" for i, w in out.items()))
    heard, heard_others, others = {}, {}, {}
    if not a.no_listen:
        common.card_free_or_stop()
        print(f"Listening to {len(good)} recordings with the base model...", flush=True)
        import torch
        m = common.load_base()
        for i, p in good.items():
            with torch.inference_mode():
                heard[i] = m.transcribe(audio=(common.read_audio(p), RATE), context=common.HINT, language="English")[0].text
        for i in list(good):
            why = wrong_take(lines[i], heard[i], tests)
            if why:
                out[i] = why; del good[i]
        if len(good) < a.least:
            stop(f"Only {len(good)} recordings are left after listening; at least {a.least} are needed."
                 + "".join(f"\n  {i}: {w}" for i, w in out.items()))
    if run.exists():
        shutil.rmtree(run)
    (run / "sound").mkdir(parents=True)
    ids = list(good); held = set(ids[HOLD_EVERY - 1::HOLD_EVERY])
    if not a.no_listen:
        others = other_voices({i: lines[i] for i in [x for x in ids if x not in held][::3]}, run / "others")
        for i, p in others.items():
            with torch.inference_mode():
                heard_others[i] = m.transcribe(audio=(common.read_audio(p), RATE), context=common.HINT, language="English")[0].text
    train, keep, secs, norm = [], [], 0.0, score.normaliser()
    for i in ids:
        x = common.read_audio(good[i]); rng = np.random.default_rng(int(hashlib.sha256(i.encode()).hexdigest()[:8], 16))
        copies = {"as-is": x}
        if i not in held:
            by = rng.uniform(0.92, 0.98) if rng.random() < 0.5 else rng.uniform(1.02, 1.08)
            copies["speed"] = faster(x, by)
            copies["noise"] = noisy(x, rng, rng.uniform(12, 25)) * rng.uniform(0.5, 1.0)
            secs += len(x) / RATE
        for kind, y in copies.items():
            path = run / "sound" / f"{i}.{kind}.wav"; save(path, y)
            (keep if i in held else train).append({"audio": str(path), "text": SAID + written(lines[i], heard.get(i), norm), "prompt": hint_for(f"{i}.{kind}"),
                                                   "line": i, "kind": kind})
    for i, p in others.items():
        train.append({"audio": str(p), "text": SAID + written(lines[i], heard_others[i], norm), "prompt": hint_for(f"{i}.other"),
                      "line": f"{i}-other", "kind": "other"})
    for n in range(max(1, len(train) // 3 // 25)):           # nobody speaks: write nothing, not the hint and not a guess
        rng = np.random.default_rng(9000 + n); path = run / "sound" / f"none{n}.wav"
        save(path, hiss(int(RATE * rng.uniform(1.0, 5.0)), rng) * 10 ** rng.uniform(-3.5, -1.3))
        train.append({"audio": str(path), "text": SAID, "prompt": common.HINT, "line": f"none{n}", "kind": "none"})
    report = {"name": a.name, "clips": str(folder), "lines": str(a.lines), "used": len(ids), "trained_on": len(ids) - len(held),
              "held_apart": sorted(held), "minutes_of_speech": round(secs / 60, 1), "other_voices": len(others), "left_out": out, "unknown_files": strays,
              "listened": not a.no_listen, "compared_with_test_recordings": compared, "heard_by_base": heard,
              "source_sha256": sorted(hashlib.sha256(p.read_bytes()).hexdigest() for p in good.values())}
    common.write_json(run / "report.json", report)
    for name, rows in (("held", keep), ("train", train)):
        with open(run / f"{name}.part", "w", encoding="utf-8") as f:
            f.writelines(common.json.dumps(r, ensure_ascii=False) + "\n" for r in rows)
        os.replace(run / f"{name}.part", run / f"{name}.jsonl")   # train.jsonl last: go.py takes it as "prepared"
    print(f"{len(ids)} recordings ready: {len(ids) - len(held)} to train on ({report['minutes_of_speech']} minutes), "
          f"{len(held)} kept apart. Compared with {compared} test recordings: none is among them.")
    if out:
        print(f"{len(out)} left out. Redo these in the recorder if you like:" + "".join(f"\n  {i} ({lines[i]!r}): {w}" for i, w in out.items()))
    if strays:
        print("Not in the list of lines, ignored:", ", ".join(strays))


if __name__ == "__main__":
    main()
