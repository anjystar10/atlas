"""All four steps: prepare, train, merge, judge.

  python go.py NAME       run it again with the same name to carry on after a stop

Needs his recordings of train_lines.tsv (at least 60) and of the fifty test lines. Nothing leaves the laptop, and the model
Atlas uses is not changed: at the end it says whether the tuned one is better.
"""
import argparse, subprocess, sys

import common, guard


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("name", help="a name for this attempt, for example first"); ap.add_argument("--clips", default=str(common.CLIPS))
    ap.add_argument("--test-clips", default=str(common.TEST_CLIPS)); ap.add_argument("--general", default=str(common.GENERAL))
    ap.add_argument("--least", default="60"); ap.add_argument("--epochs", default="8")
    a = ap.parse_args()
    have = len({p.name.split(".")[0] for p in guard.test_recordings(a.test_clips)} & set(guard.record.read_lines(guard.LAB / "fifty.tsv")))
    if have < 45:
        common.stop(f"{have} of the fifty test lines are recorded; 45 are needed, or nobody can tell whether training helped.\n"
                    f"Record them first: python {guard.LAB / 'record.py'}")
    run = common.RUNS / a.name
    steps = [("prepare", ["--clips", a.clips, "--least", a.least, "--test-clips", a.test_clips], (run / "train.jsonl").exists()),
             ("train", ["--epochs", a.epochs], (run / "model").exists()), ("merge", [], (run / "model").exists()),
             ("judge", ["--test-clips", a.test_clips, "--general", a.general], False)]
    for name, more, done in steps:
        if done:
            print(f"{name}: already done for {a.name!r}. To use newer recordings, start again under another name.")
            continue
        print(f"\n== {name} ==", flush=True)
        p = subprocess.Popen([sys.executable, str(guard.HERE / f"{name}.py"), a.name, *more])
        while True:
            try:
                p.wait(3); break
            except subprocess.TimeoutExpired:
                if name != "train" and common.recording_now():   # train.py sees to this itself, and saves first
                    p.kill(); p.wait()
                    common.stop("The recorder was opened, so this stopped to keep the laptop quiet. Run the same command to carry on.")
        if p.returncode:
            sys.exit(p.returncode)


if __name__ == "__main__":
    main()
