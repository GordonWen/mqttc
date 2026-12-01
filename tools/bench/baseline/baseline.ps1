# Measure the reference Slint binary, which accepts no CLI flags.
#
# Historical baseline tooling: this only exists to reproduce the cross-framework
# comparison recorded in docs/BENCHMARK.md. The shipped client is measured by
# tools\bench\run-all.ps1 instead; keep this script unchanged unless the Slint
# reference binary is rebuilt.
#
# The un-instrumented baseline is driven through its window: the script pins
# the window to a fixed client area, clicks "Connect" (and, for S4, "Timed"),
# then samples with the same sampler.ps1 used for the new apps.
#
# Prerequisite: a broker must already be listening on -Port. Start them the way
# run-all.ps1 does, with the same port map:
#
#   cargo build --release -p mqttc-test-broker
#   target\release\mqttc-test-broker.exe --port 1883 --prepare 200   # S2 retained
#   target\release\mqttc-test-broker.exe --port 1884                 # S1 / S4 idle
#   target\release\mqttc-test-broker.exe --port 1885 --stream 10     # S3 stream
#
#   .\baseline.ps1 -Scenario s1 -Runs 3 -Port 1884
#   .\baseline.ps1 -Scenario s2 -Runs 3 -Port 1883
#   .\baseline.ps1 -Scenario s3 -Runs 3 -Port 1885
#   .\baseline.ps1 -Scenario s4 -Runs 3 -Port 1884 -TimedX 1228 -TimedY 756
#
# -ClickX/-ClickY and -TimedX/-TimedY are **client-relative physical pixels**;
# re-verify them with shot.ps1 after changing the window size or display DPI.
#
# Results append to the same bench\out\summary.csv as run-all.ps1, so a baseline
# row set can be compared directly against an iced row set.
param(
    [string]$Exe = "dist\baseline-slint\mqttc.exe",
    [ValidateSet("s1", "s2", "s3", "s4")][string]$Scenario = "s2",
    [int]$Runs = 3,
    [int]$Port = 1883,
    [int]$ClickX = 1522,
    [int]$ClickY = 47,
    [int]$TimedX = -1,
    [int]$TimedY = -1,
    [string]$Title = "mqttc",
    [string]$Config = "tools\bench\fixtures\mqttc.json",
    [string]$OutDir = "bench\out",
    [string]$WinSize = "1712,1109"
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "..\win32.ps1")
Initialize-Win32
$root = Resolve-Path (Join-Path $PSScriptRoot "..\..\..")
Set-Location $root
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

if (-not (Test-Path $Exe)) { throw "missing $Exe" }
$exeFull = (Resolve-Path $Exe).Path
$exeDir = Split-Path -Parent $exeFull

# One config per run: the baseline always reads mqttc.json next to the exe.
function Write-Fixture([int]$p) {
    $cfg = Get-Content $Config -Raw | ConvertFrom-Json
    $cfg.connections[0].port = "$p"
    $json = $cfg | ConvertTo-Json -Depth 12
    $path = Join-Path $exeDir "mqttc.json"
    [IO.File]::WriteAllText($path, $json, (New-Object System.Text.UTF8Encoding($false)))
}

function Wait-Window([int]$timeoutMs = 15000) {
    $deadline = (Get-Date).AddMilliseconds($timeoutMs)
    while ((Get-Date) -lt $deadline) {
        $handle = [MqttcWin32]::FindWindow([NullString]::Value, $Title)
        if ($handle -ne [IntPtr]::Zero) { return $handle }
        Start-Sleep -Milliseconds 200
    }
    throw "window '$Title' not found"
}

function Pin-Window([IntPtr]$handle) {
    $size = $WinSize.Split(",")
    [MqttcWin32]::SetWindowPos($handle, [IntPtr]::Zero, 0, 0, [int]$size[0], [int]$size[1], 0x0040) | Out-Null
    [MqttcWin32]::SetForegroundWindow($handle) | Out-Null
    Start-Sleep -Milliseconds 400
}

function Click-At([int]$x, [int]$y) {
    & (Join-Path $PSScriptRoot "uia-click.ps1") -Title $Title -X $x -Y $y | Out-Null
    Start-Sleep -Milliseconds 500
}

$sampler = Join-Path $PSScriptRoot "..\sampler.ps1"
$summary = Join-Path $OutDir "summary.csv"

for ($run = 1; $run -le $Runs; $run++) {
    $label = "slint-$Scenario-run$run"
    Write-Fixture $Port
    $p = Start-Process -FilePath $exeFull -WorkingDirectory $exeDir -PassThru
    try {
        Start-Sleep -Seconds 2
        $window = Wait-Window
        Pin-Window $window

        if ($Scenario -eq "s1") {
            Start-Sleep -Seconds 1
            & $sampler -ProcessId $p.Id -Label "$label-2s" -Seconds 1 -IntervalMs 250 -Csv $summary | Out-Null
            Start-Sleep -Seconds 2
            & $sampler -ProcessId $p.Id -Label "$label-5s" -Seconds 1 -IntervalMs 250 -Csv $summary | Out-Null
            Start-Sleep -Seconds 24
            & $sampler -ProcessId $p.Id -Label "$label-30s" -Seconds 5 -IntervalMs 1000 -Csv $summary | Out-Null
        } else {
            Click-At $ClickX $ClickY
            if ($Scenario -eq "s4") {
                if ($TimedX -lt 0 -or $TimedY -lt 0) { throw "s4 needs -TimedX/-TimedY (client pixels)" }
                Start-Sleep -Seconds 2
                Click-At $TimedX $TimedY
            }
            Start-Sleep -Seconds 5
            & $sampler -ProcessId $p.Id -Label $label -Seconds 60 -IntervalMs 1000 -Csv $summary | Out-Null
        }
    } finally {
        if (-not $p.HasExited) {
            $p.CloseMainWindow() | Out-Null
            if (-not $p.WaitForExit(5000)) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
        }
        Start-Sleep -Seconds 1
    }
    Write-Host "done $label"
}
