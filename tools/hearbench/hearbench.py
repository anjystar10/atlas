"""Which engine could hear him on the phone itself? Compared on public Nigerian English (OpenSLR SLR70, CC BY-SA 4.0), never on his own recordings.

  python hearbench.py pick ZIPS_DIR CLIPS_DIR                     the same clips for every engine: short commands and sentences, all speakers, clean and with voices behind
  python hearbench.py run ENGINE MODEL_DIR CLIPS_DIR OUT.json     one engine writes them down (--part 1/4, --threads 2)
  python hearbench.py report OUT_DIR                              the table, with a 95% range that treats a speaker, not a clip, as the unit

Times are this CI machine's. His phone (Snapdragon 6 Gen 1) is another processor: they rank the engines, they don't tell him how long he waits.
"""
import array, collections, glob, io, json, math, os, random, re, sys, time, wave, zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
SHORT, SHORTS, LONGS, RATE, BEHIND_DB = 4, 160, 240, 16000, 10


# ---------------------------------------------------------------- the clips

def index(text):
    """{ clip: words } of a line_index file."""
    rows = (r.rstrip("\n").split("\t", 1) for r in text.splitlines() if "\t" in r)
    return {i.strip(): t.strip().replace('\\"', '"') for i, t in rows}


def speaker(clip):
    return "_".join(clip.split("_")[:2])


def choose(lines, shorts=SHORTS, longs=LONGS, seed=70):
    """One clip of each speaker in turn, so nobody counts for more than he has to; short commands and sentences apart. Always the same choice."""
    rnd, out = random.Random(seed), []
    for want, fits in ((shorts, lambda n: n <= SHORT), (longs, lambda n: n > SHORT)):
        by = collections.defaultdict(list)
        for c in sorted(lines):
            if fits(len(lines[c].split())):
                by[speaker(c)].append(c)
        for l in by.values():
            rnd.shuffle(l)
        got = []
        while len(got) < want and any(by.values()):
            for s in sorted(by):
                if by[s] and len(got) < want:
                    got.append(by[s].pop())
        out += got
    return out


def read_wav(data):
    import numpy as np
    with wave.open(io.BytesIO(data)) as w:
        if w.getsampwidth() != 2:
            raise ValueError("not 16-bit")
        x = np.frombuffer(w.readframes(w.getnframes()), dtype=np.int16).astype(np.float32) / 32768
        x = x.reshape(-1, w.getnchannels()).mean(axis=1)
        return x, w.getframerate()


def to_16k(x, rate):
    import soxr
    return x if rate == RATE else soxr.resample(x, rate, RATE)


def behind(x, others, db=BEHIND_DB):
    """The same clip with four other people talking behind it, [db] quieter (a shop, a bus)."""
    import numpy as np
    b = sum(np.resize(o / (np.sqrt(np.mean(o ** 2)) + 1e-9), len(x)) for o in others)
    b = b / (np.sqrt(np.mean(b ** 2)) + 1e-9) * np.sqrt(np.mean(x ** 2)) * 10 ** (-db / 20)
    return np.clip(x + b, -1, 1)


