#!/usr/bin/env bash
# Screens B pictures from the real app: every page and sub-state of Bots, Trade, Link, Projects and Email, taken with
# the screens' ATLAS_SCENE hook (src/screens/*.rs `scene`). Run from rust/ after `cargo build -p atlas-win`:
#   docs/../ui-b/shots.sh target/debug/atlas <out-folder>      (needs Xvfb and ImageMagick's `import`)
# The shell's own suite (`atlas --screenshots`) covers the first state of each page; this adds the rest.
set -u
bin=${1:?the atlas binary}; out=${2:?an output folder}
mkdir -p "$out"
export SLINT_BACKEND=winit-skia-software
scenes=(
  "bots bots:" "bots-thread bots:thread" "bots-approval bots:approval" "bots-group bots:group" "bots-details bots:info"
  "bots-newbot bots:newbot-trader" "bots-newgroup bots:newgroup" "bots-mission bots:mission" "bots-trigger bots:trigger"
  "trade trade:" "trade-connect trade:connect-projectx" "trade-limits trade:limits" "trade-preapprove trade:preapprove"
  "trade-live trade:live" "trade-stop trade:stop" "trade-stopped trade:stopped"
  "link link:" "link-name link:name" "link-unlink link:unlink" "link-unlinked link:unlinked"
  "projects projects:" "projects-open projects:open" "projects-delete projects:delete"
  "email email:" "email-connect email:connect" "email-remove email:remove"
)
for s in "${scenes[@]}"; do
  name=${s%% *}; scene=${s#* }; page=${scene%%:*}
  xvfb-run -a -s "-screen 0 1280x900x24" bash -c "
    ATLAS_SCENE='$scene' '$bin' --classic --page '$page' --quit-after 6 &
    sleep 4; import -window root -crop 1180x820+0+0 '$out/$name.png'; wait" >/dev/null 2>&1
  echo "$out/$name.png"
done
