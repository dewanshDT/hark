# Asserts every Hark Windows binary carries Hark's icon and version info, and writes the icons as PNGs.
# usage: pwsh scripts/check-windows-resources.ps1 -Files a.exe,b.exe -Version 0.6.0-beta.2 -Out icons [-FlutterIcon other.ico] (default: scripts/fixtures, Flutter's stock icon)
param(
  [Parameter(Mandatory)][string[]]$Files,
  [Parameter(Mandatory)][string]$Version,
  [string]$Out = 'icons',
  [string]$FlutterIcon = ''
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$hark = (Resolve-Path (Join-Path $here '..\app\windows\runner\resources\app_icon.ico')).Path
if (-not $FlutterIcon) { $FlutterIcon = Join-Path $here 'fixtures\flutter-default-app_icon.ico' }
New-Item -ItemType Directory -Force $Out | Out-Null

function Get-PixelData([System.Drawing.Icon]$icon) {
  $bmp = New-Object System.Drawing.Bitmap 32, 32
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.Clear([System.Drawing.Color]::White)
  $g.DrawIcon($icon, (New-Object System.Drawing.Rectangle 0, 0, 32, 32))
  $g.Dispose()
  $px = New-Object 'System.Collections.Generic.List[int]'
  for ($y = 0; $y -lt 32; $y++) { for ($x = 0; $x -lt 32; $x++) { $c = $bmp.GetPixel($x, $y); $px.Add($c.R); $px.Add($c.G); $px.Add($c.B) } }
  , $px.ToArray()
}
function Get-Diff($a, $b) {
  $s = 0
  for ($i = 0; $i -lt $a.Length; $i++) { $s += [math]::Abs($a[$i] - $b[$i]) }
  $s / $a.Length
}

$harkPx = Get-PixelData (New-Object System.Drawing.Icon $hark, 32, 32)
$flutterPx = $null
if ($FlutterIcon -and (Test-Path $FlutterIcon)) { $flutterPx = Get-PixelData (New-Object System.Drawing.Icon $FlutterIcon, 32, 32) }
else { Write-Warning 'Flutter default icon not found; skipping the not-Flutter comparison' }

$bad = @()
foreach ($f in $Files) {
  $path = (Resolve-Path $f).Path
  $name = Split-Path -Leaf $path
  $vi = [System.Diagnostics.FileVersionInfo]::GetVersionInfo($path)
  "{0}: ProductName='{1}' Company='{2}' Description='{3}' FileVersion='{4}' ProductVersion='{5}'" -f $name, $vi.ProductName, $vi.CompanyName, $vi.FileDescription, $vi.FileVersion, $vi.ProductVersion
  if ($vi.ProductName.Trim() -ne 'Hark') { $bad += "$name ProductName is '$($vi.ProductName)'" }
  if ($vi.CompanyName.Trim() -ne 'Dewansh Singh Thakur') { $bad += "$name CompanyName is '$($vi.CompanyName)'" }
  if (-not $vi.FileDescription) { $bad += "$name has no FileDescription" }
  $core = ($Version -split '[-+]')[0]
  if (-not ($vi.ProductVersion -like "$core*")) { $bad += "$name ProductVersion '$($vi.ProductVersion)' does not start with $core" }
  if ($name -notlike '*.exe') { continue }
  $icon = [System.Drawing.Icon]::ExtractAssociatedIcon($path)
  $png = Join-Path $Out ([IO.Path]::GetFileNameWithoutExtension($name) + '.png')
  $icon.ToBitmap().Save($png, [System.Drawing.Imaging.ImageFormat]::Png)
  $px = Get-PixelData $icon
  $dh = Get-Diff $px $harkPx
  $msg = "{0}: icon diff vs Hark {1:N1}" -f $name, $dh
  if ($flutterPx) {
    $df = Get-Diff $px $flutterPx
    $msg += ", vs Flutter default {0:N1}" -f $df
    if ($df -le $dh) { $bad += "$name icon looks like Flutter's default" }
  }
  $msg
  if ($dh -gt 25) { $bad += "$name icon does not match Hark's (diff $dh)" }
}
if ($bad) { $bad | ForEach-Object { Write-Error $_ -ErrorAction Continue }; throw 'Windows resource check failed' }
'all Windows resources OK'