def write_wav(path, x):
    import numpy as np
    with wave.open(path, "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE); w.writeframes((x * 32767).astype(np.int16).tobytes())


def pick(zips, out):
    os.makedirs(out, exist_ok=True)
    lines, where = {}, {}
    for g in ("female", "male"):
        z = zipfile.ZipFile(os.path.join(zips, f"en_ng_{g}.zip"))
        for n in z.namelist():
            if n.endswith(".wav"):
                where[os.path.basename(n)[:-4]] = (z, n)
        lines.update(index(open(os.path.join(zips, f"line_index_{g}.tsv"), encoding="utf-8").read()))
    lines = {c: t for c, t in lines.items() if c in where}
    chosen = choose(lines); rnd = random.Random(7); table = []
    sound = {c: to_16k(*read_wav(where[c][0].read(where[c][1]))) for c in chosen}
    for c in chosen:
        others = rnd.sample([o for o in chosen if speaker(o) != speaker(c)], 4)
        write_wav(os.path.join(out, c + ".clean.wav"), sound[c])
        write_wav(os.path.join(out, c + ".behind.wav"), behind(sound[c], [sound[o] for o in others]))
        table.append({"clip": c, "said": lines[c], "seconds": round(len(sound[c]) / RATE, 2)})
    json.dump(table, open(os.path.join(out, "clips.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=0)
    n = sum(len(r["said"].split()) <= SHORT for r in table)
    print(f"{len(table)} clips, {n} of them short commands, {len({speaker(r['clip']) for r in table})} speakers, {sum(r['seconds'] for r in table) / 60:.0f} minutes")


# ---------------------------------------------------------------- the engines

def one(folder, *names):
    """The int8 file when there is one."""
    for n in names:
        hit = sorted(glob.glob(os.path.join(folder, "**", n), recursive=True))
        if hit:
            return hit[0]
    raise SystemExit(f"{names} isn't in {folder}")


def sherpa(engine, folder, threads):
    import sherpa_onnx
    R = sherpa_onnx.OfflineRecognizer; f = lambda *n: one(folder, *n)
    if engine == "parakeet":
        return R.from_transducer(f("encoder.int8.onnx"), f("decoder.int8.onnx"), f("joiner.int8.onnx"), f("tokens.txt"), num_threads=threads, model_type="nemo_transducer")
    if engine == "moonshine":
        return R.from_moonshine_v2(f("encoder*.ort", "encoder*.onnx"), f("decoder*.ort", "decoder*.onnx"), f("tokens.txt"), num_threads=threads)
    if engine == "whisper":
        return R.from_whisper(f("*encoder.int8.onnx"), f("*decoder.int8.onnx"), f("*tokens.txt"), language="en", num_threads=threads)
    if engine == "qwen-small":
        return R.from_qwen3_asr(f("conv_frontend*.onnx"), f("encoder*.onnx"), f("decoder*.onnx"), os.path.dirname(f("vocab.json")), num_threads=threads)
    raise SystemExit("unknown engine " + engine)


def rss_mb():
    for l in open("/proc/self/status"):
        if l.startswith("VmHWM"):
            return int(l.split()[1]) / 1024


def run(engine, folder, clips, out, part="1/1", threads=2):
    k, n = map(int, part.split("/"))
    table = json.load(open(os.path.join(clips, "clips.json"), encoding="utf-8"))[k - 1::n]
    began = time.perf_counter()
    if engine == "laptop":      # the laptop's own hearing: the real server, asked as Atlas asks it, and its own word on whether it was sure
        sys.path.insert(0, os.path.join(HERE, "..", "hearlab")); from score import hear_local
        url, token = os.environ["HEAR_URL"], os.environ["HEAR_TOKEN"]

        def hear(path):
            r = hear_local(url, token, open(path, "rb").read(), "Atlas", "en")
            if "error" in r:
                raise SystemExit(f"{path}: {r['error']}")
            return r["text"], {"sure": r.get("unsure") is False, "mean": r.get("confidence"), "low": r.get("weakest")}
    else:
        r = sherpa(engine, folder, threads)

        def hear(path):
            x, rate = read_wav(open(path, "rb").read()); s = r.create_stream(); s.accept_waveform(rate, x); r.decode_stream(s); got = s.result
            p = [float(v) for v in getattr(got, "ys_log_probs", [])]
            return got.text.strip(), ({"mean": sum(p) / len(p), "low": min(p)} if p else {})
        hear(os.path.join(clips, table[0]["clip"] + ".clean.wav"))      # (the first one also warms up)
    load = time.perf_counter() - began; rows = []
    for c in table:
        for kind in ("clean", "behind"):
            t = time.perf_counter(); text, score = hear(os.path.join(clips, f"{c['clip']}.{kind}.wav"))
            rows.append({**c, "kind": kind, "heard": text, "ms": round((time.perf_counter() - t) * 1000), **score})
    size = sum(os.path.getsize(p) for p in used(engine, folder)) / 1e6 if folder and os.path.isdir(folder) else None
    json.dump({"engine": engine, "threads": threads, "load_s": round(load, 1), "peak_mb": None if engine == "laptop" else round(rss_mb()), "disk_mb": size and round(size), "machine": os.environ.get("HEAR_MACHINE", ""), "rows": rows},
              open(out, "w", encoding="utf-8"), ensure_ascii=False, indent=0)
    print(engine, part, len(rows), "written down")


def used(engine, folder):
    """Only what the phone would have to keep."""
    files = [p for p in glob.glob(os.path.join(folder, "**", "*"), recursive=True) if os.path.isfile(p) and "test_wavs" not in p and os.path.splitext(p)[1] in (".onnx", ".ort", ".txt", ".json")]
    return [p for p in files if engine != "whisper" or ".int8." in p or p.endswith("tokens.txt")]


# ---------------------------------------------------------------- what it comes to

def wrong(said, heard):
    """Words wrong, missing or too many."""
    a, b = said.split(), heard.split(); row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        prev, row[0] = row[0], i
        for j, y in enumerate(b, 1):
            prev, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, prev + (x != y))
    return row[-1]


def spread(rows, value, times=2000, seed=1):
    """value(rows) with its 95% range: whole speakers are drawn again and again, since one person's clips are alike."""
    by = collections.defaultdict(list)
    for r in rows:
        by[speaker(r["clip"])].append(r)
    names, rnd, got = sorted(by), random.Random(seed), []
    for _ in range(times):
        got.append(value([r for s in rnd.choices(names, k=len(names)) for r in by[s]]))
    got = sorted(g for g in got if g is not None)
    return value(rows), got[int(0.025 * len(got))], got[min(len(got) - 1, int(0.975 * len(got)))]


def wer(rows):
    n = sum(r["n"] for r in rows); return sum(r["bad"] for r in rows) / n if n else None


def line_wrong(rows):
    return sum(r["bad"] > 0 for r in rows) / len(rows) if rows else None


def bar(rows, most=0.05):
    """The lowest "weakest word piece" above which at most [most] of the lines are wrong, taking as many as possible; None when no bar manages that."""
    best = None; seen = bad = 0; rows = sorted(rows, key=lambda r: -r["low"])
    for i, r in enumerate(rows):
        seen += 1; bad += r["bad"] > 0
        if i + 1 < len(rows) and rows[i + 1]["low"] == r["low"]:
            continue    # (a bar lets in every line with that score, not some of them)
        if seen >= 20 and bad / seen <= most:
            best = r["low"]
    return best


def sure(rows):
    """(sure and wrong, sure, all). The laptop says itself whether it's sure. An engine with a score gets its bar from one half of the speakers and is judged
    on the other, both ways round, so no speaker sets the bar for himself. One without a score can't say that it's unsure: None."""
    if rows and "sure" in rows[0]:
        s = [r for r in rows if r["sure"]]; return sum(r["bad"] > 0 for r in s), len(s), len(rows)
    if not rows or any(r["heard"] and r.get("low") is None for r in rows):
        return None
    rows = [{**r, "low": r["low"] if r.get("low") is not None else -math.inf} for r in rows]
    names = sorted({speaker(r["clip"]) for r in rows}); random.Random(3).shuffle(names); half = set(names[::2]); s = []
    for mine in (True, False):
        b = bar([r for r in rows if (speaker(r["clip"]) in half) != mine])
        s += [r for r in rows if (speaker(r["clip"]) in half) == mine and b is not None and r["low"] >= b and r["heard"]]
    return sum(r["bad"] > 0 for r in s), len(s), len(rows)


YES = re.compile(r"\b(yes|yeah|yep|yup|okay|ok|sure|go ahead|do it|approved?|allow|confirm)\b", re.I)


def report(folder):
    sys.path.insert(0, os.path.join(HERE, "..", "hearlab")); from score import normaliser
    norm = normaliser(); runs = collections.defaultdict(list); about = {}
    for p in sorted(glob.glob(os.path.join(folder, "**", "*.json"), recursive=True)):
        d = json.load(open(p, encoding="utf-8")); runs[d["engine"]] += d["rows"]; about.setdefault(d["engine"], d)
    for rows in runs.values():
        for r in rows:
            a, b = norm(r["said"]), norm(r["heard"]); r["n"], r["bad"], r["short"] = len(a.split()), wrong(a, b), len(r["said"].split()) <= SHORT
    clips = {e: {(r["clip"], r["kind"]) for r in rows} for e, rows in runs.items()}
    if len({frozenset(c) for c in clips.values()}) > 1:
        print("**Not every engine finished all clips: only those that all of them wrote down are compared.**\n")
        same = set.intersection(*clips.values()); runs = {e: [r for r in rows if (r["clip"], r["kind"]) in same] for e, rows in runs.items()}
    pc = lambda v: "–" if v is None else f"{100 * v:.1f}%"
    first = next(iter(runs.values()))
    print(f"SLR70, Nigerian English read aloud: {len(first) // 2} clips by {len({speaker(r['clip']) for r in first})} speakers, each clean and with four voices behind it ({BEHIND_DB} dB). In brackets: 95% range over speakers.\n")
    for kind, title in (("clean", "Clean"), ("behind", "With voices behind")):
        print(f"### {title}\n\n| Engine | Words wrong, all | Words wrong, sentences | Words wrong, commands | Commands not right as a whole | Heard nothing | Sure and wrong, of those it was sure of | Sure, of all |\n|---|---|---|---|---|---|---|---|")
        for e, rows in runs.items():
            k = [r for r in rows if r["kind"] == kind]; lo = [r for r in k if not r["short"]]; sh = [r for r in k if r["short"]]
            cell = lambda rs, v: (lambda x: f"{pc(x[0])} ({pc(x[1])} to {pc(x[2])})")(spread(rs, v)) if rs else "–"
            s = sure(k); tell = ("can't say when it's unsure", "–") if s is None else ("nothing it may be sure of", "0") if not s[1] else (f"{s[0]} of {s[1]} ({pc(s[0] / s[1])})", pc(s[1] / s[2]))
            print(f"| {e} | {cell(k, wer)} | {cell(lo, wer)} | {cell(sh, wer)} | {cell(sh, line_wrong)} | {sum(not r['heard'].strip() for r in k)} | {tell[0]} | {tell[1]} |")
        print()
    print("### A yes nobody said\n\nThe set has no spoken yes or no, so how often a real yes or no is misheard is **not measured here**. This only counts yes-like words written down where none was said:\n")
    for e, rows in runs.items():
        odd = [r for r in rows if YES.search(r["heard"]) and not YES.search(r["said"])]
        print(f"- {e}: {len(odd)} of {len(rows)}" + "".join(f"\n  - said “{r['said']}”, heard “{r['heard']}” ({r['kind']})" for r in odd[:8]))
    print("\n### Size, memory and time\n\n**Times are the CI machine's, not his phone's.** They only rank the engines.\n\n| Engine | On disk | Most memory | Starts in | A command (middle, slowest twentieth) | A sentence | Share of the sound's length | Machine |\n|---|---|---|---|---|---|---|---|")
    for e, rows in runs.items():
        d = about[e]; q = lambda rs, p: sorted(r["ms"] for r in rs)[min(len(rs) - 1, int(p * len(rs)))] if rs else 0; sh = [r for r in rows if r["short"]]; lo = [r for r in rows if not r["short"]]
        mb = lambda v: f"{v} MB" if v else "–"
        print(f"| {e} | {mb(d['disk_mb'])} | {mb(d['peak_mb'])} | {d['load_s']} s | {q(sh, .5)} ms, {q(sh, .95)} ms | {q(lo, .5)} ms, {q(lo, .95)} ms | {sum(r['ms'] for r in rows) / sum(r['seconds'] * 1000 for r in rows):.2f} | {d['machine']}, {d['threads']} threads |")


if __name__ == "__main__":
    a = sys.argv[1:]; opt = {a[i][2:]: a[i + 1] for i in range(len(a) - 1) if a[i].startswith("--")}; a = a[:next((i for i, x in enumerate(a) if x.startswith("--")), len(a))]
    if a[:1] == ["pick"]: pick(*a[1:3])
    elif a[:1] == ["run"]: run(*a[1:5], part=opt.get("part", "1/1"), threads=int(opt.get("threads", 2)))
    elif a[:1] == ["report"]: report(a[1])
    else: sys.exit(__doc__)
