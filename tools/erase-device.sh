#!/usr/bin/env bash
# Erase Atlas on an emulator, with made-up data only (app/src/androidTest/.../EraseOnDevice.kt): pressed through with real
# touches and Android's own PIN screen, cancelled once and then for real, and cut off after every step. What is left is
# looked at from outside, as root. Never run it against a phone: it refuses anything but an emulator.
set -u
ADB_BIN=$(type -P adb); adb() { timeout 180 "$ADB_BIN" "$@"; }
[[ "$(adb shell getprop ro.kernel.qemu; adb shell getprop ro.boot.qemu)" == *1* ]] || { echo "not an emulator"; exit 2; }
PKG=com.anjy.atlas; OUT=erase-out; mkdir -p $OUT; bad=0
adb root > /dev/null; sleep 3; adb wait-for-device
for s in window_animation_scale transition_animation_scale animator_duration_scale; do adb shell settings put global $s 0; done
adb install -r -g app/build/outputs/apk/debug/app-debug.apk && adb install -r app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk || exit 2
adb shell locksettings set-pin 1234; adb shell svc power stayon true
run() { adb shell am instrument -w "$@" $PKG.test/$PKG.EraseOnDevice 2>&1 | tr -d '\r'; }
fill() { run -e step fill | tee -a $OUT/log.txt | grep -q "ERASE STEP OK" || { echo "FAIL fill: nothing else can be judged"; tail -5 $OUT/log.txt; adb logcat -d | tail -300 > $OUT/logcat.txt; exit 1; }; }
D=/data/data/$PKG
# made-up words, the old files, or a key of Atlas's in the Keystore; everything Atlas makes again by itself is new and empty
clean() {
  sleep 9; local left; left=$(adb shell "grep -rl MADE-UP $D /data/user_de/0/$PKG /sdcard/Android/data/$PKG/files/MADE* 2>/dev/null; ls -d $D/.erasing $D/files/bot/job1 $D/files/models/atlas-model.part $D/app_webview/Cookies $D/files/vault.enc 2>/dev/null" | tr -d '\r')
  if [ -n "$left" ]; then echo "FAIL $1: left behind: $left"; bad=1; else echo "ok   $1: nothing is left"; fi
  [ -n "$(adb shell pidof $PKG)" ] && echo "ok   $1: Atlas runs" || { echo "FAIL $1: Atlas isn't running"; bad=1; }
  run -e step look | tee -a $OUT/log.txt | grep -q "ERASE STEP OK" && echo "ok   $1: no key, alarm or job is left" || { echo "FAIL $1: a key, alarm or job is left"; bad=1; }
}
press() { # theme cancel
  adb logcat -c; run -e step press -e theme "$1" -e cancel "$2" > "$OUT/press-$1-$2.txt" & local job=$!
  for i in $(seq 90); do adb logcat -d -s EraseOnDevice | grep -q "ASKED FOR THE PIN" && break; kill -0 $job 2>/dev/null || break; sleep 1; done
  sleep 3; adb exec-out screencap -p > "$OUT/$1-android-asks.png"; adb shell input text 1234; adb shell input keyevent 66
  sleep 1; adb shell dumpsys activity activities | grep -m3 -i "resumed" >> $OUT/log.txt
  for i in $(seq 30); do adb logcat -d -s EraseOnDevice | grep -q "COUNTING" && break; kill -0 $job 2>/dev/null || break; sleep 1; done
  adb pull "/sdcard/Android/data/$PKG/files/" "$OUT/shots-$1" > /dev/null 2>&1; wait $job; tee -a $OUT/log.txt < "$OUT/press-$1-$2.txt"
}
adb shell input keyevent 82; adb shell input text 1234; adb shell input keyevent 66
fill
press dark 1; grep -q "ERASE STEP OK" $OUT/press-dark-1.txt && echo "ok   Cancel in the countdown: nothing went" || { echo "FAIL Cancel"; bad=1; }
for theme in dark light; do
  fill; press $theme 0; grep -q "STEP FAILED" "$OUT/press-$theme-0.txt" && { echo "FAIL pressed through ($theme)"; bad=1; }
  adb exec-out screencap -p > "$OUT/$theme-after.png"; clean "pressed through ($theme)"; adb exec-out screencap -p > "$OUT/$theme-new-again.png"
done
for at in UNLINK KEYS DATA REST OUTSIDE SYSTEM; do
  fill; run -e step cut -e at $at >> $OUT/log.txt; adb logcat -d -s EraseOnDevice | grep -q "CUT $at" || { echo "FAIL it was not cut after $at"; bad=1; }
  adb shell "ls -a $D" | grep -q .erasing && echo "ok   cut off after $at: the marker waits" || echo "note the marker was already used after $at"
  adb shell am start -n $PKG/.MainActivity > /dev/null; clean "cut off after $at"
done
adb logcat -d | grep -E "AtlasErase|FATAL EXCEPTION|AndroidRuntime" | tail -60 > $OUT/logcat.txt; grep -A6 "FATAL" $OUT/logcat.txt && bad=1
[ $bad = 0 ] && echo "ERASE ON DEVICE OK" || echo "ERASE ON DEVICE FAILED"
exit $bad
