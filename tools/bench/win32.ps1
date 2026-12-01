# Shared Win32 P/Invoke declarations for the baseline scripts.
#
# Dot-source this instead of redeclaring the same user32 entry points in every
# script:
#
#   . (Join-Path $PSScriptRoot "..\win32.ps1")
#
# All coordinates used by these helpers are client-relative physical pixels.

if (-not ("MqttcWin32" -as [type])) {
    Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class MqttcWin32 {
    [DllImport("user32.dll", SetLastError=true, CharSet=CharSet.Unicode)]
    public static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")]
    public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")]
    public static extern bool GetClientRect(IntPtr h, out RECT rect);
    [DllImport("user32.dll")]
    public static extern bool ClientToScreen(IntPtr h, ref POINT pt);
    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")]
    public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    [DllImport("user32.dll")]
    public static extern bool SetProcessDPIAware();
    public struct RECT { public int Left, Top, Right, Bottom; }
    public struct POINT { public int X, Y; }
}
"@
}

function Initialize-Win32 {
    # Match physical-pixel coordinates on a scaled display; without this Windows
    # virtualises ClientToScreen and clicks land in the wrong place.
    [MqttcWin32]::SetProcessDPIAware() | Out-Null
}

function Find-WindowByTitle([string]$Title) {
    # PowerShell marshals $null as "" for a [string] parameter, which FindWindow
    # treats as a class-name filter; pass a real NULL instead.
    $handle = [MqttcWin32]::FindWindow([NullString]::Value, $Title)
    if ($handle -eq [IntPtr]::Zero) { throw "window '$Title' not found" }
    return $handle
}
