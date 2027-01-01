# Every switch on the notch's board and on its page for the screen is pressed for real, on and off again, and what comes
# of it is asked of Windows, not of the switch. The night light in both of its ways, and after a new start.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("gdi32.dll")] static extern bool GetDeviceGammaRamp(IntPtr d, ushort[] r);
  [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
  public static string Ramp() { var r = new ushort[768]; return GetDeviceGammaRamp(GetDC(IntPtr.Zero), r) ? r[188] + " " + r[444] + " " + r[700] : "none"; }
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  public static int[] Where(IntPtr h) { R r; GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] m, uint f);
  public static int Size(int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsW(m, 0); }
  // How many points of each strip of 20 stand out from the one to their right: words, signs and pictures, no plain ground.
  public static int[] Strips(byte[] b, int stride, int w, int h) {
    var n = new int[w / 20]; for (int y = 4; y < h - 4; y += 2) for (int x = 0; x + 3 < n.Length * 20; x += 2) { int i = y * stride + x * 4, j = i + 8;
      if (Math.Abs(b[i] - b[j]) + Math.Abs(b[i + 1] - b[j + 1]) + Math.Abs(b[i + 2] - b[j + 2]) > 30) n[x / 20]++; } return n;
  }
}
"@
[L]::SetProcessDPIAware() | Out-Null; "size $([L]::Size(1920, 1080))"; Start-Sleep 3; $fails = 0; $none = [IntPtr]::Zero
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
$W = 1240; $H = 600; $X = 340; $b = New-Object Drawing.Bitmap $W, $H; $g = [Drawing.Graphics]::FromImage($b)
function Notch { [L]::FindWindowW("DocktNotch", [NullString]::Value) }
function Sheet { [L]::FindWindowW("DocktSheet", [NullString]::Value) }
function State { $f = "$env:DOCKT_FOLDER\notch.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW((Notch), 0x8069, $none, $none) | Out-Null; foreach ($n in 1..20) { Start-Sleep -Milliseconds 60; if (Test-Path $f) { break } }; Get-Content $f -ErrorAction SilentlyContinue }
function Look {
  $g.CopyFromScreen($X, 0, 0, 0, $b.Size); $k = $b.LockBits((New-Object Drawing.Rectangle 0, 0, $W, $H), "ReadOnly", "Format32bppArgb"); $all = New-Object byte[] ($k.Stride * $H)
  [Runtime.InteropServices.Marshal]::Copy($k.Scan0, $all, 0, $all.Length); $b.UnlockBits($k); , [L]::Strips($all, $k.Stride, $W, $H)
}
function Say($name) { $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $null); Write-Host ("LOOK $name " + [Convert]::ToBase64String($m.ToArray())) }
function Point($hit) { $z = (State) -match "zone .* $([regex]::Escape($hit))$" | Select-Object -First 1; if ($z) { $n = $z -split " "; , @([int](([int]$n[1] + [int]$n[3]) / 2), [int](([int]$n[2] + [int]$n[4]) / 2)) } }
function Click { [L]::mouse_event(2, 0, 0, 0, $none); [L]::mouse_event(4, 0, 0, 0, $none) }
function Escape { [L]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero); [L]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero) }

$env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; $env:DOCKT_CLOCK = "0:58:58"; New-Item -ItemType Directory -Force $env:KASHKOOL_STYLE | Out-Null
$paper = New-Object Drawing.Bitmap 1920, 1080; $p = [Drawing.Graphics]::FromImage($paper); $p.Clear([Drawing.Color]::FromArgb(70, 96, 130)); $p.Dispose(); $paper.Save("$PWD\plain.bmp", [Drawing.Imaging.ImageFormat]::Bmp); Set-ItemProperty "HKCU:\Control Panel\Desktop" WallPaper "$PWD\plain.bmp"; rundll32.exe user32.dll, UpdatePerUserSystemParameters 1, True
function Begin($name, $more) { $env:DOCKT_FOLDER = "$PWD\board-$name"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null; [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "dark=1`r`ndock=1`r`nseconds=1`r`ncursors=0`r`n$more"); (New-Object -ComObject Shell.Application).MinimizeAll(); [L]::SetCursorPos(300, 700) | Out-Null; Start-Process $Exe; Start-Sleep 9
  [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x8044, [IntPtr]1, $none) | Out-Null; Start-Sleep 1; Over }
