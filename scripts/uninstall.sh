#!/bin/sh
# Removes Hark. Options: --purge (also delete config, models, history, logs),
# --remove-identity (delete the "Hark Local Signing" certificate), --yes (no prompts), --help.
# Env: HARK_APP_DIR (default /Applications), HARK_KEYCHAIN (default login keychain).
set -eu

IDENTITY="Hark Local Signing"
APP_DIR=${HARK_APP_DIR:-/Applications}
KEYCHAIN=${HARK_KEYCHAIN:-}
purge=0
identity=0
yes=0

for a in "$@"; do
  case $a in
    --purge) purge=1 ;;
    --remove-identity) identity=1 ;;
    --yes|-y) yes=1 ;;
    -h|--help) sed -n '2,4p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option: $a" >&2; exit 1 ;;
  esac
done

ask() {
  [ "$yes" -eq 1 ] && return 0
  printf '%s [y/N] ' "$1"
  read -r reply </dev/tty || return 1
  case $reply in y|Y|yes) return 0 ;; *) return 1 ;; esac
}

osascript -e 'tell application "Hark" to quit' >/dev/null 2>&1 || true
osascript -e 'tell application "Hark Settings" to quit' >/dev/null 2>&1 || true
sleep 1
pkill -x hark-agent 2>/dev/null || true
pkill -x hark-worker 2>/dev/null || true

if [ -x "$APP_DIR/Hark.app/Contents/MacOS/hark-agent" ]; then
  "$APP_DIR/Hark.app/Contents/MacOS/hark-agent" --unregister-login-item >/dev/null 2>&1 || true
fi
rm -rf "$APP_DIR/Hark.app"
echo "removed $APP_DIR/Hark.app"

tccutil reset All dev.dewansh.hark >/dev/null 2>&1 || true
tccutil reset All dev.dewansh.hark.settings >/dev/null 2>&1 || true

rm -rf "$HOME/Library/Preferences/dev.dewansh.hark.settings.plist" \
  "$HOME/Library/Saved Application State/dev.dewansh.hark.settings.savedState" \
  "$HOME/Library/Caches/dev.dewansh.hark.settings"

if [ "$purge" -eq 1 ] && ask "Delete Hark config, models, history and logs?"; then
  rm -rf "$HOME/Library/Application Support/Hark" "$HOME/Library/Application Support/dev.dewansh.hark" \
    "$HOME/Library/Logs/Hark" "$HOME/Library/Caches/Hark" "$HOME/Library/Preferences/dev.dewansh.hark.plist"
  echo "removed Hark data"
fi

if [ "$purge" -eq 0 ]; then
  echo "kept your config, models, history and logs in ~/Library (run again with --purge to delete them)"
fi

if [ "$identity" -eq 1 ] || { [ "$yes" -eq 0 ] && ask "Also remove the \"$IDENTITY\" signing identity?"; }; then
  # shellcheck disable=SC2086
  while security delete-identity -c "$IDENTITY" $KEYCHAIN >/dev/null 2>&1; do :; done
  echo "removed the signing identity"
fi
