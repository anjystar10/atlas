#!/usr/bin/env bash
# How fast the same Atlas is as a debug build and as a release build, on one emulator, made-up data, no network. They take turns (D R R D D R), so a
# machine that slows down hurts both. Each turn: installed afresh, started once uncounted, then 8 cold starts and a scroll through Me; then the same once
# more after Android's own compile step, which a phone does by itself while it charges (it skips debug builds).
# Usage: speed-device.sh DEBUG_APK RELEASE_APK OUT_DIR   (on an emulator only; numbers from it say which is faster, not how fast his phone is)
set -u
HERE=$(dirname "$0"); PKG=com.anjy.atlas; OUT=$3; mkdir -p "$OUT"; ADB_BIN=$(type -P adb); adb() { timeout 240 "$ADB_BIN" "$@" < /dev/null; }
bash "$HERE/only-emulator.sh" || exit 2
adb root > /dev/null; sleep 3; adb wait-for-device
for k in window_animation_scale transition_animation_scale animator_duration_scale; do adb shell settings put global $k 0; done
read -r W H < <(adb shell wm size | tail -1 | tr -d '\r' | sed 's/.*: //; s/x/ /'); HZ=$(adb shell getconf CLK_TCK | tr -d '\r')
put() { local o; o=$(adb shell stat -c %u /data/data/$PKG | tr -d '\r'); adb push "$1" /data/local/tmp/p > /dev/null; adb shell "cp /data/local/tmp/p /data/data/$PKG/$2 && chown $o:$o /data/data/$PKG/$2 && chmod 600 /data/data/$PKG/$2 && restorecon -R /data/data/$PKG"; }
ticks() { adb shell "cat /proc/$(adb shell pidof $PKG | tr -d '\r')/stat" | tr -d '\r' | sed 's/.*) //' | awk '{print $12 + $13}'; }
measure() { # kind stage turn
  for _ in 1 2 3 4 5 6 7 8; do
    adb shell am force-stop $PKG; sleep 2; adb logcat -c
    MS=$(adb shell am start -W -n $PKG/.MainActivity | tr -d '\r' | sed -n 's/^TotalTime: //p'); sleep 5
    echo "$1 $2 start $MS"; echo "$1 $2 cpu $(( $(ticks) * 1000 / HZ ))"
    adb logcat -d -s AtlasCore:I AtlasSecrets:I | tr -d '\r' | sed "s/^/$1 $2 turn $3: /" >> "$OUT/log.txt"
  done
  adb shell am start -W -n $PKG/.MainActivity --es tab me > /dev/null; sleep 4; adb shell dumpsys gfxinfo $PKG reset > /dev/null
  A=$(ticks); for _ in 1 2 3 4 5 6; do adb shell input swipe $((W/2)) $((H*7/10)) $((W/2)) $((H*3/10)) 300; done; for _ in 1 2 3 4 5 6; do adb shell input swipe $((W/2)) $((H*3/10)) $((W/2)) $((H*7/10)) 300; done; sleep 1
  echo "$1 $2 scrollcpu $(( ($(ticks) - A) * 1000 / HZ ))"
  adb shell dumpsys gfxinfo $PKG | tr -d '\r' > "$OUT/gfx-$1-$2-$3.txt"; for p in 50 90 99; do echo "$1 $2 frame$p $(sed -n "s/^${p}th percentile: \([0-9]*\)ms/\1/p" "$OUT/gfx-$1-$2-$3.txt" | head -1)"; done
}
T=0; for kind in debug release release debug debug release; do
  T=$((T + 1)); APK=$1; [ $kind = release ] && APK=$2
  adb uninstall $PKG > /dev/null 2>&1; adb install -g "$APK" > /dev/null 2>&1 || { echo "FAIL: $kind doesn't install"; exit 1; }
  bash "$HERE/offline-emulator.sh" $PKG > /dev/null || { echo "FAIL: no cut-off"; exit 1; }
  adb shell am start -W -n $PKG/.MainActivity > /dev/null; sleep 10; adb shell am force-stop $PKG
  python3 tools/seed_state.py "$(( $(adb shell date +%s | tr -d '\r') * 1000 ))" dark "$OUT/state.json" && put "$OUT/state.json" files/atlas-state.json
  printf '<?xml version="1.0" encoding="utf-8" standalone="yes" ?>\n<map><boolean name="reduceMotion" value="true" /></map>\n' > "$OUT/ui.xml"; put "$OUT/ui.xml" shared_prefs/atlas_ui.xml
  measure $kind installed $T
  adb shell cmd package compile -m speed-profile -f $PKG > "$OUT/compile-$kind-$T.txt" 2>&1; adb shell dumpsys package dexopt | tr -d '\r' | grep -A6 "\[$PKG\]" | sed "s/^/$kind turn $T: /" >> "$OUT/dexopt.txt"
  measure $kind compiled $T
done > "$OUT/numbers.txt"
python3 - "$OUT/numbers.txt" <<'PY' | tee "$OUT/speed.md"
import collections, statistics as st, sys
d = collections.defaultdict(list)
for l in open(sys.argv[1]):
    p = l.split()
    if len(p) == 4 and p[3].lstrip("-").isdigit(): d[p[0], p[1], p[2]].append(int(p[3]))
    elif l.startswith("FAIL") or len(p) != 4: print("note:", l.strip())
names = {"start": "cold start, until the first frame (ms)", "cpu": "processor time in the first 5 s (ms)", "scrollcpu": "processor time of 12 swipes through Me (ms)", "frame50": "half the frames are faster than (ms)", "frame90": "9 of 10 frames are faster than (ms)", "frame99": "99 of 100 frames are faster than (ms)"}
print("| middle value (lowest to highest, count) | debug | release | release, once Android has compiled it | debug, after the same step |\n|---|---|---|---|---|")
def c(k): v = d.get(k); return f"{st.median(v):g} ({min(v)} to {max(v)}, {len(v)})" if v else "-"
for m, n in names.items(): print(f"| {n} | {c(('debug','installed',m))} | {c(('release','installed',m))} | {c(('release','compiled',m))} | {c(('debug','compiled',m))} |")
sys.exit(0 if len(d[("release", "compiled", "start")]) >= 20 and len(d[("debug", "installed", "start")]) >= 20 else 1)
PY
exit "${PIPESTATUS[0]}"
