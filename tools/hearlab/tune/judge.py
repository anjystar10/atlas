"""Step 4: does the tuned model hear him better, without getting worse at anything else?

  python judge.py NAME [--test-clips DIR] [--general DIR]

Both models write down the same recordings through the real server (desktop/hear-server/server.py), with the same names
hint: his fifty test lines, and the machine voices. The tuned model wins only if ALL of this holds:
  - at least 45 of the 50 test lines are recorded, every request was answered, and none of them was trained on
  - it gets fewer of his words wrong, by more than luck explains
  - no more names missed, on either set
  - not one line with an amount, a yes or a no that the base model had right and it has wrong, on either set
  - no more words wrong on the machine voices, and nothing invented when nobody speaks
  - where accents.py and crowd.py have been used, also on real people it was not trained on (other Nigerian speakers, and general
    English): not more words wrong by more than luck or by more than a tenth, and no more lines with a wrong amount or yes/no
Anything else means: keep the base model. This step only reports; it switches nothing over.
"""
import argparse, hashlib, math, os, secrets, subprocess, sys
from pathlib import Path

import accents, common, guard
from common import stop

sys.path.insert(0, str(guard.LAB))
import score                                                # noqa: E402

SERVER = guard.LAB.parents[1] / "desktop" / "hear-server" / "server.py"
NEEDED = 45


def slips(row, norm):
    """What matters most in one answer: is an amount wrong, has a yes or no changed."""
    said, heard = norm(row["said"]), norm(row["heard"])
    return {k for k, f in (("amount", score.digits), ("yes/no", score.polar)) if (f(said) or f(heard)) and f(said) != f(heard)}


def side(base, tuned, norm):
    """One set of recordings, base against tuned."""
    a, b = ({r["clip"]: r for r in x["rows"] if r["kind"] == "speech"} for x in (base, tuned))
    if set(a) != set(b):
        stop("The two models were not given the same recordings.")
    total = lambda rows, k: sum((len(r[k]) if isinstance(r[k], list) else r[k]) for r in rows.values())
    return {"clips": len(a), "words": total(a, "words"), "wrong": [total(a, "errors"), total(b, "errors")],
            "names_missed": [total(a, "names_missed"), total(b, "names_missed")],
            "better": sum(b[c]["errors"] < a[c]["errors"] for c in a), "worse": sum(b[c]["errors"] > a[c]["errors"] for c in a),
            "new_slips": [f"{c}: {', '.join(sorted(n))} (said {a[c]['said']!r}, tuned heard {b[c]['heard']!r})"
                          for c in a if (n := slips(b[c], norm) - slips(a[c], norm))],
            "slips": [sum(bool(slips(r, norm)) for r in x.values()) for x in (a, b)],
            "failed": sum(bool(r.get("error")) for x in (base, tuned) for r in x["rows"]),
            "invented": [sum(not r["ok"] for r in x["rows"] if r["kind"] == "no speech") for x in (base, tuned)]}


def luck(better, worse):
    """The chance of a gap this lopsided if the two were equally good (sign test over the lines that differ)."""
    n = better + worse
    return min(1.0, 2 * sum(math.comb(n, k) for k in range(min(better, worse) + 1)) / 2 ** n) if n else 1.0


def verdict(his, general):
    """(wins, reasons against)"""
    no = []
    if his["clips"] < NEEDED:
        no.append(f"only {his['clips']} of his 50 test lines are recorded ({NEEDED} are needed)")
    if his["failed"] or general["failed"]:
        no.append(f"{his['failed'] + general['failed']} requests failed")
    if not general["clips"]:
        no.append("there were no general recordings to check for forgetting")
    if his["wrong"][1] >= his["wrong"][0]:
        no.append(f"it doesn't hear him better: {his['wrong'][1]} words wrong, the base model {his['wrong'][0]}")
    elif (p := luck(his["better"], his["worse"])) > 0.1:
        no.append(f"it did better on {his['better']} of his lines and worse on {his['worse']}, which could be luck (chance {p:.0%})")
    if general["wrong"][1] > general["wrong"][0]:
        no.append(f"it got worse at general speech: {general['wrong'][1]} words wrong, the base model {general['wrong'][0]}")
    for name, s in (("his lines", his), ("the general recordings", general)):
        if s["names_missed"][1] > s["names_missed"][0]:
            no.append(f"it misses more names on {name}: {s['names_missed'][1]}, the base model {s['names_missed'][0]}")
        if s["new_slips"]:
            no.append(f"new mistakes with an amount or a yes/no on {name}: " + "; ".join(s["new_slips"]))
        if s["invented"][1] > s["invented"][0]:
            no.append(f"it writes words when nobody speaks, on {name}")
    return not no, no


def crowd_verdict(name, s):
    """Reasons against, from hundreds of clips by real people. One more slip in thousands of words is chance, so here the
    totals count. (These limits were set before any result was seen.)"""
    no = []
    if s["failed"]:
        no.append(f"{s['failed']} requests failed on {name}")
    if s["wrong"][1] > s["wrong"][0] and (luck(s["better"], s["worse"]) <= 0.1 or s["wrong"][1] > 1.1 * s["wrong"][0]):
        no.append(f"it got worse on {name}: {s['wrong'][1]} words wrong, the base model {s['wrong'][0]}")
    if s["slips"][1] > s["slips"][0]:
        no.append(f"more lines with a wrong amount or yes/no on {name}: {s['slips'][1]}, the base model {s['slips'][0]}")
    return no


