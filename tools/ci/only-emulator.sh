#!/usr/bin/env bash
# The first thing a script does that switches the network off, replaces Atlas's data or plays with its settings: it stops unless the one device adb talks to is an emulator, by two signs that have
# nothing to do with each other: the name adb gives it, and what Android says of its own hardware. His phone, plugged in, is neither. Ends with 2.
set -u
S=$(adb get-serialno 2> /dev/null | tr -d '\r'); Q=$(adb shell 'getprop ro.kernel.qemu; getprop ro.boot.qemu' 2> /dev/null | tr -d '\r'); H=$(adb shell 'getprop ro.hardware; getprop ro.boot.hardware' 2> /dev/null | tr -d '\r')
case "$S" in emulator-[0-9]*) ;; *) echo "only-emulator: not an emulator, by its name"; exit 2;; esac
[[ "$Q" == *1* && "$H" =~ (ranchu|goldfish) ]] || { echo "only-emulator: not an emulator, by its hardware"; exit 2; }
