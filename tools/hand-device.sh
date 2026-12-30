#!/usr/bin/env bash
# Only his own finger says yes (R32), on an emulator: HandOnDevice.kt, once with another app that merely has accessibility
# access and once with one that says it is an assistive tool. Touches come from the emulator's own touch screen, as a finger's
# do. Never run it against a phone: it refuses anything but an emulator.
set -u
[[ "$(adb shell getprop ro.kernel.qemu; adb shell getprop ro.boot.qemu)" == *1* ]] || { echo "not an emulator"; exit 2; }
P=com.anjy.atlas; bad=0
adb install -r -g app/build/outputs/apk/debug/app-debug.apk > /dev/null && adb install -r -g app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk > /dev/null || exit 2
adb shell locksettings set-pin 1234; adb shell svc power stayon true; adb shell cmd connectivity airplane-mode enable   # no network
adb shell input text 1234; adb shell input keyevent 66; sleep 2
adb shell cmd notification allow_listener $P.test/$P.outside.Ears
for tool in 0 1; do
  adb shell settings put secure enabled_accessibility_services $P.test/$P.outside.$([ $tool = 1 ] && echo Tool || echo Hands); adb shell settings put secure accessibility_enabled 1; sleep 4
  adb logcat -c; adb shell am instrument -w -e tool $tool $P.test/$P.HandOnDevice > hand-$tool.txt & job=$!
  touched=0; pinned=0
  while kill -0 $job 2> /dev/null; do
    if [ $touched = 0 ] && at=$(adb logcat -d -s HandOnDevice | tr -d '\r' | grep -o 'TOUCH [0-9]* [0-9]*'); then
      read -r _ x y <<< "$at"; adb emu event mouse "$x" "$y" 0 1 > /dev/null; sleep 0.15; adb emu event mouse "$x" "$y" 0 0 > /dev/null; touched=1; fi
    if [ $pinned = 0 ] && adb logcat -d -s HandOnDevice | grep -q ': PIN'; then sleep 1; adb shell input text 1234; adb shell input keyevent 66; pinned=1; fi
    sleep 1
  done
  tr -d '\r' < hand-$tool.txt | grep -E "^(ok|FAIL|HAND|INSTRUMENTATION_|Process)"; grep -q "HAND ON DEVICE OK" hand-$tool.txt || bad=1
done
[ $bad = 0 ] || adb logcat -d | grep -E "FATAL|AndroidRuntime" | head -20
exit $bad
