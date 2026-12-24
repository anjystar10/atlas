"""Hearing lab: score a hearing engine on recorded lines, by word error rate.

  python score.py CLIPS_DIR OUT_DIR --engine local --url http://127.0.0.1:47900 --token T [--hint-file hint.txt] [--tag NAME]
  python score.py CLIPS_DIR OUT_DIR --engine groq --yes-send-to-groq [--hint-file hint.txt]
      (uploads the recordings to Groq; needs GROQ_API_KEY; whisper-large-v3, what Atlas uses first today)
  python score.py compare A.json B.json          two result files of the same clips: who heard better, in plain words

--lines FILE picks the list of sentences (default lines.tsv; fifty.tsv for King Anjy's own recordings).
CLIPS_DIR holds <id>.wav or <id>.<anything>.wav, where <id> is a line in the list; a clip whose id starts with "_"
(silence, noise) should come back empty or unsure. Writes OUT_DIR/<tag>.json and <tag>.md.

Word error rate = (wrong + missing + extra words) / words that were said, after the usual tidy-up (lower case, no
punctuation, numbers written one way). 0% is perfect. "Names" counts the words Atlas must not get wrong (hint.txt).
"""
import argparse, base64, glob, json, math, os, re, sys, time, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))


def refs(path=None):
    out = {}
    for row in open(path or os.path.join(HERE, "lines.tsv"), encoding="utf-8"):
        if row.strip():
            i, text = row.rstrip("\n").split("\t", 1)
            out[i] = text
    return out


HOURS = {w: n for n, w in enumerate("one two three four five six seven eight nine ten eleven twelve".split(), 1)}
HOUR = r"(1[0-2]|[1-9]|" + "|".join(HOURS) + r")\b"
PAST = {"five": 5, "ten": 10, "quarter": 15, "a quarter": 15, "twenty": 20, "half": 30, "5": 5, "10": 10, "20": 20}


def one_way(s):
    """Times and naira the normaliser leaves alone, written one way, so "quarter past three" and "3:15" are the same."""
    hour = lambda h: HOURS.get(h.lower()) or int(h)
    s = s.replace("\u2019", "'")
    s = re.sub(r"\b(a quarter|quarter|half|five|ten|twenty|5|10|20) past " + HOUR,
               lambda m: f"{hour(m[2])}:{PAST[m[1].lower()]:02d}", s, flags=re.I)
    s = re.sub(r"\b" + HOUR + r" o'?clock\b", lambda m: f"{hour(m[1])}:00", s, flags=re.I)
    s = re.sub(r"\b(1[0-2]|[1-9])\.([0-5]\d)(?= ?[ap]\.?m\b)", r"\1:\2", s, flags=re.I)
    return re.sub(r"(?:\u20a6|\bNGN ?|\bN(?=\d)) ?(\d[\d,]*(?:\.\d+)?)", r"\1 naira", s)


def normaliser():
    try:
        from whisper_normalizer.english import EnglishTextNormalizer
        tidy = EnglishTextNormalizer()
        return lambda s: tidy(one_way(s))
    except Exception:
        print("whisper-normalizer is missing: numbers written as words and as digits will count as different. "
              "pip install whisper-normalizer", file=sys.stderr)
        return lambda s: " ".join(re.sub(r"[^\w\s']", " ", s.lower()).split())


def names_in(text, names):
    low = " " + "".join(c.lower() if c.isalnum() else " " for c in text) + " "
    low = " ".join(low.split())
    return [n for n in names if f" {n.lower()} " in f" {low} "]


