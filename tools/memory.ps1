# What Dockt keeps in memory: after the start, at rest, with everything opened once, and a while later.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class M {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
}
"@
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $middle = [int]($screen.Width / 2); "screen $($screen.Width)x$($screen.Height)"
$env:DOCKT_QUIET = "1"
function Find($c) { [M]::FindWindowW($c, [NullString]::Value) }
function Post($c, $m, $w = 0) { [M]::PostMessageW((Find $c), $m, [IntPtr]$w, [IntPtr]::Zero) | Out-Null }
function Key($k) { [M]::keybd_event($k, 0, 0, [UIntPtr]::Zero); [M]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }
function Weigh($when) {
  $f = "$env:DOCKT_FOLDER\memory.txt"; Remove-Item $f -ErrorAction SilentlyContinue; Post "Dockt" 0x8006
  foreach ($n in 1..60) { Start-Sleep -Milliseconds 100; if ((Test-Path $f) -and (Get-Item $f).Length) { break } }
  "---- $when"; Get-Content $f -ErrorAction SilentlyContinue
}
foreach ($look in "Liquid Glass", "Windows") {
  $env:DOCKT_FOLDER = "$PWD\own-memory-$($look[0])"; $env:KASHKOOL_STYLE = "$PWD\own-memory-style"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nlook=$look`r`ndark=1`r`ndock=1`r`nmore=date,weather`r`n"); "======== $look"
  [M]::SetCursorPos(300, 600) | Out-Null; Start-Process $Exe; foreach ($n in 1..40) { Start-Sleep -Milliseconds 300; if ((Find "DocktNotch") -ne [IntPtr]::Zero) { break } }; Start-Sleep 3
  Weigh "just started"; Start-Sleep 100; Weigh "at rest, the names of the files are gathered"
  foreach ($round in 1..2) {
    [M]::SetCursorPos($middle, 14) | Out-Null; [M]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep 2; Weigh "the notch is open ($round)"; [M]::SetCursorPos(300, 600) | Out-Null; [M]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep 2
    Post "DocktFind" 0x801E; Start-Sleep 2; Weigh "Start is open ($round)"; Key 0x1B; Start-Sleep 2
    foreach ($page in 0..9) { Post "DocktEdit" 0x803C $page; Start-Sleep -Milliseconds 900 }; Weigh "the settings are open ($round)"; Key 0x1B; Start-Sleep 1
    foreach ($n in 1..3) { [M]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); Key 0x09; Start-Sleep -Milliseconds 500; [M]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 400 }
    foreach ($k in 0xAF, 0xAE) { Key $k; Start-Sleep 1 }; Start-Sleep 3
    Weigh "everything opened and closed ($round)"
  }
  Start-Sleep 60; Weigh "a minute later"
  Post "Dockt" 0x10; Start-Sleep 4; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force
}
