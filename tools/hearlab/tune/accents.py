"""Speech by many Nigerian English speakers, from public collections, to tune the hearing model on.

  python accents.py            fetches the chosen parts into SPEECH (about 4 GB); run it again to carry on

What is taken, and from whom (all of it free to use, share and build on, with credit; "SA" means that something built on it
and SHARED must carry the same licence):

  slr70       Crowdsourced high-quality Nigerian English speech data set, Google, openslr.org/70               CC BY-SA 4.0
  naijas2st   NaijaS2ST, Maltais, Jeon and others 2026, huggingface.co/datasets/McGill-NLP/NaijaS2ST             CC BY 4.0
  edacc       Edinburgh International Accents of English Corpus, Sanabria and others 2023, groups.inf.ed.ac.uk/edacc  CC BY-SA 4.0
  libri       LibriSpeech, Panayotov and others 2015, openslr.org/12 (general English, so it isn't forgotten)      CC BY 4.0

No account, no login and no terms to accept. Left out for that reason: AfriSpeech-200, SautiDB, NaijaVoices, Common Voice.
NaijaS2ST's "British" training voices (EB...) are left out: their paper says a machine speaks them.

The files are treated as untrusted: only sound and text are read from them, and no code from any dataset runs. Everything
is kept outside the repo. Speakers, not clips, are divided into train / val / test, and a sentence that is read in val or
test is not trained on, whoever reads it.
"""
import argparse, csv, io, json, os, sys, time, urllib.request, zipfile
from pathlib import Path

import numpy as np

import common, guard
from common import RATE

SPEECH = Path(os.environ.get("ATLAS_HEAR_SPEECH") or common.HOME / "atlas-hear-tune" / "speech")
HF = "https://huggingface.co/datasets/{}/resolve/main/{}"
SHORTEST, LONGEST = 1.0, 15.0

SLR_VAL, SLR_TEST = {"02436", "08784", "00610", "15223"}, {"09697", "08421", "02121", "03349"}
NAIJA_VAL, NAIJA_TEST = {"EN003", "EY001"}, {"EN001", "EY003"}
EDACC_VAL, EDACC_TEST = {"EDACC-C41-A"}, {"EDACC-C45-A", "EDACC-C45-B"}
EDACC_TRAIN = {"EDACC-C29-A", "EDACC-C29-B"}
OTHER_ACCENTS = ("Mainstream US English", "Southern British English", "Indian English", "Irish English")


class Remote(io.RawIOBase):
    """A file on the internet, read a piece at a time, so a part of it can be fetched."""
    def __init__(self, url):
        self.url, self.at = url, 0
        self.size = int(self.ask(method="HEAD").headers["Content-Length"])

    def ask(self, method="GET", **headers):
        return urllib.request.urlopen(urllib.request.Request(self.url, method=method, headers={"User-Agent": "curl/8", **headers}), timeout=60)

    def readable(self): return True
    def seekable(self): return True
    def tell(self): return self.at

    def seek(self, to, how=0):
        self.at = to if how == 0 else to + (self.at if how == 1 else self.size)
        return self.at

    def readinto(self, into):
        if self.at >= self.size:
            return 0
        end = min(self.size, self.at + len(into)) - 1
        for go in range(8):
            try:
                got = self.ask(Range=f"bytes={self.at}-{end}").read(); break
            except Exception:
                if go == 7:
                    raise
                time.sleep(5 * (go + 1))
        into[:len(got)] = got; self.at += len(got)
        return len(got)


def sound(data):
    """Any plain sound file's bytes as 16 kHz mono."""
    import soundfile
    x, rate = soundfile.read(io.BytesIO(data), dtype="float32", always_2d=True)
    x = x.mean(1)
    if rate != RATE:
        import soxr
        x = soxr.resample(x, rate, RATE)
    return x


