# Installing Hark

Hark is for Apple silicon Macs on macOS 13 or later. The repo is private, so the installer needs
access: either `gh auth login` (GitHub CLI), or a token in `HARK_TOKEN` that can read `dewanshDT/hark`.

```sh
gh api repos/dewanshDT/hark/contents/scripts/install.sh -H 'Accept: application/vnd.github.raw' | sh
# or, with a token
curl -fsSL -H "Authorization: Bearer $HARK_TOKEN" -H 'Accept: application/vnd.github.raw' \
  https://api.github.com/repos/dewanshDT/hark/contents/scripts/install.sh | HARK_TOKEN=$HARK_TOKEN sh
```

Pin a release with `sh install.sh --version 1.0.0`.

## What the script does

1. Downloads the latest release zip and checks its sha256.
2. Creates a self-signed code-signing certificate, "Hark Local Signing", in your login keychain the first
   time (a one-off). It re-signs every install with it, so macOS keeps your permission grants across updates.
   If that fails it falls back to an ad-hoc signature and warns you.
3. Quits a running Hark, replaces `/Applications/Hark.app`, clears the quarantine flag.
4. Registers Hark as a login item and opens it.

## Permissions to grant

Hark asks on first run, in System Settings > Privacy & Security:
Microphone, Input Monitoring (for the fn key) and Accessibility (to type into the focused app).

## Update

Run the install command again.

## Uninstall

```sh
sh scripts/uninstall.sh            # removes the app and resets its permissions
sh scripts/uninstall.sh --purge    # also deletes config, models, history and logs (asks first)
sh scripts/uninstall.sh --remove-identity   # also deletes the signing certificate
```
