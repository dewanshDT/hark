#!/bin/sh
# Hark installer for macOS (Apple silicon). Idempotent: re-run it to update.
#
#   curl -fsSL https://raw.githubusercontent.com/dewanshDT/hark/main/scripts/install.sh | sh
#   curl -fsSL https://raw.githubusercontent.com/dewanshDT/hark/main/scripts/install.sh | sh -s -- --version 1.0.0
#
# Options: --version X.Y.Z | --from-zip PATH | --no-open | --after-update | --help
#          (--after-update: Hark's own updater; the reopened Hark shows Settings > About)
# Env:     HARK_APP_DIR (default /Applications), HARK_KEYCHAIN (default login keychain),
#          HARK_KEYCHAIN_PASSWORD (only needed for a non-login keychain, as in CI),
#          HARK_CACHE_DIR (default ~/Library/Caches/Hark), HARK_OPENSSL (default /usr/bin/openssl),
#          HARK_TCCUTIL (default tccutil)
set -eu

REPO=dewanshDT/hark
IDENTITY="Hark Local Signing"
APP_DIR=${HARK_APP_DIR:-/Applications}
KEYCHAIN=${HARK_KEYCHAIN:-}
CACHE=${HARK_CACHE_DIR:-$HOME/Library/Caches/Hark}
BUNDLE_ID=dev.dewansh.hark
version=
zip=
open_after=1
after_update=0

say() { printf '==> %s\n' "$*"; }
warn() { printf 'warning: %s\n' "$*" >&2; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

while [ $# -gt 0 ]; do
  case $1 in
    --version) [ $# -ge 2 ] || die "--version needs a value"; version=${2#v}; shift 2 ;;
    --from-zip) [ $# -ge 2 ] || die "--from-zip needs a path"; zip=$2; shift 2 ;;
    --no-open) open_after=0; shift ;;
    --after-update) after_update=1; shift ;;
    -h|--help) sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) die "unknown option: $1" ;;
  esac
done

[ "$(uname -s)" = Darwin ] || die "Hark only runs on macOS"
[ "$(uname -m)" = arm64 ] || die "Hark needs an Apple silicon Mac"

work=$(mktemp -d "${TMPDIR:-/tmp}/hark-install.XXXXXX")
trap 'rm -rf "$work"' EXIT INT TERM

download() {
  if [ -z "$version" ]; then
    say "looking up the latest release"
    tag=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest" 2>/dev/null) || tag=
    tag=${tag##*/}
    case $tag in
      v[0-9]*) version=${tag#v} ;;
      *) die "no release published yet for $REPO" ;;
    esac
  fi
  name="Hark-$version-macos-arm64.zip"
  base="https://github.com/$REPO/releases/download/v$version"
  say "downloading Hark $version"
  curl -fsSL -o "$work/$name" "$base/$name" || die "download of $name failed (is v$version a published release?)"
  curl -fsSL -o "$work/$name.sha256" "$base/$name.sha256" || die "download of $name.sha256 failed"
}

if [ -n "$zip" ]; then
  [ -f "$zip" ] || die "no such file: $zip"
  cp "$zip" "$work/$(basename "$zip")"
  [ -f "$zip.sha256" ] && cp "$zip.sha256" "$work/$(basename "$zip").sha256"
else
  download
fi

zipfile=$(find "$work" -maxdepth 1 -name 'Hark-*-macos-arm64.zip' | head -n 1)
[ -z "$zipfile" ] && zipfile=$(find "$work" -maxdepth 1 -name '*.zip' | head -n 1)
[ -n "$zipfile" ] || die "no release zip found"

if [ -f "$zipfile.sha256" ]; then
  say "verifying sha256"
  (cd "$work" && shasum -a 256 -c "$(basename "$zipfile").sha256") || die "checksum mismatch"
else
  warn "no .sha256 file next to the zip; skipping checksum verification"
fi

say "unpacking"
mkdir "$work/unpack"
ditto -x -k "$zipfile" "$work/unpack"
[ -d "$work/unpack/Hark.app" ] || die "the zip does not contain Hark.app"
new="$work/unpack/Hark.app"

kc_args=
[ -n "$KEYCHAIN" ] && kc_args=$KEYCHAIN

identity_hash() {
  # shellcheck disable=SC2086
  security find-identity -p codesigning $kc_args 2>/dev/null | grep "\"$IDENTITY\"" | head -n 1 | awk '{print $2}'
}

pick_openssl() {
  if [ -n "${HARK_OPENSSL:-}" ]; then
    openssl_bin=$HARK_OPENSSL
  elif [ -x /usr/bin/openssl ]; then
    openssl_bin=/usr/bin/openssl
  else
    openssl_bin=openssl
  fi
}

# Homebrew OpenSSL 3+ writes PBES2/AES + SHA-256 PKCS#12 files that macOS `security import` rejects,
# so ask for the legacy algorithms explicitly.
p12_export() {
  d=$1
  pw=$2
  shift 2
  "$openssl_bin" pkcs12 -export -inkey "$d/key.pem" -in "$d/cert.pem" -name "$IDENTITY" \
    -keypbe PBE-SHA1-3DES -certpbe PBE-SHA1-3DES -macalg sha1 "$@" \
    -out "$d/id.p12" -passout "pass:$pw" 2>"$d/p12.err"
}

