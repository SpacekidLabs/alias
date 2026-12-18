#!/bin/sh
# render fx.html#<name> -> <name>.png (1000x400 at 1.4x)
cd "$(dirname "$0")"
for n in "$@"; do
 "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --disable-gpu --hide-scrollbars --allow-file-access-from-files \
  --window-size=1000,400 --force-device-scale-factor=1.4 --virtual-time-budget=3000 --run-all-compositor-stages-before-draw --screenshot="$PWD/$n.png" "file://$PWD/fx.html#$n" 2>/dev/null
done
