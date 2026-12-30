# Used on another screen, the notch goes up on the first and comes down there: search, the board, the sound and the
# language, with a clock on the other screen and without one. Afterwards every screen looks as it did before.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class M {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, byte[] m, IntPtr h, uint f, IntPtr l);
  public static int Size(string d, int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsExW(d, m, IntPtr.Zero, 1, IntPtr.Zero); }
  public static int Differ(byte[] a, byte[] b) { int n = 0; for (int i = 0; i + 2 < a.Length; i += 4) if (Math.Abs(a[i] - b[i]) + Math.Abs(a[i + 1] - b[i + 1]) + Math.Abs(a[i + 2] - b[i + 2]) > 60) n++; return n; }
}
"@
[M]::SetProcessDPIAware() | Out-Null
. "$PSScriptRoot\second.ps1"
$nul = [NullString]::Value; $none = [IntPtr]::Zero; $script:fails = 0
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
$l = New-WinUserLanguageList en-US; $l.Add("ar-SA"); Set-WinUserLanguageList $l -Force -ErrorAction SilentlyContinue
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
"sizes: $([M]::Size($other.DeviceName, 1920, 1080)) $([M]::Size([Windows.Forms.Screen]::PrimaryScreen.DeviceName, 1920, 1080))"; Start-Sleep 5
$code = [Windows.Forms.Screen].GetField("s_screens", "NonPublic,Static"); if ($code) { $code.SetValue($null, $null) }
$one = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $two = ([Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | Select-Object -First 1).Bounds; "first $one, second $two"
$w = 1000; $h = 760
function Part($s) { $b = New-Object Drawing.Bitmap $w, $h, ([Drawing.Imaging.PixelFormat]::Format32bppRgb); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($s.Left + [int](($s.Width - $w) / 2), $s.Top, 0, 0, $b.Size); $g.Dispose(); $b }
function Bytes($b, $high) { $d = $b.LockBits((New-Object Drawing.Rectangle 0, 0, $w, $high), 1, $b.PixelFormat); $o = New-Object byte[] ($d.Stride * $high); [Runtime.InteropServices.Marshal]::Copy($d.Scan0, $o, 0, $o.Length); $b.UnlockBits($d); , $o }
# Both screens side by side, moment by moment, each with its time.
function Follow($name, $ms) { $all = @(); $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { $all += , @($t.ElapsedMilliseconds, (Part $one), (Part $two)) }
  $pick = @($all); if ($pick.Count -gt 12) { $pick = 0..11 | ForEach-Object { , $all[[int]($_ * ($all.Count - 1) / 11)] } }
  $sheet = New-Object Drawing.Bitmap 1640, (250 * [Math]::Ceiling($pick.Count / 3)); $g = [Drawing.Graphics]::FromImage($sheet); $font = New-Object Drawing.Font "Segoe UI", 11; $n = 0
  foreach ($p in $pick) { $x = ($n % 3) * 547; $y = [int][Math]::Floor($n / 3) * 250; $g.DrawImage($p[1], $x, $y + 22, 268, 224); $g.DrawImage($p[2], $x + 272, $y + 22, 268, 224); $g.DrawString("$($p[0]) ms: first, second", $font, [Drawing.Brushes]::White, $x, $y); $n++ }
  $m = New-Object IO.MemoryStream; $sheet.Save($m, $jpeg, $null); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace '(..)', '$1.'); $all | ForEach-Object { $_[1].Dispose(); $_[2].Dispose() }; $g.Dispose(); $sheet.Dispose() }
function Key($k) { [M]::keybd_event($k, 0, 0, $none); [M]::keybd_event($k, 0, 2, $none) }
function Win { [M]::keybd_event(0x5B, 0, 1, $none); [M]::keybd_event(0x5B, 0, 3, $none) }
function Language { [M]::keybd_event(0x5B, 0, 1, $none); Key 0x20; [M]::keybd_event(0x5B, 0, 3, $none) }
function Check($good, $words) { if ($good) { "ok      $words" } else { "FAILED  $words"; $script:fails++ } }
foreach ($clock in 1, 0) {
  $env:DOCKT_FOLDER = "$PWD\travel$clock"; $env:KASHKOOL_STYLE = "$PWD\travel-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Mac`r`ndark=1`r`ndock=1`r`ncursors=0`r`nsecond=$clock`r`n"); $away = { [M]::SetCursorPos($two.Left + 960, $two.Top + 900) | Out-Null }; & $away; Start-Process $Exe; Start-Sleep 10
  $a = Bytes (Part $one) 60; $b = Bytes (Part $two) 60
  foreach ($way in "search", "sound", "language", "search on the first") {
    if ($way -eq "search on the first") { [M]::SetCursorPos($one.Left + 960, $one.Top + 900) | Out-Null; Start-Sleep -Milliseconds 300 }
    switch -wildcard ($way) { "search*" { Win } "sound" { Key 0xAF } "language" { Language } }
    Follow "clock$clock-$($way -replace ' ', '-')-comes" 900
    if ($way -like "search*") { Start-Sleep 1; Win; Follow "clock$clock-$($way -replace ' ', '-')-goes" 900 } else { Start-Sleep 3 }
    Start-Sleep 3
    # The minute may have turned meanwhile: a few points of the figures.
    $c = [M]::Differ($a, (Bytes (Part $one) 60)); $d = [M]::Differ($b, (Bytes (Part $two) 60)); Check ($c -lt 500 -and $d -lt 500) "clock on the other screen $clock, ${way}: afterwards both are as before ($c and $d points differ)"
  }
  [M]::PostMessageW([M]::FindWindowW("Dockt", $nul), 0x10, $none, $none) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
}
"$fails failed"; if ($fails) { exit 1 }
