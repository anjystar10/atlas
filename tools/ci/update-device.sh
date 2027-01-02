#!/usr/bin/env bash
# LIVE-R6 on an emulator whose adb can be root: the published Atlas (a debug build) is filled with made-up data, the new one goes over it
# as an update would, and everything must still be there and open (KeptOnDevice.kt), with no way in for a computer any more.
# Atlas is cut off from the network the whole time (offline-emulator.sh): it holds a made-up link code.
# Usage: update-device.sh PUBLISHED_APK NEW_APK TEST_APK OUT_DIR
set -u
OLD=$1; NEW=$2; TEST=$3; OUT=$4; PKG=com.anjy.atlas; D=/data/user/0/$PKG; HERE=$(dirname "$0"); mkdir -p "$OUT"
ADB_BIN=$(type -P adb); adb() { timeout 240 "$ADB_BIN" "$@" < /dev/null; }
BAD=0; say() { echo "== $*" | tee -a "$OUT/update.txt"; }; bad() { BAD=1; say "FAIL: $*"; }; ok() { say "ok: $*"; }
bash "$HERE/only-emulator.sh" || exit 2
say "Android $(adb shell getprop ro.build.version.release | tr -d '\r'), $(adb shell getprop ro.build.type | tr -d '\r') image"
MARK=$(python3 -c 'import secrets; print(secrets.token_hex(12))')
CODE=$(python3 -c 'import secrets; A="ABCDEFGHJKMNPQRSTVWXYZ23456789"; print("ATLS-" + "-".join("".join(secrets.choice(A) for _ in range(4)) for _ in range(5)))')
as_computer() { adb shell su shell "$@" 2>&1 | tr -d '\r'; }   # as the computer's own user, not as root
flags() { adb shell dumpsys package $PKG | tr -d '\r' | grep -m1 -E '^ +(pkgFlags|flags)=\['; }
field() { adb shell dumpsys package $PKG | tr -d '\r' | grep -m1 -oE "$1=[^ ]+" | cut -d= -f2; }
allowed() { adb shell dumpsys package $PKG | tr -d '\r' | grep -E '^ +android.permission.*granted=true' | sed 's/^ *//; s/:.*//' | sort -u; adb shell appops get $PKG SYSTEM_ALERT_WINDOW | tr -d '\r' | head -1; adb shell settings get secure enabled_accessibility_services | tr -d '\r'; adb shell dumpsys deviceidle whitelist | tr -d '\r' | grep $PKG; }
files() { adb shell "cd $D && find files shared_prefs databases no_backup app_webview -type f 2>/dev/null | sort | xargs -d '\n' sha256sum" | tr -d '\r'; }
step() { # step name → its report; the app is stopped first, as Android does for a test
  adb shell am force-stop $PKG; adb shell am instrument -w -e step "$1" -e mark "$MARK" -e code "$CODE" com.anjy.atlas.test/com.anjy.atlas.KeptOnDevice | tr -d '\r' > "$OUT/$2.txt"
  grep -vE '^KEYS ' "$OUT/$2.txt" | sed "s/$MARK/[mark]/g; s/$CODE/[code]/g" | tee -a "$OUT/update.txt"; grep -q '^KEPT ON DEVICE OK' "$OUT/$2.txt"
}

# ---------------------------------------------------------------- the published Atlas, filled
adb install -g "$OLD" > "$OUT/install-old.txt" 2>&1 || { cat "$OUT/install-old.txt"; bad "the published Atlas doesn't install"; exit 1; }
bash "$HERE/offline-emulator.sh" $PKG | tee -a "$OUT/update.txt"; [ "${PIPESTATUS[0]}" = 0 ] || { bad "Atlas couldn't be cut off from the network: nothing was filled in"; exit 1; }
adb install "$TEST" > "$OUT/install-test.txt" 2>&1 || { cat "$OUT/install-test.txt"; bad "the test APK doesn't install"; exit 1; }
say "before: Atlas $(field versionName) ($(field versionCode)) $(flags)"
adb shell appops set $PKG SYSTEM_ALERT_WINDOW allow; adb shell dumpsys deviceidle whitelist +$PKG > /dev/null
adb shell am start -W -n $PKG/.MainActivity > /dev/null; sleep 12
# the fault itself, on the published one: a computer on the cable reads his data
W=$(as_computer run-as $PKG ls files); grep -q atlas-state.json <<< "$W" && ok "before: run-as opens the published Atlas's folder ($(wc -l <<< "$W") entries): this is LIVE-R6" || bad "before: run-as should open a debug build: $W"
step fill 1-filled || { bad "the published Atlas couldn't be filled"; adb logcat -d | grep -E "AndroidRuntime|Kept|Instrumentation" | tail -40; exit 1; }
adb shell am force-stop $PKG; sleep 2
files > "$OUT/files-before.txt"
# phone control, last: Android switches it off for an app that is stopped by force
adb shell settings put secure enabled_accessibility_services $PKG/$PKG.AtlasAccess; adb shell settings put secure accessibility_enabled 1; sleep 3
allowed > "$OUT/allowed-before.txt"; USER_ID=$(field '(userId|appId)'); SINCE=$(field firstInstallTime)