function Over { [L]::SetCursorPos(960, 14) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); Start-Sleep -Milliseconds 2200 }
function End { [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, $none, $none) | Out-Null; Start-Sleep 2; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force }
function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
function Column($name) { $t = (State) -match "^time " | Select-Object -First 1; $n = $t -split " "; Check ($n.Count -gt 3 -and [double]$n[1] -le 257) "${name}: the time is $($n[1]) wide, $($n[2]) high: $t" }
function Sheets { $f = "$env:DOCKT_FOLDER\sheet.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW((Sheet), 0x8052, $none, $none) | Out-Null; foreach ($n in 1..20) { Start-Sleep -Milliseconds 60; if (Test-Path $f) { break } }; Get-Content $f -ErrorAction SilentlyContinue }
function Is($what) { $line = (State) -match "^switches " | Select-Object -First 1; if ($line -match " $what (\d)") { $Matches[1] } }
function At($p) { [L]::SetCursorPos($p[0], $p[1]) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); Start-Sleep -Milliseconds 300; Click; Start-Sleep -Milliseconds 1200 }
function Press($hit) { $p = Point $hit; if (-not $p) { Over; $p = Point $hit }; if ($p) { At $p } else { Check $false "${hit}: it is not there" } }
function PressIn($hit) { $z = (Sheets) -match "^zone $([regex]::Escape($hit)) " | Select-Object -First 1; if ($z) { $n = $z -split " "; $w = [L]::Where((Sheet)); At @(($w[0] + [int]$n[-2]), ($w[1] + [int]$n[-1])) } else { Check $false "${hit}: it is not on the page"; (Sheets) -match "^zone" | Select-Object -First 12 } }
function Dot { $g.CopyFromScreen($X, 500, 0, 0, (New-Object Drawing.Size 4, 4)); $c = $b.GetPixel(1, 1); "$($c.R) $($c.G) $($c.B)" }
$themes = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
foreach ($way in "", "1") {
  $env:DOCKT_WARM = $way; if (-not $way) { Remove-Item Env:DOCKT_WARM -ErrorAction SilentlyContinue }; $name = if ($way) { "as with HDR" } else { "plain" }
  Begin "turns$way" "look=Frosted`r`nboard=music+switches|calendar+notes|weather+moon/timer`r`n"; Look | Out-Null; Say "turns$way-before"; $ramp = [L]::Ramp(); "ramp at rest $ramp, a point $(Dot)"
  Press "Tile(4)"; $n = Is "night"; "${name}: way $n, ramp $([L]::Ramp()), a point $(Dot)"; Look | Out-Null; Say "turns$way-on"
  Check ($n -in "1", "2") "${name}: the night light goes on by its tile"; if ($way) { Check ($n -eq "2") "it is made with the colours of the whole picture" } elseif ($n -eq "1") { Check ([L]::Ramp() -ne $ramp) "the screen has other colours" }
  # A new start: as it was left.
  [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, $none, $none) | Out-Null; Start-Sleep 3; Check ([L]::Ramp() -eq $ramp) "${name}: Dockt gone, the colours are as before: $([L]::Ramp())"
  Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Process $Exe; Start-Sleep 7; Over; Check ((Is "night") -in "1", "2") "${name}: on again after a new start"
  Press "Tile(4)"; Check ((Is "night") -eq "0" -and [L]::Ramp() -eq $ramp) "${name}: off again, ramp $([L]::Ramp())"
  # The page for the screen.
  Press "Arrow(4)"; Look | Out-Null; Say "turns$way-page"; PressIn "Warm"; Check ((Is "night") -in "1", "2") "${name}: the night light goes on by the switch on the page"; Look | Out-Null; Say "turns$way-page-on"
  PressIn "Warmth(3)"; Check ((Is "night") -in "1", "2") "${name}: strong"; PressIn "Warm"; Check ((Is "night") -eq "0" -and [L]::Ramp() -eq $ramp) "${name}: and off"
  if (-not $way) {
    foreach ($n in 1..3) { $was = (Get-ItemProperty $themes).AppsUseLightTheme; PressIn "Darken"; Start-Sleep 1; $now = (Get-ItemProperty $themes).AppsUseLightTheme; Look | Out-Null; Say "turns-dark$n"; Check ("$was" -ne "$now") "dark mode: Windows had light '$was' and has '$now'" }
    Escape; Start-Sleep 1
    foreach ($s in @(2, "quiet"), @(3, "awake"), @(5, "tiling")) { foreach ($n in 1..2) { $was = Is $s[1]; Press "Tile($($s[0]))"; if ($s[0] -eq 5) { Start-Sleep 1 }; $now = Is $s[1]
      # With Windows' own Do Not Disturb on, the tile leads to Windows' page, the only place where that ends.
      if ($s[0] -eq 2 -and "$was" -eq "$now") { Start-Sleep 3; $own = Get-Process SystemSettings -ErrorAction SilentlyContinue; Check ([bool]$own) "Windows holds the notifications back itself: its page opened"; $own | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 1; continue }
      Check ("$was" -ne "$now") "$($s[1]) went from $was to $now"
      if ($s[0] -eq 3) { $asks = (powercfg /requests | Out-String) -match "Dockt"; Check ($asks -eq ($now -eq "1")) "awake is $now and Windows knows of it: $asks" } } }
  }
  End
}
"$fails failed"; exit $(if ($fails) { 1 } else { 0 })
