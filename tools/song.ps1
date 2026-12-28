# The pill of the song: when nothing plays there is nothing of it left on the bar, in every look and however it ended.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class S {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
}
"@
$fails = 0
function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
$env:DOCKT_FOLDER = "$PWD\own-song"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"
New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $wide = 400
function Bar { [S]::FindWindowW("Dockt", [NullString]::Value) }
function Song($n) { [S]::PostMessageW((Bar), 0x8044, [IntPtr]$n, [IntPtr]::Zero) | Out-Null }
function Pill { $f = "$env:DOCKT_FOLDER\state.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [S]::PostMessageW((Bar), 0x8006, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; foreach ($n in 1..20) { if (Test-Path $f) { break }; Start-Sleep -Milliseconds 100 }; Start-Sleep -Milliseconds 100; [int]("$(Get-Content $f | Where-Object { $_ -match '^pill ' })" -replace "pill ", "") }
function Middle { $b = New-Object Drawing.Bitmap $wide, 46; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen([int](($screen.Width - $wide) / 2), 0, 0, 0, $b.Size); $g.Dispose(); $b }
# How many points differ, by more than a breath.
function Apart($a, $b) { $n = 0; for ($y = 0; $y -lt 46; $y += 1) { for ($x = 0; $x -lt $wide; $x += 1) { $p = $a.GetPixel($x, $y); $q = $b.GetPixel($x, $y); if ([Math]::Abs($p.R - $q.R) + [Math]::Abs($p.G - $q.G) + [Math]::Abs($p.B - $q.B) -gt 24) { $n++ } } }; $n }
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Say($name, $b) { $q = New-Object Drawing.Imaging.EncoderParameters 1; $q.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 88L; $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $q); "LOOK $name " + [Convert]::ToBase64String($m.ToArray()) }
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1; [S]::SetCursorPos(300, 500) | Out-Null
$looks = "Island", "Windows", "Mac", "Liquid", "Frosted", "Aero", "Midnight", "Pure black", "Pure white", "Wallpaper", "Terminal", "Kashkool", "GNOME", "Plasma", "Tiling"
$sheet = New-Object Drawing.Bitmap ($wide * 3), (46 * $looks.Count); $g = [Drawing.Graphics]::FromImage($sheet); $row = 0
foreach ($look in $looks) {
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=0`r`nlook=$look`r`ndock=1`r`ncursors=0`r`npill_rest=1`r`n")
  $p = Start-Process $Exe -PassThru; foreach ($n in 1..40) { Start-Sleep -Milliseconds 300; if ((Bar) -ne [IntPtr]::Zero) { break } }; Start-Sleep 4
  $with = Middle; $there = Pill; Song 0; Start-Sleep 1; $none = Middle
  Check ($there -gt 0 -and (Apart $with $none) -gt 100 -and (Pill) -eq 0) "${look}: with a song the pill is there ($there wide), without one it is gone"
  Song 1; Start-Sleep -Milliseconds 1500; Song 0; Start-Sleep -Milliseconds 700; $b = Middle; $n = Apart $b $none; Check ($n -eq 0 -and (Pill) -eq 0) "${look}: the song ends: $n points left"
  Song 1; Start-Sleep -Milliseconds 1500; Song 2; Start-Sleep -Milliseconds 2600; $b = Middle; $n = Apart $b $none; Check ($n -eq 0 -and (Pill) -eq 0) "${look}: paused, the player still open: $n points left"
  $g.DrawImage($with, 0, $row * 46); $g.DrawImage($none, $wide, $row * 46); $g.DrawImage($b, $wide * 2, $row * 46); $row++
  foreach ($k in 1..6) { Song 1; Start-Sleep -Milliseconds 90; Song 0; Start-Sleep -Milliseconds 70; Song 3; Start-Sleep -Milliseconds 60; Song 2; Start-Sleep -Milliseconds 50 }; Song 0; Start-Sleep -Milliseconds 800
  $b = Middle; $n = Apart $b $none; Check ($n -eq 0 -and (Pill) -eq 0) "${look}: started and stopped quickly, then nothing: $n points left"
  foreach ($k in 1..4) { Song 0; Start-Sleep -Milliseconds 70; Song 3; Start-Sleep -Milliseconds 90 }; Start-Sleep 1; Check ((Pill) -gt 0) "${look}: and with a song at the end the pill is there"
  if ($look -in "Island", "Mac", "Terminal") {
    $strip = New-Object Drawing.Bitmap $wide, (46 * 14); $t = [Drawing.Graphics]::FromImage($strip); Start-Sleep -Milliseconds 2500; Song 0
    $all = foreach ($k in 0..13) { Middle; Start-Sleep -Milliseconds 12 }; $k = 0; foreach ($b in $all) { $t.DrawImage($b, 0, 46 * $k++) }; $t.Dispose(); Say "song-leaves-$look" $strip
  }
  [S]::PostMessageW((Bar), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; $p.WaitForExit(8000) | Out-Null; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 300
}
$g.Dispose(); Say "song" $sheet
"$fails failed"
exit $(if ($fails) { 1 } else { 0 })
