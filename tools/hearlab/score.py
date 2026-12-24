"""Hearing lab: score a hearing engine on recorded lines, by word error rate.

  python score.py CLIPS_DIR OUT_DIR --engine local --url http://127.0.0.1:47900 --token T [--hint-file hint.txt] [--tag NAME]
  python score.py CLIPS_DIR OUT_DIR --engine groq  [--hint-file hint.txt]        (needs GROQ_API_KEY; whisper-large-v3,
                                                                                  what Atlas uses first today)

CLIPS_DIR holds <id>.wav or <id>.<anything>.wav, where <id> is a line in lines.tsv; a clip whose id starts with "_"
(silence, noise) should come back empty or unsure. Writes OUT_DIR/<tag>.json and <tag>.md.

Word error rate = (wrong + missing + extra words) / words that were said, after the usual tidy-up (lower case, no
punctuation, numbers written one way). 0% is perfect. "Names" counts the words Atlas must not get wrong (hint.txt).
"""
import argparse, base64, glob, json, os, sys, time, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))


def refs():
    out = {}
    for row in open(os.path.join(HERE, "lines.tsv"), encoding="utf-8"):
        if row.strip():
            i, text = row.rstrip("\n").split("\t", 1)
            out[i] = text
    return out


def normaliser():
    try:
        from whisper_normalizer.english import EnglishTextNormalizer
        return EnglishTextNormalizer()
    except Exception:
        import re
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
                                 headers={"Authorization": "Bearer " + key, "Content-Type": f"multipart/form-data; boundary={b}"})
    t = time.time()
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            o = json.loads(r.read())
    except urllib.error.HTTPError as e:
        return {"text": "", "error": f"{e.code} {e.read().decode('utf-8', 'replace')[:200]}"}
    return {"text": o.get("text", "").strip(), "language": o.get("language"), "ms": int((time.time() - t) * 1000)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("clips"); ap.add_argument("out")
    ap.add_argument("--engine", choices=["local", "groq"], default="local")
    ap.add_argument("--url", default="http://127.0.0.1:47900"); ap.add_argument("--token", default="")
    ap.add_argument("--hint-file"); ap.add_argument("--language", default="en"); ap.add_argument("--tag")
    a = ap.parse_args()
    import jiwer
    norm = normaliser()
    hint = open(a.hint_file, encoding="utf-8").read().strip() if a.hint_file else ""
    names = [n.strip() for n in open(os.path.join(HERE, "hint.txt"), encoding="utf-8").read().split(",") if n.strip()]
    ref = refs()
    tag = a.tag or f"{a.engine}-{'hint' if hint else 'nohint'}"
    os.makedirs(a.out, exist_ok=True)
    key = os.environ.get("GROQ_API_KEY", "")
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
            row.update(kind="speech", said=want, words=n, errors=e, wer=round(e / max(1, n), 4),
                       names_missed=[x for x in wn if x not in hn])
        else:
            row["kind"] = "unknown id"
        rows.append(row)
        print(json.dumps(row), flush=True)

    speech = [r for r in rows if r["kind"] == "speech"]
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
