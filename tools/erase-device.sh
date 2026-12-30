#!/usr/bin/env bash
# Erase Atlas on an emulator, with made-up data only (app/src/androidTest/.../EraseOnDevice.kt): pressed through with real
# touches and Android's own PIN screen, cancelled once and then for real, and cut off after every step. What is left is
# looked at from outside, as root (and once more after each merge with other branches), and Atlas has to be in front again, new, with its models and voices. Never run it against a phone: it refuses anything but an emulator.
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
  run -e step look -e pictures "${2:-1}" | tee -a $OUT/log.txt | grep -q "ERASE STEP OK" && echo "ok   $1: no key, alarm, job or link is left, and the models and the voice still work; the pictures he saved: ${2:-1}" || { echo "FAIL $1: a key, alarm, job, link or picture is wrong"; bad=1; }
}
press() { # theme: through the page inside a test, with Cancel in the countdown
  adb logcat -c; run -e step press -e theme "$1" > "$OUT/press-$1.txt" & local job=$!
  for i in $(seq 90); do adb logcat -d -s EraseOnDevice | grep -q "ASKED FOR THE PIN" && break; kill -0 $job 2>/dev/null || break; sleep 1; done
  sleep 3; pin
  for i in $(seq 30); do adb logcat -d -s EraseOnDevice | grep -q "COUNTING" && break; kill -0 $job 2>/dev/null || break; sleep 1; done
  adb pull "/sdcard/Android/data/$PKG/files/" "$OUT/shots-$1" > /dev/null 2>&1; wait $job; tee -a $OUT/log.txt < "$OUT/press-$1.txt"
  adb logcat -d -s EraseOnDevice | grep -o "AT .*" | tr -d '\r' > "$OUT/at-$1.txt"
  grep -q "ERASE STEP OK" "$OUT/press-$1.txt" && echo "ok   $1: a waiting bot stops it, the copy is good, Cancel in the countdown: nothing went" || { echo "FAIL $1: pressed with Cancel"; tail -3 "$OUT/press-$1.txt"; bad=1; }
}
pin() { adb shell input text 1234; adb shell input keyevent 66; }
top() { adb shell dumpsys activity activities | grep -m1 topResumedActivity | tr -d '\r'; }
tap() { local x y; read -r _ _ x y < <(grep "AT $2 " "$OUT/at-$1.txt" | tail -1); [ -n "${y:-}" ] || { echo "FAIL no place for $2"; bad=1; return; }; adb emu event mouse "$x" "$y" 0 1 > /dev/null; sleep 0.15; adb emu event mouse "$x" "$y" 0 0 > /dev/null; }   # the emulator's own touch screen: a made tap says no yes (R32)
down() { for i in $(seq "$1"); do adb shell input swipe 160 520 160 120 120; done; sleep 2; }
through() { # theme, tick (1: also his saved pictures): the same from outside, as his finger, and for real
  adb shell am force-stop $PKG; adb shell am start -W -n $PKG/.MainActivity --es tab me > /dev/null; sleep 5; down 45; tap "$1" me; sleep 11; down 8
  [ "$2" = 1 ] && { tap "$1" tick; sleep 1; }; adb shell dumpsys window | grep -m1 mCurrentFocus >> $OUT/log.txt
  tap "$1" continue; sleep 2; adb shell input text ERASE%sATLAS; sleep 1; adb shell dumpsys input_method | grep -q "mInputShown=true" && adb shell input keyevent 111; sleep 1; tap "$1" red; sleep 4; pin
  sleep 4; adb shell "ls $D/files/chat.json" > /dev/null 2>&1 && echo "ok   $1: nothing goes before the ten seconds are over" || { echo "FAIL $1: gone too early"; bad=1; }
  for i in $(seq 25); do [ -z "$(adb shell "ls $D/files/chat.json 2>/dev/null; ls $D/.erasing 2>/dev/null")" ] && break; sleep 1; done; sleep 5
  top | tee -a $OUT/log.txt | grep -q "$PKG/.MainActivity" && echo "ok   $1: Atlas opened again by itself" || { echo "FAIL $1: not in front: $(top)"; bad=1; }
  adb exec-out screencap -p > "$OUT/$1-6-new-again.png"
}
sleep 2; pin; adb shell cmd connectivity airplane-mode enable; adb shell svc wifi disable; adb shell svc data disable; sleep 6   # no network: a made-up link code never reaches the real sync cloud
adb shell wm size | tee -a $OUT/log.txt
for theme in dark light; do
  t=$([ $theme = light ] && echo 1 || echo 0); fill; press $theme; through $theme $t; clean "erased for real ($theme)" $((1 - t))
done
for at in UNLINK KEYS DATA REST OUTSIDE SYSTEM; do
  fill; run -e step cut -e at $at >> $OUT/log.txt; adb logcat -d -s EraseOnDevice | grep -q "CUT $at" || { echo "FAIL it was not cut after $at"; bad=1; }
  adb shell "ls -a $D" | grep -q .erasing && echo "ok   cut off after $at: the marker waits" || echo "note the marker was already used after $at"
  adb shell am start -n $PKG/.MainActivity > /dev/null; clean "cut off after $at"
done
adb logcat -d | grep -E "AtlasErase|FATAL EXCEPTION|AndroidRuntime" | tail -60 > $OUT/logcat.txt; grep -A6 "FATAL" $OUT/logcat.txt && bad=1
[ $bad = 0 ] && echo "ERASE ON DEVICE OK" || echo "ERASE ON DEVICE FAILED"
exit $bad
