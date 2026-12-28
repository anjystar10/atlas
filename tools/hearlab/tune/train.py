"""Step 2: train a small add-on (LoRA) for the hearing model on this laptop's graphics card.

  python train.py NAME            starts, or carries on where it stopped
  python train.py NAME --probe    a few steps on the longest clip, to measure memory; nothing is kept

The base model is frozen and never written to: only the add-on (about 40 MB) learns. After every half pass over the data
the lines kept apart are scored, and the add-on that did best on them is the one kept. It stops when they stop improving.
It also stops, safely, when the card is wanted (the recorder, Atlas Hearing, another program, or a file called PAUSE beside the
runs folder): run the same command later to carry on, or let night.py do that.
"""
import argparse, math, os, time
from pathlib import Path

import common
from common import seeded, stop

# Attention in the ear (the audio encoder: how he sounds) and in the writer (the language model). The rest stays as it is.
WHERE = r"thinker\.(audio_tower\.layers\.\d+\.self_attn\.(q|k|v|out)_proj|model\.layers\.\d+\.self_attn\.(q|k|v|o)_proj)"


def quantised(bits):
    """For --bits 8 or 4: the writer's weights squeezed, the ear and the output left whole."""
    import torch
    from transformers import BitsAndBytesConfig
    skip = ["audio_tower", "lm_head"]
    if bits == 8:
        return BitsAndBytesConfig(load_in_8bit=True, llm_int8_skip_modules=skip)
    return BitsAndBytesConfig(load_in_4bit=True, bnb_4bit_quant_type="nf4", bnb_4bit_compute_dtype=torch.bfloat16,
                              llm_int8_skip_modules=skip)


def load(args):
    import torch
    from peft import LoraConfig, inject_adapter_in_model
    if args.bits == 16:
        m = common.load_base(args.base)
    else:
        from qwen_asr import Qwen3ASRModel
        m = Qwen3ASRModel.from_pretrained(str(args.base), device_map={"": 0}, dtype=torch.bfloat16, quantization_config=quantised(args.bits))
    model = m.model
    model.requires_grad_(False)
    inject_adapter_in_model(LoraConfig(r=args.rank, lora_alpha=args.rank * 2, lora_dropout=0.05, target_modules=WHERE), model)
    learn = {n: p for n, p in model.named_parameters() if "lora_" in n}
    for p in learn.values():
        p.data = p.data.float(); p.requires_grad_(True)
    model.thinker.gradient_checkpointing_enable(gradient_checkpointing_kwargs={"use_reentrant": False})
    return m, model, learn


def batch(m, row):
    """One example as the model takes it. The loss counts only what it should write, not the question."""
    import torch
    proc = m.processor
    ask = m._build_text_prompt(context=row["prompt"], force_language=None)
    end = proc.tokenizer.eos_token
    wav = common.read_audio(row["audio"])
    full = proc(text=[ask + row["text"] + end], audio=[wav], return_tensors="pt", padding=True)
    n = proc(text=[ask], audio=[wav], return_tensors="pt", padding=True)["input_ids"].shape[1]
    # with the language already given (as Atlas gives it), only the words and the end are to be written
    given = len(proc.tokenizer(row["text"].split("<asr_text>")[0] + "<asr_text>", add_special_tokens=False)["input_ids"])
    labels = full["input_ids"].clone(); labels[:, :n + given] = -100
    full = full.to("cuda:0")
    full["input_features"] = full["input_features"].to(torch.bfloat16)
    return full, labels.to("cuda:0")


def loss_of(m, model, row):
    x, labels = batch(m, row)
    with_grad = model.thinker(**x, labels=labels, use_cache=False)
    return with_grad.loss, int((labels != -100).sum())


def score(m, model, rows):
    """Average loss per word piece on the lines kept apart."""
    import torch
    model.eval(); total = n = 0
    with torch.no_grad():
        for r in rows:
            l, k = loss_of(m, model, r); total += float(l) * k; n += k
    model.train()
    return total / max(1, n)


