# Builds Hark-<v>-windows-x64-setup.exe (+ .sha256) from a Hark-<v>-windows-x64.zip. usage: pwsh scripts/build-setup.ps1 -Zip <zip> [-OutDir .]
param([Parameter(Mandatory)][string]$Zip, [string]$OutDir = '.')
$ErrorActionPreference = 'Stop'
$Zip = (Resolve-Path $Zip).Path
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$iss = Join-Path $here '..\packaging\windows\hark.iss'
$OutDir = (New-Item -ItemType Directory -Force $OutDir).FullName

$iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) {
  choco install innosetup -y --no-progress | Out-Host
  $iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $iscc) { throw 'Inno Setup (ISCC.exe) not found' }

$sha = "$Zip.sha256"
if (Test-Path $sha) {
  $want = ((Get-Content $sha -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
  if ((Get-FileHash $Zip -Algorithm SHA256).Hash.ToLowerInvariant() -ne $want) { throw 'zip checksum mismatch' }
}

$src = Join-Path ([IO.Path]::GetTempPath()) ('hark-setup-src-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
Expand-Archive -LiteralPath $Zip -DestinationPath $src
Copy-Item -LiteralPath (Join-Path $here 'install.ps1') -Destination (Join-Path $src 'install.ps1') -Force
$version = (Get-Content (Join-Path $src 'VERSION') -Raw).Trim()
$num = if ($version -match '^(\d+)\.(\d+)\.(\d+)') { "$($Matches[1]).$($Matches[2]).$($Matches[3]).0" } else { '0.0.0.0' }
& $iscc "/DAppVersion=$version" "/DNumVersion=$num" "/DSourceDir=$src" "/O$OutDir" $iss | Out-Host
if ($LASTEXITCODE -ne 0) { throw "ISCC failed with $LASTEXITCODE" }
Remove-Item -Recurse -Force $src

$name = "Hark-$version-windows-x64-setup.exe"
$out = Join-Path $OutDir $name
if (-not (Test-Path $out)) { throw "missing $out" }
$hash = (Get-FileHash $out -Algorithm SHA256).Hash.ToLower()
Set-Content -NoNewline -Path "$out.sha256" -Value "$hash  $name`n"
Get-Item $out | ForEach-Object { "setup: {0:N1} MB" -f ($_.Length / 1MB) }
if ($env:GITHUB_OUTPUT) { "setup=$out" >> $env:GITHUB_OUTPUT }
