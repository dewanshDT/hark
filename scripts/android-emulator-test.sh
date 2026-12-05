#!/usr/bin/env bash
# Runs the A0 integration test on the booted emulator and samples the app's memory meanwhile.
set -euo pipefail
cd "$(dirname "$0")/../app"
pkg=dev.dewansh.hark.settings
out=${A0_OUT:-/tmp/a0}
mkdir -p "$out"
(
  while true; do
    adb shell dumpsys meminfo "$pkg" 2>/dev/null | grep -E "TOTAL PSS|TOTAL RSS|^ *TOTAL" | head -1 >>"$out/meminfo.log" || true
    sleep 1
  done
) &
sampler=$!
trap 'kill $sampler 2>/dev/null || true' EXIT
flutter test integration_test/android_core_test.dart --no-pub 2>&1 | tee "$out/test.log"
