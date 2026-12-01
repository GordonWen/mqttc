# Drive the un-instrumented Slint baseline through its window.
#
# Historical baseline tooling: the reference binary accepts no CLI parameters,
# so baseline.ps1 pins its window to a known position and clicks a coordinate
# relative to the window client area. Verify the offsets once per resolution /
# DPI (shot.ps1) and pass them in.
#
#   .\uia-click.ps1 -Title "mqttc" -X 763 -Y 46           # click "Connect"
#   .\uia-click.ps1 -Title "mqttc" -X 763 -Y 46 -Move 0,0 -Size 1360,860
param(
    [string]$Title = "mqttc",
    [int]$X = 0,
    [int]$Y = 0,
    [string]$Move = "",
    [string]$Size = ""
)

$ErrorActionPreference = "Stop"

. (Join-Path $PSScriptRoot "..\win32.ps1")
Initialize-Win32

$handle = Find-WindowByTitle $Title

if ($Move -and $Size) {
    $move = $Move.Split(","); $size = $Size.Split(",")
    [MqttcWin32]::SetWindowPos($handle, [IntPtr]::Zero, [int]$move[0], [int]$move[1], [int]$size[0], [int]$size[1], 0x0040) | Out-Null
    Start-Sleep -Milliseconds 300
}

[MqttcWin32]::SetForegroundWindow($handle) | Out-Null
Start-Sleep -Milliseconds 200
$point = New-Object MqttcWin32+POINT
$point.X = $X; $point.Y = $Y
[MqttcWin32]::ClientToScreen($handle, [ref]$point) | Out-Null
[MqttcWin32]::SetCursorPos($point.X, $point.Y) | Out-Null
Start-Sleep -Milliseconds 100
[MqttcWin32]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)  # left down
[MqttcWin32]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)  # left up
Write-Host "clicked ($X,$Y) in '$Title'"