class Shelf:
    """One collection's sounds and list, written so that a stop halfway loses nothing."""
    def __init__(self, name):
        self.name = name; self.folder = SPEECH / "sound" / name; self.folder.mkdir(parents=True, exist_ok=True)
        self.list = SPEECH / f"{name}.jsonl"
        self.have = {r["id"] for r in common.read_jsonl(self.list)} if self.list.exists() else set()

    def add(self, i, x, text, speaker, split, **more):
        secs = len(x) / RATE
        if i in self.have or not SHORTEST <= secs <= LONGEST or not text.strip() or np.abs(x).max() < 0.005:
            return False
        from prepare import save
        path = self.folder / f"{i}.wav"; save(path, x / max(1.0, np.abs(x).max()))
        with open(self.list, "a", encoding="utf-8") as f:
            f.write(json.dumps({"id": i, "audio": str(path), "said": " ".join(text.split()), "speaker": f"{self.name}:{speaker}", "split": split,
                                "source": self.name, "seconds": round(secs, 2), **more}, ensure_ascii=False) + "\n")
        self.have.add(i)
        return True


def side(speaker, val, test):
    return "val" if speaker in val else "test" if speaker in test else "train"


def fetch(url, path):
    """A whole file, carrying on where an earlier try stopped."""
    path.parent.mkdir(parents=True, exist_ok=True); part = Path(str(path) + ".part")
    if path.exists():
        return
    far = Remote(url); far.seek(part.stat().st_size if part.exists() else 0)
    with open(part, "ab") as f:
        while got := far.read(2 ** 22):
            f.write(got)
    os.replace(part, path)


def slr70():
    shelf = Shelf("slr70")
    for f in ("LICENSE", "line_index_male.tsv", "line_index_female.tsv", "en_ng_male.zip", "en_ng_female.zip"):
        fetch(f"https://www.openslr.org/resources/70/{f}", SPEECH / "raw" / f)
    for g in ("male", "female"):
        rows = {}
        for r in (SPEECH / "raw" / f"line_index_{g}.tsv").read_text(encoding="utf-8").splitlines():
            i, _, text = r.partition("\t"); rows[i.strip()] = text.replace('\\"', '"')
        with zipfile.ZipFile(SPEECH / "raw" / f"en_ng_{g}.zip") as z:
            for n in z.namelist():
                i = os.path.basename(n)[:-4]
                if n.endswith(".wav") and i in rows and i not in shelf.have:
                    who = i.split("_")[1]
                    shelf.add(i, sound(z.read(n)), rows[i], who, side(who, SLR_VAL, SLR_TEST), gender=g)
    return shelf


def groups_of(meta, want):
    """{(file, group): rows wanted}, from the text columns read earlier."""
    by = {}
    for r in meta:
        if want(r):
            by.setdefault((r["file"], r["group"]), set()).add(r["row"])
    return by


def rows_from(repo, file, group, wanted, columns, step=20):
    """Those rows of a remote parquet row group, stopping as soon as the last one has arrived."""
    import pyarrow.parquet as pq
    p = pq.ParquetFile(Remote(HF.format(repo, file)), pre_buffer=False, buffer_size=2 ** 22); n = 0
    for b in p.iter_batches(batch_size=step, row_groups=[group], columns=columns):
        for r in b.to_pylist():
            if n in wanted:
                yield n, r
            n += 1
        if n > max(wanted):
            return


