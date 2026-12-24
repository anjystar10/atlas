"""Reads the lists (who speaks, what is said, how long) of the two collections accents.py picks clips from. No sound: about 6 MB.

  python accents_meta.py
"""
import json, urllib.request
from concurrent.futures import ThreadPoolExecutor

import accents, common

WANTED = {"naijas2st": ("McGill-NLP/NaijaS2ST", "data/english"), "edacc": ("edinburghcstr/edacc", "data")}


def read(repo, path):
    import pyarrow.parquet as pq
    p = pq.ParquetFile(accents.Remote(accents.HF.format(repo, path)), pre_buffer=True)
    columns = [c for c in p.schema_arrow.names if c != "audio"]
    return [{**r, "file": path, "group": g, "row": n} for g in range(p.num_row_groups)
            for n, r in enumerate(p.read_row_group(g, columns=columns).to_pylist())]


def main():
    out = common.private(accents.SPEECH) / "meta"; out.mkdir(parents=True, exist_ok=True)
    for name, (repo, folder) in WANTED.items():
        with urllib.request.urlopen(f"https://huggingface.co/api/datasets/{repo}/tree/main/{folder}", timeout=60) as r:
            files = [x["path"] for x in json.loads(r.read()) if x["path"].endswith(".parquet")]
        with ThreadPoolExecutor(8) as pool:
            rows = [r for part in pool.map(lambda f: read(repo, f), files) for r in part]
        with open(out / f"{name}.jsonl", "w", encoding="utf-8") as f:
            f.writelines(json.dumps(r, ensure_ascii=False) + "\n" for r in rows)
        print(f"{name}: {len(rows)} clips listed")


if __name__ == "__main__":
    main()
