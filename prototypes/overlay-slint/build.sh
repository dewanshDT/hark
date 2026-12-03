#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

app=build/HarkSlint.app
cargo build --release
rm -rf build
mkdir -p "$app/Contents/MacOS"
cp target/release/overlay-slint "$app/Contents/MacOS/HarkSlint"
cp Info.plist "$app/Contents/Info.plist"
codesign --force --sign - "$app"
(cd build && ditto -c -k --keepParent HarkSlint.app ../overlay-slint.zip)
echo "built $PWD/overlay-slint.zip"
