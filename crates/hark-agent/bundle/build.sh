#!/usr/bin/env bash
# Assembles Hark.app (ad-hoc signed) and zips it to hark-app.zip at the repo root.
# Contents: hark-agent (main), hark-worker, hark-rs, and Helpers/Hark Settings.app (Flutter).
# HARK_SETTINGS_APP=/path/to/"Hark Settings.app" skips the Flutter build and uses that app.
set -euo pipefail
cd "$(dirname "$0")/../../.."
root=$PWD

version=$(cargo metadata --no-deps --format-version 1 |
  python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="hark-agent"))')

# Separate builds keep the agent small and independent of the worker's dependencies.
cargo build --release -p hark-agent
cargo build --release -p hark-worker
cargo build --release -p hark-cli

settings=${HARK_SETTINGS_APP:-}
if [ -z "$settings" ]; then
  (cd app && flutter pub get && flutter build macos --release)
  settings="$root/app/build/macos/Build/Products/Release/Hark Settings.app"
fi

icns=target/hark-app-icon/Hark.icns
mkdir -p "$(dirname "$icns")"
scripts/make-icon.sh "$icns"

app=target/hark-app/Hark.app
rm -rf target/hark-app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$app/Contents/Helpers"
cp target/release/hark-agent target/release/hark-worker target/release/hark-rs "$app/Contents/MacOS/"
cp "$icns" "$app/Contents/Resources/Hark.icns"
cp scripts/install.sh "$app/Contents/Resources/install.sh"
sed "s/__VERSION__/${version%%-*}/g" crates/hark-agent/bundle/Info.plist >"$app/Contents/Info.plist"

helper="$app/Contents/Helpers/Hark Settings.app"
ditto "$settings" "$helper"
cp "$icns" "$helper/Contents/Resources/Hark.icns"
pb=/usr/libexec/PlistBuddy
"$pb" -c "Set :CFBundleIconFile Hark" "$helper/Contents/Info.plist"
"$pb" -c "Set :CFBundleShortVersionString ${version%%-*}" "$helper/Contents/Info.plist"
"$pb" -c "Set :CFBundleVersion ${version%%-*}" "$helper/Contents/Info.plist"

# Inside-out: nested frameworks and dylibs, the helper, the loose executables, then the bundle.
find "$helper" -depth \( -name '*.framework' -o -name '*.dylib' -o -name '*.xpc' \) -exec codesign --force --sign - {} \;
codesign --force --sign - --identifier dev.dewansh.hark.settings "$helper"
for bin in hark-worker hark-rs hark-agent; do
  codesign --force --sign - "$app/Contents/MacOS/$bin"
done
codesign --force --sign - --identifier dev.dewansh.hark "$app"
codesign --verify --deep --strict "$app"

rm -f hark-app.zip
(cd target/hark-app && ditto -c -k --keepParent Hark.app ../../hark-app.zip)
"$app/Contents/MacOS/hark-agent" --version
echo "built $PWD/hark-app.zip"
