#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

app=build/HarkAppKit.app
rm -rf build
mkdir -p "$app/Contents/MacOS"
swiftc -O -swift-version 5 -o "$app/Contents/MacOS/HarkAppKit" Sources/main.swift -framework AppKit
cp Info.plist "$app/Contents/Info.plist"
codesign --force --sign - "$app"
(cd build && ditto -c -k --keepParent HarkAppKit.app ../overlay-appkit.zip)
echo "built $PWD/overlay-appkit.zip"
