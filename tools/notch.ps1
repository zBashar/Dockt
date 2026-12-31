# The notch on a real desktop: a film of every picture it draws (time goes on by one sixtieth of a second for each), and stills.
param([string]$Exe = ".\Dockt.exe", [string]$Said = "")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string d, int n, byte[] m);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] m, uint f);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int n);
  public static int Size(int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsW(m, 0); }
}
"@
"size: $([L]::Size(1920, 1080))"; Start-Sleep 3
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; "screen $($screen.Width)x$($screen.Height)"
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
$q = New-Object Drawing.Imaging.EncoderParameters 1; $q.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 95L
$W = 1280; $H = 700; $X = [int](($screen.Width - $W) / 2)
$b = New-Object Drawing.Bitmap $W, $H; $g = [Drawing.Graphics]::FromImage($b)
function Say($name, $top = 0) { $g.CopyFromScreen($X, $top, 0, 0, $b.Size); $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $q); "LOOK $name " + [Convert]::ToBase64String($m.ToArray()) }
$env:DOCKT_FOLDER = "$PWD\own-notch"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; $env:USERNAME = "Layla"
New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE, "$PWD\film" | Out-Null
# A desktop of our own: soft colours, light at one side and dark at the other.
$d = New-Object Drawing.Bitmap 1920, 1080; $e = [Drawing.Graphics]::FromImage($d); $e.SmoothingMode = "AntiAlias"
$sky = New-Object Drawing.Drawing2D.LinearGradientBrush (New-Object Drawing.Point 0, 0), (New-Object Drawing.Point 700, 1080), ([Drawing.Color]::FromArgb(233, 139, 90)), ([Drawing.Color]::FromArgb(24, 32, 62)); $e.FillRectangle($sky, 0, 0, 1920, 1080)
foreach ($n in 0..2) { $points = @(New-Object Drawing.PointF 0, 1080) + (0..96 | ForEach-Object { New-Object Drawing.PointF ($_ * 20), (640 + 120 * $n + 60 * [Math]::Sin($_ / 15 + 2 * $n)) }) + @(New-Object Drawing.PointF 1920, 1080); $e.FillPolygon((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(70 + 40 * $n, 18, 16, 40))), [Drawing.PointF[]]$points) }
$d.Save("$PWD\wall.png"); [L]::SystemParametersInfoW(20, 0, "$PWD\wall.png", 3) | Out-Null
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" HideIcons 1 -Type DWord; Stop-Process -Name explorer -Force; Start-Sleep 6
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
function Bar { [L]::FindWindowW("Dockt", [NullString]::Value) }
function Start-Window { [L]::FindWindowW("DocktFind", [NullString]::Value) }
function Toggle { [L]::PostMessageW((Start-Window), 0x801E, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 400 }
function Key($k) { [L]::keybd_event($k, 0, 0, [UIntPtr]::Zero); [L]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }
function Notch { [L]::FindWindowW("DocktNotch", [NullString]::Value) }
function Get-Bounds { [L]::GetSystemMetrics(0); [L]::GetSystemMetrics(1) }
function Start-Dockt($look, $more) { [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nlook=$look`r`ndock=1`r`nmore=date,weather`r`ntown=Riyadh`r`ncursors=0`r`n$more"); Start-Process $Exe; foreach ($n in 1..30) { Start-Sleep -Milliseconds 400; if ((Notch) -ne [IntPtr]::Zero) { break } }; Start-Sleep 5 }
function Stop-Dockt { [L]::PostMessageW((Bar), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; foreach ($n in 1..20) { Start-Sleep -Milliseconds 300; if (-not (Get-Process Dockt -ErrorAction SilentlyContinue)) { break } }; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; if (Test-Path "$env:DOCKT_FOLDER\crash.txt") { "FAIL crash: $(Get-Content "$env:DOCKT_FOLDER\crash.txt")"; Remove-Item "$env:DOCKT_FOLDER\crash.txt" } }
function State { $f = "$env:DOCKT_FOLDER\notch.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW((Notch), 0x8069, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; foreach ($n in 1..20) { Start-Sleep -Milliseconds 60; if (Test-Path $f) { break } }; Get-Content $f -ErrorAction SilentlyContinue }
function Check($ok, $what) { if ($ok) { "ok   $what" } else { "FAIL $what" } }
function Made($n) { [L]::PostMessageW((Bar), 0x8044, [IntPtr]$n, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 80 }
function Tell($what, $with) { [L]::PostMessageW((Bar), 0x8044, [IntPtr]$what, [IntPtr]$with) | Out-Null; Start-Sleep -Milliseconds 60 }
$middle = [int]($screen.Width / 2)
function Slide($x, $y, $steps) { $p = [Windows.Forms.Cursor]::Position; foreach ($n in 1..$steps) { [L]::SetCursorPos([int]($p.X + ($x - $p.X) * $n / $steps), [int]($p.Y + ($y - $p.Y) * $n / $steps)) | Out-Null; [L]::mouse_event(1, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 16 } }
function Zone($hit) { $z = (State) -match "zone .* $([regex]::Escape($hit))$" | Select-Object -Last 1; if ($z) { $n = $z -split " "; [int](([int]$n[1] + [int]$n[3]) / 2); [int](([int]$n[2] + [int]$n[4]) / 2) } }
function Press($hit) { $z = (State) -match "zone .* $([regex]::Escape($hit))$" | Select-Object -First 1; if (-not $z) { "FAIL no $hit"; return }; $n = $z -split " "; [L]::SetCursorPos([int](([int]$n[1] + [int]$n[3]) / 2), [int](([int]$n[2] + [int]$n[4]) / 2)) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 120; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 900 }
# ---- the bar instead of the notch, left alone: what does it hear all the time?
Remove-Item Env:\DOCKT_FILM -ErrorAction SilentlyContinue; [L]::SetCursorPos(300, 500) | Out-Null; Start-Dockt "Windows" "notch=0`r`n"; Tell 10 40; Start-Sleep 5
$r = [L]::FindWindowW("DocktPop", [NullString]::Value); if ([L]::IsWindowVisible($r)) { "FAIL in the bar's way the brightness goes by itself" } else { "ok   in the bar's way the brightness goes by itself" }
[L]::PostMessageW((Bar), 0x8006, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 1; Get-Content "$env:DOCKT_FOLDER\frames.txt"
foreach ($c in "Dockt", "DocktDock", "DocktNotch", "DocktPop", "DocktFind", "DocktSheet") { "$c $('{0:x}' -f [long][L]::FindWindowW($c, [NullString]::Value))" }; Stop-Dockt
# ---- the film
function Tidy { Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance, SystemPropertiesComputerName -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Get-Process | Where-Object { $_.MainWindowTitle -eq "System Properties" } | Stop-Process -Force -ErrorAction SilentlyContinue }
Tidy
if ($Said -notmatch "no film") {
Get-Process | Where-Object { $_.MainWindowTitle } | ForEach-Object { "$($_.Name): $($_.MainWindowTitle)" }; Tidy
$env:DOCKT_FILM = "1"; [L]::SetCursorPos(300, 800) | Out-Null; Start-Dockt "Liquid Glass" "dark=1`r`n"; $n = Notch; Made 0
"window $n"; $done = 0; $spent = 0; $none = [IntPtr]::Zero
$FW = 1600; $FX = [int](($screen.Width - $FW) / 2); $fb = New-Object Drawing.Bitmap $FW, $H; $fg = [Drawing.Graphics]::FromImage($fb)
$plan = @{ 48 = { Made 1 }; 168 = { [L]::SetCursorPos($middle + 200, 60) }; 172 = { [L]::SetCursorPos($middle + 60, 30) }; 175 = { [L]::SetCursorPos($middle + 8, 18) }
  280 = { [L]::SetCursorPos(700, 190) }; 300 = { [L]::SetCursorPos(640, 210) }; 325 = { [L]::SetCursorPos(960, 230) }; 350 = { [L]::SetCursorPos(1420, 120) }; 380 = { [L]::SetCursorPos(1420, 700) }
  500 = { [L]::SetCursorPos($middle - 82, 20) }; 600 = { [L]::SetCursorPos($middle - 82, 600) }; 690 = { Made 0 }
  # Half way in and out again, and once more in: nothing may jump.
  820 = { [L]::SetCursorPos($middle, 18) }; 844 = { [L]::SetCursorPos($middle, 900) }; 878 = { [L]::SetCursorPos($middle, 18) }; 900 = { [L]::SetCursorPos($middle, 900) }
  # Start: out of the small notch and back, then out of the open board and back.
  1000 = { Toggle }; 1080 = { Toggle }; 1150 = { [L]::SetCursorPos($middle, 18) }; 1240 = { Toggle; [L]::SetCursorPos(300, 800) }; 1340 = { Toggle }
  # A part pulled across the board and back again: its neighbours make room. Then a page behind an arrow, and back.
  1430 = { [L]::SetCursorPos($middle, 18) }; 1520 = { Hold "Sky" "Part(0)" 1524 54 }; 1600 = { [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
  1660 = { Hold "Sky" "Moon" 1664 50 }; 1740 = { [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
  1800 = { $a = Zone "Arrow(4)"; [L]::SetCursorPos($a[0], $a[1]) }; 1816 = { [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
  1910 = { Key 0x1B }; 1980 = { [L]::SetCursorPos($middle, 1000) }
  # The brightness and a notification, both out of the notch: alone, then one after the other.
  2080 = { Tell 10 40 }; 2110 = { Tell 10 55 }; 2130 = { Tell 10 70 }; 2330 = { Tell 11 0 }; 2430 = { Tell 12 0 } }
$script:way = $null
function Hold($from, $to, $first, $long) { $a = Zone $from; $z = Zone $to; if ($a -and $z) { [L]::SetCursorPos($a[0], $a[1]) | Out-Null; $script:way = @($a[0], $a[1], $z[0], ([Math]::Max($z[1] - 40, $a[1])), $first, $long); [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero) } }
$start = Start-Window
foreach ($f in 0..2960) {
  if ($plan[$f]) { & $plan[$f] | Out-Null }
  if ($way -and $f -gt $way[4] -and $f -le $way[4] + $way[5]) { $k = (1 - [Math]::Cos([Math]::PI * ($f - $way[4]) / $way[5])) / 2; [L]::SetCursorPos([int]($way[0] + ($way[2] - $way[0]) * $k), [int]($way[1] + ($way[3] - $way[1]) * $k)) | Out-Null; [L]::mouse_event(1, 0, 0, 0, [IntPtr]::Zero) }
  $w = 16 + [int](($f % 3) -gt 0); $t = [Diagnostics.Stopwatch]::StartNew()
  [L]::SendMessageTimeoutW($n, 0x806A, [IntPtr]$w, $none, 0, 4000, [ref]$none) | Out-Null; $spent += $t.Elapsed.TotalMilliseconds; $none = [IntPtr]::Zero
  [L]::SendMessageTimeoutW($start, 0x8024, [IntPtr]::Zero, $none, 0, 4000, [ref]$none) | Out-Null; $none = [IntPtr]::Zero
  $fg.CopyFromScreen($FX, 0, 0, 0, $fb.Size); $fb.Save("$PWD\film\$('{0:d4}' -f $f).jpg", $jpeg, $q); $done++
  if ($f -in 100, 270, 330) { State | Select-Object -First 90 }
}
"frames $done, each $([int]($spent / $done)) ms"; Stop-Dockt; Remove-Item Env:\DOCKT_FILM
$ffmpeg = python -c "import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())"
& $ffmpeg -loglevel error -y -framerate 60 -i "$PWD\film\%04d.jpg" -c:v libx264 -preset slow -crf 15 -pix_fmt yuv420p "$PWD\film.mp4"
"FILM notch " + [Convert]::ToBase64String([IO.File]::ReadAllBytes("$PWD\film.mp4"))
}
# ---- a window is opened from the notch while the mouse rests on it: it closes once and stays closed until it is reached again.
Start-Dockt "Liquid Glass" "dark=1`r`n"; [L]::SetCursorPos($middle, 14) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1500
foreach ($way in "resting", "slowly away") {
  [L]::SetCursorPos($middle, 14) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1500; Press "Foot(1)" ; $z = Zone "Every"; [L]::SetCursorPos($z[0], $z[1]) | Out-Null; Start-Sleep -Milliseconds 150
  [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); $seen = @(); if ($way -eq "resting") { [L]::SetCursorPos($middle, 14) | Out-Null }
  foreach ($n in 1..34) { if ($way -ne "resting") { [L]::SetCursorPos($z[0], $z[1] + 4 * $n) | Out-Null }; [L]::mouse_event(1, 0, 0, 0, [IntPtr]::Zero); $seen += ((@(State) -match "^wants ")[0] -split " ")[1]; Start-Sleep -Milliseconds 20 }
  Check (($seen -join "") -match "^1?0+$") "with the mouse $way it closes once and stays closed: $($seen -join '')"; Say "settings-$way"
  Check ([L]::IsWindowVisible([L]::FindWindowW("DocktEdit", [NullString]::Value))) "and the settings are open"; [L]::SetCursorPos(300, 900) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep 1; Key 0x1B; Start-Sleep -Milliseconds 600
}
# ---- a right-click on the notch brings the menu; its last line ends Dockt, and Windows' own taskbar is there again.
[L]::SetCursorPos($middle, 14) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 700; [L]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 1
$m = [L]::FindWindowW("DocktMenu", [NullString]::Value); Check ([L]::IsWindowVisible($m)) "a right-click on the notch brings the menu"; Say "menu"
$p = New-Object L+R; [L]::GetWindowRect($m, [ref]$p) | Out-Null; [L]::SetCursorPos([int](($p.l + $p.r) / 2), $p.b - 24) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 300; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero)
foreach ($n in 1..30) { Start-Sleep -Milliseconds 200; if (-not (Get-Process Dockt -ErrorAction SilentlyContinue)) { break } }
Check (-not (Get-Process Dockt -ErrorAction SilentlyContinue)) "its last line ends Dockt"; Start-Sleep 1; Check ([L]::IsWindowVisible([L]::FindWindowW("Shell_TrayWnd", [NullString]::Value))) "and the taskbar of Windows is there again"
Stop-Dockt
# ---- as it is used: real time, a real mouse
[L]::SetCursorPos(300, 800) | Out-Null; Start-Dockt "Liquid Glass" "dark=1`r`n"; Say "small"
$s = State; Check ($s -contains "through 1") "small, the mouse goes through it"
[L]::SetCursorPos($middle, 0) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1500; $s = State
Check (($s -match "^wants 1") -and ($s -match "^open 1\.0|^open 0\.99")) "the mouse at the very top over it opens it: $($s[0])"
Check ($s -contains "through 0") "open, it hears the mouse"; Say "open"
# The pages behind the arrows open within it, and going back leads back.
function Gone { $t = 0; while ([L]::IsWindowVisible($h) -and $t -lt 1500) { Start-Sleep -Milliseconds 50; $t += 50 }; Start-Sleep -Milliseconds 150 }
$i = 0; foreach ($page in "wifi", "bluetooth", "quiet", "awake", "timer", "tiling", "sound", "display") {
  Press "Arrow($i)"; $h = [L]::FindWindowW("DocktSheet", [NullString]::Value); Check ([L]::IsWindowVisible($h)) "the page of $page opens"; Say "page-$page"
  $front = [L]::GetForegroundWindow(); Key 0x1B; $ms = 0; while ([L]::IsWindowVisible($h) -and $ms -lt 3000) { Start-Sleep -Milliseconds 50; $ms += 50 }; Check ($ms -lt 1200) "Escape leads back from $page (after $ms ms; in front $front, the page $h)"; $i++
}
# What has more than two choices shows them all at once.
Press "Arrow(7)"; [L]::SetCursorPos($middle - 276, 247) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 150; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 900
$list = [L]::FindWindowW("DocktMenu", [NullString]::Value); Check ([L]::IsWindowVisible($list)) "the sizes of the screen stand in a list"; Say "sizes"
Key 0x1B; Start-Sleep -Milliseconds 500; Check (-not [L]::IsWindowVisible($list)) "Escape shuts the list"; Check ([L]::IsWindowVisible($h)) "and the page is still there"; Key 0x1B; Gone; if ([L]::IsWindowVisible($h)) { Key 0x1B; Gone }
# A day and what is written down for it, and the list of the notifications.
Press "Day(12)"; Check ([L]::IsWindowVisible($h)) "the page of a day opens"
foreach ($c in 0x31, 0x34, 0xBA) { if ($c -eq 0xBA) { [L]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero) }; Key $c }; [L]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero)
foreach ($c in 0x33, 0x30, 0x20, 0x43, 0x41, 0x4C, 0x4C) { Key $c }; Start-Sleep -Milliseconds 200; Key 0x0D; Start-Sleep -Milliseconds 500; Say "day"
$d = Get-Content "$env:DOCKT_FOLDER\days.txt" -ErrorAction SilentlyContinue; Check ("$d" -match "-12\t14:30 call") "what is typed is kept for that day: $d"
Key 0x1B; Gone; Check (-not [L]::IsWindowVisible($h)) "Escape leads back from a day"
Press "Notes"; Check ([L]::IsWindowVisible($h)) "the list of the notifications opens"; Say "notes"; Key 0x1B; Start-Sleep -Milliseconds 700
foreach ($p in @("Part(0)", "pc"), @("Screen", "screen"), @("Sky", "sky"), @("Clock", "today")) { Press $p[0]; Start-Sleep -Milliseconds 500; Check ([L]::IsWindowVisible($h)) "the page of $($p[1]) opens within it"; Say "page-$($p[1])"; Key 0x1B; Gone; Check (-not [L]::IsWindowVisible($h)) "Escape leads back from $($p[1])" }
Check ((State) -match "^wants 1") "the notch stays open all the while"
# The board is arranged: parts are pulled anywhere, taken off and put on.
function Is { ((State) -match "^board is" | Select-Object -First 1) -replace "^board is ", "" }
Press "Foot(1)"; Say "arrange"; Check ((State) -contains "arranges 1") "the gear opens the shelf"
$from = Zone "Whole(5)"; $to = Zone "Whole(7)"; [L]::SetCursorPos($from[0], $from[1]) | Out-Null; Start-Sleep -Milliseconds 100; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Slide ($to[0]) ($to[1] + 60) 30; Start-Sleep -Milliseconds 500; Say "in-hand"
[L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 900; Say "moved"; $is = Is; Check ($is -match "/.*moon") "the moon stands with the parts of the PC now: $is"
$from = Zone "Add(14)"; $to = Zone "Whole(4)"; [L]::SetCursorPos($from[0], $from[1]) | Out-Null; Start-Sleep -Milliseconds 100; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Slide ($to[0]) ($to[1] + 70) 30; Start-Sleep -Milliseconds 300; [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 900
$is = Is; Check ($is -match "weather\+sun") "the sun came out of the shelf to its place: $is"
Press "Gone(6)"; $is = Is; Check ($is -notmatch "screen") "the cross takes a part off: $is"; Press "Add(11)"; $is = Is; Check ($is -match "timer") "a press puts one on: $is"; Say "arranged"
Check ((Get-Content "$env:DOCKT_FOLDER\settings.txt") -contains "board=$is") "the board is kept"
Press "Usual"; $is = Is; Check ($is -eq "music+switches|calendar+notes|weather+moon+screen/chip+memory+graphics+lines") "as it was at first: $is"; Press "Done"; Check ((State) -contains "arranges 0") "done"
[L]::SetCursorPos(300, 800) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1600; $s = State
Check (($s -match "^wants 0") -and ($s -contains "through 1")) "away from it, it shuts: $($s[0])"
# Out of the notch: the brightness, then a notification, and both at once.
Tell 10 40; Start-Sleep -Milliseconds 90; Say "pop-1"; Start-Sleep -Milliseconds 60; Say "pop-2"; Start-Sleep -Milliseconds 900; Say "pop"; $r = [L]::FindWindowW("DocktPop", [NullString]::Value); Check ([L]::IsWindowVisible($r)) "the brightness comes out of the notch"
Tell 11 0; Start-Sleep -Milliseconds 700; Say "pop-note"; Start-Sleep -Milliseconds 2600; Check (-not [L]::IsWindowVisible($r)) "and goes again"; Say "note"
[L]::SetCursorPos($middle, 14) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1500; Say "note-board"; [L]::SetCursorPos(300, 800) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1600
# With the keys alone: Windows+A opens it, the arrows go about, Enter opens a page, Escape goes back step by step.
function Win($c) { [L]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); Key $c; [L]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero) }
$app = [L]::GetForegroundWindow(); Win 0x41; Start-Sleep -Milliseconds 1200; Check ((State) -match "^wants 1") "Windows+A opens the board"
Key 0x28; Key 0x27; Key 0x28; Start-Sleep -Milliseconds 400; Say "keys"; State | Select-String "^hot"; Key 0x1B; Start-Sleep -Milliseconds 900; Check ((State) -match "^wants 0") "Escape closes it"; Check ([L]::GetForegroundWindow() -eq $app) "and the program from before has the keyboard again"
Win 0x4E; Start-Sleep -Milliseconds 1800; Check (([L]::IsWindowVisible($h)) -and ((State) -match "^wants 1")) "Windows+N opens it on the notifications"; Say "keys-notes"; Key 0x1B; Gone; Check ((-not [L]::IsWindowVisible($h)) -and ((State) -match "^wants 1")) "Escape goes back to the board"; Key 0x1B; Start-Sleep -Milliseconds 900; Check ((State) -match "^wants 0") "and out of it"
# Start: the Windows key, and typing in the same moment.
$before = [L]::GetForegroundWindow()
foreach ($n in 1..3) {
  Key 0x5B; foreach ($c in 0x4E, 0x4F, 0x54, 0x45) { Key $c }; Start-Sleep -Milliseconds 900
  $f = "$env:DOCKT_FOLDER\find.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW((Start-Window), 0x8022, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 400
  $t = Get-Content $f -ErrorAction SilentlyContinue; Check ($t -contains "typed note") "no letter is lost right after the Windows key: $($t[0])"; if ($n -eq 1) { Say "start-typed" }
  Key 0x1B; Start-Sleep -Milliseconds 1100; Check (-not [L]::IsWindowVisible((Start-Window))) "Escape sends Start back into the notch"
}
"in front before $before, now $([L]::GetForegroundWindow())"
Key 0x5B; Start-Sleep -Milliseconds 1200; Say "start"; [L]::SetCursorPos($middle, 14) | Out-Null; Key 0x5B; Start-Sleep -Milliseconds 1500; $s = State
Check ($s -match "^wants 0") "the board does not open by itself under a mouse that lies there"; [L]::SetCursorPos(300, 800) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 300; Stop-Dockt
foreach ($look in "Windows", "Mac", "Liquid Glass", "Aero", "Clear", "Linux", "Kashkool", "Frosted") { foreach ($dark in 1, 0) {
  $name = ($look -replace " ", "") + $(if ($dark) { "-dark" } else { "-light" }); Start-Dockt $look "dark=$dark`r`n"; Made 1; Start-Sleep -Milliseconds 1500; Say "$name-small"
  [L]::SetCursorPos($middle, 14) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1700; Say "$name-open"; [L]::SetCursorPos(300, 800) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1300
  if ($dark) { Key 0x5B; foreach ($c in 0x53, 0x45) { Key $c }; Start-Sleep -Milliseconds 1200; Say "$name-start"; Key 0x1B; Start-Sleep -Milliseconds 700 }
  Stop-Dockt } }
# The page of the styles, with the wheel.
Start-Dockt "Windows" "dark=1`r`n"; [L]::PostMessageW([L]::FindWindowW("DocktEdit", [NullString]::Value), 0x803C, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 1500; Say "styles" 170
function Page($n) { [L]::PostMessageW([L]::FindWindowW("DocktEdit", [NullString]::Value), 0x803C, [IntPtr]$n, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 1200 }
Page 2; Say "settings-bar" 170; Page 8; Say "settings-about" 170
# The library of cursors: looked at, one put on with a press, the own one back.
$was = (Get-ItemProperty "HKCU:\Control Panel\Cursors").Arrow; $edit = [L]::FindWindowW("DocktEdit", [NullString]::Value)
function Place($hit) { $f = "$env:DOCKT_FOLDER\edit.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW($edit, 0x803D, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 400; $z = (Get-Content $f -ErrorAction SilentlyContinue) -match "$([regex]::Escape($hit))$" | Select-Object -First 1; if ($z) { $n = $z -split " "; [int]$n[1]; [int]$n[2] } else { "FAIL no $hit" | Out-Host } }
function Click($hit) { $a = Place $hit; if ($a) { [L]::SetCursorPos($a[0], $a[1]) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 100; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 900 } }
# The style's own wallpaper: only after a press.
$paper = (Get-ItemProperty "HKCU:\Control Panel\Desktop").WallPaper; Page 1; Check ((Get-ItemProperty "HKCU:\Control Panel\Desktop").WallPaper -eq $paper) "the wallpaper is only offered"
foreach ($k in 1..6) { [L]::SetCursorPos(1200, 540) | Out-Null; [L]::mouse_event(0x0800, 0, 0, -120, [IntPtr]::Zero); Start-Sleep -Milliseconds 400 }; Click "Paper"; Start-Sleep 4; $now = (Get-ItemProperty "HKCU:\Control Panel\Desktop").WallPaper; Check ($now -match "Sails") "a press puts the style's wallpaper on: $now"; Say "paper-on" 170; Say "paper-desktop"
# Resting on a style, or going there with the arrows, changes nothing; a press or Enter does. Undo goes back step by step.
function Look { (Get-Content "$env:DOCKT_FOLDER\settings.txt") -match "^look=" | Select-Object -First 1 }
function Shared { Get-Content "$env:KASHKOOL_STYLE\style.txt", "$env:KASHKOOL_STYLE" -ErrorAction SilentlyContinue | Out-String }
foreach ($k in 1..12) { [L]::SetCursorPos(1200, 540) | Out-Null; [L]::mouse_event(0x0800, 0, 0, 120, [IntPtr]::Zero); Start-Sleep -Milliseconds 200 }; Page 1; $own = Look; $all = Shared; $a = Place "Look(5)"; [L]::SetCursorPos($a[0], $a[1]) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep 1; Say "rest-on-linux" 0
Check ((Look) -eq $own -and (Shared) -eq $all) "resting on a style changes nothing"; [L]::SetCursorPos(300, 1000) | Out-Null; Start-Sleep -Milliseconds 400
Click "Look(3)"; Start-Sleep 1; $one = Look; Click "Look(1)"; Start-Sleep 1; $two = Look; Say "undo-there" 0; Click "Undo"; Start-Sleep -Milliseconds 700; $first = Look; Click "Undo"; Start-Sleep -Milliseconds 700
Check ($one -ne $own -and $two -ne $one -and $first -eq $one -and (Look) -eq $own) "Undo goes back step by step: $own, $one, $two, then $first, $(Look)"; [L]::SetCursorPos(300, 1000) | Out-Null; Start-Sleep -Milliseconds 500; Say "undo-done" 0
Page 9; Start-Sleep 1; Say "cursors-page" 170; $a = Place "Set(2)"; [L]::SetCursorPos($a[0], $a[1]) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); foreach ($n in 1..5) { Start-Sleep -Milliseconds 700; Say "cursors-mood-$n" 170 }
Check (-not (Test-Path "$env:DOCKT_FOLDER\cursors.txt")) "looking changes no cursor"
Click "Set(0)"; Start-Sleep 2; Check ((Test-Path "$env:DOCKT_FOLDER\cursors.txt") -and ((Get-Content "$env:DOCKT_FOLDER\settings.txt") -contains "cursor=mac-black")) "a press puts a set on"; Say "cursors-on" 170
Click "Wide(3)"; Start-Sleep 2; Say "cursors-large" 170; Click "Switch(25)"; Start-Sleep 1; Check (-not (Test-Path "$env:DOCKT_FOLDER\cursors.txt") -and (Get-ItemProperty "HKCU:\Control Panel\Cursors").Arrow -eq $was) "one press gives the own cursor back"
foreach ($n in 1..3) { [L]::mouse_event(0x800, 0, 0, -120 * 4, [IntPtr]::Zero); Start-Sleep -Milliseconds 100; [L]::mouse_event(0x800, 0, 0, -120, [IntPtr]::Zero); [L]::mouse_event(0x800, 0, 0, -120, [IntPtr]::Zero); [L]::mouse_event(0x800, 0, 0, -120, [IntPtr]::Zero); Start-Sleep -Milliseconds 900; Say "cursors-down-$n" 170 }
Stop-Dockt
# In Arabic everything stands the other way round, and the board still opens under the clock.
function Over { [L]::SetCursorPos($middle, 14) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1700 }
function Off { [L]::SetCursorPos(200, ($screen.Height - 200)) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1500 }
Start-Dockt "Liquid Glass" "dark=1`r`nlanguage=ar`r`n"; $h = [L]::FindWindowW("DocktSheet", [NullString]::Value); Made 1; Start-Sleep 1; Say "arabic-small"; Over; Say "arabic-open"; Press "Arrow(4)"; Say "arabic-timer"; Key 0x1B; Gone; Press "Arrow(7)"; Say "arabic-display"; Key 0x1B; Gone; Press "Sky"; Say "arabic-sky"; Key 0x1B; Gone; Press "Foot(1)"; Say "arabic-arrange"; Press "Done"; Off
Tell 10 60; Start-Sleep -Milliseconds 900; Say "arabic-pop"; Tell 11 0; Start-Sleep 1; Say "arabic-note"; Key 0x5B; Start-Sleep -Milliseconds 1300; Say "arabic-start"; Key 0x1B; Start-Sleep 1; Stop-Dockt
# Another screen: its clock stands in the middle too, and the notch comes to it. (Here the one screen plays the other one.)
$env:DOCKT_SECOND_TEST = "1"; Start-Dockt "Mac" "dark=0`r`nsecond=1`r`n"; Say "second" ($screen.Height - 700)
[L]::SetCursorPos($middle, ($screen.Height - 98)) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); foreach ($t in 1..8) { Start-Sleep -Milliseconds 350; $s = State; if ($s -match "^wants 1") { break } }; Check ($s -match "^wants 1") "the clock of another screen calls the notch"; Say "second-open"
Start-Sleep -Milliseconds 1500; Check ((State) -match "^visits 0") "and it goes home again"; Stop-Dockt; Remove-Item Env:DOCKT_SECOND_TEST
# Small screens: what has no room steps aside, nothing is cut.
foreach ($size in @(1280, 720), @(1024, 768)) {
  "size $size`: $([L]::Size($size[0], $size[1]))"; Start-Sleep 2; $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $r = Get-Bounds; $W = [Math]::Min(1280, $r[0]); $H = [Math]::Min(700, $r[1]); $X = 0; $middle = [int]($r[0] / 2)
  $b = New-Object Drawing.Bitmap $W, $H; $g = [Drawing.Graphics]::FromImage($b); "now $($r[0]) x $($r[1])"
  Start-Dockt "Liquid Glass" "dark=1`r`n"; Made 1; Over; Say "small-$($size[0])"; $s = State; $s | Select-String "^shape|^board"
  Key 0x5B; Start-Sleep -Milliseconds 1300; Say "small-$($size[0])-start"; Key 0x1B; Start-Sleep 1; Stop-Dockt
}
