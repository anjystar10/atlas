#!/usr/bin/env bash
# The emulator without a network, and sure of it: airplane mode; and where one stays up or comes back (a test that turns airplane mode off again), a firewall rule on
# Atlas's own user id, which reaches its helper processes, raw sockets and web pages too. What is on the phone itself, `adb reverse` included, stays within reach.
# Usage: offline-emulator.sh [PACKAGE]   with a package (installed, on an emulator with root): the firewall rule as well. Ends with 1 if Atlas could still get out.
set -u
bash "$(dirname "$0")/only-emulator.sh" || exit 2
adb shell cmd connectivity airplane-mode enable > /dev/null 2>&1; adb shell svc wifi disable > /dev/null 2>&1; adb shell svc data disable > /dev/null 2>&1
none() { [ "$(adb shell dumpsys connectivity 2> /dev/null | tr -d '\r' | grep -m1 'Active default network' | sed 's/.*: *//')" = none ]; }
for i in $(seq 15); do none && break; sleep 2; done
if [ -n "${1:-}" ]; then
  adb root > /dev/null 2>&1; sleep 3; adb wait-for-device
  U=$(adb shell "dumpsys package $1" | tr -d '\r' | grep -m1 -oE '(userId|appId)=[0-9]+' | cut -d= -f2); [ -n "$U" ] || { echo "offline-emulator: $1 isn't installed"; exit 1; }
  for t in iptables ip6tables; do
    adb shell "$t -C OUTPUT ! -o lo -m owner --uid-owner $U -j REJECT 2>/dev/null || $t -I OUTPUT 1 ! -o lo -m owner --uid-owner $U -j REJECT"
    adb shell "$t -C OUTPUT ! -o lo -m owner --uid-owner $U -j REJECT && echo held" | grep -q held || { echo "offline-emulator: $t didn't take the rule"; exit 1; }
  done
  echo "offline-emulator: $1 (user $U) is cut off"; exit 0
fi
none && { echo "offline-emulator: no network"; exit 0; }
echo "offline-emulator: a network is still up"; adb shell dumpsys connectivity | grep -m3 -iE "default network|NetworkAgentInfo"; exit 1
