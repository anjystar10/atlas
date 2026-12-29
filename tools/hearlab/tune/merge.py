"""Step 3: put the add-on into a COPY of the model, in the form desktop/hear-server/server.py loads (--model FOLDER).

  python merge.py NAME

The base model's files are only read. Works a piece at a time, so it needs about 1 GB of memory and no graphics card.
"""
import argparse, hashlib, os, shutil
from pathlib import Path

import common
from common import stop

PIECE = 900 * 2 ** 20


def key_of(name):
    """thinker.x.q_proj.lora_A.weight -> thinker.x.q_proj.weight"""
    return name.rsplit(".lora_", 1)[0] + ".weight"


def merge(base, adapter, out, extra=None):
    import torch
    from safetensors import safe_open
    from safetensors.torch import load_file, save_file
    base, adapter, out = Path(base).resolve(), Path(adapter), Path(out).resolve()
    if out == base or base in out.parents or out in base.parents:
        stop("The tuned model may not be written over the base model.")
    if out.exists():
        stop(f"{out} is already there. Delete it first, or use another name.")
    info = common.read_json(adapter / "adapter.json"); add = load_file(str(adapter / "adapter.safetensors"))
    pairs = {}
    for n, v in add.items():
        pairs.setdefault(key_of(n), {})["A" if ".lora_A." in n else "B"] = v
    files = sorted(base.glob("*.safetensors")); part = Path(str(out) + ".part")
    if part.exists():
        shutil.rmtree(part)
    part.mkdir(parents=True)
    held, size, names, where, total, done = {}, 0, [], {}, 0, set()

    def flush():
        nonlocal held, size
        if held:
            f = f"piece-{len(names) + 1:03d}.safetensors"
            save_file(held, str(part / f), metadata={"format": "pt"}); where.update({k: f for k in held}); names.append(f)
            held, size = {}, 0
    for f in files:
        with safe_open(str(f), "pt") as s:
            for k in s.keys():
                v = s.get_tensor(k)
                if k in pairs:
                    d = pairs[k]["B"].float() @ pairs[k]["A"].float() * info["scale"]
                    if d.shape != v.shape or not torch.isfinite(d).all():
                        stop(f"The add-on doesn't fit the model at {k}.")
                    v = (v.float() + d).to(v.dtype); done.add(k)
                b = v.numel() * v.element_size(); total += b
                if size + b > PIECE:
                    flush()
                held[k] = v.clone(); size += b
    flush()
    if done != set(pairs):
        stop(f"The add-on has parts this model doesn't: {sorted(set(pairs) - done)[:3]}")
    common.write_json(part / "model.safetensors.index.json", {"metadata": {"total_size": total}, "weight_map": where})
    for p in base.iterdir():                                 # the settings and the word list, not the weights
        if p.is_file() and p.suffix in (".json", ".txt") and p.name != "model.safetensors.index.json":
            shutil.copy2(p, part / p.name)
    common.write_json(part / "atlas-tune.json", {"base": str(base), "changed": len(done), "adapter": info,
                                                 "note": "Tuned in the hearing lab; report.json of the same run says on whose speech. Stays on this laptop.", **(extra or {})})
    os.replace(part, out)
    return len(done)


def fingerprint(folder):
    """Sizes and times of the base model's files: judge.py checks that they never changed."""
    return hashlib.sha256(repr(sorted((p.name, p.stat().st_size, p.stat().st_mtime_ns) for p in Path(folder).iterdir() if p.is_file()))
                          .encode()).hexdigest()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("name"); a = ap.parse_args()
    run = common.private(common.RUNS / a.name)
    if not (run / "best" / "adapter.json").exists():
        stop(f"There is no trained add-on in {run}: run train.py {a.name} first.")
    base = common.read_json(run / "best" / "adapter.json")["base"]; before = fingerprint(base)
    report = common.read_json(run / "report.json")
    n = merge(base, run / "best", run / "model", {"trained_on_sha256": report["source_sha256"]})
    if fingerprint(base) != before:
        stop("The base model's files changed while merging. Don't use the result; check the base model.")
    print(f"The tuned model is in {run / 'model'} ({n} parts changed). The base model was not touched.")


if __name__ == "__main__":
    main()
