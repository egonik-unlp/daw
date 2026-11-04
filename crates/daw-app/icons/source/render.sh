#!/usr/bin/env bash
# Redraws the app icon from icon.html and regenerates every size the app uses, in crates/daw-app/icons.
#
#   ./render.sh            the icon as chosen (sleeve crayons)
#   ./render.sh ember      another crayon set: crayon, ember, cold or app
#
# Needs Google Chrome (or set CHROME to another Chromium-based browser) and the Tauri CLI.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
app="$(dirname "$(dirname "$here")")"
chrome="${CHROME:-google-chrome}"
palette="${1:-crayon}"
master="$app/icons/app-icon.png"

"$chrome" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
  --default-background-color=00000000 --window-size=1024,1024 \
  --screenshot="$master" "file://$here/icon.html?size=1024&p=$palette" >/dev/null 2>&1
echo "drew $master"

# The Tauri CLI also makes Windows Store, Android and iOS icons. The app ships for Linux and Windows
# desktop only, so only the desktop sizes are kept.
generated="$(mktemp -d)"
trap 'rm -rf "$generated"' EXIT
if ! log="$(cd "$app" && cargo tauri icon "$master" -o "$generated" 2>&1)"; then
  echo "$log" >&2
  echo "cargo tauri icon failed" >&2
  exit 1
fi
for file in icon.png icon.ico 32x32.png 64x64.png 128x128.png 128x128@2x.png; do
  cp "$generated/$file" "$app/icons/$file"
done
echo "updated the icon sizes in $app/icons"