# ---------------------------------------------------------------- the update
adb logcat -c
adb install -r "$NEW" 2>&1 | tee "$OUT/install-new.txt" | tail -2; grep -q Success "$OUT/install-new.txt" || { bad "the new Atlas doesn't install over the published one"; exit 1; }
say "after: Atlas $(field versionName) ($(field versionCode)) $(flags)"
sleep 15   # Android tells Atlas that it was replaced, and it sets its alarms again: nobody has opened it yet
adb shell dumpsys alarm | tr -d '\r' | grep -qE "Alarm\{.* $PKG\}" && ok "his reminders' alarm is set again, before he opens Atlas" || bad "no alarm after the update"
files > "$OUT/files-after.txt"
allowed > "$OUT/allowed-after.txt"; diff "$OUT/allowed-before.txt" "$OUT/allowed-after.txt" > "$OUT/allowed-diff.txt" && ok "every permission he gave is still given ($(wc -l < "$OUT/allowed-after.txt") lines compared)" || { bad "permissions differ"; cat "$OUT/allowed-diff.txt"; }
python3 - "$OUT/files-before.txt" "$OUT/files-after.txt" <<'PY' | tee -a "$OUT/update.txt"
import sys
def read(p): return {l[66:].rstrip("\n"): l[:64] for l in open(p, encoding="utf-8") if len(l) > 66}
a, b = read(sys.argv[1]), read(sys.argv[2])
gone = [f for f in a if f not in b]; changed = [f for f in a if f in b and a[f] != b[f]]
sealed = [f for f in a if f.endswith(".enc") or f in ("files/email.json", "shared_prefs/atlas_secrets.xml")]
print(f"== files: {len(a)} before, {len(b)} after, {len(a) - len(gone) - len(changed)} the same to the last byte; changed: {changed}; gone: {gone}")
print(f"== sealed files: {sealed}; changed: {[f for f in sealed if f in changed]}")
# (Chromium keeps journals and caches of its own beside the cookies, and may tidy them)
lost = [f for f in gone if not f.startswith("app_webview/")]
if lost or len(sealed) < 5 or any(f in changed for f in sealed): print("== FAIL: files"); sys.exit(1)
PY
[ "${PIPESTATUS[0]}" = 0 ] || BAD=1
step look 2-after-update && ok "everything is there and opens in the new Atlas" || bad "something is missing or doesn't open in the new Atlas"
[ "$(grep '^KEYS ' "$OUT/1-filled.txt")" = "$(grep '^KEYS ' "$OUT/2-after-update.txt")" ] && ok "the phone's key store holds the same keys" || bad "the keys differ"
[ "$USER_ID" = "$(field '(userId|appId)')" ] && [ "$SINCE" = "$(field firstInstallTime)" ] && ok "Android sees the same app, updated" || bad "Android sees another app"

# ---------------------------------------------------------------- no way in any more
flags | grep -q DEBUGGABLE && bad "Android still marks it debuggable" || ok "Android no longer marks it debuggable"
W=$(as_computer run-as $PKG ls files); grep -q "not debuggable" <<< "$W" && ok "after: run-as is refused: $W" || bad "after: run-as isn't refused: $W"

# ---------------------------------------------------------------- it opens as usual
adb logcat -b crash -c
for tab in atlas log me; do adb shell am force-stop $PKG; adb shell am start -W -n $PKG/.MainActivity --es tab $tab | grep -E "Status|TotalTime" | tr -d '\r' | paste -sd' ' | sed "s/^/   $tab: /" | tee -a "$OUT/update.txt"; sleep 8; adb exec-out screencap -p > "$OUT/after-$tab.png"; adb shell pidof $PKG > /dev/null || bad "Atlas isn't running on $tab"; done
# (the wake word's engine is ARM code this emulator can't always translate: tools/smoke.sh)
adb logcat -d -b crash | grep -E "Process: $PKG|Fatal signal.*anjy" | grep -v "atlas-hotword" > "$OUT/crashes.txt"; [ -s "$OUT/crashes.txt" ] && { bad "it crashed"; cat "$OUT/crashes.txt"; } || ok "no crash"
step look 3-after-use && ok "and after it was opened three times, everything still opens" || bad "something was lost when it was opened"
adb logcat -d > "$OUT/logcat.txt"; grep -qF -e "$MARK" -e "$CODE" "$OUT/logcat.txt" && bad "a made-up secret is in the log" || ok "no made-up secret in the log"
[ $BAD = 0 ] && say "UPDATE ON DEVICE: PASS" || say "UPDATE ON DEVICE: FAIL"
exit $BAD
