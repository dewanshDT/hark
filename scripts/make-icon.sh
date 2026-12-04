#!/bin/sh
# Renders assets/icon/hark.svg to an .icns. Needs rsvg-convert and (macOS) iconutil.
# usage: scripts/make-icon.sh OUT.icns
set -eu
out=${1:?usage: make-icon.sh OUT.icns}
root=$(cd "$(dirname "$0")/.." && pwd)
set_dir=$(mktemp -d)/Hark.iconset
mkdir -p "$set_dir"
for s in 16 32 128 256 512; do
  src="$root/assets/icon/hark.svg"
  [ "$s" -eq 16 ] && src="$root/assets/icon/hark-small.svg"
  rsvg-convert -w "$s" -h "$s" "$src" -o "$set_dir/icon_${s}x${s}.png"
  d=$((s * 2))
  rsvg-convert -w "$d" -h "$d" "$root/assets/icon/hark.svg" -o "$set_dir/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$set_dir" -o "$out"
