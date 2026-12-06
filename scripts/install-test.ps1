# CI check for install.ps1 against a built zip. usage: pwsh scripts/install-test.ps1 -Zip Hark-<v>-windows-x64.zip
param([Parameter(Mandatory)][string]$Zip)
$ErrorActionPreference = 'Stop'
$Zip = (Resolve-Path $Zip).Path
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$script = Join-Path $here 'install.ps1'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Hark'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$lnk = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Hark.lnk'
$env:HARK_CACHE_DIR = Join-Path $env:RUNNER_TEMP 'hark-cache'
if (-not $env:RUNNER_TEMP) { $env:HARK_CACHE_DIR = Join-Path ([IO.Path]::GetTempPath()) 'hark-cache' }

function Check($ok, $msg) { if (-not $ok) { throw "FAIL: $msg" } else { Write-Host "ok: $msg" } }
function AgentRunning { [bool](Get-Process hark-agent -ErrorAction SilentlyContinue) }

Write-Host '--- fresh install, no start'
& $script -ZipPath $Zip -NoStart
foreach ($f in 'hark-agent.exe', 'hark-worker.exe', 'hark-rs.exe', 'install.ps1', 'VERSION', 'settings\hark_settings.exe', 'settings\flutter_windows.dll', 'settings\hark_ffi.dll', 'settings\vcruntime140.dll') {
  Check (Test-Path (Join-Path $dir $f)) "installed $f"
}
$runValue = (Get-ItemProperty $run).Hark
Check ($runValue -eq "`"$dir\hark-agent.exe`" --login") "Run key is $runValue"
Check (Test-Path $lnk) 'Start Menu shortcut'
Check (Test-Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Hark') 'Apps and features entry'
$ver = (Get-Content (Join-Path $dir 'VERSION') -Raw).Trim()
$cli = (& (Join-Path $dir 'hark-rs.exe') --version) -join ' '
Check ($cli -like "*$ver*") "hark-rs --version ($cli) matches VERSION ($ver)"
Check (-not (Test-Path (Join-Path $dir 'hark-agent.exe:Zone.Identifier'))) 'no Mark of the Web'

Write-Host '--- reinstall over a running agent, as the updater does'
$p = Start-Process (Join-Path $dir 'hark-agent.exe') -PassThru
Start-Sleep -Seconds 4
Check (AgentRunning) 'agent running before the update'
& $script -ZipPath $Zip -AfterUpdate
Start-Sleep -Seconds 4
Check (AgentRunning) 'agent relaunched after the update'
Check (Test-Path (Join-Path $env:HARK_CACHE_DIR 'after-update')) 'after-update marker written'
Check ((Get-ItemProperty $run).Hark -eq $runValue) 'Run key kept'

Write-Host '--- a user who turned autostart off keeps it off on update'
Remove-ItemProperty $run -Name Hark
& $script -ZipPath $Zip -NoStart
Check ($null -eq (Get-ItemProperty $run -Name Hark -ErrorAction SilentlyContinue)) 'Run key not re-added'

Write-Host '--- bad checksum is refused'
$bad = Join-Path ([IO.Path]::GetTempPath()) 'bad'
New-Item -ItemType Directory -Force $bad | Out-Null
Copy-Item $Zip $bad
$badZip = Join-Path $bad (Split-Path $Zip -Leaf)
Set-Content "$badZip.sha256" ('0' * 64)
$failed = $false
try { & $script -ZipPath $badZip -NoStart } catch { $failed = $true }
Check $failed 'checksum mismatch aborts'

Write-Host '--- uninstall via iex with env vars'
$data = Join-Path $env:APPDATA 'Hark'
New-Item -ItemType Directory -Force $data | Out-Null
$env:HARK_UNINSTALL = '1'; $env:HARK_PURGE = '1'
Invoke-Expression (Get-Content $script -Raw)
Remove-Item Env:HARK_UNINSTALL, Env:HARK_PURGE
Check (-not (Test-Path $dir)) 'install dir removed'
Check (-not (AgentRunning)) 'agent stopped'
Check (-not (Test-Path $lnk)) 'shortcut removed'
Check (-not (Test-Path $data)) 'data purged'
Check ($null -eq (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Hark' -ErrorAction SilentlyContinue)) 'uninstall entry removed'
Write-Host 'install.ps1 checks passed'
