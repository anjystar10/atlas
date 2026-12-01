#!/usr/bin/env bash
# electron-baseline.sh <desktop-dir> <label> [app args...]
# Cold start of the Atlas Electron app on Xvfb with a fresh profile, then idle RAM (whole process tree: RSS and PSS)
# and idle CPU. Linux + Xvfb + software GL is a proxy for the Windows laptop, not the real thing.
set -u
dir=$1; label=$2; shift 2
S=$(cd "$(dirname "$0")" && pwd)
home=$(mktemp -d); probe=$home/probe.txt
disp=:$((60 + RANDOM % 20))
Xvfb $disp -screen 0 1920x1080x24 +extension GLX >/dev/null 2>&1 & xv=$!; sleep 1
t0=$(date +%s%3N)
( cd "$dir" && HOME=$home XDG_CONFIG_HOME=$home/.config DISPLAY=$disp PROBE_OUT=$probe NODE_OPTIONS="--require $S/startup-probe.cjs" \
  exec ./node_modules/electron/dist/electron . --no-sandbox "$@" ) >$home/out.log 2>&1 & pid=$!
for i in $(seq 1 300); do grep -q "did-finish-load" $probe 2>/dev/null && break; sleep 0.1; done
sleep 2
echo "== $label (t0=$t0)"; awk -v t0=$t0 '!seen[$1]++ {printf "  %-26s %6d ms\n", $1, $2-t0}' $probe 2>/dev/null
tree() { local p=$1; echo $p; for c in $(cat /proc/$p/task/*/children 2>/dev/null); do tree $c; done; }
ticks() { local s=0; for p in $(tree $pid); do [ -r /proc/$p/stat ] && s=$((s + $(awk '{print $14+$15}' /proc/$p/stat))); done; echo $s; }
mem() { local r=0 q=0 n=0; for p in $(tree $pid); do [ -r /proc/$p/smaps_rollup ] || continue; n=$((n+1)); r=$((r + $(awk '/^Rss:/{print $2}' /proc/$p/smaps_rollup))); q=$((q + $(awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup))); done; echo "$n $r $q"; }
sleep ${SETTLE:-30}
read n rss pss < <(mem); a=$(ticks); sleep ${WINDOW:-30}; b=$(ticks)
hz=$(getconf CLK_TCK)
printf "  idle after %ss: processes=%s RSS=%.0f MB PSS=%.0f MB CPU=%.2f%% of one core over %ss\n" ${SETTLE:-30} $n $(echo "$rss/1024" | bc -l) $(echo "$pss/1024" | bc -l) $(awk -v a=$a -v b=$b -v w=${WINDOW:-30} -v hz=$hz 'BEGIN{print (b-a)/hz/w*100}') ${WINDOW:-30}
declare -A t1; for p in $(tree $pid); do t1[$p]=$(awk '{print $14+$15}' /proc/$p/stat 2>/dev/null); done; sleep 10
for p in $(tree $pid); do [ -r /proc/$p/cmdline ] && printf "    PSS %6s kB  CPU %5.1f%%  %s\n" "$(awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup 2>/dev/null)" "$(awk -v a=${t1[$p]:-0} -v hz=$hz '{print ($14+$15-a)/hz/10*100}' /proc/$p/stat 2>/dev/null)" "$(tr '\0' ' ' < /proc/$p/cmdline | grep -oE -- '--type=[a-z-]+|electron \.|dist/electron \.' | head -1)"; done
pkill -TERM -P $pid 2>/dev/null; kill $pid 2>/dev/null; sleep 1; pkill -9 -f "$home" 2>/dev/null; kill $xv 2>/dev/null
rm -rf "$home"
