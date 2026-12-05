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
adb shell pm grant "$pkg" android.permission.WRITE_SECURE_SETTINGS
adb shell settings put secure enabled_accessibility_services "$pkg/dev.dewansh.hark.service.HarkAccessibilityService"
adb shell settings put secure accessibility_enabled 1
adb shell input keyevent 82 || true
adb logcat -c
(adb logcat -v time >"$out/logcat.txt" 2>&1 &)
set +e
adb shell am instrument -w -e class dev.dewansh.hark.service.ServiceDictationTest \
  "$pkg.test/androidx.test.runner.AndroidJUnitRunner" 2>&1 | tee "$out/instrument.log"
set -e
grep -q "^OK (1 test)" "$out/instrument.log"
