#!/usr/bin/env bash
# LIVE-R6 on an emulator locked as his phone is (a Google Play image: a "user" build, where adb can't be root). What a computer on the cable
# can do to the published Atlas, and no longer to the new one; and whether an old debug build can be put back over the new one to get in.
# Usage: user-device.sh PUBLISHED_APK LAST_DEBUG_APK NEW_APK OUT_DIR
#        user-device.sh web DEBUG_APK RELEASE_APK TEST_APK OUT_DIR   (the same throwaway key on all three: can a computer see into an open web page?)
set -u
HERE=$(dirname "$0"); PKG=com.anjy.atlas
ADB_BIN=$(type -P adb); adb() { timeout 240 "$ADB_BIN" "$@" < /dev/null; }
MODE=update; [ "$1" = web ] && { MODE=web; shift; }
OUT=$4; mkdir -p "$OUT"; BAD=0
say() { echo "== $*" | tee -a "$OUT/user.txt"; }; bad() { BAD=1; say "FAIL: $*"; }; ok() { say "ok: $*"; }
bash "$HERE/only-emulator.sh" || exit 2
T=$(adb shell getprop ro.build.type | tr -d '\r'); say "Android $(adb shell getprop ro.build.version.release | tr -d '\r'), $T image"; [ "$T" = user ] || { bad "this isn't a locked image"; exit 1; }
bash "$HERE/offline-emulator.sh" | tee -a "$OUT/user.txt"; [ "${PIPESTATUS[0]}" = 0 ] || { bad "the emulator couldn't be cut off from the network"; exit 1; }

if [ "$MODE" = web ]; then
  for kind in debug release; do
    APK=$1; [ $kind = release ] && APK=$2
    adb uninstall $PKG > /dev/null 2>&1; adb install -g "$APK" > /dev/null 2>&1 && adb install -r "$3" > /dev/null 2>&1 || { bad "$kind: it doesn't install"; exit 1; }
    adb logcat -c; adb shell am instrument -w -e step web -e mark none -e code none com.anjy.atlas.test/com.anjy.atlas.KeptOnDevice > "$OUT/web-$kind.txt" 2>&1 &
    R=$!; for _ in $(seq 60); do adb logcat -d -s KeptOnDevice | grep -q "WEB PAGE OPEN" && break; sleep 1; done; sleep 5
    P=$(adb shell pidof $PKG | tr -d '\r'); S=$(adb shell cat /proc/net/unix | tr -d '\r' | grep -c "webview_devtools_remote_$P"); wait $R
    grep -q "KEPT ON DEVICE OK" "$OUT/web-$kind.txt" || { bad "$kind: the page wasn't open"; cat "$OUT/web-$kind.txt"; }
    if [ $kind = debug ]; then [ "$S" -ge 1 ] && ok "debug build: a computer can look into the open web page (this is what LIVE-R6 feared)" || bad "debug build: no way into the page was found, so the next line proves nothing"
    else [ "$S" = 0 ] && ok "release build: no way into the open web page" || bad "release build: a computer can look into the open web page"; fi
  done
  [ $BAD = 0 ] && say "WEB PAGES: PASS" || say "WEB PAGES: FAIL"; exit $BAD
fi

OLD=$1; LAST=$2; NEW=$3
KEY="TEST-KEEP-$(python3 -c 'import secrets; print(secrets.token_hex(12))')"; MASK="TEST••••${KEY: -4}"
open_me() { adb shell am force-stop $PKG; adb shell am start -W -n $PKG/.MainActivity --es tab me > /dev/null; sleep 8; }
shows_key() { # Me → Brain shows the planted key, masked: Atlas could open it
  read -r W H < <(adb shell wm size | tail -1 | tr -d '\r' | sed 's/.*: //; s/x/ /'); open_me
  for _ in $(seq 60); do
    adb shell uiautomator dump /sdcard/k.xml > /dev/null 2>&1; adb exec-out cat /sdcard/k.xml > "$OUT/k.xml"
    WANT=$MASK python3 -I -c 'import html,os,sys; sys.exit(0 if os.environ["WANT"] in html.unescape(open(sys.argv[1],encoding="utf-8",errors="replace").read()) else 1)' "$OUT/k.xml" && return 0
    adb shell input swipe $((W/2)) $((H*7/10)) $((W/2)) $((H*3/10)) 500; sleep 1
  done; return 1
}
seen_by_computer() { timeout 6 "$ADB_BIN" jdwp < /dev/null | tr -d '\r' | grep -qx "$(adb shell pidof $PKG | tr -d '\r')"; }   # the list a debugger attaches from
inside() { adb shell run-as $PKG cat shared_prefs/atlas_secrets.xml 2>&1 | tr -d '\r'; }

