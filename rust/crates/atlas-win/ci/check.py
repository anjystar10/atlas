"""Checks measure.json files against the phase-7 targets and prints a Markdown table.

Targets (ROADMAP M7, on the user's laptop): under 80 MB of RAM, 0 % CPU when hidden, first frame under 300 ms.
CI machines have no GPU and differ from the laptop, so here: hidden CPU is a hard gate (anything above 0.2 % of a
core means something wakes up while hidden: a bug), RAM and the first frame are reported against the target and
fail only if they're far off (RAM > 120 MB, first frame > 1000 ms), which would mean a real regression.
"""
import json
import sys

rows, failed = [], []
for path in sys.argv[1:]:
    with open(path) as f:
        m = json.load(f)
    label = path.replace("\\", "/").split("/")[-2]
    ram = m.get("pss_shown_mb", m.get("ws_shown_mb"))
    ram_hidden = m.get("pss_hidden_mb", m.get("ws_hidden_mb"))
    ff = (m.get("first_frame") or {}).get("first_frame_ms_since_launch") or (m.get("first_frame") or {}).get(
        "first_frame_ms_since_main"
    )
    rows.append((m["os"], label, ram, ram_hidden, m["cpu_shown_pct"], m["cpu_hidden_pct"], ff, m.get("threads")))
    if m["cpu_hidden_pct"] > 0.2:
        failed.append(f"{m['os']} {label}: {m['cpu_hidden_pct']} % CPU while hidden (target 0 %)")
    for name, value in (("RAM shown", ram), ("RAM hidden", ram_hidden), ("first frame", ff)):
        if value is None:
            failed.append(f"{m['os']} {label}: no {name} figure (the measurement itself is broken)")
    if ram_hidden is not None and ram_hidden > max(120, (ram or 0) + 10):
        failed.append(f"{m['os']} {label}: {ram_hidden} MB once hidden (it should not grow)")
    if ram is not None and ram > 120:
        failed.append(f"{m['os']} {label}: {ram} MB shown (target < 80 MB)")
    if ff is not None and ff > 1000:
        failed.append(f"{m['os']} {label}: first frame {ff:.0f} ms (target < 300 ms)")

print("| OS | mode | RAM shown (MB) | RAM hidden (MB) | CPU shown (%) | CPU hidden (%) | first frame (ms) | threads |")
print("|---|---|---|---|---|---|---|---|")
for r in rows:
    print("| " + " | ".join("—" if v is None else (f"{v:.1f}" if isinstance(v, float) else str(v)) for v in r) + " |")
print("\nRAM is PSS on Linux and the whole working set on Windows (shared system files included, so it reads high). Targets: < 80 MB, 0 % hidden, < 300 ms.")
if failed:
    print("\n**Over the limits:**\n" + "\n".join(f"- {f}" for f in failed))
    sys.exit(1)
