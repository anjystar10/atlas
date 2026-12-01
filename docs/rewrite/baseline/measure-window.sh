#!/usr/bin/env bash
# measure.sh <label> <settle-seconds> <cpu-window-seconds> -- <command...>
# Runs the command on an Xvfb display, then reports for the whole process tree: RSS, PSS (smaps_rollup), and CPU % of
# one core over the window. Linux proxy only.
set -u
label=$1; settle=$2; win=$3; shift 4
disp=:$((90 + RANDOM % 9))
Xvfb $disp -screen 0 1280x800x24 +extension GLX >/dev/null 2>&1 & xv=$!
sleep 1
log=${TMPDIR:-/tmp}/measure-$(echo "$label" | tr " /" "__").log; DISPLAY=$disp "$@" >"$log" 2>&1 & pid=$!
t0=$(date +%s.%N)
tree() { local p=$1; echo $p; for c in $(cat /proc/$p/task/*/children 2>/dev/null); do tree $c; done; }
ticks() { local s=0; for p in $(tree $pid); do [ -r /proc/$p/stat ] && s=$((s + $(awk '{print $14+$15}' /proc/$p/stat))); done; echo $s; }
mem() { local r=0 q=0 n=0; for p in $(tree $pid); do [ -r /proc/$p/smaps_rollup ] || continue; n=$((n+1)); r=$((r + $(awk '/^Rss:/{print $2}' /proc/$p/smaps_rollup))); q=$((q + $(awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup))); done; echo "$n $r $q"; }
sleep $settle
read n rss pss < <(mem); a=$(ticks); sleep $win; b=$(ticks)
hz=$(getconf CLK_TCK)
cpu=$(awk -v a=$a -v b=$b -v w=$win -v hz=$hz 'BEGIN{printf "%.1f", (b-a)/hz/w*100}')
alive=$(kill -0 $pid 2>/dev/null && echo yes || echo no)
printf "%-28s procs=%s rss=%.1fMB pss=%.1fMB cpu=%s%% alive=%s\n" "$label" $n $(echo "$rss/1024" | bc -l) $(echo "$pss/1024" | bc -l) $cpu $alive
kill $pid 2>/dev/null; sleep 0.5; pkill -P $pid 2>/dev/null; kill -9 $pid 2>/dev/null; kill $xv 2>/dev/null; wait 2>/dev/null
