#!/usr/bin/env bash
# Does Atlas's drawing take the emulator down? Opens and kills Atlas again and again and watches the emulator itself.
A=$(type -P adb); adb() { timeout 40 "$A" "$@"; }; P=com.anjy.atlas; APK=$1; N=${2:-40}
Q() { pgrep -f qemu-system | head -1; }
mem() { local q; q=$(Q); echo "$1 qemu=$(awk '/VmRSS/{print int($2/1024)}' /proc/$q/status 2>/dev/null)MB threads=$(ls /proc/$q/task 2>/dev/null | wc -l) free=$(free -m | awk '/Mem:/{print $7}')MB"; }
adb install -r -g "$APK" | tail -1; adb logcat -c; mem start; T0=$(date +%s)
end() { mem "$1"; adb logcat -d 2>/dev/null | grep -E "FATAL|AtlasMind|MindView|EGL_|GLES|lowmemory" | tail -15; echo "== kernel"; sudo dmesg | grep -iE "out of memory|killed process|segfault|trap|qemu" | tail -8; echo "== dumps"; find /tmp ~/.android -name "*.dmp" -mmin -20 2>/dev/null | head; echo "== vkcube/host"; tail -5 /tmp/emu.log 2>/dev/null; }
for i in $(seq 1 $N); do
  adb shell am force-stop $P >/dev/null; adb shell am start -W -n $P/.MainActivity --es tab $([ $((i%2)) = 0 ] && echo home || echo atlas) >/dev/null 2>&1; sleep 5
  if ! Q >/dev/null || [ -z "$(Q)" ]; then echo "RESULT: EMULATOR DIED at launch $i after $(( $(date +%s)-T0 ))s"; end dead; exit 1; fi
  [ $((i%5)) = 0 ] && mem "launch $i"
done
echo "RESULT: ALIVE after $N launches, $(( $(date +%s)-T0 ))s"; end alive
