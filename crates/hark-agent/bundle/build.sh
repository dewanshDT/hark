#!/usr/bin/env bash
# Assembles Hark.app (ad-hoc signed) and zips it to hark-app.zip at the repo root.
# Optional: HARK_SETTINGS_APP=/path/to/"Hark Settings.app" is copied into Contents/Helpers.
set -euo pipefail
cd "$(dirname "$0")/../../.."

version=$(cargo metadata --no-deps --format-version 1 |
  python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="hark-agent"))')

# Separate builds keep the agent small and independent of the worker's dependencies.
cargo build --release -p hark-agent
cargo build --release -p hark-worker

app=target/hark-app/Hark.app
rm -rf target/hark-app
mkdir -p "$app/Contents/MacOS"
cp target/release/hark-agent target/release/hark-worker "$app/Contents/MacOS/"
sed "s/__VERSION__/$version/g" crates/hark-agent/bundle/Info.plist >"$app/Contents/Info.plist"
if [ -n "${HARK_SETTINGS_APP:-}" ]; then
  mkdir -p "$app/Contents/Helpers"
  ditto "$HARK_SETTINGS_APP" "$app/Contents/Helpers/$(basename "$HARK_SETTINGS_APP")"
fi

# Inner code first, then the bundle, so the bundle seal covers signed binaries.
codesign --force --sign - "$app/Contents/MacOS/hark-worker"
codesign --force --sign - "$app/Contents/MacOS/hark-agent"
codesign --force --sign - --identifier dev.dewansh.hark "$app"
codesign --verify --deep --strict "$app"

rm -f hark-app.zip
(cd target/hark-app && ditto -c -k --keepParent Hark.app ../../hark-app.zip)
"$app/Contents/MacOS/hark-agent" --version
echo "built $PWD/hark-app.zip"