adb install -g "$OLD" 2>&1 | grep -q Success || { bad "the published Atlas doesn't install"; exit 1; }
open_me; adb shell am force-stop $PKG
# planted as a computer could, through the open door: a made-up key where 0.12.0 kept it. Atlas seals it at its next start
printf '<?xml version="1.0" encoding="utf-8" standalone="yes" ?>\n<map>\n<boolean name="reduceMotion" value="true" />\n<string name="keys_gemini">[{&quot;key&quot;:&quot;%s&quot;,&quot;restUntil&quot;:0,&quot;bad&quot;:false,&quot;fails&quot;:0,&quot;problem&quot;:&quot;&quot;}]</string>\n</map>\n' "$KEY" > "$OUT/ui.xml"
adb push "$OUT/ui.xml" /data/local/tmp/ui.xml > /dev/null; adb shell "cat /data/local/tmp/ui.xml | run-as $PKG sh -c 'cat > shared_prefs/atlas_ui.xml'"; adb shell rm /data/local/tmp/ui.xml; rm "$OUT/ui.xml"
open_me
inside | grep -q 'enc1:' && ok "before: a computer reads the published Atlas's files, and the made-up key is sealed there" || bad "before: $(inside | head -3)"
seen_by_computer && ok "before: a debugger can attach to the published Atlas" || bad "before: a debugger should see a debug build"
shows_key && ok "before: Me shows the key" || bad "before: Me doesn't show the key"

adb install -r "$NEW" 2>&1 | tail -1 | tee "$OUT/new.txt"; grep -q Success "$OUT/new.txt" || { bad "the new Atlas doesn't install over the published one"; exit 1; }
shows_key && ok "after: the new Atlas opened the key the old one sealed" || bad "after: the key is gone"
W=$(inside); grep -q "not debuggable" <<< "$W" && ok "after: run-as is refused: $W" || bad "after: run-as isn't refused"
seen_by_computer && bad "after: a debugger still sees Atlas" || ok "after: a debugger doesn't see Atlas"

# can an old debug build be put back over it, his data still inside? (both are public, and signed with his key)
code() { adb shell dumpsys package $PKG | tr -d '\r' | grep -m1 -oE 'versionCode=[0-9]+' | cut -d= -f2; }
NOW=$(code)
for apk in "$OLD" "$LAST"; do for how in "-r" "-r -d"; do
  R=$(adb install $how "$apk" 2>&1 | tr -d '\r' | grep -oE 'Success|INSTALL_[A-Z_]+' | tail -1)
  [ "$(code)" = "$NOW" ] && [ "$R" != Success ] && ok "putting $(basename "$apk") back (install $how) is refused: $R" || bad "putting $(basename "$apk") back (install $how): $R"
done; done
# taken off with its data left behind, then the old one
adb shell pm uninstall -k $PKG | tr -d '\r' | sed 's/^/   uninstall, data kept: /' | tee -a "$OUT/user.txt"
for apk in "$OLD" "$LAST"; do for how in "" "-d"; do
  R=$(adb install $how "$apk" 2>&1 | tr -d '\r' | grep -oE 'Success|INSTALL_[A-Z_]+' | tail -1)
  if [ "$R" = Success ]; then
    if inside | grep -q 'enc1:'; then bad "taken off with its data kept, then $(basename "$apk") (install $how): it goes on, AND HIS DATA IS OPEN"; else ok "taken off with its data kept, then $(basename "$apk") (install $how): it goes on, but the data is gone"; fi
    adb shell pm uninstall -k $PKG > /dev/null
  else ok "taken off with its data kept, then $(basename "$apk") (install $how) is refused: $R"; fi
done; done
adb install "$NEW" 2>&1 | tail -1 | sed 's/^/   the new one again: /' | tee -a "$OUT/user.txt"; shows_key && say "   and the key is still there" || say "   and the key is gone"
[ $BAD = 0 ] && say "LOCKED PHONE: PASS" || say "LOCKED PHONE: FAIL"
exit $BAD
