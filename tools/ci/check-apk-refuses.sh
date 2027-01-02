#!/usr/bin/env bash
# The check of the check: tools/ci/check-apk.sh takes the good APK, and refuses, each for its own reason, the published 0.12.6 (a debug
# build), a number that is too low, and the same APK signed by someone else.
# Usage: check-apk-refuses.sh GOOD_APK PUBLISHED_0126_APK PUBLISHED_CODE
set -u
GOOD=$1; OLD=$2; CODE=$3; C="$(dirname "$0")/check-apk.sh"; T=$(ls -d "$ANDROID_HOME"/build-tools/*/ | sort -V | tail -1); W=$(mktemp -d); BAD=0
bash "$C" "$GOOD" "$CODE" || { echo "::error::the good APK is refused"; BAD=1; }
refused() { # what, the words it must say, then the check's arguments
  local what=$1 words=$2 out; shift 2
  if out=$(bash "$C" "$@" 2>&1); then echo "::error::NOT refused: $what"; BAD=1
  elif [ "$(grep -c 'check-apk:' <<< "$out")" -ge 1 ] && grep -q "$words" <<< "$out"; then echo "refused, as it should be: $what: $(grep "$words" <<< "$out" | head -1 | sed 's/^::error:://')"
  else echo "::error::refused for another reason: $what: $(sed 's/^::error:://' <<< "$out")"; BAD=1; fi
}
refused "the published 0.12.6, a debug build" "it is debuggable" "$OLD" any
refused "the published 0.12.6, by its manifest" "manifest says debuggable" "$OLD" any
refused "the same number as the published one" "its version code is" "$GOOD" 999
refused "a published number that can't be read" "can't be read" "$GOOD" ""x
keytool -genkeypair -keystore "$W/k.jks" -alias a -storepass other-key -keypass other-key -dname "CN=someone else" -keyalg RSA -keysize 2048 -validity 2 > /dev/null 2>&1
"${T}apksigner" sign --ks "$W/k.jks" --ks-pass pass:other-key --out "$W/other.apk" "$GOOD" && refused "the same APK, signed by someone else" "another certificate" "$W/other.apk" "$CODE"
[ -f "$W/other.apk" ] || { echo "::error::couldn't make the APK signed by someone else"; BAD=1; }
rm -rf "$W"; exit $BAD
