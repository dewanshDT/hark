#!/bin/bash
# CI check for install.sh/uninstall.sh against a built zip, using a throwaway keychain and app dir.
# usage: scripts/install-test.sh hark-app.zip
set -euo pipefail
zip=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
here=$(cd "$(dirname "$0")" && pwd)

tmp=$(mktemp -d)
export HARK_APP_DIR=$tmp/Applications
export HARK_KEYCHAIN=$tmp/hark-test.keychain-db
export HARK_KEYCHAIN_PASSWORD=ci-test-password
security create-keychain -p "$HARK_KEYCHAIN_PASSWORD" "$HARK_KEYCHAIN"
security set-keychain-settings -t 3600 "$HARK_KEYCHAIN"
security unlock-keychain -p "$HARK_KEYCHAIN_PASSWORD" "$HARK_KEYCHAIN"
orig_list=$(security list-keychains -d user | tr -d '"')
# shellcheck disable=SC2086
security list-keychains -d user -s "$HARK_KEYCHAIN" $orig_list
cleanup() {
  # shellcheck disable=SC2086
  security list-keychains -d user -s $orig_list || true
  security delete-keychain "$HARK_KEYCHAIN" || true
  rm -rf "$tmp"
}
trap cleanup EXIT

dr() { codesign -d -r- "$HARK_APP_DIR/Hark.app" 2>&1 | grep '^designated' ; }

export HARK_CACHE_DIR=$tmp/cache
export HARK_TCCUTIL=$tmp/tccutil
printf '#!/bin/sh\necho "$*" >>"%s/tcc.log"\n' "$tmp" >"$tmp/tccutil"
chmod +x "$tmp/tccutil"

sh "$here/install.sh" --from-zip "$zip" --no-open 2>&1 | tee "$tmp/out1.txt"
[ ! -e "$tmp/tcc.log" ] || { echo "fresh install reset permissions"; exit 1; }
codesign -dv --verbose=4 "$HARK_APP_DIR/Hark.app" 2>&1 | tee "$tmp/dv1.txt"
grep -q 'Authority=Hark Local Signing' "$tmp/dv1.txt" || { echo "not signed with Hark Local Signing"; exit 1; }
first=$(dr); echo "$first"
grep -q 'using /usr/bin/openssl' "$tmp/out1.txt" || { echo "install.sh did not use /usr/bin/openssl"; exit 1; }

sh "$here/install.sh" --from-zip "$zip" --no-open
second=$(dr); echo "$second"
[ "$first" = "$second" ] || { echo "designated requirement changed across installs"; exit 1; }

[ ! -e "$tmp/tcc.log" ] || { echo "an unchanged signature reset permissions"; exit 1; }
[ ! -e "$HARK_CACHE_DIR/signing-adhoc" ] || { echo "adhoc marker present after a signed install"; exit 1; }

codesign --force --sign - "$HARK_APP_DIR/Hark.app"
echo "adhoc: $(dr)"; codesign -d -r- "$HARK_APP_DIR/Hark.app" 2>&1 || true
sh "$here/install.sh" --from-zip "$zip" --no-open 2>&1 | tee "$tmp/out3.txt"
grep -q "signature changed" "$tmp/out3.txt" || { echo "no signature-changed notice"; exit 1; }
for svc in Accessibility ListenEvent Microphone; do
  grep -qx "reset $svc dev.dewansh.hark" "$tmp/tcc.log" || { echo "$svc not reset"; exit 1; }
done
[ "$(dr)" = "$first" ] || { echo "designated requirement not restored"; exit 1; }

brew_ssl=$(brew --prefix openssl@3 2>/dev/null || true)
if [ -x "$brew_ssl/bin/openssl" ]; then
  echo "== Homebrew OpenSSL 3: $("$brew_ssl/bin/openssl" version)"
  security delete-identity -c "Hark Local Signing" "$HARK_KEYCHAIN" >/dev/null 2>&1 || security delete-certificate -c "Hark Local Signing" "$HARK_KEYCHAIN"
  HARK_OPENSSL="$brew_ssl/bin/openssl" sh "$here/install.sh" --from-zip "$zip" --no-open 2>&1 | tee "$tmp/out4.txt"
  grep -q 'using .*/openssl@3.*/bin/openssl' "$tmp/out4.txt" || { echo "homebrew openssl not used"; exit 1; }
  codesign -dv --verbose=4 "$HARK_APP_DIR/Hark.app" 2>&1 | grep -q 'Authority=Hark Local Signing' || { echo "not signed after Homebrew openssl"; exit 1; }
else
  echo "== no Homebrew openssl@3 on this runner; skipping"
fi

sh "$here/install.sh" --from-zip "$zip" --no-open --after-update
[ -f "$HARK_CACHE_DIR/after-update" ] || { echo "no after-update marker"; exit 1; }
[ -f "$HARK_APP_DIR/Hark.app/Contents/Resources/install.sh" ] || { echo "the app does not bundle install.sh"; exit 1; }

for p in "Contents/Helpers/Hark Settings.app" Contents/MacOS/hark-worker Contents/MacOS/hark-rs; do
  codesign -dv --verbose=4 "$HARK_APP_DIR/Hark.app/$p" 2>&1 | grep -q 'Authority=Hark Local Signing' || { echo "$p not signed with the local identity"; exit 1; }
done

sh "$here/uninstall.sh" --yes --purge --remove-identity
[ ! -e "$HARK_APP_DIR/Hark.app" ] || { echo "app still present"; exit 1; }
if security find-certificate -c "Hark Local Signing" "$HARK_KEYCHAIN" >/dev/null 2>&1; then
  echo "identity still present"; exit 1
fi
echo "install test passed"
