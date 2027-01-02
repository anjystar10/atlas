"""Writes Atlas Native's release description, latest-native-<os>.json: what the app's updater reads.

The same fields as the Electron app's latest.json (desktop/scripts/latest-json.js), so both apps' rules read it
(atlas-rules::updates::parse_latest): version, versionCode, url, sha256, size, notes, builtFrom. The file is then
signed (sign.sh); the app refuses it unsigned, and refuses the package unless its SHA-256 matches this file.

Two more are for the updater: os and channel, so a file signed for one system is refused on the other.

Usage: describe.py --os win --version 0.13.0 --package path/to/AtlasNative-0.13.0-full.nupkg --base <release url ending in />
                   --out latest-native-win.json [--changelog ../../../../CHANGELOG.json] [--built-from <sha>]
"""
import argparse
import hashlib
import json
import os
import re
import sys

p = argparse.ArgumentParser()
p.add_argument("--os", required=True, choices=["win", "linux"])
p.add_argument("--version", required=True)
p.add_argument("--package", required=True)
p.add_argument("--base", required=True)
p.add_argument("--out", required=True)
p.add_argument("--changelog")
p.add_argument("--built-from", default=os.environ.get("GITHUB_SHA", ""))
a = p.parse_args()

if not re.fullmatch(r"\d+\.\d+(\.\d+)?", a.version):
    sys.exit(f"not a plain version: {a.version}")
if not a.base.endswith("/"):
    sys.exit("--base must end with /")
name = os.path.basename(a.package)
if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", name):
    sys.exit(f"not a plain file name: {name}")

h = hashlib.sha256()
size = 0
with open(a.package, "rb") as f:
    for chunk in iter(lambda: f.read(1 << 20), b""):
        h.update(chunk)
        size += len(chunk)

notes, code = [], 0
if a.changelog and os.path.exists(a.changelog):
    with open(a.changelog, encoding="utf-8") as f:
        cl = json.load(f)
    entry = next((v for v in cl.get("versions", []) if v.get("version") == a.version), {})
    notes, code = entry.get("notes", []), entry.get("versionCode", 0)

out = {
    "os": a.os,
    "channel": "desktop",
    "version": a.version,
    "versionCode": code,
    "url": a.base + name,
    "sha256": h.hexdigest(),
    "size": size,
    "notes": notes,
    "builtFrom": a.built_from,
}
# written once, byte for byte what gets signed and published (no re-serialising afterwards)
with open(a.out, "w", encoding="utf-8", newline="\n") as f:
    json.dump(out, f, indent=1, ensure_ascii=False)
print(json.dumps(out, indent=1, ensure_ascii=False))
