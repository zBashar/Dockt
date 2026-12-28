# Whole-screen pictures of every look, dark and light, on a dark and on a light desktop picture, at a large screen
# size: the bar and dock at rest, Alt+Tab, the quick controls and the search, four to a sheet. They go into the log
# as text: LOOK <name> <base64 jpeg>. Nothing is checked here; the pictures are looked at.
param([string]$Exe = ".\Dockt.exe", [int]$Part = 0, [int]$Parts = 1)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  // DEVMODEW as plain bytes: its size stands at 68, what is set at 72, width and height at 172 and 176.
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string d, int n, byte[] m);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] m, uint f);
  static byte[] Mode() { var m = new byte[220]; m[68] = 220; return m; }
  public static int[][] Sizes() {
    var all = new System.Collections.Generic.List<int[]>();
    for (int n = 0; ; n++) { var m = Mode(); if (!EnumDisplaySettingsW(null, n, m)) break; int w = BitConverter.ToInt32(m, 172), h = BitConverter.ToInt32(m, 176); if (!all.Exists(s => s[0] == w && s[1] == h)) all.Add(new int[] { w, h }); }
    return all.ToArray();
  }
  public static int Size(int w, int h) { var m = Mode(); BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsW(m, 0); }
}
"@
function Key($k, $up = $false) { [L]::keybd_event($k, 0, $(if ($up) { 2 } else { 0 }), [UIntPtr]::Zero); Start-Sleep -Milliseconds 120 }
function Tap($k) { Key $k; Key $k $true }
function Bar { [L]::FindWindowW("Dockt", [NullString]::Value) }
# The largest screen size this machine lets itself be set to, up to 2560x1440.
$sizes = @([L]::Sizes() | Sort-Object { $_[0] * $_[1] } -Descending)
"sizes: $(($sizes | ForEach-Object { "$($_[0])x$($_[1])" }) -join ' ')"
foreach ($size in $sizes) { if ($size[0] -le 2560 -and [L]::Size($size[0], $size[1]) -eq 0) { break } }
Start-Sleep 3
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
"screen $($screen.Width)x$($screen.Height)"
function Grab {
  $b = New-Object Drawing.Bitmap $screen.Width, $screen.Height
  $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose(); $b
}
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Say($name, $b) {
  $q = New-Object Drawing.Imaging.EncoderParameters 1
  $q.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 82L
  $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $q)
  "LOOK $name " + [Convert]::ToBase64String($m.ToArray())
}
# Four whole screens on one sheet.
function Sheet($name, $four) {
  # At full size while the screen is small (the test machine's stays at 1024x768), at half size on a large one.
  $part = if ($screen.Width -gt 1400) { 2 } else { 1 }
  $w = [int]($screen.Width / $part); $h = [int]($screen.Height / $part)
  $b = New-Object Drawing.Bitmap ($w * 2), ($h * 2)
  $g = [Drawing.Graphics]::FromImage($b); $g.InterpolationMode = "HighQualityBicubic"
  foreach ($n in 0..3) { if ($four[$n]) { $g.DrawImage($four[$n], ($n % 2) * $w, [Math]::Floor($n / 2) * $h, $w, $h) } }
  $g.Dispose(); Say $name $b
}
# The two desktop pictures: a dark one with a little red light, as dark photos are, and a light one.
function Paper($dark) {
  $b = New-Object Drawing.Bitmap $screen.Width, $screen.Height
  $g = [Drawing.Graphics]::FromImage($b)
  $r = New-Object Drawing.Rectangle 0, 0, $screen.Width, $screen.Height
  if ($dark) {
    $brush = New-Object Drawing.Drawing2D.LinearGradientBrush $r, ([Drawing.Color]::FromArgb(44, 50, 54)), ([Drawing.Color]::FromArgb(6, 7, 9)), 90.
    $g.FillRectangle($brush, $r)
    $g.SmoothingMode = "AntiAlias"
    $g.FillEllipse((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(20, 22, 26))), [int]($screen.Width * 0.22), [int]($screen.Height * 0.36), [int]($screen.Width * 0.56), [int]($screen.Height * 0.24))
    $g.FillRectangle((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(255, 40, 90))), [int]($screen.Width * 0.58), [int]($screen.Height * 0.52), [int]($screen.Width * 0.06), 10)
    $g.FillRectangle((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(150, 20, 60))), [int]($screen.Width * 0.58), [int]($screen.Height * 0.9), [int]($screen.Width * 0.05), 40)
  } else {
    $brush = New-Object Drawing.Drawing2D.LinearGradientBrush $r, ([Drawing.Color]::FromArgb(196, 222, 246)), ([Drawing.Color]::FromArgb(250, 244, 232)), 90.
    $g.FillRectangle($brush, $r)
    $g.SmoothingMode = "AntiAlias"
    $g.FillEllipse((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(255, 214, 150))), [int]($screen.Width * 0.6), [int]($screen.Height * 0.3), [int]($screen.Height * 0.3), [int]($screen.Height * 0.3))
  }
  $g.Dispose()
  $file = "$PWD\paper-$([int]$dark).bmp"; $b.Save($file, [Drawing.Imaging.ImageFormat]::Bmp); $b.Dispose()
  [L]::SystemParametersInfoW(20, 0, $file, 3) | Out-Null; Start-Sleep 3
}
$env:DOCKT_FOLDER = "$PWD\own-looks"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
$env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"
# Ordinary windows for Alt+Tab, away from the middle so that the desktop picture stays in sight.
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
"A short note." | Set-Content "$PWD\Note.txt"; Start-Process notepad "$PWD\Note.txt"; Start-Process explorer "$env:USERPROFILE\Pictures"; Start-Process mspaint
Start-Sleep 6
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2
$looks = "Mac", "Liquid", "Island", "Windows", "Aero", "Midnight", "Terminal", "Kashkool", "Wallpaper", "Pure black", "Pure white", "Frosted", "GNOME", "Plasma", "Tiling"
$looks = @(0..($looks.Count - 1) | Where-Object { $_ % $Parts -eq $Part } | ForEach-Object { $looks[$_] })
foreach ($paper in 1, 0) {
  Paper ([bool]$paper)
  foreach ($look in $looks) {
    # On the light picture only the looks that let it through are looked at again.
    if (-not $paper -and $look -notin "Mac", "Liquid", "Island", "Frosted", "Windows", "Aero", "Midnight") { continue }
    foreach ($dark in 1, 0) {
      [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=0`r`nlook=$look`r`ndark=$dark`r`ndock=1`r`nmore=date,weather,moon$(if ($look -in "GNOME", "Plasma", "Tiling") { ",desktops`r`nleft=desktops" })`r`ntown=Riyadh`r`n")
      Start-Process $Exe; foreach ($n in 1..30) { Start-Sleep -Milliseconds 500; if ((Bar) -ne [IntPtr]::Zero) { break } }; Start-Sleep 4
      [L]::SetCursorPos([int]($screen.Width * 0.3), [int]($screen.Height * 0.7)) | Out-Null
      $four = @($null, $null, $null, $null)
      $four[0] = Grab
      Key 0x12; Tap 0x09; Start-Sleep -Milliseconds 1500; $four[1] = Grab; Tap 0x1B; Key 0x12 $true; Start-Sleep 1
      Key 0x5B; Tap 0x41; Key 0x5B $true; Start-Sleep 2; $four[2] = Grab; Tap 0x1B; Start-Sleep 1
      Tap 0x5B; Start-Sleep 1; Tap 0x4E; Tap 0x4F; Start-Sleep 2; $four[3] = Grab; Tap 0x1B; Start-Sleep 1
      $name = "$($look -replace ' ', '')-$(if ($dark) { 'dark' } else { 'light' })-on-$(if ($paper) { 'dark' } else { 'light' })"
      Sheet $name $four
      if ($look -eq "Mac") { Say "$name-rest" $four[0]; Say "$name-alt-tab" $four[1] }
      $four | ForEach-Object { if ($_) { $_.Dispose() } }
      [L]::PostMessageW((Bar), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
      foreach ($n in 1..20) { Start-Sleep -Milliseconds 300; if (-not (Get-Process Dockt -ErrorAction SilentlyContinue)) { break } }
      Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
    }
  }
}
"looks done"
