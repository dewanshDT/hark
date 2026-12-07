<#
.SYNOPSIS
  Hark installer for Windows 10 (1803+) / 11, x64. Idempotent: run it again to update.

.DESCRIPTION
  irm https://raw.githubusercontent.com/dewanshDT/hark/main/scripts/install.ps1 | iex
  & ([scriptblock]::Create((irm https://raw.githubusercontent.com/dewanshDT/hark/main/scripts/install.ps1))) -Pre
  & ([scriptblock]::Create((irm https://raw.githubusercontent.com/dewanshDT/hark/main/scripts/install.ps1))) -Uninstall

  Piped into iex it cannot take parameters, so these environment variables work too:
  HARK_VERSION, HARK_PRE=1, HARK_INSTALL_DIR, HARK_ZIP, HARK_NO_START=1, HARK_UNINSTALL=1, HARK_PURGE=1.

.PARAMETER Version   Install this release (for example 0.6.0-beta.1) instead of the newest.
.PARAMETER Pre       Include pre-releases when picking the newest release.
.PARAMETER ZipPath   Install from a local Hark-<v>-windows-x64.zip (its .sha256 beside it is checked).
.PARAMETER InstallDir Where to install; default %LOCALAPPDATA%\Programs\Hark.
.PARAMETER NoStart   Do not start Hark afterwards.
.PARAMETER AfterUpdate Used by Hark's own updater: reopens Settings on About.
.PARAMETER Uninstall Remove Hark.
.PARAMETER Purge     With -Uninstall: also delete settings, history and downloaded models, without asking.
.PARAMETER KeepData  With -Uninstall: keep settings, history and models, without asking.
#>
param(
  [string]$Version,
  [switch]$Pre,
  [string]$ZipPath,
  [string]$InstallDir,
  [switch]$NoStart,
  [switch]$AfterUpdate,
  [switch]$Uninstall,
  [switch]$Purge,
  [switch]$KeepData
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
try { [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12 } catch {}

function Say($m) { Write-Host "==> $m" }
function Warn($m) { Write-Host "warning: $m" -ForegroundColor Yellow }
function Die($m) { throw "error: $m" }
function EnvFlag($n) { $v = [Environment]::GetEnvironmentVariable($n); return [bool]($v -and $v -ne '0') }

$Repo = 'dewanshDT/hark'
$RunKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$UninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Hark_is1'
$LegacyUninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Hark'

if (-not $Version -and $env:HARK_VERSION) { $Version = $env:HARK_VERSION }
$Pre = $Pre.IsPresent -or (EnvFlag 'HARK_PRE')
if (-not $ZipPath -and $env:HARK_ZIP) { $ZipPath = $env:HARK_ZIP }
if (-not $InstallDir -and $env:HARK_INSTALL_DIR) { $InstallDir = $env:HARK_INSTALL_DIR }
$NoStart = $NoStart.IsPresent -or (EnvFlag 'HARK_NO_START')
$Uninstall = $Uninstall.IsPresent -or (EnvFlag 'HARK_UNINSTALL')
$Purge = $Purge.IsPresent -or (EnvFlag 'HARK_PURGE')
$DefaultDir = [IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Programs\Hark'))
if (-not $InstallDir) { $InstallDir = $DefaultDir }
$InstallDir = [IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
$IsDefaultDir = $InstallDir -eq $DefaultDir.TrimEnd('\')
$Version = "$Version" -replace '^v', ''
$Shortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Hark.lnk'
$CacheDir = if ($env:HARK_CACHE_DIR) { $env:HARK_CACHE_DIR } else { Join-Path $env:LOCALAPPDATA 'Hark\cache' }

if ($env:OS -ne 'Windows_NT') { Die 'Hark for Windows needs Windows' }
if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64' -and $env:PROCESSOR_ARCHITEW6432 -ne 'AMD64') { Die 'Hark needs 64-bit Windows on an x64 processor' }

function Stop-Hark {
  $procs = @(Get-Process -Name 'hark-agent', 'hark-worker', 'hark_settings', 'hark-rs' -ErrorAction SilentlyContinue | Where-Object {
      try { $_.Path -and $_.Path.StartsWith("$InstallDir\", [StringComparison]::OrdinalIgnoreCase) } catch { $false }
    })
  if ($procs.Count -eq 0) { return }
  Say 'stopping Hark'
  $procs | Stop-Process -Force -ErrorAction SilentlyContinue
  $procs | ForEach-Object { try { $null = $_.WaitForExit(5000) } catch {} }
}

function Remove-Tree($path) {
  for ($i = 0; $i -lt 5 -and (Test-Path -LiteralPath $path); $i++) {
    try { Remove-Item -LiteralPath $path -Recurse -Force -ErrorAction Stop } catch { Start-Sleep -Milliseconds 500 }
  }
  return -not (Test-Path -LiteralPath $path)
}

if ($Uninstall) {
  Stop-Hark
  Say 'removing the autostart entry, Start Menu shortcut and program files'
  if ($IsDefaultDir) {
    Remove-ItemProperty -Path $RunKey -Name 'Hark' -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $UninstallKey, $LegacyUninstallKey -Recurse -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $Shortcut -Force -ErrorAction SilentlyContinue
  }
  $self = $MyInvocation.MyCommand.Path
  if (-not (Remove-Tree $InstallDir)) {
    if ($self -and $self.StartsWith("$InstallDir\", [StringComparison]::OrdinalIgnoreCase)) {
      Start-Process -WindowStyle Hidden -FilePath cmd.exe -ArgumentList '/c', "ping -n 4 127.0.0.1 >nul & rmdir /s /q `"$InstallDir`""
    } else {
      Warn "could not remove $InstallDir completely; delete it by hand"
    }
  }
  $dataDirs = @((Join-Path $env:APPDATA 'Hark'), (Join-Path $env:LOCALAPPDATA 'Hark')) | Where-Object { Test-Path -LiteralPath $_ }
  if ($dataDirs) {
    $delete = $false
    if ($Purge) {
      $delete = $true
    } elseif (-not $KeepData -and [Environment]::UserInteractive) {
      Write-Host 'Hark keeps your settings, history, vocabulary and downloaded models in:'
      $dataDirs | ForEach-Object { Write-Host "  $_" }
      try { $delete = (Read-Host 'Delete them too? [y/N]') -match '^(y|yes)$' } catch { $delete = $false }
    }
    if ($delete) {
      foreach ($d in $dataDirs) { if (-not (Remove-Tree $d)) { Warn "could not remove $d" } }
      Say 'deleted your Hark data'
    } else {
      Say 'kept your Hark data'
    }
  }
  Say 'Hark is uninstalled'
  return
}

$work = Join-Path ([IO.Path]::GetTempPath()) ('hark-install-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Path $work | Out-Null
try {
  if ($ZipPath) {
    if (-not (Test-Path -LiteralPath $ZipPath)) { Die "no such file: $ZipPath" }
    $zip = Join-Path $work (Split-Path $ZipPath -Leaf)
    Copy-Item -LiteralPath $ZipPath -Destination $zip
    if (Test-Path -LiteralPath "$ZipPath.sha256") { Copy-Item -LiteralPath "$ZipPath.sha256" -Destination "$zip.sha256" }
  } else {
    $api = @{ 'User-Agent' = 'Hark-installer'; 'Accept' = 'application/vnd.github+json' }
    if ($Version) {
      $tag = "v$Version"
      Say "looking up Hark $Version"
    } else {
      if ($Pre) { Say 'looking up the newest release, pre-releases included' } else { Say 'looking up the latest release' }
      try { $releases = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases?per_page=30" -Headers $api }
      catch { Die "could not reach GitHub: $($_.Exception.Message)" }
      $pick = @($releases | Where-Object {
          -not $_.draft -and ($Pre -or -not $_.prerelease) -and
          @($_.assets | Where-Object { $_.name -like 'Hark-*-windows-x64.zip' }).Count -gt 0
        }) | Select-Object -First 1
      if (-not $pick) {
        if ($Pre) { Die 'no release has a Windows build yet' }
        Die 'no stable release has a Windows build yet. The Windows beta is a pre-release: add -Pre (see INSTALL.md)'
      }
      $tag = $pick.tag_name
    }
    $Version = $tag -replace '^v', ''
    $name = "Hark-$Version-windows-x64.zip"
    $base = "https://github.com/$Repo/releases/download/$tag"
    Say "downloading Hark $Version"
    $zip = Join-Path $work $name
    $ua = @{ 'User-Agent' = 'Hark-installer' }
    try { Invoke-WebRequest -UseBasicParsing -Uri "$base/$name" -OutFile $zip -Headers $ua }
    catch { Die "download of $name failed (is $tag a published release with a Windows build?)" }
    try { Invoke-WebRequest -UseBasicParsing -Uri "$base/$name.sha256" -OutFile "$zip.sha256" -Headers $ua }
    catch { Die "download of $name.sha256 failed" }
  }

  if (Test-Path -LiteralPath "$zip.sha256") {
    Say 'verifying sha256'
    $want = ((Get-Content -LiteralPath "$zip.sha256" -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
    $got = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($want -ne $got) { Die 'checksum mismatch' }
  } else {
    Warn 'no .sha256 file next to the zip; skipping checksum verification'
  }

  Say 'unpacking'
  $unpack = Join-Path $work 'unpack'
  Expand-Archive -LiteralPath $zip -DestinationPath $unpack -Force
  foreach ($f in 'hark-agent.exe', 'hark-worker.exe', 'hark-rs.exe', 'settings\hark_settings.exe', 'VERSION') {
    if (-not (Test-Path -LiteralPath (Join-Path $unpack $f))) { Die "the zip is missing $f" }
  }
  $newVersion = (Get-Content -LiteralPath (Join-Path $unpack 'VERSION') -Raw).Trim()

  $existed = Test-Path -LiteralPath (Join-Path $InstallDir 'hark-agent.exe')
  $hadRunKey = $null -ne (Get-ItemProperty -Path $RunKey -Name 'Hark' -ErrorAction SilentlyContinue)
  Stop-Hark
  $innoUninstall = (Get-ItemProperty -Path $UninstallKey -Name 'UninstallString' -ErrorAction SilentlyContinue).UninstallString -match 'unins\d+\.exe'
  $keepDir = Join-Path $work 'inno-uninstaller'
  if ($innoUninstall -and $IsDefaultDir) {
    New-Item -ItemType Directory -Path $keepDir | Out-Null
    Get-ChildItem -LiteralPath $InstallDir -Filter 'unins*' -File -ErrorAction SilentlyContinue | Copy-Item -Destination $keepDir
  }

  Say "installing to $InstallDir"
  New-Item -ItemType Directory -Path (Split-Path $InstallDir -Parent) -Force | Out-Null
  $aside = $null
  if (Test-Path -LiteralPath $InstallDir) {
    if (-not (Remove-Tree $InstallDir)) {
      $aside = "$InstallDir.old-" + [guid]::NewGuid().ToString('N').Substring(0, 6)
      Move-Item -LiteralPath $InstallDir -Destination $aside
    }
  }
  Move-Item -LiteralPath $unpack -Destination $InstallDir
  Get-ChildItem -LiteralPath $InstallDir -Recurse -File | Unblock-File -ErrorAction SilentlyContinue
  if ($aside) { $null = Remove-Tree $aside }
  if (Test-Path -LiteralPath $keepDir) { Copy-Item -Path (Join-Path $keepDir '*') -Destination $InstallDir -Force }

  $agent = Join-Path $InstallDir 'hark-agent.exe'
  if ($IsDefaultDir) {
    if (-not $existed -or $hadRunKey) {
      Say 'starting Hark with Windows'
      Set-ItemProperty -Path $RunKey -Name 'Hark' -Value "`"$agent`" --login"
    }
    $lnk = (New-Object -ComObject WScript.Shell).CreateShortcut($Shortcut)
    $lnk.TargetPath = $agent
    $lnk.WorkingDirectory = $InstallDir
    $lnk.IconLocation = "$agent,0"
    $lnk.Description = 'Hark: dictate anywhere'
    $lnk.Save()
    Remove-Item -LiteralPath $LegacyUninstallKey -Recurse -ErrorAction SilentlyContinue
    if ($innoUninstall) {
      Set-ItemProperty -Path $UninstallKey -Name 'DisplayVersion' -Value $newVersion
    } else {
      New-Item -Path $UninstallKey -Force | Out-Null
      $props = @{
        DisplayName     = 'Hark'
        DisplayVersion  = $newVersion
        InstallLocation = $InstallDir
        DisplayIcon     = $agent
        UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$(Join-Path $InstallDir 'install.ps1')`" -Uninstall"
      }
      foreach ($k in $props.Keys) { Set-ItemProperty -Path $UninstallKey -Name $k -Value $props[$k] }
      Set-ItemProperty -Path $UninstallKey -Name 'NoModify' -Value 1 -Type DWord
      Set-ItemProperty -Path $UninstallKey -Name 'NoRepair' -Value 1 -Type DWord
    }
  }

  if ($AfterUpdate) {
    New-Item -ItemType Directory -Path $CacheDir -Force | Out-Null
    New-Item -ItemType File -Path (Join-Path $CacheDir 'after-update') -Force | Out-Null
  }

  if (-not $NoStart) { Start-Process -FilePath $agent -WorkingDirectory $InstallDir }
  Say "done: Hark $newVersion"
  if (-not $NoStart) { Say 'Look for the Hark icon in the tray (click the ^ by the clock if it is hidden)' }
} finally {
  Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
