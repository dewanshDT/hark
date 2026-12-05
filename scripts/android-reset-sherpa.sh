#!/usr/bin/env bash
# rust-cache restores sherpa-onnx-sys build output that points at a prebuilt directory it did not
# restore; deleting both makes the next build download the Android libraries again.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -d target ] || exit 0
rm -rf target/sherpa-onnx-prebuilt
find target -maxdepth 4 -type d -name 'sherpa-onnx-sys*' -prune -exec rm -rf {} +