def listen(model, jobs, out, tag):
    """Runs the real server with this model, and score.py against it."""
    common.card_free_or_stop()
    token = secrets.token_hex(16); quiet = getattr(subprocess, "CREATE_NO_WINDOW", 0)
    env = {**os.environ, "HF_HUB_OFFLINE": "1", "PYTHONUTF8": "1"}
    with open(out / f"server-{tag}.log", "w", encoding="utf-8") as err:
        p = subprocess.Popen([sys.executable, str(SERVER), "--model", str(model), "--port", "0", "--until-stdin-closes"], stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, stderr=err, text=True, env={**env, "ATLAS_HEAR_TOKEN": token}, creationflags=quiet)
        try:
            port = p.stdout.readline().split()[-1]; ready = p.stdout.readline().strip()
            if not ready.startswith("ready"):
                stop(f"The hearing server could not load {model}: {ready or 'see ' + err.name}")
            common.full_speed(p.pid)
            for name, clips, lines in jobs:
                r = subprocess.run([sys.executable, str(guard.LAB / "score.py"), str(clips), str(out), "--url", f"http://127.0.0.1:{port}",
                                    "--token", token, "--hint-file", str(guard.LAB / "hint.txt"), "--lines", str(lines), "--tag", f"{name}-{tag}"],
                                   capture_output=True, text=True, encoding="utf-8", env=env, creationflags=quiet)
                if not (out / f"{name}-{tag}.json").exists():
                    stop("Scoring failed: " + r.stderr[-600:])
        finally:
            p.stdin.close()                                  # the server stops when this closes
            try:
                p.wait(30)
            except subprocess.TimeoutExpired:
                p.kill(); p.wait()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("name"); ap.add_argument("--test-clips", default=str(common.TEST_CLIPS)); ap.add_argument("--general", default=str(common.GENERAL))
    ap.add_argument("--no-crowd", action="store_true", help="leave out the public recordings of real people")
    a = ap.parse_args()
    run = common.private(common.RUNS / a.name); tuned = run / "model"
    if not (tuned / "atlas-tune.json").exists():
        stop(f"There is no tuned model in {run}: run merge.py {a.name} first.")
    info = common.read_json(tuned / "atlas-tune.json"); base = Path(info["base"])
    his, general = guard.test_recordings(a.test_clips), guard.test_recordings(a.general)
    trained = set(info["trained_on_sha256"])
    seen = [p.name for p in his + general if hashlib.sha256(p.read_bytes()).hexdigest() in trained]
    if seen:
        raise guard.Leak(f"These test recordings were trained on, so the result would mean nothing: {', '.join(seen)}")
    if not his:
        stop(f"There are no test recordings in {a.test_clips}. Record the fifty lines first: python tools/hearlab/record.py")
    if not score_ready():
        stop("jiwer or whisper-normalizer is missing from this Python: pip install jiwer whisper-normalizer")
    out = run / "results"; out.mkdir(exist_ok=True)
    for old in out.glob("*.json"):
        old.unlink()
    jobs = [("his", a.test_clips, guard.LAB / "fifty.tsv"), ("general", a.general, guard.LAB / "lines.tsv")]
    crowds = [d for d in sorted(accents.SPEECH.glob("judge-*")) if (d / "lines.tsv").exists()] if not a.no_crowd else []
    names = {"nigerian": "Nigerian speakers it was not trained on", "general": "general English by real people"}
    jobs += [(d.name, d, d / "lines.tsv") for d in crowds]
    for tag, model in (("base", base), ("tuned", tuned)):
        print(f"The {tag} model is listening...", flush=True)
        listen(model, jobs, out, tag)
    norm = score.normaliser(); got = {f"{s}-{t}": common.read_json(out / f"{s}-{t}.json") for s in [j[0] for j in jobs] for t in ("base", "tuned")}
    h, g = (side(got[f"{s}-base"], got[f"{s}-tuned"], norm) for s in ("his", "general"))
    wins, no = verdict(h, g)
    many = {d.name: side(got[f"{d.name}-base"], got[f"{d.name}-tuned"], norm) for d in crowds}
    for d, s in many.items():
        no += crowd_verdict(names.get(d[6:], d), s)
    wins = not no
    pct = lambda s, k: f"{100 * s['wrong'][k] / max(1, s['words']):.1f}%"
    text = ["The tuned model WINS." if wins else "Keep the base model.", *(f"  - {n}" for n in no), "",
            f"His lines ({h['clips']}): words wrong {pct(h, 0)} -> {pct(h, 1)} ({h['wrong'][0]} -> {h['wrong'][1]} of {h['words']}); "
            f"names missed {h['names_missed'][0]} -> {h['names_missed'][1]}; better on {h['better']} lines, worse on {h['worse']}",
            f"General ({g['clips']}): words wrong {pct(g, 0)} -> {pct(g, 1)} ({g['wrong'][0]} -> {g['wrong'][1]} of {g['words']}); "
            f"names missed {g['names_missed'][0]} -> {g['names_missed'][1]}",
            *(f"{names.get(d[6:], d)} ({s['clips']}): words wrong {pct(s, 0)} -> {pct(s, 1)} ({s['wrong'][0]} -> {s['wrong'][1]} of {s['words']}); "
              f"wrong amount or yes/no on {s['slips'][0]} -> {s['slips'][1]} lines; better on {s['better']}, worse on {s['worse']}" for d, s in many.items()), "",
            f"The tuned model: {tuned}\nThe base model, unchanged: {base}\nNothing was switched over."]
    common.write_json(out / "verdict.json", {"wins": wins, "against": no, "his": h, "general": g, "crowds": many})
    (out / "verdict.txt").write_text("\n".join(text) + "\n\n" + score.compare(got["his-base"], got["his-tuned"], norm), encoding="utf-8")
    print("\n".join(text) + f"\nLine by line: {out / 'verdict.txt'}")


def score_ready():
    try:
        import jiwer, whisper_normalizer                    # noqa: F401
        return True
    except ImportError:
        return False


if __name__ == "__main__":
    main()