def hear_local(url, token, wav, hint, language):
    body = json.dumps({"audio": base64.b64encode(wav).decode(), "hint": hint, "language": language}).encode()
    req = urllib.request.Request(url.rstrip("/") + "/hear", data=body,
                                 headers={"X-Atlas-Token": token, "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=600) as r:
            return json.loads(r.read())
    except urllib.error.HTTPError as e:
        return {"text": "", "error": f"{e.code} {e.read().decode('utf-8', 'replace')[:200]}"}
    except OSError as e:
        return {"text": "", "error": f"no answer: {e}"}


def hear_groq(key, wav, hint, language):
    """Groq's whisper-large-v3, the way Atlas's Hear.kt asks it (verbose_json, temperature 0, the hint as the prompt)."""
    b = "atlaslab" + str(time.time_ns())
    parts = []
    def field(name, value):
        parts.append(f'--{b}\r\nContent-Disposition: form-data; name="{name}"\r\n\r\n{value}\r\n'.encode())
    field("model", "whisper-large-v3"); field("response_format", "verbose_json"); field("temperature", "0")
    if hint:
        field("prompt", hint)
    if language and language != "auto":
        field("language", language[:2].lower())
    parts.append(f'--{b}\r\nContent-Disposition: form-data; name="file"; filename="speech.wav"\r\nContent-Type: audio/wav\r\n\r\n'.encode())
    parts.append(wav); parts.append(f"\r\n--{b}--\r\n".encode())
    req = urllib.request.Request("https://api.groq.com/openai/v1/audio/transcriptions", data=b"".join(parts),
                                 headers={"Authorization": "Bearer " + key, "Content-Type": f"multipart/form-data; boundary={b}",
                                          "User-Agent": "atlas-hearlab"})
    for go in range(6):
        t = time.time()
        try:
            with urllib.request.urlopen(req, timeout=120) as r:
                o = json.loads(r.read())
            break
        except urllib.error.HTTPError as e:
            if e.code == 429 and go < 5:                    # the free tier's limit per minute: wait, then ask again
                try:
                    wait = float(e.headers.get("Retry-After", ""))
                except ValueError:
                    wait = 15
                if wait <= 90:
                    time.sleep(max(1, wait)); continue
            return {"text": "", "error": f"{e.code} {e.read().decode('utf-8', 'replace')[:200]}".replace(key, "***")}
        except OSError as e:
            return {"text": "", "error": f"no answer: {e}".replace(key, "***")}
    return {"text": o.get("text", "").strip(), "language": o.get("language"), "ms": int((time.time() - t) * 1000)}


POLAR = {"yes": "yes", "yeah": "yes", "yep": "yes", "yup": "yes", "no": "no", "nope": "no", "not": "not", "never": "not",
         "stop": "stop", "cancel": "cancel", "wait": "wait", "approve": "approve"}


def polar(tidy):
    """The words that turn an approval round, in order."""
    return [POLAR[w] for w in tidy.split() if w in POLAR]


def digits(tidy):
    return re.sub(r"\D", "", tidy)


def compare(a, b, norm):
    """Two results ({"summary", "rows"}) of the same clips, as a plain-words report."""
    na, nb = a["summary"]["tag"], b["summary"]["tag"]
    if na == nb:
        na, nb = na + " (first)", nb + " (second)"
    ra, rb = ({r["clip"]: r for r in x["rows"] if r.get("kind") == "speech"} for x in (a, b))
    both = [c for c in ra if c in rb and ra[c]["said"] == rb[c]["said"]]
    good = [c for c in both if not ra[c].get("error") and not rb[c].get("error")]
    left_out = sorted((set(ra) | set(rb)) - set(good))
    if not good:
        return "Nobody won: the two files have no line that both engines answered.\n"
    tally = {k: [0, 0, 0] for k in ("words", "names", "amounts", "polar")}     # wrong by A, wrong by B, out of
    better, differ = [0, 0], []
    for c in good:
        said = norm(ra[c]["said"]); one = []
        for x, r in enumerate((ra[c], rb[c])):
            heard = norm(r["heard"]); slips = []
            tally["words"][x] += r["errors"]; tally["names"][x] += len(r["names_missed"])
            if r["names_missed"]:
                slips.append("missed the name " + ", ".join(r["names_missed"]))
            if digits(said) and digits(heard) != digits(said):
                tally["amounts"][x] += 1; slips.append("wrong number")
            if polar(said) and polar(heard) != polar(said):
                tally["polar"][x] += 1; slips.append("yes/no changed")
            one.append((heard, slips))
        tally["words"][2] += ra[c]["words"]; tally["names"][2] += ra[c].get("names", 0)
        tally["amounts"][2] += bool(digits(said)); tally["polar"][2] += bool(polar(said))
        ea, eb = ra[c]["errors"], rb[c]["errors"]
        if ea != eb:
            better[ea > eb] += 1
        if one[0][0] != one[1][0]:
            differ.append((c, ea, eb, one[0][1], one[1][1]))

    lead = lambda k: None if tally[k][0] == tally[k][1] else (na if tally[k][0] < tally[k][1] else nb)
    words = lead("words")
    against = [t for k, t in (("names", "names"), ("amounts", "amounts"), ("polar", "yes/no lines"))
               if lead(k) and words and lead(k) != words]
    n = sum(better); luck = min(1, 2 * sum(math.comb(n, k) for k in range(min(better) + 1)) / 2 ** n) if n else 1
    if not words:
        head = "It's a tie on words wrong."
    elif against:
        head = f"No clear winner: {words} got fewer words wrong, but did worse on {' and '.join(against)}."
    elif luck > 0.1:
        head = f"{words} did slightly better, but the gap is small enough to be luck."
    else:
        head = f"{words} won."
    if len(left_out) > 0.1 * (len(good) + len(left_out)):
        head = "Don't decide yet: too many lines are missing from one side. So far: " + head
    out = [f"# {na} against {nb}", "", f"**{head}**", "", f"Compared on {len(good)} recordings.", "",
           f"| | {na} | {nb} | better |", "|---|---|---|---|"]
    for k, title, unit in (("words", "Words wrong", "words"), ("names", "Names missed", "names"),
                           ("amounts", "Lines with a wrong number", "lines"), ("polar", "Yes/no lines changed", "lines")):
        x, y, of = tally[k]
        out.append(f"| {title}" + (f" (of {of} {unit})" if of else "") + f" | {x} | {y} | {lead(k) or 'same'} |")
    out += ["", f"Line by line: {na} did better on {better[0]}, {nb} on {better[1]}, and they scored the same on {len(good) - n}."]
    if left_out:
        out += ["", f"Left out, because one side is missing or its request failed: {', '.join(left_out)}."]
    if differ:
        out += ["", f"## The {len(differ)} lines they heard differently", ""]
        for c, ea, eb, sa, sb in sorted(differ, key=lambda d: -abs(d[1] - d[2])):
            mark = lambda e, s: f"{e} wrong" + (f"; {'; '.join(s)}" if s else "")
            out += [f"- **{c}**: {ra[c]['said']}", f"  - {na}: {ra[c]['heard'] or '(nothing)'} [{mark(ea, sa)}]",
                    f"  - {nb}: {rb[c]['heard'] or '(nothing)'} [{mark(eb, sb)}]"]
    return "\n".join(out) + "\n"


def compare_main(argv):
    ap = argparse.ArgumentParser(prog="score.py compare")
    ap.add_argument("a"); ap.add_argument("b"); ap.add_argument("--save", help="also write the report to this file")
    o = ap.parse_args(argv)
    load = lambda p: json.load(open(p, encoding="utf-8"))
    text = compare(load(o.a), load(o.b), normaliser())
    if o.save:
        with open(o.save, "w", encoding="utf-8") as f:
            f.write(text)
    sys.stdout.buffer.write(text.encode("utf-8"))


def main():
    if sys.argv[1:2] == ["compare"]:
        return compare_main(sys.argv[2:])
    ap = argparse.ArgumentParser()
    ap.add_argument("clips"); ap.add_argument("out")
    ap.add_argument("--engine", choices=["local", "groq"], default="local")
    ap.add_argument("--url", default="http://127.0.0.1:47900"); ap.add_argument("--token", default="")
    ap.add_argument("--hint-file"); ap.add_argument("--language", default="en"); ap.add_argument("--tag")
    ap.add_argument("--yes-send-to-groq", action="store_true", help="needed with --engine groq: it uploads the recordings to Groq")
    ap.add_argument("--lines", help="the list of sentences, id<TAB>text (default lines.tsv)")
    a = ap.parse_args()
    import jiwer
    norm = normaliser()
    hint = open(a.hint_file, encoding="utf-8").read().strip() if a.hint_file else ""
    names = [n.strip() for n in open(os.path.join(HERE, "hint.txt"), encoding="utf-8").read().split(",") if n.strip()]
    ref = refs(a.lines)
    tag = a.tag or f"{a.engine}-{'hint' if hint else 'nohint'}"
    os.makedirs(a.out, exist_ok=True)
    key = os.environ.get("GROQ_API_KEY", "")
    if a.engine == "groq" and not a.yes_send_to_groq:
        sys.exit("This would upload every recording in that folder to Groq, a company on the internet. If they are your own "
                 "voice, your voice goes to Groq. Nothing was sent. To go ahead, add --yes-send-to-groq")
    if a.engine == "groq" and not key:
        sys.exit("GROQ_API_KEY is not set")

    rows, said, errors, name_said, name_heard = [], 0, 0, 0, 0
    for path in sorted(glob.glob(os.path.join(a.clips, "*.wav"))):
        base = os.path.basename(path)[:-4]
        i = base.split(".")[0]
        wav = open(path, "rb").read()
        r = hear_local(a.url, a.token, wav, hint, a.language) if a.engine == "local" else hear_groq(key, wav, hint, a.language)
        heard = r.get("text", "")
        row = {"clip": base, "heard": heard, "unsure": r.get("unsure"), "confidence": r.get("confidence"), "weakest": r.get("weakest"),
               "scored": r.get("scored"), "ms": r.get("ms"), "seconds": r.get("seconds"), "error": r.get("error")}
        if i.startswith("_"):
            row["kind"] = "no speech"
            row["ok"] = (heard.strip() == "") or bool(r.get("unsure"))
        elif i in ref:
            want = ref[i]
            m = jiwer.process_words(norm(want) or "x", norm(heard) or "")
            n = len(norm(want).split())
            e = m.substitutions + m.deletions + m.insertions
            said += n; errors += e
            wn = names_in(want, names); hn = names_in(heard, wn)
            name_said += len(wn); name_heard += len(hn)
            row.update(kind="speech", said=want, words=n, errors=e, wer=round(e / max(1, n), 4), names=len(wn),
                       names_missed=[x for x in wn if x not in hn])
        else:
            row["kind"] = "unknown id"
        rows.append(row)
        print(json.dumps(row), flush=True)

    speech = [r for r in rows if r["kind"] == "speech"]
    strays = [r["clip"] for r in rows if r["kind"] == "unknown id"]
    if strays:
        print(f"Not scored, no such line in the list (is --lines right?): {', '.join(strays)}", file=sys.stderr)
    confs = [r["confidence"] for r in speech if r.get("confidence") is not None]
    ms = [r["ms"] for r in speech if r.get("ms")]
    secs = [r["seconds"] for r in speech if r.get("seconds")]
    summary = {"tag": tag, "engine": a.engine, "hint": hint, "clips": len(speech), "words": said, "errors": errors,
               "wer": round(errors / max(1, said), 4), "names_said": name_said, "names_heard": name_heard,
               "perfect_clips": sum(1 for r in speech if r["errors"] == 0),
               "unsure_on_speech": sum(1 for r in speech if r.get("unsure")),
               "failed_requests": sum(1 for r in rows if r.get("error")),
               "no_speech_ok": [r["ok"] for r in rows if r["kind"] == "no speech"],
               "confidence_min": min(confs) if confs else None, "confidence_mean": round(sum(confs) / len(confs), 4) if confs else None,
               "ms_per_audio_second": round(sum(ms) / max(0.001, sum(secs)), 1) if ms and secs and len(ms) == len(secs) else None}
    json.dump({"summary": summary, "rows": rows}, open(os.path.join(a.out, tag + ".json"), "w"), indent=1)
    with open(os.path.join(a.out, tag + ".md"), "w", encoding="utf-8") as f:
        f.write(f"## {tag}\n\n")
        f.write(f"Word error rate **{summary['wer'] * 100:.1f}%** ({errors} of {said} words) over {len(speech)} clips; "
                f"{summary['perfect_clips']} perfect; names heard {name_heard} of {name_said}; "
                f"unsure on real speech {summary['unsure_on_speech']}; failed requests {summary['failed_requests']}.\n\n")
        f.write("| clip | WER | unsure | confidence | weakest | ms | heard | names missed |\n|---|---|---|---|---|---|---|---|\n")
        for r in rows:
            if r["kind"] == "speech":
                f.write(f"| {r['clip']} | {r['wer'] * 100:.0f}% | {r['unsure']} | {r['confidence']} | {r['weakest']} | {r['ms']} | {r['heard']} | {', '.join(r['names_missed'])} |\n")
            else:
                f.write(f"| {r['clip']} | ({r['kind']}) | {r['unsure']} | {r['confidence']} | {r['weakest']} | {r['ms']} | {r['heard']!r} | {'ok' if r.get('ok') else 'NOT OK'} |\n")
    print(json.dumps(summary, indent=1))
    if summary["failed_requests"]:
        sys.exit(f"{summary['failed_requests']} requests failed")


if __name__ == "__main__":
    main()
