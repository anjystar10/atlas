"""Step 1 for speech by many people (accents.py): make it training data. The other steps are the same as for his own lines.

  python crowd.py NAME          the base model listens to every clip first (an hour or two); run it again to carry on

  1. nothing from the fifty test lines goes in, nor any sentence that is read in the validation or test clips
  2. a clip is left out when the base model hears more than half of it differently: then the transcript is probably wrong
  3. the text trained on is the clip's transcript, in the base model's own way of writing (capitals, full stops, "6:30")
  4. many clips get a names hint, as Atlas sends one: often with names that are in the clip, often with names that aren't
  5. half of each pass over the data is noisy or faster or slower copies

Writes RUNS/NAME/{train,held}.jsonl; held is the validation speakers. Also the test folders for judge.py: SPEECH/judge-*.
"""
import argparse, difflib, json, re, shutil

import numpy as np

import accents, common, guard, prepare
from common import RATE, seeded, stop

AT_ONCE = 8                 # clips the base model listens to together: measured to fit the card
SOURCES = ("slr70", "naijas2st", "edacc", "libri")
VAL_EACH, TEST_EACH = {"slr70": 110, "naijas2st": 110, "edacc": 60}, {"slr70": 130, "naijas2st": 130, "edacc": 120}


def key(w):
    return "".join(c for c in w.lower() if c.isalnum())


def dress(said, heard, norm):
    """The words that were said, written the way the base model writes: its capitals, punctuation and digits wherever it
    heard the same thing."""
    a, b = said.split(), heard.split(); out = []
    shouted = said.isupper()                                 # a transcript in capitals says nothing about names
    if norm(said) == norm(heard):
        return heard.strip()
    for op, i, j, k, l in difflib.SequenceMatcher(None, [key(w) for w in a], [key(w) for w in b], autojunk=False).get_opcodes():
        mine, its = a[i:j], b[k:l]
        if op == "equal" or (op == "replace" and (norm(" ".join(mine)) == norm(" ".join(its)) or key("".join(mine)) == key("".join(its)))):
            if k == 0 and out and its[0] != "I" and not its[0].startswith("I'") and (shouted or not a[i][:1].isupper()):
                its = [its[0][0].lower() + its[0][1:]] + its[1:]          # its first word isn't ours: no capital
            out += its[:-1] + [its[-1].rstrip(".?!") if l == len(b) and j < len(a) else its[-1]]   # its last word, not ours
        elif op in ("replace", "delete"):
            mine = [w.lower() if shouted and w != "I" and not w.startswith("I'") else w for w in mine]
            if its and mine[-1][-1:].isalnum() and its[-1][-1:] in ".,?!":
                mine[-1] += its[-1][-1]
            out += mine
    s = " ".join(out).rstrip(",;: ")
    if s and s[0].islower() and heard[:1].isupper():
        s = s[0].upper() + s[1:]
    if s and s[-1].isalnum() and heard.strip()[-1:] in tuple(".?!"):
        s += heard.strip()[-1]
    return s


def differs(said, heard, norm):
    """How much of the line the base model heard differently: 0 none, 1 or more all of it."""
    a, b = norm(said).split(), norm(heard).split()
    same = sum(m.size for m in difflib.SequenceMatcher(None, a, b, autojunk=False).get_matching_blocks())
    return (max(len(a), len(b)) - same) / max(1, len(a))


def names_of(text):
    """Words with a capital that don't start a sentence: mostly names."""
    return [m[1] for m in re.finditer(r"(?<=[a-z,;] )([A-Z][a-z]{2,}(?: [A-Z][a-z]{2,})?)", text)]


def hint_for(i, text, pool):
    r = seeded("crowd", i); x = r.random(); mine = names_of(text); usual = [n.strip() for n in common.HINT.split(",")]
    if x < 0.3:
        return common.HINT
    if x < 0.75:
        h = usual + r.sample(pool, min(len(pool), r.randint(2, 8))) + (mine if r.random() < 0.7 else [])
        h = list(dict.fromkeys(h)); r.shuffle(h)
        return ", ".join(h)
    return ""


