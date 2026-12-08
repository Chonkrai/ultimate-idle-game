# Build a portable Windows zip: osu-idle.exe + skin/
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

Write-Host "Building release..."
cargo build --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$Dist = Join-Path $Root "release-dist\osu-idle"
Remove-Item -Recurse -Force (Join-Path $Root "release-dist") -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $Dist | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $Dist "skin") | Out-Null

Copy-Item (Join-Path $Root "target\release\osu-idle.exe") (Join-Path $Dist "osu-idle.exe") -Force
Copy-Item (Join-Path $Root "assets\skin\*") (Join-Path $Dist "skin\") -Force
Copy-Item (Join-Path $Root "README.md") (Join-Path $Dist "README.md") -Force

$Zip = Join-Path $Root "release-dist\osu-idle-windows.zip"
if (Test-Path $Zip) { Remove-Item $Zip -Force }
Compress-Archive -Path (Join-Path $Dist "*") -DestinationPath $Zip -Force

Write-Host "Packed: $Zip"
Get-Item $Zip | Format-List FullName, Length
