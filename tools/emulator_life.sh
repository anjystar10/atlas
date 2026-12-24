#!/usr/bin/env bash
# Runs the smoke test up to the offline chat, while a watcher catches the emulator freezing and writes down its threads.
A=$(type -P adb); APK=$1; "$A" root >/dev/null; sleep 3; "$A" wait-for-device; "$A" shell setprop debug.atlas.off "${OFF:-none}"; echo "off: $("$A" shell getprop debug.atlas.off)"; mkdir -p diag; cp "$APK" apk/Atlas-latest.apk
sudo sysctl -q kernel.yama.ptrace_scope=0
Q=$(pgrep -f qemu-system | head -1); sudo prlimit --core=unlimited --pid $Q; sudo sysctl -q kernel.core_pattern=/tmp/core.%p; echo "qemu $Q"
( while true; do "$A" logcat -v time 2>/dev/null >> diag/logcat.txt; sleep 1; done ) & LC=$!
( bad=0; while kill -0 $Q 2>/dev/null; do
    if timeout 9 "$A" shell echo ok 2>/dev/null | grep -q ok; then bad=0; else bad=$((bad+1)); echo "$(date +%T) no answer ($bad) $(awk '/VmRSS/{print int($2/1024)}' /proc/$Q/status 2>/dev/null)MB cpu=$(ps -o pcpu= -p $Q)"
      if [ $bad = 1 ] || [ $bad = 3 ]; then sudo timeout 60 gdb -p $Q -batch -ex "set pagination off" -ex "thread apply all bt 14" > diag/threads-$bad.txt 2>/dev/null; echo "$(date +%T) threads written $(wc -l < diag/threads-$bad.txt)"; fi; fi
    sleep 2; done; echo "$(date +%T) EMULATOR GONE" ) > diag/watch.txt 2>&1 & WA=$!
sed '/CRASH in offline chat/q' tools/smoke.sh > /tmp/part.sh; timeout 420 bash /tmp/part.sh 2>&1 | grep -E "^== |not found" | head -40
sleep 3; kill $LC $WA 2>/dev/null; echo "== WATCH"; cat diag/watch.txt
kill -0 $Q 2>/dev/null && echo "RESULT: ALIVE" || echo "RESULT: EMULATOR DIED"
echo "== KERNEL"; sudo dmesg | grep -iE "out of memory|killed process|segfault|traps:|general protection" | tail -5
C=$(ls /tmp/core.* 2>/dev/null | head -1); [ -n "$C" ] && { echo "== CORE"; sudo timeout 200 gdb -batch -ex "x/6i \$pc" -ex "x/12fw \$rsp" -x tools/core.py "$(ls $ANDROID_HOME/emulator/qemu/linux-x86_64/qemu-system-x86_64-headless)" $C 2>&1 | grep -vE "^.New|^warning|^$" | tail -30; }
for t in diag/threads-*.txt; do echo "== $t"; grep -E "^#" $t 2>/dev/null | grep -vE "poll|futex|cond_wait|epoll|nanosleep|clone|start_thread|\?\? \(\)|ioctl|select" | sed -E 's/0x[0-9a-f]+//g; s/^#[0-9]+ +//' | sort | uniq -c | sort -rn | head -25; done
echo "== LOG"; grep -E "com.anjy.atlas|AtlasMind|FATAL EXCEPTION" diag/logcat.txt | tail -25 | cut -c1-170
exit 0
