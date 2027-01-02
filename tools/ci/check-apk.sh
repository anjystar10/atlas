#!/usr/bin/env bash
# Is this the APK King Anjy may get? Stops (exit 1, naming each fault) unless it
#   - isn't debuggable and isn't a test-only build: on a debuggable Atlas anyone with his unlocked phone, a cable and an allowed
#     computer can read all its data and act as Atlas (LIVE-R6);
#   - is com.anjy.atlas, signed with his key and no other: otherwise Android refuses it as an update;
#   - has a version code above the published one, and above 36. Every build up to 36 was debuggable, is signed with his key and
#     can be downloaded by anyone. Android lets a build replace one with the same or a lower number, so a release at 36 could be
#     swapped for such a build with the data still in place. 36 never changes.
# Usage: check-apk.sh APK PUBLISHED_CODE   (PUBLISHED_CODE "any": the number isn't looked at, for a build nobody gets)
# Needs Android's build tools (ANDROID_HOME). docs/process/PHONE-RELEASE-BUILD.md
set -uo pipefail
APK=${1:?usage: check-apk.sh APK PUBLISHED_CODE|any}; PUBLISHED=${2:?usage: check-apk.sh APK PUBLISHED_CODE|any}
PKG=com.anjy.atlas
# the SHA-256 of his certificate, as in the published 0.12.6 (public: it's in every APK; the key itself is not here)
CERT=2bc25659e002fdc2b7cbe47e1a7837122919425923382495977bc7cdf76d2216
LAST_DEBUGGABLE=36
T=$(ls -d "${ANDROID_HOME:?}"/build-tools/*/ | sort -V | tail -1)
BAD=0; bad() { BAD=1; echo "::error::check-apk: $*"; }

[ -f "$APK" ] || { echo "::error::check-apk: no such file: $APK"; exit 1; }
B=$("${T}aapt2" dump badging "$APK") || { echo "::error::check-apk: the APK can't be read"; exit 1; }
M=$("${T}aapt2" dump xmltree --file AndroidManifest.xml "$APK") || { echo "::error::check-apk: its manifest can't be read"; exit 1; }
NAME=$(sed -n "s/^package: name='\([^']*\)'.*/\1/p" <<< "$B"); CODE=$(sed -n "s/^package:.* versionCode='\([0-9]*\)'.*/\1/p" <<< "$B"); V=$(sed -n "s/^package:.* versionName='\([^']*\)'.*/\1/p" <<< "$B")
[ "$NAME" = "$PKG" ] || bad "the package is '$NAME', not $PKG"
# twice, by two readings: the summary line, and the attribute in the manifest itself (missing or false is right)
grep -q '^application-debuggable' <<< "$B" && bad "it is debuggable"
grep ':debuggable(' <<< "$M" | grep -qv '=false' && bad "its manifest says debuggable"
grep -E ':testOnly\(' <<< "$M" | grep -qv '=false' && bad "it is a test-only build"
if S=$("${T}apksigner" verify --min-sdk-version 33 --print-certs "$APK" 2>&1); then
  CERTS=$(grep -oiE 'certificate SHA-256 digest: [0-9a-f]{64}' <<< "$S" | awk '{print tolower($NF)}' | sort -u)
  [ "$CERTS" = "$CERT" ] || bad "it is signed with another certificate: ${CERTS:-none}"
else bad "its signature doesn't hold"; fi
if [ "$PUBLISHED" != any ]; then
  if [[ "$PUBLISHED" =~ ^[0-9]+$ && "$CODE" =~ ^[0-9]+$ ]]; then
    MIN=$(( (PUBLISHED > LAST_DEBUGGABLE ? PUBLISHED : LAST_DEBUGGABLE) + 1 ))
    [ "$CODE" -ge "$MIN" ] || bad "its version code is $CODE; it must be $MIN or more (published: $PUBLISHED; the last debuggable build: $LAST_DEBUGGABLE). Raise versionCode in app/build.gradle.kts"
  else bad "the version codes can't be read (this one: '$CODE', published: '$PUBLISHED')"; fi
fi
[ $BAD = 0 ] || exit 1
echo "check-apk: $PKG $V ($CODE) is not debuggable, and is signed with his key"
