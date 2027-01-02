#!/usr/bin/env bash
# The secret canary (roadmap M1, Atlas 0.12.1): plants recognisable FAKE secrets exactly where Atlas 0.12.0 kept them in
# plain text, starts Atlas with the network off, and checks that:
#   1. no file under the app's data folders holds any planted value, or a recognisable piece of one;
#   2. the app still has them: Me → Brain shows the planted key (masked) and Your Devices shows the planted link code,
#      the empty pool and the already-folded pre-pool key are gone, the lone pre-pool key became a pool;
#   3. logcat (every buffer, every phase) holds none of them. Each hit is shown with its phase, process and tag, values
#      masked. The one exception is reported but not counted: a line from a process other than Atlas while the canary's
#      uiautomator reads the planted code off the screen, which is the test showing the code to the OS;
# and it measures the unlock: the first start (moving the plain values into Keystore envelopes) and later cold starts,
# from Secrets' own log line, plus how long the UI thread waited for it.
#
# Usage: tools/secret_canary.sh [OUT_DIR]   (adb connected to an emulator or phone with Atlas installed and started once)
# Reads the app's files with `run-as` when the APK is debuggable, else as root (`adb root`, as the smoke test does with
# the release APK on a google_apis emulator). Writes canary.txt (and the measurements) to OUT_DIR. Exit 1 if a check
# fails. The planted values are made fresh each run and never printed: results name files and counts only.
#
# The sync code is planted only when Atlas can't reach the network (airplane mode, or, where an emulator keeps a wired
# network up, a firewall rule on Atlas's own user id), and the network comes back only after
# Atlas is stopped and everything planted is deleted (cleanup), so Atlas can never reach the live sync database with
# it. Atlas's data is gone afterwards: the canary is the last thing a run does with the app.
# Called by tools/smoke.sh at the end of the emulator smoke test, and by .github/workflows/secrets-canary.yml (a debug
# build of any branch; publishes nothing).
set -u
PKG=com.anjy.atlas
OUT=${1:-canary-out}
mkdir -p "$OUT"
ADB_BIN=$(type -P adb)
adb() { timeout 120 "$ADB_BIN" "$@"; }
log() { echo "== canary: $*" | tee -a "$OUT/canary.txt"; }
FAIL=0
fail() { FAIL=1; log "FAIL: $*"; }
TMP=$(mktemp -d)

# ------------------------------------------------------------------ fresh fake values (never a real key or code)
eval "$(python3 - <<'PY'
import secrets
A = "ABCDEFGHJKMNPQRSTVWXYZ23456789"
core = secrets.token_hex(12)
print(f"CORE={core}")
print(f"KEY=TEST-CANARY-KEY-{core}")
print(f"KEY2=TEST-CANARY-KEY-single-{secrets.token_hex(8)}")
print(f"FOLDED=TEST-CANARY-KEY-folded-{secrets.token_hex(8)}")
print("CODE=ATLS-" + "-".join("".join(secrets.choice(A) for _ in range(4)) for _ in range(5)))
PY
)"
# what must never be found: each whole value, the key's random core, and the key's last 8 characters
PATTERNS=("$KEY" "$CORE" "${KEY: -8}" "$KEY2" "${KEY2: -8}" "$FOLDED" "$CODE" "${CODE:5:14}")

# ------------------------------------------------------------------ reading and writing the app's files
if adb shell run-as $PKG true >/dev/null 2>&1; then MODE=run-as; else adb root >/dev/null 2>&1; sleep 3; adb wait-for-device; MODE=root; fi
log "reading the app's files with $MODE"
DATA=/data/user/0/$PKG
app_sh() { # a shell command, as the app (run-as) or as root, in the app's data folder (passed base64-encoded: no quoting trouble)
  local b; b=$(printf '%s' "cd $DATA && $1" | base64 | tr -d '\n')
  if [ "$MODE" = run-as ]; then adb shell "run-as $PKG sh -c \"\$(echo $b | base64 -d)\""; else adb shell "sh -c \"\$(echo $b | base64 -d)\""; fi
}
put_app_file() { # local-file app-relative-path (the folder exists: Atlas has started once)
  if [ "$MODE" = run-as ]; then
    adb exec-in "run-as $PKG sh -c 'mkdir -p $DATA/${2%/*} && cat > $DATA/$2'" < "$1"
  else
    adb push "$1" /data/local/tmp/canary.tmp >/dev/null
    local o; o=$(adb shell stat -c %u $DATA | tr -d '\r')
    adb shell "mkdir -p $DATA/${2%/*} && chown $o:$o $DATA/${2%/*} && cp /data/local/tmp/canary.tmp $DATA/$2 && chown $o:$o $DATA/$2 && chmod 600 $DATA/$2 && restorecon -R $DATA/${2%/*} && rm /data/local/tmp/canary.tmp"
  fi
}