create_identity() {
  d=$(mktemp -d "$work/id.XXXXXX")
  pick_openssl
  say "using $openssl_bin ($("$openssl_bin" version 2>&1))"
  pw=$("$openssl_bin" rand -hex 16)
  cat >"$d/openssl.cnf" <<CNF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $IDENTITY
[ext]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
CNF
  "$openssl_bin" req -x509 -newkey rsa:2048 -nodes -days 3650 -config "$d/openssl.cnf" \
    -keyout "$d/key.pem" -out "$d/cert.pem" >"$d/req.out" 2>&1 || { cat "$d/req.out" >&2; return 1; }
  if ! p12_export "$d" "$pw"; then
    case $("$openssl_bin" version 2>&1) in
      OpenSSL\ [3-9]*) p12_export "$d" "$pw" -legacy || { cat "$d/p12.err" >&2; return 1; } ;;
      *) cat "$d/p12.err" >&2; return 1 ;;
    esac
  fi
  # shellcheck disable=SC2086
  security import "$d/id.p12" ${KEYCHAIN:+-k "$KEYCHAIN"} -P "$pw" -T /usr/bin/codesign >"$d/import.out" 2>&1 \
    || { cat "$d/import.out" >&2; return 1; }
  if [ -n "${HARK_KEYCHAIN_PASSWORD:-}" ] && [ -n "$KEYCHAIN" ]; then
    security set-key-partition-list -S apple-tool:,apple: -s -k "$HARK_KEYCHAIN_PASSWORD" "$KEYCHAIN" >/dev/null 2>&1 || true
  fi
  return 0
}

designated_requirement() {
  codesign -d -r- "$1" 2>&1 | sed -n 's/^\(# \)\{0,1\}designated => //p'
}

sign_with() {
  id=$1
  app=$2
  # shellcheck disable=SC2086
  sign() { codesign --force --sign "$id" ${KEYCHAIN:+--keychain "$KEYCHAIN"} "$@"; }
  helper="$app/Contents/Helpers/Hark Settings.app"
  if [ -d "$helper" ]; then
    find "$helper" -depth \( -name '*.framework' -o -name '*.dylib' -o -name '*.xpc' \) | while IFS= read -r p; do
      sign "$p" || exit 1
    done || return 1
    sign --identifier dev.dewansh.hark.settings "$helper" || return 1
  fi
  for bin in hark-worker hark-rs hark-agent; do
    [ -f "$app/Contents/MacOS/$bin" ] && { sign "$app/Contents/MacOS/$bin" || return 1; }
  done
  sign --identifier dev.dewansh.hark "$app" || return 1
  codesign --verify --deep --strict "$app"
}

hash=$(identity_hash || true)
if [ -z "$hash" ]; then
  say "creating the local signing identity \"$IDENTITY\""
  if create_identity; then hash=$(identity_hash || true); else warn "could not create the signing identity (openssl and security output above)"; fi
fi

signed=0
if [ -n "$hash" ]; then
  say "signing with \"$IDENTITY\" (keeps your permissions across updates)"
  if sign_with "$hash" "$new"; then
    signed=1
  else
    warn "signing with the local identity failed"
  fi
fi
if [ "$signed" -eq 0 ]; then
  warn "UPDATE SIGNING IS NOT SET UP"
  warn "Hark is being signed ad-hoc, so macOS treats every update as a different app."
  warn "Microphone, Input Monitoring and Accessibility will look switched on in System Settings"
  warn "but stop working, and macOS will ask again after each update."
  warn "To fix it, fix the error above (if any) and run this installer again."
  sign_with - "$new" || die "ad-hoc signing failed"
  if ! { mkdir -p "$CACHE" && : >"$CACHE/signing-adhoc"; }; then warn "could not leave the signing marker"; fi
else
  rm -f "$CACHE/signing-adhoc"
fi

old_dr=
[ -d "$APP_DIR/Hark.app" ] && old_dr=$(designated_requirement "$APP_DIR/Hark.app")
new_dr=$(designated_requirement "$new")

say "stopping Hark"
osascript -e 'tell application "Hark" to quit' >/dev/null 2>&1 || true
osascript -e 'tell application "Hark Settings" to quit' >/dev/null 2>&1 || true
sleep 1
pkill -x hark-agent 2>/dev/null || true
pkill -x hark-worker 2>/dev/null || true

say "installing to $APP_DIR/Hark.app"
mkdir -p "$APP_DIR"
rm -rf "$APP_DIR/Hark.app"
ditto "$new" "$APP_DIR/Hark.app"
xattr -dr com.apple.quarantine "$APP_DIR/Hark.app" 2>/dev/null || true

say "registering Hark as a login item"
"$APP_DIR/Hark.app/Contents/MacOS/hark-agent" --register-login-item || warn "could not register the login item; enable it in Hark Settings"

if [ -n "$old_dr" ] && [ "$old_dr" != "$new_dr" ]; then
  say "Hark's signature changed; macOS will ask for Microphone, Input Monitoring and Accessibility once more. After this, updates keep them."
  for svc in Accessibility ListenEvent Microphone; do
    "${HARK_TCCUTIL:-tccutil}" reset "$svc" "$BUNDLE_ID" >/dev/null 2>&1 || warn "could not reset $svc permission"
  done
fi

if [ "$after_update" -eq 1 ]; then
  if ! { mkdir -p "$CACHE" && : >"$CACHE/after-update"; }; then warn "could not leave the after-update marker"; fi
fi

if [ "$open_after" -eq 1 ]; then
  open "$APP_DIR/Hark.app"
fi
say "done: $("$APP_DIR/Hark.app/Contents/MacOS/hark-agent" --version)"
say "Look for the Hark icon in your menu bar"