def listen(rows, path):
    """{id: what the base model hears}, kept on disk as it goes."""
    heard = {r["id"]: r["heard"] for r in common.read_jsonl(path)} if path.exists() else {}
    left = [r for r in rows if f"{r['source']}/{r['id']}" not in heard]
    if left:
        common.card_free_or_stop(); common.gently()
        import torch, time
        m = common.load_base(); m.max_inference_batch_size = AT_ONCE; t = time.time()
        left.sort(key=lambda r: r["seconds"])                # clips of a length together: less padding
        with open(path, "a", encoding="utf-8") as f:
            for n in range(0, len(left), AT_ONCE):
                some = left[n:n + AT_ONCE]
                with torch.inference_mode():
                    got = m.transcribe(audio=[(common.read_audio(r["audio"]), RATE) for r in some], context=[common.HINT] * len(some),
                                       language=["English"] * len(some))
                for r, h in zip(some, got):
                    k = f"{r['source']}/{r['id']}"; heard[k] = h.text
                    f.write(json.dumps({"id": k, "heard": h.text}, ensure_ascii=False) + "\n")
                f.flush(); n += len(some)
                if n % (AT_ONCE * 25) == 0:
                    print(f"listened to {n} of {len(left)}, {(time.time() - t) / 60:.0f} minutes", flush=True)
                if (why := common.card_wanted(torch.cuda.memory_reserved())):
                    print(f"{why} Stopped; run the same command to carry on."); raise SystemExit(4)
    return heard


def balanced(rows, n, seed):
    """n of them, as evenly over the speakers as they allow."""
    r = seeded(seed); by = {}
    for x in sorted(rows, key=lambda x: x["id"]):
        by.setdefault(x["speaker"], []).append(x)
    for v in by.values():
        r.shuffle(v)
    out = []
    while len(out) < n and any(by.values()):
        out += [v.pop() for v in by.values() if v]
    return out[:n]


def judge_folder(name, rows):
    """A folder score.py can read: <id>.wav, and lines.tsv beside it."""
    d = accents.SPEECH / f"judge-{name}"
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(); lines = []
    for r in rows:
        i = re.sub(r"[^a-z0-9_-]", "-", f"{r['source']}-{r['id']}".lower()); shutil.copy2(r["audio"], d / f"{i}.wav"); lines.append(f"{i}\t{r['said']}\n")
    (d / "lines.tsv").write_text("".join(lines), encoding="utf-8")
    return len(rows)


