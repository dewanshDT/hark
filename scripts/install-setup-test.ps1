# CI check for the Inno setup.exe. usage: pwsh scripts/install-setup-test.ps1 -Setup <setup.exe> -Zip <zip>
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Zip)
$ErrorActionPreference = 'Stop'
$Setup = (Resolve-Path $Setup).Path
$Zip = (Resolve-Path $Zip).Path
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$script = Join-Path $here 'install.ps1'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Hark'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$uninstallRoot = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$lnk = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Hark.lnk'
$cache = Join-Path ([IO.Path]::GetTempPath()) 'hark-cache'
$env:HARK_CACHE_DIR = $cache

function Check($ok, $msg) { if (-not $ok) { throw "FAIL: $msg" } else { Write-Host "ok: $msg" } }
function AgentRunning { [bool](Get-Process hark-agent -ErrorAction SilentlyContinue) }
function HarkEntries { @(Get-ChildItem $uninstallRoot | Where-Object { (Get-ItemProperty $_.PSPath).DisplayName -eq 'Hark' }) }
function Run-Proc($file, $argv) {
  $p = Start-Process -FilePath $file -ArgumentList $argv -Wait -PassThru
  if ($p.ExitCode -ne 0) { throw "$file exited with $($p.ExitCode)" }
}

Write-Host '--- silent install'
Run-Proc $Setup '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
foreach ($f in 'hark-agent.exe', 'hark-worker.exe', 'hark-rs.exe', 'install.ps1', 'VERSION', 'unins000.exe', 'settings\hark_settings.exe', 'settings\hark_ffi.dll') {
  Check (Test-Path (Join-Path $dir $f)) "installed $f"
}
Check ((Get-ItemProperty $run).Hark -eq "`"$dir\hark-agent.exe`" --login") 'Run key'
Check (Test-Path $lnk) 'Start Menu shortcut'
$entries = HarkEntries
Check ($entries.Count -eq 1) "one Apps and features entry ($($entries.PSChildName -join ','))"
Check ($entries[0].PSChildName -eq 'Hark_is1') 'entry is Hark_is1'
$ver = (Get-Content (Join-Path $dir 'VERSION') -Raw).Trim()
Check ((Get-ItemProperty $entries[0].PSPath).DisplayVersion -eq $ver) "DisplayVersion is $ver"
Check ((Get-FileHash (Join-Path $dir 'install.ps1')).Hash -eq (Get-FileHash $script).Hash) 'installed install.ps1 is the repo one'
Start-Process (Join-Path $dir 'hark-agent.exe')
Start-Sleep -Seconds 5
Check (AgentRunning) 'agent starts'

Write-Host '--- setup again over a running agent'
Run-Proc $Setup '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
Check (-not (AgentRunning)) 'running agent was closed'
Check ((HarkEntries).Count -eq 1) 'still one entry'

Write-Host '--- in-app update over the setup install'
Set-ItemProperty (Join-Path $uninstallRoot 'Hark_is1') -Name DisplayVersion -Value '0.0.0-old'
Start-Process (Join-Path $dir 'hark-agent.exe')
Start-Sleep -Seconds 4
Check (AgentRunning) 'agent running before the update'
$installed = Join-Path $dir 'install.ps1'
$log = Join-Path ([IO.Path]::GetTempPath()) 'inapp.log'
$savedModulePath = $env:PSModulePath
$env:PSModulePath = [Environment]::GetEnvironmentVariable('PSModulePath', 'Machine')
$p = Start-Process powershell.exe "-NoProfile -ExecutionPolicy Bypass -File `"$installed`" -ZipPath `"$Zip`" -AfterUpdate" -Wait -PassThru -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$env:PSModulePath = $savedModulePath
Get-Content $log, "$log.err" -ErrorAction SilentlyContinue | Out-Host
if ($p.ExitCode -ne 0) { throw "installed install.ps1 exited with $($p.ExitCode)" }
Start-Sleep -Seconds 4
Check (AgentRunning) 'agent relaunched after the update'
Check (-not (Test-Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Hark')) 'no legacy Hark entry'
$entries = HarkEntries
Check ($entries.Count -eq 1) 'still one entry after the update'
Check ((Get-ItemProperty $entries[0].PSPath).DisplayVersion -eq $ver) 'DisplayVersion updated'
Check ((Get-ItemProperty $entries[0].PSPath).UninstallString -like '*unins000.exe*') 'uninstaller still Inno'
Check (Test-Path (Join-Path $dir 'unins000.exe')) 'unins000.exe survived the update'
Check (Test-Path (Join-Path $cache 'after-update')) 'after-update marker written'

Write-Host '--- silent uninstall with purge'
$roaming = Join-Path $env:APPDATA 'Hark'
New-Item -ItemType Directory -Force (Join-Path $roaming 'data') | Out-Null
Run-Proc (Join-Path $dir 'unins000.exe') '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /PURGE'
Start-Sleep -Seconds 2
Check (-not (Test-Path $dir)) 'install dir removed'
Check (-not (AgentRunning)) 'agent stopped'
Check (-not (Test-Path $lnk)) 'shortcut removed'
Check ($null -eq (Get-ItemProperty $run -Name Hark -ErrorAction SilentlyContinue)) 'Run key removed'
Check ((HarkEntries).Count -eq 0) 'no Apps and features entry'
Check (-not (Test-Path $roaming)) 'data purged'

Write-Host '--- setup over a script install keeps one entry, then uninstalls via the entry'
& $script -ZipPath $Zip -NoStart
Check ((HarkEntries).Count -eq 1) 'script install: one entry'
Run-Proc $Setup '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
$entries = HarkEntries
Check ($entries.Count -eq 1) 'setup over script install: one entry'
Check ($entries[0].PSChildName -eq 'Hark_is1') 'legacy entry replaced by Hark_is1'
Run-Proc (Join-Path $dir 'unins000.exe') '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
Check (-not (Test-Path $dir)) 'install dir removed'
Check ((HarkEntries).Count -eq 0) 'no entry left'
Write-Host 'setup.exe checks passed'