def order(rows, epoch, seed):
    """One pass: every line once, in one of its versions, in a new order each time. The same after a restart."""
    r = seeded(seed, epoch); by = {}
    for x in rows:
        by.setdefault(x["line"], []).append(x)
    out = [r.choice(v) for _, v in sorted(by.items())]
    r.shuffle(out)
    return out


def rate(step, steps, top):
    warm = max(1, steps // 10)
    return top * (step + 1) / warm if step < warm else top * 0.5 * (1 + math.cos(math.pi * (step - warm) / max(1, steps - warm)))


def save(path, data):
    import torch
    with open(str(path) + ".part", "wb") as f:
        torch.save(data, f); f.flush(); os.fsync(f.fileno())  # on the disk before it takes the old one's place
    os.replace(str(path) + ".part", path)


def save_adapter(folder, learn, args, extra):
    from safetensors.torch import save_file
    folder.mkdir(exist_ok=True)
    save_file({n.replace(".default", ""): p.detach().cpu().contiguous() for n, p in learn.items()}, str(folder / "adapter.safetensors.part"))
    os.replace(folder / "adapter.safetensors.part", folder / "adapter.safetensors")
    common.write_json(folder / "adapter.json", {"rank": args.rank, "scale": 2.0, "base": str(args.base), **extra})


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("name"); ap.add_argument("--base", default=str(common.BASE))
    ap.add_argument("--rank", type=int, default=16); ap.add_argument("--lr", type=float, default=1e-4)
    ap.add_argument("--epochs", type=int, default=8); ap.add_argument("--group", type=int, default=8, help="recordings per step")
    ap.add_argument("--patience", type=int, default=4, help="stop after this many checks without improvement")
    ap.add_argument("--bits", type=int, default=16, choices=[16, 8, 4]); ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("--checks", type=int, default=2, help="looks at the lines kept apart, per pass")
    ap.add_argument("--probe", action="store_true"); ap.add_argument("--stop-after", type=int, help="stop after this many steps (for testing)")
    args = ap.parse_args()
    run = common.private(common.RUNS / args.name)
    if not (run / "train.jsonl").exists():
        stop(f"Nothing is prepared in {run}: run prepare.py {args.name} first.")
    rows, held = common.read_jsonl(run / "train.jsonl"), common.read_jsonl(run / "held.jsonl")
    if {r["line"] for r in rows} & {r["line"] for r in held}:
        stop("A line kept apart is also in the training data. Run prepare.py again.")
    common.guard.check_lines({r["line"]: r["text"].split("<asr_text>")[1] or "(nobody speaks)" for r in rows + held})
    common.card_free_or_stop()
    import torch
    torch.manual_seed(args.seed); common.gently()
    t = time.time(); m, model, learn = load(args)
    print(f"Loaded in {time.time() - t:.0f} s. {sum(p.numel() for p in learn.values()) / 1e6:.1f} million numbers will learn.", flush=True)
    opt = torch.optim.AdamW(list(learn.values()), lr=args.lr, weight_decay=0.0)
    model.train()
    mib = lambda b: round(b / 2 ** 20)
    if args.probe:
        rows = sorted(rows, key=lambda r: -Path(r["audio"]).stat().st_size)[:1] * 6
        torch.cuda.reset_peak_memory_stats(); t = time.time()
        for r in rows:
            l, _ = loss_of(m, model, r); l.backward(); opt.step(); opt.zero_grad(set_to_none=True)
        print(common.json.dumps({"bits": args.bits, "clip_seconds": round(len(common.read_audio(rows[0]["audio"])) / 16000, 1),
                                 "loss_last": round(float(l), 3), "peak_used_mib": mib(torch.cuda.max_memory_allocated()),
                                 "peak_reserved_mib": mib(torch.cuda.max_memory_reserved()), "card_mib": common.card_used(),
                                 "seconds_per_clip": round((time.time() - t) / 6, 2)}))
        return
    per = len(order(rows, 0, args.seed)); steps_in = math.ceil(per / args.group); steps = steps_in * args.epochs
    check = max(1, steps_in // args.checks)
    settings = {k: getattr(args, k) for k in ("rank", "lr", "epochs", "group", "bits", "seed", "base")}
    step, stale, log = 0, 0, []
    if (run / "state.pt").exists():
        s = torch.load(run / "state.pt", map_location="cpu", weights_only=True)
        if s["settings"] != settings:
            stop(f"This run was started with other settings ({s['settings']}). Use the same ones, or another name.")
        for n, p in learn.items():
            p.data.copy_(s["learn"][n])
        opt.load_state_dict(s["opt"]); step, stale, log = s["step"], s["stale"], s["log"]
        torch.set_rng_state(s["rng"]); torch.cuda.set_rng_state(s["cuda_rng"])
        print(f"Carrying on at step {step} of at most {steps}.", flush=True)
    else:
        log.append({"step": 0, "held": round(score(m, model, held), 4)})
        print(f"Before training: {log[0]['held']} on the {len(held)} lines kept apart (lower is better).", flush=True)
    best = min(x["held"] for x in log)

    def keep():
        save(run / "state.pt", {"settings": settings, "learn": {n: p.detach().cpu() for n, p in learn.items()}, "opt": opt.state_dict(),
                                "step": step, "stale": stale, "log": log, "rng": torch.get_rng_state(), "cuda_rng": torch.cuda.get_rng_state()})
        common.write_json(run / "log.json", {"settings": settings, "steps_at_most": steps, "log": log})

    began, start, paused, skipped = time.time(), step, None, 0
    while step < steps and stale < args.patience:
        epoch, at = divmod(step, steps_in)
        group = order(rows, epoch, args.seed)[at * args.group:(at + 1) * args.group]
        for g in opt.param_groups:
            g["lr"] = rate(step, steps, args.lr)
        got = 0.0
        for r in group:
            try:
                l, _ = loss_of(m, model, r); (l / len(group)).backward(); got += float(l.detach()) / len(group)
            except torch.OutOfMemoryError:                   # one clip too many for the card: go on without it
                l = None; torch.cuda.empty_cache(); skipped += 1
        torch.nn.utils.clip_grad_norm_(list(learn.values()), 1.0)
        opt.step(); opt.zero_grad(set_to_none=True); step += 1
        if not math.isfinite(got):
            stop("The training broke down (the loss is not a number). Nothing was kept from this step; try a lower --lr.")
        if step % check == 0 or step == steps:
            h = score(m, model, held); log.append({"step": step, "train": round(got, 4), "held": round(h, 4)})
            better = h < best - 1e-4
            stale = 0 if better else stale + 1
            if better:
                best = h; save_adapter(run / "best", learn, args, {"step": step, "held": round(h, 4), "held_before": log[0]["held"]})
            keep()
            print(f"step {step}/{steps}: training {got:.4f}, kept apart {h:.4f}{'  (best so far)' if better else ''}, "
                  f"{(time.time() - began) / (step - start):.1f} s a step", flush=True)
        elif step % 10 == 0:
            keep()                                           # a shutdown costs a minute or two, not the night
        if (why := common.card_wanted(torch.cuda.memory_reserved())):
            paused = f"{why} Training stopped."
        elif args.stop_after and step - start >= args.stop_after:
            paused = "Stopped as asked."
        if paused:
            keep(); print(f"{paused} Run the same command to carry on at step {step}."); raise SystemExit(4)
    print(f"Done after {step} steps, {(time.time() - began) / 60:.1f} minutes; most memory used {mib(torch.cuda.max_memory_reserved())} MiB; clips skipped: {skipped}. "
          f"Kept apart: {log[0]['held']} before, {best:.4f} at best.")
    if not (run / "best").exists():
        stop("Training never did better than the base model on the lines kept apart. There is nothing to use: keep the base model.")


if __name__ == "__main__":
    main()
