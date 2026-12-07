# Installing Hark

Hark runs on Apple silicon Macs (macOS 13 or later) and, as a beta, on 64-bit Windows 10 (1803+) and 11.
Windows instructions are at the end of this file.

## macOS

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
Microphone and Accessibility (to hear the shortcut and type into the focused app).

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
signing certificate if it's missing, re-signs Hark with it, and resets the permissions once.
macOS then asks for Microphone and Accessibility one more time, and updates keep them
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

## Windows (beta)

Windows 10 version 1803 or later, or Windows 11, 64-bit (x64). Hark for Windows is a pre-release for now, so the
installer needs `-Pre`. No admin rights needed.

**Option 1: the installer.** Download `Hark-<version>-windows-x64-setup.exe` from the
[latest release](https://github.com/dewanshDT/hark/releases) and double-click it. One click on Install; the
"Start Hark when Windows starts" box is checked by default, and "Launch Hark" is offered at the end.

**Option 2: PowerShell.**

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/dewanshDT/hark/main/scripts/install.ps1))) -Pre
```

Pin a version: `... -Version 0.6.0-beta.1` (add `-Pre` only when you want the newest pre-release).
Once a stable release has a Windows build, the plain `irm https://raw.githubusercontent.com/dewanshDT/hark/main/scripts/install.ps1 | iex`
installs it.

What it does:

1. Downloads the release zip and checks its sha256.
2. Stops a running Hark, unpacks to `%LOCALAPPDATA%\Programs\Hark` and removes the "downloaded from the internet" mark.
3. Adds Hark to Start with Windows (`HKCU\...\Run`, started with `--login` so it stays quiet), creates a
   Start Menu shortcut and an Apps and features entry.
4. Starts Hark. Look for its icon in the tray (click the ^ by the clock if it is hidden). Hold **Right Ctrl** and talk.

Hark is open source under the [MIT license](LICENSE) (see also [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)). Windows builds are not code-signed yet; signing through SignPath Foundation is pending, see the [Code signing policy](README.md#code-signing-policy). If SmartScreen says "Windows protected your PC" when you open the setup file or when
Hark starts, click **More info**, then **Run anyway**.

Both options install the same files to the same place, and Apps and features shows a single Hark entry either way.
Uninstalling from Apps and features asks whether to delete your settings, history and models too.

Files:

| What | Where |
|---|---|
| Program | `%LOCALAPPDATA%\Programs\Hark` (`hark-agent.exe`, `hark-worker.exe`, `hark-rs.exe`, `settings\`, `VERSION`) |
| Settings, vocabulary | `%APPDATA%\Hark\config` |
| History, downloaded models | `%APPDATA%\Hark\data` |
| Sockets, cache, logs | `%LOCALAPPDATA%\Hark` |

Update: from Hark Settings > About, the same way as on the Mac. A beta install is offered newer betas and stable
releases; a stable install never sees a pre-release. Re-running the install command also updates.

Uninstall (asks before deleting your settings, history and models; add `-Purge` to delete them without asking
or `-KeepData` to keep them):

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/dewanshDT/hark/main/scripts/install.ps1))) -Uninstall
```

or use Apps and features, or `powershell -File "%LOCALAPPDATA%\Programs\Hark\install.ps1" -Uninstall`.

Known limits: Hark cannot type into windows running as administrator, or into the UAC and lock screens
(Windows blocks input from a normal program there); some full-screen games and remote-desktop sessions do not
deliver the shortcut; the microphone must be allowed under Settings > Privacy & security > Microphone.