def naijas2st(each=80):
    shelf = Shelf("naijas2st"); repo = "McGill-NLP/NaijaS2ST"
    meta = [r for r in common.read_jsonl(SPEECH / "meta" / "naijas2st.jsonl") if not r["user_id"].startswith("EB") and r["snr_db"] >= 25
            and SHORTEST <= r["duration"] <= LONGEST and "(" not in r["text"]]
    for who in sorted({r["user_id"] for r in meta}, key=lambda w: (side(w, NAIJA_VAL, NAIJA_TEST) == "train", w)):
        mine = [r for r in meta if r["user_id"] == who]; best = {}
        for r in mine:
            best.setdefault((r["file"], r["group"]), []).append(r["row"])
        (file, group), rows = min(best.items(), key=lambda b: (-min(each, len(b[1])), sorted(b[1])[:each][-1]))   # the shortest way to enough clips
        want = {n for n in sorted(rows)[:each] if f"{who}-{group}-{n}" not in shelf.have}
        if want:
            for n, r in rows_from(repo, file, group, want, ["audio", "text", "user_id"]):
                if r["user_id"] == who:
                    shelf.add(f"{who}-{group}-{n}", sound(r["audio"]["bytes"]), r["text"], who, side(who, NAIJA_VAL, NAIJA_TEST))
        print(f"naijas2st: {who}, {len(shelf.have)} clips so far", flush=True)
    return shelf


def edacc():
    shelf = Shelf("edacc"); repo = "edinburghcstr/edacc"; meta = common.read_jsonl(SPEECH / "meta" / "edacc.jsonl")
    nigerian = EDACC_TRAIN | EDACC_VAL | EDACC_TEST
    by = groups_of(meta, lambda r: r["speaker"] in nigerian)
    for accent in OTHER_ACCENTS:                             # a little of four other accents, to test general English with
        g = {}
        for r in meta:
            if r["accent"] == accent and len(r["text"].split()) >= 4:
                g.setdefault((r["file"], r["group"]), set()).add(r["row"])
        k = max(g, key=lambda k: len(g[k])); by.setdefault(k, set()).update(g[k])
    info = {(r["file"], r["group"], r["row"]): r for r in meta}
    for (file, group), rows in sorted(by.items()):
        tag = file.split("/")[1].split("-of")[0]
        want = {n for n in rows if f"{tag}-{group}-{n}" not in shelf.have}
        want = {n for n in want if len(info[file, group, n]["text"].split()) >= 3 and "<" not in info[file, group, n]["text"]}
        if not want or (shelf.folder / f"{tag}-{group}.done").exists():
            continue
        for n, r in rows_from(repo, file, group, want, ["audio", "text", "speaker"]):
            m = info[file, group, n]; who = r["speaker"]
            split = side(who, EDACC_VAL, EDACC_TEST) if who in nigerian else "general"
            text = " ".join(w for w in r["text"].split() if w not in ("UM", "UH", "UHM", "ERM", "HMM", "MM"))
            shelf.add(f"{tag}-{group}-{n}", sound(r["audio"]["bytes"]), text, who, split, gender=m["gender"], accent=m["accent"], capitals=True)
        (shelf.folder / f"{tag}-{group}.done").touch()
        print(f"edacc: {len(shelf.have)} clips so far", flush=True)
    return shelf


def libri(each=700):
    """General English: one set of readers to train with, others to test with."""
    shelf = Shelf("libri"); import pyarrow.parquet as pq
    for file, split in (("clean/test/0000.parquet", "general"), ("clean/validation/0000.parquet", "train")):
        have = sum(i.startswith(split) for i in shelf.have)
        p = pq.ParquetFile(Remote(HF.format("openslr/librispeech_asr", file)), pre_buffer=False, buffer_size=2 ** 22)
        per = max(1, -(-each // p.num_row_groups))
        for g in range(p.num_row_groups):
            if have >= each:
                break
            for n, r in rows_from("openslr/librispeech_asr", file, g, set(range(per)), ["audio", "text", "speaker_id"]):
                have += shelf.add(f"{split}-{g}-{n}", sound(r["audio"]["bytes"]), r["text"], r["speaker_id"], split, capitals=True)
            print(f"libri: {len(shelf.have)} clips so far", flush=True)
    return shelf


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("only", nargs="*", help="just these collections"); a = ap.parse_args()
    common.private(SPEECH)
    for f in (slr70, naijas2st, edacc, libri):
        if not a.only or f.__name__ in a.only:
            print(f"{f.__name__}: {len(f().have)} clips are ready", flush=True)


if __name__ == "__main__":
    main()
