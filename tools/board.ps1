# Every tile of the board is pressed once and opens a page of its own, and the clock keeps to its column with the longest
# time there is, 12:58:58 AM, in every style and in Arabic. Without an answer the weather says so and shows what it had.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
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
foreach ($style in "Windows", "Mac", "Liquid Glass", "Aero", "Clear", "Linux", "Kashkool", "Frosted") { Begin ($style -replace ' ') "look=$style`r`ntown=Riyadh`r`n"; Look | Out-Null; Say "board-$($style -replace ' ')"; Column $style
  # The mouse on a switch: the light stays inside its shape.
  $p = Point "Tile(0)"; [L]::SetCursorPos($p[0], $p[1]) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); Start-Sleep -Milliseconds 500; Look | Out-Null; Say "hover-$($style -replace ' ')"; End }
foreach ($style in "Windows", "Liquid Glass", "Aero") { Begin "light$($style -replace ' ')" "look=$style`r`ntown=Riyadh`r`ndark=0`r`n"; Look | Out-Null; Say "light-$($style -replace ' ')"; End }
foreach ($way in "en", "ar") {
  Begin "tiles$way" "look=Liquid Glass`r`ntown=Riyadh`r`nlanguage=$way`r`n"; Look | Out-Null; Say "board-$way"; Column $way; $seen = @{}
  foreach ($hit in "Sky", "Moon", "Part(0)", "Screen", "Clock", "Notes", "Arrow(0)", "Arrow(1)", "Arrow(4)", "Arrow(6)", "Arrow(7)") {
    $p = Point $hit; if (-not $p) { Over; $p = Point $hit }; if (-not $p) { Check $false "$way ${hit}: it is not on the board"; continue }
    [L]::SetCursorPos($p[0], $p[1]) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); Start-Sleep -Milliseconds 300; Click; Start-Sleep -Milliseconds 1300
    $page = (State) -match "^page " | Select-Object -First 1; Check ([L]::IsWindowVisible((Sheet)) -and $page -and -not $seen[$page]) "$way $hit opens a page of its own: $page$(if ($seen[$page]) { ", the same as $($seen[$page])" })"; $seen[$page] = $hit
    Look | Out-Null; if ($way -eq "en" -or $hit -in "Sky", "Moon") { Say "page-$way-$($hit -replace '\W')" }; Escape; Start-Sleep -Milliseconds 900
  }
  End
}
# Without an answer: a town nobody knows stands for having no internet.
$env:DOCKT_FOLDER = "$PWD\board-offline"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null; $at = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - 5400
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\weather.txt", (@("town`tQqxzzvw", "at`t$at", "now`t21`t2`t40`t12`t20", "sun`t06:31`t17:12", "day`t24`t11`t2`t0", "day`t22`t10`t61`t60", "day`t20`t9`t3`t10", "day`t23`t12`t0`t0") + (0..23 | ForEach-Object { "hour`t$(($_ + 20) % 24)`t$(20 - $_ % 8)`t2`t5" }) -join "`n"))
Begin "offline" "look=Windows`r`ntown=Qqxzzvw`r`n"; Look | Out-Null; Say "board-offline"; $p = Point "Sky"; if ($p) { [L]::SetCursorPos($p[0], $p[1]) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); Click; Start-Sleep 2; Look | Out-Null; Say "page-offline" }
Check ((State) -match "^weather .*offline: true") "offline it keeps what it had and says so"; End
Begin "nocity" "look=Windows`r`n"; $p = Point "Sky"; if ($p) { [L]::SetCursorPos($p[0], $p[1]) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); Click; Start-Sleep 2; Look | Out-Null; Say "page-nocity" }; End
# Escape closes the board under a mouse that goes on resting there, and it opens again once the mouse has been away.
Begin "rests" "look=Windows`r`n"; $was = (State) -match "^wants "; Escape; Start-Sleep 3; $rests = (State) -match "^wants "; [L]::SetCursorPos(300, 700) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); Start-Sleep 1; Over; $again = (State) -match "^wants "
Check ("$was" -eq "wants 1" -and "$rests" -eq "wants 0" -and "$again" -eq "wants 1") "Escape closes the notch under a resting mouse: $was, then $rests, and after the mouse was away $again"; End
"$fails failed"; exit $(if ($fails) { 1 } else { 0 })
