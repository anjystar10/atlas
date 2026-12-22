#!/usr/bin/env bash
# Measures the native app on Linux the way BASELINE.md measured the Electron app: RAM (PSS and RSS from
# /proc/<pid>/smaps_rollup) and CPU (utime+stime from /proc/<pid>/stat, over a window) with the window shown, then
# again after it hides to the tray (--hide-after), plus the first frame (ATLAS_MEASURE, written by the app itself).
#
# With COVER=1 the window isn't hidden: another window is put over all of it instead (xlogo), and the "hidden"
# numbers are the covered ones.
#
# usage: measure-linux.sh <atlas binary> <out dir> [extra app args...]
# needs: a running X server in $DISPLAY (Xvfb in CI), bc
set -euo pipefail
bin=$1; out=$2; shift 2
mkdir -p "$out"
SHOWN_SETTLE=${SHOWN_SETTLE:-8}    # seconds after start before measuring the shown window
WINDOW=${WINDOW:-10}               # seconds of CPU sampling
HIDE_AT=$((SHOWN_SETTLE + WINDOW + 2))
hz=$(getconf CLK_TCK)

ticks() { awk '{print $14 + $15}' "/proc/$1/stat"; }
mem() { awk '/^Pss:/{p=$2} /^Rss:/{r=$2} END{printf "%.1f %.1f\n", p/1024, r/1024}' "/proc/$1/smaps_rollup"; }
cpu_over() { # pid seconds -> percent of one core
  local a b; a=$(ticks "$1"); sleep "$2"; b=$(ticks "$1")
  echo "scale=2; ($b - $a) * 100 / ($hz * $2)" | bc
}

hide=(--hide-after "$HIDE_AT"); [ -n "${COVER:-}" ] && hide=()
rm -f "$out/first-frame.jsonl"
launch_ns=$(date +%s%N)
ATLAS_MEASURE="$out/first-frame.jsonl" ATLAS_LAUNCH_NS=$launch_ns "$bin" --ephemeral "${hide[@]}" "$@" &
pid=$!
trap 'kill $pid ${cover_pid:-} 2>/dev/null || true' EXIT
sleep "$SHOWN_SETTLE"
read -r pss_shown rss_shown < <(mem $pid)
cpu_shown=$(cpu_over $pid "$WINDOW")
if [ -n "${COVER:-}" ]; then xlogo -geometry 1920x1080+0+0 & cover_pid=$!; fi
sleep $((HIDE_AT - SHOWN_SETTLE - WINDOW + 3))
read -r pss_hidden rss_hidden < <(mem $pid)
cpu_hidden=$(cpu_over $pid "$WINDOW")
threads=$(ls /proc/$pid/task | wc -l)
kill $pid 2>/dev/null || true
wait $pid 2>/dev/null || true

first=$(head -1 "$out/first-frame.jsonl" 2>/dev/null || echo '{}')
cat > "$out/measure.json" <<JSON
{"os":"linux","args":"$*","pss_shown_mb":$pss_shown,"rss_shown_mb":$rss_shown,"cpu_shown_pct":$cpu_shown,
 "pss_hidden_mb":$pss_hidden,"rss_hidden_mb":$rss_hidden,"cpu_hidden_pct":$cpu_hidden,"threads":$threads,"first_frame":$first}
JSON
cat "$out/measure.json"
