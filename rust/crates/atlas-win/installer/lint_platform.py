"""Fails on any clippy finding in atlas-win/src/platform/ (R10's files) and on any compile error (E0xxx) anywhere.

Reads `cargo clippy --message-format=json` from stdin. Lint findings in the shell's or the screens' files (warnings,
and deny-level lints such as `todo`) are their owners' to fix and are only counted, so this job says exactly whether
R10's own code is clean.
"""
import json
import sys

mine, others, errors = 0, 0, 0
for line in sys.stdin:
    try:
        m = json.loads(line)
    except ValueError:
        continue
    if m.get("reason") != "compiler-message":
        continue
    msg = m["message"]
    level = msg.get("level")
    if level not in ("warning", "error"):
        continue
    files = [s["file_name"].replace("\\", "/") for s in msg.get("spans", []) if s.get("is_primary")]
    if any("src/platform/" in f for f in files):
        mine += 1
        print(msg.get("rendered", ""), end="")
    elif level == "error" and (msg.get("code") or {}).get("code", "").startswith("E"):
        # a real compile error (E0xxx): the crate didn't build, so R10's code wasn't fully checked either
        errors += 1
        print(msg.get("rendered", ""), end="")
    else:
        others += 1
print(f"src/platform/: {mine} finding(s); compile errors elsewhere: {errors}; warnings in other owners' files: {others}")
sys.exit(1 if mine or errors else 0)
