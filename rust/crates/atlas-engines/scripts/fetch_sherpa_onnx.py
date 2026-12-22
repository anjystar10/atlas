#!/usr/bin/env python3
"""Download, mandatorily SHA-256 verify, and extract pinned prebuilt sherpa-onnx v1.12.23 archives (P5-R2).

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
STAMP_FILE = ".atlas-sherpa-verified"

# Official archive filenames and SHA-256 digests from k2-fsa/sherpa-onnx release v1.12.23.
# Kept strictly in sync with rust/crates/atlas-engines/src/manifest.rs (enforced by unit test).
PINNED = {
    "aarch64-linux-android": (
        "sherpa-onnx-v1.12.23-android.tar.bz2",
        "74ed3079808f6fda2fe035bf52e22f90c7ff5fc2e7c3dbf4eecd7c9e4df2c07b",
    ),
    "x86_64-linux-android": (
        "sherpa-onnx-v1.12.23-android.tar.bz2",
        "74ed3079808f6fda2fe035bf52e22f90c7ff5fc2e7c3dbf4eecd7c9e4df2c07b",
    ),
    "x86_64-pc-windows-msvc": (
        "sherpa-onnx-v1.12.23-win-x64-shared.tar.bz2",
        "cff9ce91e5dde019d0dd37f7a2fa5b07ded7c920d9c7a78985ca3fa0ede69676",
    ),
    "x86_64-pc-windows-gnu": (
        "sherpa-onnx-v1.12.23-win-x64-shared.tar.bz2",
        "cff9ce91e5dde019d0dd37f7a2fa5b07ded7c920d9c7a78985ca3fa0ede69676",
    ),
    "x86_64-unknown-linux-gnu": (
        "sherpa-onnx-v1.12.23-linux-x64-shared.tar.bz2",
        "db01ace06659c1adb6706c8bf26d2e51d2af20b87a560d1368458bfdbe3989a9",
    ),
    "aarch64-unknown-linux-gnu": (
        "sherpa-onnx-v1.12.23-linux-aarch64-shared-cpu.tar.bz2",
        "6cfdc6d905cc2a3d972b433c103c937120f6d555c233f9660b71b63941456311",
    ),
}


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser(description="Fetch SHA-256 verified prebuilt sherpa-onnx C-API bundle")
    parser.add_argument("--target", required=True, choices=sorted(PINNED.keys()))
    parser.add_argument("--out", default=".cache/sherpa-onnx")
    args = parser.parse_args()

    archive_name, expected_sha256 = PINNED[args.target]
    url = f"{BASE_URL}/{archive_name}"
    os.makedirs(args.out, exist_ok=True)
    archive_path = os.path.join(args.out, archive_name)

    if not os.path.exists(archive_path):
        print(f"Downloading {url} ...", file=sys.stderr)
        urllib.request.urlretrieve(url, archive_path)

    digest = sha256_file(archive_path).lower()
    print(f"SHA-256: {digest}", file=sys.stderr)
    if digest != expected_sha256:
        print(f"ERROR: SHA-256 mismatch (expected {expected_sha256}, got {digest}); removing archive", file=sys.stderr)
        try:
            os.remove(archive_path)
        except OSError:
            pass
        return 1

    extract_dir = os.path.join(args.out, args.target)
    os.makedirs(extract_dir, exist_ok=True)
    with tarfile.open(archive_path, "r:bz2") as tf:
        tf.extractall(extract_dir, filter="data")

    entries = [os.path.join(extract_dir, e) for e in os.listdir(extract_dir)]
    if (
        len(entries) == 1
        and os.path.isdir(entries[0])
        and os.path.basename(entries[0]) not in ("jniLibs", "lib", "include")
    ):
        root = entries[0]
    else:
        root = extract_dir
    stamp_path = os.path.join(root, STAMP_FILE)
    with open(stamp_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(f"version={VERSION}\n")
        f.write(f"target={args.target}\n")
        f.write(f"archive={archive_name}\n")
        f.write(f"sha256={digest}\n")

    print(f"ATLAS_SHERPA_ONNX_DIR={os.path.abspath(root)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
