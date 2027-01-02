#!/usr/bin/env bash
# Runs a command on a Linux CI machine with nothing but this machine in reach: a network of its own that holds only "localhost". It covers what a guard
# inside the code can't: programs a test starts, raw sockets, anything new (docs/rewrite/netguard.md). Fetch everything first.
# Usage: tools/ci/offline.sh COMMAND [ARG...]   (as the ordinary user; sudo is only used to make the network)
set -euo pipefail
# (this sudo doesn't carry the environment over, so it goes by file; readable by this user alone, and gone before the command starts)
vars=$(mktemp); chmod 600 "$vars"; export -p > "$vars"
exec sudo unshare --net -- bash -c '
  set -e; ip link set lo up
  if timeout 6 bash -c "exec 3<>/dev/tcp/1.1.1.1/443" 2>/dev/null; then echo "offline.sh: the internet is still there" >&2; exit 97; fi
  echo "offline.sh: only this machine is in reach"
  exec setpriv --reuid="$1" --regid="$2" --init-groups -- bash -c "cd \"\$1\"; source \"\$2\"; rm -f \"\$2\"; exec \"\${@:3}\"" offline "$3" "$4" "${@:5}"' offline "$(id -u)" "$(id -g)" "$PWD" "$vars" "$@"
