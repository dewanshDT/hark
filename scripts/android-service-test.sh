#!/usr/bin/env bash
# Dictates jfk.wav into a real EditText through the real AccessibilityService on the booted emulator.
set -euo pipefail
cd "$(dirname "$0")/../app"
out=${A1_OUT:-/tmp/a1}
mkdir -p "$out"
pkg=dev.dewansh.hark.settings

flutter build apk --debug --target-platform android-x64 --no-pub
(cd android && ./gradlew app:assembleDebugAndroidTest -Ptarget-platform=android-x64)
test_apk=$(find build -path '*androidTest*' -name '*.apk' | head -1)
echo "test apk: $test_apk"

adb install -r -t build/app/outputs/flutter-apk/app-debug.apk
adb install -r -t "$test_apk"
for perm in WRITE_SECURE_SETTINGS RECORD_AUDIO POST_NOTIFICATIONS; do adb shell pm grant "$pkg" "android.permission.$perm" || true; done
adb shell settings put secure enabled_accessibility_services "$pkg/dev.dewansh.hark.service.HarkAccessibilityService"
adb shell settings put secure accessibility_enabled 1
adb shell input keyevent 82 || true
adb logcat -c
(adb logcat -v time >"$out/logcat.txt" 2>&1 &)
set +e
adb shell am instrument -w "$pkg.test/dev.dewansh.hark.service.HarkTestRunner" 2>&1 | tee "$out/instrument.log"
set -e
adb shell dumpsys accessibility >"$out/a11y.txt" 2>&1 || true
grep -q "HARK_A1_OK" "$out/instrument.log" && grep -q "INSTRUMENTATION_CODE: -1" "$out/instrument.log"
