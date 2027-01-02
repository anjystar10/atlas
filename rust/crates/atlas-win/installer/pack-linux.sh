#!/usr/bin/env bash
# Packs Atlas Native for Linux with Velopack: one AppImage (AtlasNative.AppImage) and the full package. The updater
# replaces the AppImage file itself (src/platform/update.rs); start-with-Linux points at it ($APPIMAGE).
#
#   pack-linux.sh <version> <folder with atlas> <out folder>
set -euo pipefail
version="$1"; app="$2"; out="$3"
[[ "$version" =~ ^[0-9]+\.[0-9]+(\.[0-9]+)?$ ]] || { echo "not a plain version: $version" >&2; exit 1; }
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$out"
vpk pack --packId AtlasNative --packVersion "$version" --packDir "$app" --mainExe atlas \
  --packTitle 'Atlas Native' --packAuthors 'King Anjy' --icon "$here/../ui/images/icon.png" \
  --channel linux --runtime linux-x64 --outputDir "$out"
ls -l "$out"
