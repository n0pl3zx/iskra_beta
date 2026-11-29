param([string]$Path = "D:\Messenger\target\release\iskra.exe")
$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class ResEnum {
    public delegate bool EnumProc(IntPtr h, IntPtr t, IntPtr name, IntPtr p);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr LoadLibraryEx(string p, IntPtr h, uint f);
    [DllImport("kernel32.dll")] public static extern bool EnumResourceTypes(IntPtr h, EnumProc cb, IntPtr p);
    [DllImport("kernel32.dll")] public static extern bool EnumResourceNames(IntPtr h, IntPtr t, EnumProc cb, IntPtr p);
    [DllImport("kernel32.dll")] public static extern bool FreeLibrary(IntPtr h);
    public static string TypeName(IntPtr t) { return t.ToInt64() < 65536 ? ("#" + t.ToInt64()) : Marshal.PtrToStringUni(t); }
    public static string Name(IntPtr n) { return n.ToInt64() < 65536 ? ("#" + n.ToInt64()) : Marshal.PtrToStringUni(n); }
}
"@
$h = [ResEnum]::LoadLibraryEx($Path, [IntPtr]::Zero, 0x00000002)
if ($h -eq [IntPtr]::Zero) { throw "load failed" }
$types = New-Object System.Collections.ArrayList
$cbType = [ResEnum+EnumProc]{ param($m,$t,$p)
  $names = New-Object System.Collections.ArrayList
  $cbName = [ResEnum+EnumProc]{ param($mm,$tt,$nn,$pp)
    [void]$names.Add([ResEnum]::Name($nn)); return $true
  }
  [void][ResEnum]::EnumResourceNames($m, $t, $cbName, [IntPtr]::Zero)
  [void]$types.Add(([ResEnum]::TypeName($t) + ': ' + ($names -join ',')))
  return $true
}
[void][ResEnum]::EnumResourceTypes($h, $cbType, [IntPtr]::Zero)
[void][ResEnum]::FreeLibrary($h)
$types