# ------------------------------------------------------------------ the way out, whatever happens (review R10)
# The network only comes back once Atlas is stopped (which also cancels its jobs and alarms) and everything planted is
# deleted, and only if no sync code is left: Atlas must never reach the live sync database with the planted code.
FIREWALL=""
cleanup() {
  adb shell am force-stop $PKG >/dev/null 2>&1
  app_sh "rm -f shared_prefs/atlas_secrets.xml shared_prefs/atlas_secrets.xml.bak shared_prefs/atlas_ui.xml shared_prefs/atlas_ui.xml.bak files/sync-state.json files/sync-gone.json" >/dev/null 2>&1
  if app_sh "grep -l sync_code shared_prefs/*.xml 2>/dev/null" | grep -q .; then
    echo "== canary: the planted state couldn't be removed, so the network stays off" | tee -a "$OUT/canary.txt"
  else
    [ -n "$FIREWALL" ] && adb shell "iptables -D OUTPUT -m owner --uid-owner $FIREWALL -j REJECT; ip6tables -D OUTPUT -m owner --uid-owner $FIREWALL -j REJECT" >/dev/null 2>&1
    adb shell cmd connectivity airplane-mode disable >/dev/null 2>&1
  fi
  rm -rf "$TMP"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

# ------------------------------------------------------------------ network off, so a planted code can't reach the cloud
adb shell cmd connectivity airplane-mode enable >/dev/null 2>&1
sleep 4
NET=$(adb shell dumpsys connectivity 2>/dev/null | tr -d '\r' | grep -m1 "Active default network" | sed 's/.*: *//')
AIR=$(adb shell settings get global airplane_mode_on | tr -d '\r')
if [ "$AIR" = 1 ] && { [ -z "$NET" ] || [ "$NET" = none ]; }; then PLANT_CODE=1; log "network off (airplane mode)"
else
  # some emulators keep a wired network in airplane mode: then Atlas alone is cut off, by a firewall rule on its user id
  # (as root), and the code is planted only once both rules are confirmed in place
  adb root >/dev/null 2>&1; sleep 3; adb wait-for-device
  APP_UID=$(adb shell "dumpsys package $PKG" | tr -d '\r' | grep -m1 -o 'userId=[0-9]*' | cut -d= -f2)
  if [ -n "$APP_UID" ] && adb shell "iptables -I OUTPUT 1 -m owner --uid-owner $APP_UID -j REJECT && ip6tables -I OUTPUT 1 -m owner --uid-owner $APP_UID -j REJECT" >/dev/null 2>&1 \
     && adb shell "iptables -C OUTPUT -m owner --uid-owner $APP_UID -j REJECT && ip6tables -C OUTPUT -m owner --uid-owner $APP_UID -j REJECT" >/dev/null 2>&1; then
    FIREWALL=$APP_UID; PLANT_CODE=1; log "a network stays up in airplane mode: Atlas alone is cut off by a firewall rule on its user id"
  else PLANT_CODE=0; log "the network is still up and Atlas couldn't be cut off: the sync code isn't planted, so the live database is never touched"; fi
fi

# ------------------------------------------------------------------ plant where 0.12.0 kept them: shared_prefs/atlas_ui.xml
python3 - "$TMP/atlas_ui.xml" "$KEY" "$KEY2" "$FOLDED" "$CODE" "$PLANT_CODE" <<'PY'
import json, sys
from xml.sax.saxutils import quoteattr, escape
out, key, key2, folded, code, plant_code = sys.argv[1:]
pool = json.dumps([{"key": key, "restUntil": 0, "bad": False, "fails": 0, "problem": ""}])
meta = json.dumps({"gemini": {"added": {key: 1}, "removed": {}, "seen": [key]}})
strings = {
    "provider": "gemini",
    "keys_gemini": pool,          # a key pool with the planted key
    "keys_groq": "[]",            # an empty pool, as 0.12.0 saved for every service it looked at
    "gemini_key": folded,         # a pre-pool key 0.12.0 had already folded into keys_gemini
    "key_openai": key2,           # a pre-pool key whose service never got a pool
    "keyshare_meta": meta,        # Share My AI Keys' bookkeeping (it names keys)
    "share_keys": "0",
}
if plant_code == "1": strings["sync_code"] = code
with open(out, "w", encoding="utf-8") as f:
    f.write('<?xml version="1.0" encoding="utf-8" standalone="yes" ?>\n<map>\n    <boolean name="reduceMotion" value="true" />\n')
    for k, v in strings.items(): f.write(f"    <string name={quoteattr(k)}>{escape(v)}</string>\n")
    f.write("</map>\n")
PY
adb shell am force-stop $PKG
app_sh "rm -f shared_prefs/atlas_secrets.xml shared_prefs/atlas_secrets.xml.bak shared_prefs/atlas_ui.xml.bak"
put_app_file "$TMP/atlas_ui.xml" shared_prefs/atlas_ui.xml
log "planted: a key pool, an empty pool, a folded and a lone pre-pool key, Share My AI Keys' bookkeeping$([ $PLANT_CODE = 1 ] && echo ', the sync code')"

# ------------------------------------------------------------------ start Atlas: the move and the first unlock
unlock_line() { # waits for Secrets' unlock line of this start (up to 40 s)
  for _ in $(seq 1 40); do
    local l; l=$(adb logcat -d -s AtlasSecrets:I | grep "unlocked:" | tail -1)
    [ -n "$l" ] && { echo "$l" | sed 's/^.*AtlasSecrets: //'; return 0; }
    sleep 1
  done
  return 1
}
waited_line() { adb logcat -d -s AtlasSecrets:I | grep "the UI thread waited" | tail -1 | sed 's/^.*AtlasSecrets: //'; }
adb logcat -c
adb shell am start -W -n $PKG/.MainActivity --es tab me > "$TMP/start.txt" 2>&1
FIRST=$(unlock_line) || fail "no unlock line from Secrets within 40 s"
log "first start (the move out of plain text): ${FIRST:-none}"
W=$(waited_line); [ -n "$W" ] && log "  $W"
grep -E "TotalTime|WaitTime" "$TMP/start.txt" | sed 's/^/  launch /' | tee -a "$OUT/canary.txt"
sleep 8   # the writer thread finishes, and Me folds the lone pre-pool key into a pool

# ------------------------------------------------------------------ 1. no planted value in any file
SCAN="$DATA /data/user_de/0/$PKG"
HITS=0
for p in "${PATTERNS[@]}"; do
  f=$(app_sh "grep -rlaF -e '$p' $SCAN 2>/dev/null" | tr -d '\r')
  e=$(adb shell "grep -rlaF -e '$p' /sdcard/Android/data/$PKG 2>/dev/null" | tr -d '\r')
  if [ -n "$f$e" ]; then HITS=$((HITS + 1)); echo "$f $e" | tr ' ' '\n' | grep . | sed 's/^/  found in: /' | tee -a "$OUT/canary.txt"; fi
done
[ "$HITS" = 0 ] && log "files: none of the planted values (or pieces of them) in any file of the app" || fail "planted values found in files ($HITS patterns)"
ENC=$(app_sh "grep -c 'enc1:' shared_prefs/atlas_secrets.xml" | tr -d '\r')
RAW=$(app_sh "grep -c 'raw1:' shared_prefs/atlas_secrets.xml" | tr -d '\r')
NAMES=$(app_sh "grep -o 'name=\"[^\"]*\"' shared_prefs/atlas_secrets.xml" | tr -d '\r' | sed 's/name=//; s/"//g' | sort | tr '\n' ' ')
log "atlas_secrets.xml: ${ENC:-0} envelopes, ${RAW:-0} kept in plain text; names: $NAMES"
[ "${RAW:-0}" = 0 ] || fail "the Keystore refused: values kept in plain text (raw1)"
[ "${ENC:-0}" -ge 3 ] || fail "fewer envelopes than planted secrets"
echo "$NAMES" | grep -qw keys_groq && fail "the empty pool was sealed instead of deleted"
echo "$NAMES" | grep -qw gemini_key && fail "the folded pre-pool key was kept"
echo "$NAMES" | grep -qw key_openai && fail "the lone pre-pool key wasn't folded into its pool"
echo "$NAMES" | grep -qw keys_openai || fail "the lone pre-pool key has no pool"
UI_LEFT=$(app_sh "grep -cE 'name=\"(keys_|key_|gemini_key|sync_code|keyshare_)' shared_prefs/atlas_ui.xml" | tr -d '\r')
[ "${UI_LEFT:-0}" = 0 ] && log "atlas_ui.xml: no secret names left" || fail "atlas_ui.xml still has ${UI_LEFT} secret entries"

# ------------------------------------------------------------------ logcat, kept phase by phase
# Each phase's logcat (every buffer) is saved before it's cleared, with the process list, so every line is checked and
# each hit can be put down to a process and a phase. grab PHASE
grab() { adb logcat -d -b all -v threadtime >> "$TMP/lc-$1.txt" 2>/dev/null; adb shell ps -A -o PID,NAME >> "$TMP/ps.txt" 2>/dev/null; adb logcat -c; }
grab 1-running

# ------------------------------------------------------------------ 2. the app still has them (seen on screen, never printed)
read W H < <(adb shell wm size | tail -1 | sed 's/.*: //; s/x/ /' | tr -d '\r')
seen_on_screen() { # python regex (from the environment, never printed) → 0 if some screen of Me shows it
  # swipes of 40% of the screen, slow enough not to fling (uiautomator skips a view that is half off the screen), until the page's end: two swipes that
  # change nothing. (It used to stop after 25, which ended one swipe above the link code when the page had grown.) 120 is only there so it can't go on for ever.
  local was="" now same=0
  for _ in $(seq 1 120); do
    adb shell uiautomator dump /sdcard/canary-ui.xml >/dev/null 2>&1; adb pull /sdcard/canary-ui.xml "$TMP/ui.xml" >/dev/null 2>&1
    adb shell rm -f /sdcard/canary-ui.xml
    WANT="$1" python3 -c 'import os,re,sys,html; x=html.unescape(open(sys.argv[1],encoding="utf-8").read()); sys.exit(0 if re.search(os.environ["WANT"], x) else 1)' "$TMP/ui.xml" && { rm -f "$TMP/ui.xml"; return 0; }
    now=$(python3 -c 'import hashlib,re,sys; x=open(sys.argv[1],encoding="utf-8").read(); print(hashlib.sha256(repr(re.findall(r"text=\"([^\"]*)\"[^>]*bounds=\"([^\"]*)\"", x)).encode()).hexdigest())' "$TMP/ui.xml" 2>/dev/null)
    if [ -n "$now" ] && [ "$now" = "$was" ]; then same=$((same + 1)); [ $same -ge 2 ] && break; else same=0; fi; was=$now
    adb shell input swipe $((W/2)) $((H*7/10)) $((W/2)) $((H*3/10)) 500; sleep 1
  done
  # missed: what the last screen showed, for the log (planted values masked)
  printf '%s\n' "${PATTERNS[@]}" > "$TMP/patterns.txt"
  python3 - "$TMP/ui.xml" "$TMP/patterns.txt" <<'PY' | tee -a "$OUT/canary.txt"
import html, re, sys
try: x = html.unescape(open(sys.argv[1], encoding="utf-8").read())
except Exception: print("  (no screen dump)"); sys.exit()
pats = [p for p in open(sys.argv[2], encoding="utf-8").read().split("\n") if p]
texts = [t for t in re.findall(r'text="([^"]*)"', x) if t.strip()]
for p in sorted(pats, key=len, reverse=True): texts = [t.replace(p, "[planted]") for t in texts]
print("  searched to the end of the page; the last screen showed: " + " | ".join(t[:60] for t in texts[:40]))
PY
  rm -f "$TMP/ui.xml"; return 1
}
adb shell am start -W -n $PKG/.MainActivity --es tab me >/dev/null 2>&1; sleep 4
MASK="TEST••••${KEY: -4}"
if seen_on_screen "$(python3 -c 'import re,sys; print(re.escape(sys.argv[1]))' "$MASK")"; then log "Me → Brain shows the planted key (masked)"; else fail "Me → Brain doesn't show the planted key"; fi
grab 2-key-on-screen

# ------------------------------------------------------------------ the code on screen: in its own phase, as it's the one
# step that shows the planted code to something outside Atlas (uiautomator reads every text on the screen)
if [ "$PLANT_CODE" = 1 ]; then
  adb shell am start -W -n $PKG/.MainActivity --es tab me >/dev/null 2>&1; sleep 3
  if seen_on_screen "$(python3 -c 'import re,sys; print(re.escape(sys.argv[1]))' "$CODE")"; then log "Me → Your Devices shows the planted link code"; else fail "Your Devices doesn't show the planted link code"; fi
  grab 3-code-on-screen
fi

# ------------------------------------------------------------------ later cold starts: the steady unlock
for i in 1 2 3; do
  adb shell am force-stop $PKG; adb logcat -c
  adb shell am start -W -n $PKG/.MainActivity --es tab me > "$TMP/start.txt" 2>&1
  L=$(unlock_line) || L="no unlock line"
  log "cold start $i: $L $(grep -m1 TotalTime "$TMP/start.txt" | tr -d '\r' | sed 's/^ *//') $(waited_line)"
  sleep 3
  grab 4-cold-starts
done

# the cut-off held: whatever Atlas tried, it reached no server (its sync attempts failed; counted, never printed)
[ "$PLANT_CODE" = 1 ] && log "sync attempts that failed while cut off: $(cat "$TMP"/lc-*.txt | grep -a 'AtlasSync' | grep -c 'sync failed')"

# ------------------------------------------------------------------ 3. logcat holds none of them
# Every hit is shown with its phase, process and tag, the planted values replaced by [planted]. Any hit fails, except
# one logged by a process other than Atlas's while uiautomator was reading the code off the screen (phase 3): that is
# the test instrument showing the code to the OS, not Atlas logging it, and it is reported as such.
printf '%s\n' "${PATTERNS[@]}" > "$TMP/patterns.txt"
python3 - "$TMP" "$PKG" > "$TMP/hits.txt" <<'PY'
import glob, os, re, sys
tmp, pkg = sys.argv[1], sys.argv[2]
pats = [p for p in open(os.path.join(tmp, "patterns.txt"), encoding="utf-8").read().split("\n") if p]
names = {}
for l in open(os.path.join(tmp, "ps.txt"), encoding="utf-8", errors="replace"):
    m = re.match(r"\s*(\d+)\s+(\S+)", l)
    if m: names[m.group(1)] = m.group(2)
line_re = re.compile(r"^\S+\s+\S+\s+(\d+)\s+\d+\s+[VDIWEFA]\s+(.*?)\s*:\s")
def mask(t):
    for p in sorted(pats, key=len, reverse=True): t = t.replace(p, "[planted]")
    return t
fails = tolerated = total = 0
for f in sorted(glob.glob(os.path.join(tmp, "lc-*.txt"))):
    phase = os.path.basename(f)[3:-4]
    lines = open(f, encoding="utf-8", errors="replace").read().splitlines()
    total += len(lines)
    for l in lines:
        if not any(p in l for p in pats): continue
        m = line_re.match(l); pid, tag = (m.group(1), m.group(2)) if m else ("?", "?")
        proc = names.get(pid, "pid " + pid)
        atlas = proc.startswith(pkg)
        ok = phase.startswith("3-code") and not atlas
        if ok: tolerated += 1
        else: fails += 1
        print(f"  logcat hit ({'outside Atlas, while uiautomator read the screen' if ok else 'FAIL'}): phase {phase}, {proc}, tag {tag}: {mask(l)[:220]}")
print(f"== canary: logcat (all buffers, {total} lines in 4 phases): {fails} lines with a planted value from Atlas or before the screen read, {tolerated} from the OS while uiautomator read the code off the screen")
sys.exit(1 if fails else 0)
PY
RC=$?; tee -a "$OUT/canary.txt" < "$TMP/hits.txt"
[ "$RC" = 0 ] || fail "planted values in logcat (see the hits above)"
cat "$TMP"/lc-*.txt | grep -a "AtlasSecrets" | sed 's/^.*AtlasSecrets: /  AtlasSecrets: /' | sort -u >> "$OUT/canary.txt"

if [ "$FAIL" = 0 ]; then log "RESULT: PASS"; else log "RESULT: FAIL"; fi
exit $FAIL
