#!/usr/bin/env bash
# One measurement run: ./run.sh <tauri|native> <keys|frames> <stopped|playing> [count]
# Results go to results/<app>-<kind>-<transport>-<timestamp>/ and the verdict is printed.
set -euo pipefail

cd "$(dirname "$0")"
app=${1:?tauri or native}
kind=${2:?keys or frames}
transport=${3:?stopped or playing}
case "$kind" in
  keys) count=${4:-200}; mode=(--keys "$count") ;;
  frames) count=${4:-60}; mode=(--frames "$count") ;;
  *) echo "kind must be keys or frames" >&2; exit 2 ;;
esac

out="results/$app-$kind-$transport-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$out"
{
  echo "date=$(date -Iseconds)"
  echo "kernel=$(uname -r)"
  echo "session=${XDG_SESSION_TYPE:-unknown}"
  echo "desktop=${XDG_CURRENT_DESKTOP:-unknown}"
  echo "cpu=$(lscpu | sed -n 's/^Model name: *//p')"
  echo "gpu=$(lspci | grep -iE 'vga|3d' | head -1)"
  echo "webkit=$(dpkg-query -W -f='${Version}' libwebkit2gtk-4.1-0 2>/dev/null || echo unknown)"
  echo "args=$*"
} > "$out/env.txt"

# A playing song is about eight times louder than one note. Level doesn't affect the timings.
gain=0.05
[ "$transport" = playing ] && gain=0.02

"target/release/ui-tech-$app" "${mode[@]}" --transport "$transport" --gain "$gain" --out "$out"
target/release/ui-tech-analyze "$out"
