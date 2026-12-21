#!/usr/bin/env bash
# Rewrite phase 2 on a real Android (emulator): the app with a state from before the store, through its own Kotlin glue.
#   1. an existing atlas-state.json (the deep rig's odd data) is imported, and every record is still there
#   2. a second start finds the store current
#   3. the file edited behind the store's back (as the previous Atlas would after a rollback) is imported again
#   4. no fallback to the Kotlin path, no crash
# Usage: store_on_device.sh APK OUTDIR (needs a rootable emulator: google_apis). Never links a sync code: the app would
# talk to the live cloud.
set -u
APK=$1; OUT=$2; PKG=com.anjy.atlas; mkdir -p "$OUT"
fail() { echo "::error::$1"; adb logcat -d -s AtlasCore:I AtlasStore:V AndroidRuntime:E | tail -40; exit 1; }
adb root > /dev/null; sleep 3; adb wait-for-device
adb install -r -g "$APK" > /dev/null || fail "install"
F=/data/data/$PKG/files
owner() { adb shell stat -c %u /data/data/$PKG | tr -d '\r'; }
put() { # local file -> the app's atlas-state.json
  adb push "$1" /data/local/tmp/s.json > /dev/null
  adb shell "mkdir -p $F && cp /data/local/tmp/s.json $F/atlas-state.json && chown $(owner):$(owner) $F $F/atlas-state.json && restorecon -R /data/data/$PKG"
}
start() { # start, wait for the store, print what attaching did
  adb logcat -c; adb shell am start -W -n $PKG/.MainActivity > /dev/null
  for _ in $(seq 30); do adb logcat -d -s AtlasCore:I | grep -q "store attached\|store.*failed\|couldn't attach" && break; sleep 1; done
  sleep 5                                             # past the mirror's two seconds
  adb logcat -d -s AtlasCore:I | tee -a "$OUT/core.log" | grep -o "store attached: .*" | tail -1
}
stop() { adb shell input keyevent HOME; sleep 2; adb shell am force-stop $PKG; }
check() { adb logcat -d -s AtlasCore:I | grep -i "failed, the Kotlin path\|couldn't" && fail "$1: the Kotlin path answered"
          adb logcat -d -b crash | grep -q "$PKG" && fail "$1: a crash"; return 0; }

python3 tools/deep/seed.py "$(( $(adb shell date +%s | tr -d '\r') * 1000 ))" "$OUT/seed"
put "$OUT/seed/atlas-state.json"
A=$(start); echo "first start:  $A"; [[ "$A" == *" imported,"* ]] || fail "first start: '$A'"; check "first start"; stop
adb pull $F/atlas-state.json "$OUT/after1.json" > /dev/null
python3 - "$OUT/seed/atlas-state.json" "$OUT/after1.json" <<'PY' || fail "records lost or changed by the import"
import json, sys
a, b = (json.load(open(p, encoding="utf-8")) for p in sys.argv[1:3])
for f, texts in (("tasks", ("title", "notes")), ("memories", ("text", "createdAt")), ("log", ("title", "detail", "at"))):
    # Store.kt drops blank titles / memories and trims them, today and before; Atlas may add records of its own
    want = [x for x in a[f] if (x.get("title") if f == "tasks" else x.get("text") if f == "memories" else "x").strip()]
    got = {x["id"]: x for x in b[f]}
    for x in want:
        y = got.get(x["id"])
        assert y is not None, (f, "missing", x["id"])
        for t in texts: assert str(x[t]).strip() == str(y[t]).strip(), (f, x["id"], t)
    order = [x["id"] for x in b[f] if x["id"] in {w["id"] for w in want}]
    assert order == [w["id"] for w in (sorted(want, key=lambda w: w["at"]) if order != [w["id"] for w in want] and f == "log" else want)], (f, "order")
    print(f"{f}: {len(want)} kept, in order ({len(b[f])} now)")
PY
A=$(start); echo "second start: $A"; [[ "$A" == *" current,"* ]] || fail "second start: '$A'"; check "second start"; stop
adb pull $F/atlas-state.json "$OUT/before3.json" > /dev/null
python3 - "$OUT/before3.json" "$OUT/rolled.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1], encoding="utf-8"))
d["memories"].append({"id": "made-in-012", "text": "Made in the previous Atlas after a rollback", "createdAt": 1})
json.dump(d, open(sys.argv[2], "w", encoding="utf-8"), ensure_ascii=False)
PY
put "$OUT/rolled.json"
A=$(start); echo "after a rollback's edit: $A"; [[ "$A" == *" reimported,"* ]] || fail "third start: '$A'"; check "third start"; stop
adb pull $F/atlas-state.json "$OUT/after3.json" > /dev/null
grep -q "made-in-012" "$OUT/after3.json" || fail "the edit made after the rollback is gone"
adb shell ls -la $F | tee "$OUT/files.txt"
echo "STORE ON DEVICE OK"
