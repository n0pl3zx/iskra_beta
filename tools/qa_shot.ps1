param(
    [string]$Theme = "iskra",
    [string]$Out = "D:\Messenger\versions\design_preview\qa.png",
    [string]$Mode = "main"
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class WinShot {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
}
"@
[WinShot]::SetProcessDPIAware() | Out-Null
$env:ISKRA_QA_THEME = $Theme
$env:ISKRA_DATA = "D:\Messenger\testdata\qa"
if ($Mode -eq "login") { Remove-Item Env:ISKRA_QA_DEMO -ErrorAction SilentlyContinue } else { $env:ISKRA_QA_DEMO = "1" }
if ($Mode -eq "settings") { $env:ISKRA_QA_SETTINGS = "1" }
if ($Mode -eq "profile") { $env:ISKRA_QA_PROFILE = "1" }
if ($Mode -eq "profileedit") { $env:ISKRA_QA_PROFILE_EDIT = "1" }
if ($Mode -eq "loginphone") { $env:ISKRA_QA_LOGIN_PHONE = "1" }
New-Item -ItemType Directory -Force (Split-Path $Out) | Out-Null
$p = Start-Process -FilePath "D:\Messenger\target\release\iskra.exe" -PassThru
Start-Sleep -Milliseconds 2200
$p.Refresh(); $h = $p.MainWindowHandle
if ($h -eq [IntPtr]::Zero) { Start-Sleep -Milliseconds 1500; $p.Refresh(); $h = $p.MainWindowHandle }
if ($h -eq [IntPtr]::Zero) { $p.Kill(); throw "no window" }
[WinShot]::ShowWindow($h, 9) | Out-Null
[WinShot]::SetForegroundWindow($h) | Out-Null
Start-Sleep -Milliseconds 500
$cr = New-Object WinShot+RECT
[WinShot]::GetClientRect($h, [ref]$cr) | Out-Null
$pt = New-Object WinShot+POINT
[WinShot]::ClientToScreen($h, [ref]$pt) | Out-Null
$w = $cr.Right - $cr.Left; $hgt = $cr.Bottom - $cr.Top
$bmp = New-Object System.Drawing.Bitmap $w, $hgt
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($pt.X, $pt.Y, 0, 0, $bmp.Size)
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
$p.CloseMainWindow() | Out-Null
Start-Sleep -Milliseconds 400
if (-not $p.HasExited) { $p.Kill() }
Write-Output ("saved " + $Out + " " + $w + "x" + $hgt)
