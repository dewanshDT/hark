# Installing Hark

Hark is for Apple silicon Macs on macOS 13 or later.

```sh
curl -fsSL https://raw.githubusercontent.com/dewanshDT/hark/main/scripts/install.sh | sh
```

Pin a release:

```sh
curl -fsSL https://raw.githubusercontent.com/dewanshDT/hark/main/scripts/install.sh | sh -s -- --version 1.0.0
```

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

From inside Hark: open Hark Settings > About. Hark checks GitHub for a new release when it starts and
once a day (turn that off with **Check automatically**, or `[updates] auto_check = false` in
`config.toml`), and shows "Hark X is available" there and in the menu bar. Press **Update** to download it,
then **Restart and update**. Hark verifies the download's sha256, replaces itself with the same install
script, re-signs it with "Hark Local Signing" so your permissions are kept, and reopens on the About page.
It never downloads or installs without you pressing the button, and only talks to github.com. The log is
`~/Library/Logs/Hark/update.log`.

In-app updating needs the "Hark Local Signing" certificate, which the install command above creates the
first time. If you have not run it yet (or removed the certificate), Hark asks you to run it once.

The install command still works at any time: run it again to update or to repair an install.

## Troubleshooting

**Permissions are on in System Settings but Hark says they're off.** Hark was signed ad-hoc, so macOS
no longer recognises it after an update. Run the install command above in Terminal: it creates the
signing certificate if it's missing, re-signs Hark with it, and resets the three permissions once.
macOS then asks for Microphone, Input Monitoring and Accessibility one more time, and updates keep them
after that. Settings > About shows a notice while update signing isn't set up.

If the installer prints "could not create the signing identity", the openssl and security output above
that line says why. The installer uses `/usr/bin/openssl`; a newer Homebrew openssl writes certificate
files that macOS can't import, which the installer works around.

## Uninstall

```sh
curl -fsSL https://raw.githubusercontent.com/dewanshDT/hark/main/scripts/uninstall.sh | sh
```

Add `-s -- --purge` to also delete config, models, history and logs (asks first), or `-s -- --remove-identity`
to also delete the signing certificate. From a clone, run `sh scripts/uninstall.sh [--purge] [--remove-identity]`.
