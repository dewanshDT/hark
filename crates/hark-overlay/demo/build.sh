#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../.."

app=target/overlay-demo/HarkOverlayDemo.app
cargo build --release -p hark-overlay --example overlay_demo
rm -rf target/overlay-demo
mkdir -p "$app/Contents/MacOS"
cp target/release/examples/overlay_demo "$app/Contents/MacOS/HarkOverlayDemo"
cp crates/hark-overlay/demo/Info.plist "$app/Contents/Info.plist"
codesign --force --sign - "$app"
(cd target/overlay-demo && ditto -c -k --keepParent HarkOverlayDemo.app ../../overlay-demo.zip)
echo "built $PWD/overlay-demo.zip"
