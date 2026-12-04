#!/bin/sh
# Regenerates the Flutter app's macOS and Android icons from assets/icon. Needs rsvg-convert.
# usage: scripts/make-app-icons.sh
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
icons="$root/assets/icon"
mac="$root/app/macos/Runner/Assets.xcassets/AppIcon.appiconset"
res="$root/app/android/app/src/main/res"
for s in 16 32 64 128 256 512 1024; do
  src="$icons/hark.svg"
  [ "$s" -eq 16 ] && src="$icons/hark-small.svg"
  rsvg-convert -w "$s" -h "$s" "$src" -o "$mac/app_icon_$s.png"
done
for pair in mdpi:48 hdpi:72 xhdpi:96 xxhdpi:144 xxxhdpi:192; do
  s=${pair#*:}
  rsvg-convert -w "$s" -h "$s" "$icons/hark-full.svg" -o "$res/mipmap-${pair%:*}/ic_launcher.png"
done
