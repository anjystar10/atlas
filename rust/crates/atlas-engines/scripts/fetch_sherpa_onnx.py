#!/usr/bin/env python3
"""Download, SHA-256 verify, and extract pinned prebuilt sherpa-onnx C-API archives.

Usage:
    python rust/crates/atlas-engines/scripts/fetch_sherpa_onnx.py --target aarch64-linux-android --out .cache/sherpa-onnx
"""
import argparse
import hashlib
import os
import sys
import tarfile
import urllib.request

VERSION = "1.12.23"
BASE_URL = f"https://github.com/k2-fsa/sherpa-onnx/releases/download/v{VERSION}"

ARCHIVES = {
    "aarch64-linux-android": f"sherpa-onnx-v{VERSION}-android-arm64-v8a-shared.tar.bz2",
    "x86_64-linux-android": f"sherpa-onnx-v{VERSION}-android-x86_64-shared.tar.bz2",
    "x86_64-pc-windows-msvc": f"sherpa-onnx-v{VERSION}-win-x64-shared.tar.bz2",
    "x86_64-pc-windows-gnu": f"sherpa-onnx-v{VERSION}-win-x64-shared.tar.bz2",
    "x86_64-unknown-linux-gnu": f"sherpa-onnx-v{VERSION}-linux-x64-shared.tar.bz2",
    "aarch64-unknown-linux-gnu": f"sherpa-onnx-v{VERSION}-linux-aarch64-shared.tar.bz2",
}


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description="Fetch prebuilt sherpa-onnx C-API bundle")
    parser.add_argument("--target", required=True, choices=sorted(ARCHIVES.keys()))
    parser.add_argument("--out", default=".cache/sherpa-onnx")
    parser.add_argument("--sha256", default="", help="Expected SHA-256 hex digest of the archive")
    args = parser.parse_args()

    archive_name = ARCHIVES[args.target]
    url = f"{BASE_URL}/{archive_name}"
    os.makedirs(args.out, exist_ok=True)
    archive_path = os.path.join(args.out, archive_name)

    if not os.path.exists(archive_path):
        print(f"Downloading {url} ...", file=sys.stderr)
        urllib.request.urlretrieve(url, archive_path)

    digest = sha256_file(archive_path)
    print(f"SHA-256: {digest}", file=sys.stderr)
    if args.sha256 and digest.lower() != args.sha256.lower():
        print(f"ERROR: SHA-256 mismatch (expected {args.sha256}, got {digest})", file=sys.stderr)
        return 1

    extract_dir = os.path.join(args.out, args.target)
    os.makedirs(extract_dir, exist_ok=True)
    with tarfile.open(archive_path, "r:bz2") as tf:
        tf.extractall(extract_dir, filter="data")

    entries = [os.path.join(extract_dir, e) for e in os.listdir(extract_dir)]
    root = entries[0] if len(entries) == 1 and os.path.isdir(entries[0]) else extract_dir
    print(f"ATLAS_SHERPA_ONNX_DIR={os.path.abspath(root)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
