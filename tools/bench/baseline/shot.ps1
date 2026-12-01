# Capture the client area of a window to a PNG, for locating click targets once.
#
# Historical baseline tooling: used to re-measure the Slint reference window
# after a resolution or DPI change (see baseline.ps1).
#
#   .\shot.ps1 -Title "mqttc" -Out bench\out\baseline.png
#   .\shot.ps1 -Title "mqttc" -Out shot.png      # bare name lands in $PWD
#
# Coordinates in the saved image are client-relative physical pixels, the same
# space that `uia-click.ps1 -X -Y` expects.
param(
    [string]$Title = "mqttc",
    [string]$Out = "bench\out\baseline.png"
)

# A failed CopyFromScreen would otherwise still save an all-black PNG and print
# a success line, which is worse than failing: the click coordinates measured
# from it would be wrong.
$ErrorActionPreference = "Stop"

. (Join-Path $PSScriptRoot "..\win32.ps1")
Initialize-Win32
Add-Type -AssemblyName System.Drawing

$handle = Find-WindowByTitle $Title

$rect = New-Object MqttcWin32+RECT
[MqttcWin32]::GetClientRect($handle, [ref]$rect) | Out-Null
$origin = New-Object MqttcWin32+POINT
[MqttcWin32]::ClientToScreen($handle, [ref]$origin) | Out-Null

$width = $rect.Right - $rect.Left
$height = $rect.Bottom - $rect.Top
if ($width -le 0 -or $height -le 0) { throw "empty client rect" }

# Resolve against $PWD before the file exists: Resolve-Path would throw, and a
# bare filename has no parent directory to create.
$outFull = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
$dir = Split-Path -Parent $outFull
if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }

$bmp = New-Object System.Drawing.Bitmap($width, $height)
$graphics = [System.Drawing.Graphics]::FromImage($bmp)
$graphics.CopyFromScreen($origin.X, $origin.Y, 0, 0, $bmp.Size)
$graphics.Dispose()
$bmp.Save($outFull, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()

"client {0}x{1} at screen {2},{3} -> {4}" -f $width, $height, $origin.X, $origin.Y, $outFull