def main():
    ap = argparse.ArgumentParser(); ap.add_argument("name"); ap.add_argument("--most", type=int, default=0, help="only this many clips (for a trial)")
    ap.add_argument("--worst", type=float, default=0.5); a = ap.parse_args()
    run = common.private(common.RUNS / a.name)
    if (run / "state.pt").exists():
        stop(f"{run} already holds a training run. Use another name.")
    rows = [r for s in SOURCES if (accents.SPEECH / f"{s}.jsonl").exists() for r in common.read_jsonl(accents.SPEECH / f"{s}.jsonl")]
    norm = prepare.score.normaliser()
    pick = lambda split, each: [x for s, n in each.items() for x in balanced([r for r in rows if r["source"] == s and r["split"] == split], n, split)]
    val, test = pick("val", VAL_EACH), pick("test", TEST_EACH)
    general = balanced([r for r in rows if r["split"] == "general" and r["source"] == "libri"], 250, "g") + \
        balanced([r for r in rows if r["split"] == "general" and r["source"] == "edacc"], 150, "g")
    print({"nigerian": judge_folder("nigerian", test), "general": judge_folder("general", general)}, flush=True)
    tests = guard.test_lines(); apart = {tuple(guard.words(r["said"])) for r in val + test + general}
    everyone = {r["speaker"] for r in rows if r["split"] != "train"}
    train = [r for r in rows if r["split"] == "train" and r["speaker"] not in everyone and tuple(guard.words(r["said"])) not in apart]
    if a.most:
        train = [x for s in SOURCES for x in balanced([r for r in train if r["source"] == s], a.most // len(SOURCES), "m")]
    spare = [r for r in rows if r["split"] == "train" and r["source"] == "libri"]
    talkers = sorted({r["speaker"] for r in spare}); last = set(talkers[-5:])            # five general readers for validation too
    val += balanced([r for r in spare if r["speaker"] in last], 40, "v"); train = [r for r in train if r["speaker"] not in last]
    train = [r for r in train if not guard.same_line(r["said"], tests)]; val = [r for r in val if not guard.same_line(r["said"], tests)]
    guard.check_audio([r["audio"] for r in balanced(train, 60, "check")], [common.TEST_CLIPS, common.GENERAL])
    heard = listen(val + train, accents.SPEECH / "heard.jsonl")
    if run.exists():
        shutil.rmtree(run)
    (run / "sound").mkdir(parents=True); keep, use, out, wrong = [], [], 0, {}
    for r in val + train:
        r["heard"] = heard[f"{r['source']}/{r['id']}"]; r["off"] = differs(r["said"], r["heard"], norm); r["text"] = dress(r["said"], r["heard"], norm)
    pool = sorted({n for r in train for n in names_of(r["text"])})
    row = lambda r, path, kind: {"audio": str(path), "text": prepare.SAID + r["text"], "prompt": hint_for(f"{r['id']}.{kind}", r["text"], pool),
                                 "line": f"{r['source']}/{r['id']}", "kind": kind}
    for r in val:
        if r["off"] <= a.worst:
            keep.append(row(r, r["audio"], "as-is"))
    for r in train:
        if r["off"] > a.worst or not r["text"] or (r["source"] == "libri" and r["off"]):    # general English: only what it already knows
            out += 1; continue
        w = wrong.setdefault(r["source"], [0, 0, 0.0]); w[0] += 1; w[1] += r["off"] > 0; w[2] += r["seconds"] / 3600
        use.append(row(r, r["audio"], "as-is"))
        x = common.read_audio(r["audio"]); rng = np.random.default_rng(seeded("copy", r["id"]).randrange(2 ** 32))
        x = prepare.faster(x, rng.uniform(0.92, 1.08)); x = prepare.noisy(x, rng, rng.uniform(10, 25)) * rng.uniform(0.3, 1.0)
        path = run / "sound" / f"{r['source']}-{r['id']}.wav"; prepare.save(path, x); use.append(row(r, path, "copy"))
    for n in range(len(use) // 2 // 60):
        rng = np.random.default_rng(9000 + n); path = run / "sound" / f"none{n}.wav"
        prepare.save(path, prepare.hiss(int(RATE * rng.uniform(1.0, 5.0)), rng) * 10 ** rng.uniform(-3.5, -1.3))
        use.append({"audio": str(path), "text": prepare.SAID, "prompt": common.HINT, "line": f"none{n}", "kind": "none"})
    report = {"name": a.name, "left_out": out, "validation": len(keep), "source_sha256": [], "speakers": len({r["speaker"] for r in train}),
              "sources": {k: {"clips": v[0], "base_heard_wrong": v[1], "hours": round(v[2], 2)} for k, v in wrong.items()}}
    common.write_json(run / "report.json", report)
    for name, rs in (("held", keep), ("train", use)):
        with open(run / f"{name}.jsonl", "w", encoding="utf-8") as f:
            f.writelines(json.dumps(r, ensure_ascii=False) + "\n" for r in rs)
    print(json.dumps(report, indent=1))


if __name__ == "__main__":
    main()
