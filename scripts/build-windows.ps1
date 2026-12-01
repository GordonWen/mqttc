# Build mqttc-iced for local benchmark and size runs. This is NOT a release asset:
# release packages come from scripts\release-windows.ps1 (Windows) and
# scripts\package-unix.sh (Linux / macOS, used by CI).
#
#   powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1 -Size
#
# Output (dist\ is ignored by .gitignore):
#   dist\mqttc-iced.exe        release build, the binary tools\bench samples
#   dist\mqttc-iced-size.exe   extra release-size build, for size comparisons
#   dist\baseline-slint\       reference binary, copied from 参考实现\ when present
param(
    [switch]$Size
)

$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $root
$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force -Path $dist | Out-Null

$app = "mqttc-iced"
Write-Host "== release $app"
cargo build --release -p $app
$exe = Join-Path $root "target\release\$app.exe"
if (-not (Test-Path $exe)) { throw "missing $exe" }
Copy-Item $exe (Join-Path $dist "$app.exe") -Force

if ($Size) {
    Write-Host "== release-size $app"
    cargo build --profile release-size -p $app
    $exe = Join-Path $root "target\release-size\$app.exe"
    Copy-Item $exe (Join-Path $dist "$app-size.exe") -Force
    "{0} (size profile)  {1:N1} MB" -f $app, ((Get-Item $exe).Length / 1MB) | Write-Host
}

# Baseline: copy the untouched reference binary (never modify the source tree).
# The reference tree is kept locally and is not published, so skip when absent.
$refExe = Join-Path $root "参考实现\dist\mqttc.exe"
$baseline = Join-Path $dist "baseline-slint"
if (Test-Path $refExe) {
    New-Item -ItemType Directory -Force -Path $baseline | Out-Null
    Copy-Item $refExe (Join-Path $baseline "mqttc.exe") -Force
    Copy-Item (Join-Path $root "assets\NOTICE.md") (Join-Path $baseline "NOTICE.md") -Force -ErrorAction SilentlyContinue
} else {
    Write-Host "skip baseline: 参考实现\dist\mqttc.exe not present"
}

Get-ChildItem $dist -Filter "*.exe" | Sort-Object Length | Format-Table Name, @{n = "MB"; e = { [math]::Round($_.Length / 1MB, 1) } }
