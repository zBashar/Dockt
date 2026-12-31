# The moves of the tiling video, done by Dockt with five programs of the Chrome kind, filmed: time runs five times slower
# for Dockt while it is filmed, so that a machine without a graphics card still gives every sixtieth of a second.
param([string]$Exe = ".\Dockt.exe", [int]$Slow = 5)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] static extern bool Spi(uint a, uint b, IntPtr c, uint d);
  public static void Whole() { Spi(37, 1, IntPtr.Zero, 2); }
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int t, bool b);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int s);
  public static int[] Seen(IntPtr h) { R r; DwmGetWindowAttribute(h, 9, out r, 16); return new int[] { r.l, r.t, r.r, r.b }; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] m, uint f);
  public static int Size(int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsW(m, 0); }
}
"@
[L]::SetProcessDPIAware() | Out-Null; [L]::Whole(); "size $([L]::Size(1920, 1080))"; Start-Sleep 3
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" AppsUseLightTheme 0 -Type DWord
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
$env:DOCKT_FOLDER = "$PWD\own-beside"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_SLOW = "$Slow"
New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE, "$PWD\pages" | Out-Null
$settings = "$env:DOCKT_FOLDER\settings.txt"
[IO.File]::WriteAllText($settings, "look=Liquid Glass`r`ndark=1`r`ndock=1`r`ncursors=0`r`ntile_used=1`r`n")
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
$head = '<!doctype html><meta charset=utf-8><style>*{box-sizing:border-box}body{margin:0;font:15px Segoe UI;color:#eee;background:#1b1c20;height:100vh;overflow:hidden;display:flex}aside{width:170px;padding:18px;background:#131417;line-height:2.1;color:#aaa;flex:none}main{flex:1;padding:22px;overflow:hidden}h1{font-size:26px;margin:0 0 14px}.g{display:grid;grid-template-columns:repeat(auto-fill,minmax(170px,1fr));gap:10px}.g div{height:130px;border-radius:10px}p{line-height:1.6;color:#bbb}</style>'
$tiles = -join (1..18 | ForEach-Object { "<div style='background:linear-gradient($($_ * 40)deg,hsl($($_ * 47 % 360),45%,55%),hsl($(($_ * 47 + 60) % 360),50%,28%))'></div>" })
$text = "Beans arrive on Tuesday. The new bags for DUNE are printed, the labels follow on Thursday, and the shop opens at eight. "
$pages = [ordered]@{
  "DUNE Library" = "$head<title>DUNE Library</title><aside>Library<br>Favourites<br>Recent<br>Albums<br>Places</aside><main><h1>Library</h1><div class=g>$tiles</div></main>"
  "DUNE Weather" = "$head<title>DUNE Weather</title><style>main{background:linear-gradient(#3a7bc8,#7db4e6);text-align:center}</style><aside>Riyadh 24°<br>Jeddah 29°<br>Abha 16°</aside><main><h1>Riyadh</h1><div style='font-size:90px'>24°</div><p style='color:#fff'>Clear until the evening, light wind from the north.</p></main>"
  "DUNE Music" = "$head<title>DUNE Music</title><main style='background:#4a3a12'><h1>Morning roast</h1><div class=g>$tiles</div></main>"
  "DUNE Messages" = "$head<title>DUNE Messages</title><main style='background:#2a2140'><h1>Launch crew</h1><p>$($text * 6)</p></main>"
  "DUNE Notes" = "$head<title>DUNE Notes</title><main><h1>Launch checklist</h1><p>$($text * 8)</p></main>"
}
function Page($name, $x, $y, $w, $h) {
  $f = "$PWD\pages\$($name -replace ' ', '').html"; [IO.File]::WriteAllText($f, $pages[$name])
  Start-Process $edge "--app=file:///$($f -replace '\\', '/')", "--user-data-dir=$PWD\edge", "--no-first-run", "--no-default-browser-check", "--window-size=$w,$h", "--window-position=$x,$y"
  foreach ($n in 1..80) { if ((Find $name) -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 }
}
function Find($name) { [L]::FindWindowW([NullString]::Value, $name) }
function At($x, $y) { [L]::SetCursorPos([int]$x, [int]$y) | Out-Null }
function Down { [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero) }
function Up { [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
# Slow at both ends, as a hand moves; the time is that of the film.
function Hand($x, $y, $tx, $ty, $ms) { $w = [Diagnostics.Stopwatch]::StartNew(); $all = $ms * $Slow; while ($w.ElapsedMilliseconds -lt $all) { $p = $w.ElapsedMilliseconds / $all; $p = $p * $p * (3 - 2 * $p); At ($x + ($tx - $x) * $p) ($y + ($ty - $y) * $p); Start-Sleep -Milliseconds 8 }; At $tx $ty }
function Rest($ms) { Start-Sleep -Milliseconds ($ms * $Slow) }
function Tiling($on, $layout) {
  $s = @(Get-Content $settings | Where-Object { $_ -notmatch "^(tiling|layout)=" }) + "tiling=$on", "layout=$layout"; [IO.File]::WriteAllLines($settings, $s)
  [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x800b, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
}
Start-Process $Exe; Start-Sleep 12
Page "DUNE Messages" 1100 130 700 560; Page "DUNE Music" 900 420 760 540; Page "DUNE Weather" 120 380 800 560; Page "DUNE Library" 420 120 900 640; Start-Sleep 5
# Edge puts them where it likes: they are spread out, so that each one is seen going back to its own place at the end.
foreach ($w in @("DUNE Messages", 1200, 90, 640, 520), @("DUNE Music", 1080, 470, 760, 480), @("DUNE Weather", 90, 430, 820, 520), @("DUNE Library", 380, 110, 900, 640)) { [L]::MoveWindow((Find $w[0]), $w[1], $w[2], $w[3], $w[4], $true) | Out-Null }
Start-Sleep 2; At 1700 1000
$ffmpeg = python -c "import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())"
$p = New-Object Diagnostics.ProcessStartInfo $ffmpeg, "-loglevel error -y -f gdigrab -framerate 30 -draw_mouse 1 -video_size 1920x1080 -i desktop -c:v libx264 -preset ultrafast -crf 14 -pix_fmt yuv420p `"$PWD\beside.mkv`""
$p.UseShellExecute = $false; $p.RedirectStandardInput = $true; $film = [Diagnostics.Process]::Start($p); $clock = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep 4
function Mark($name) { "MARK $name $([Math]::Round($clock.Elapsed.TotalSeconds, 3))" }
Mark "on"; Tiling 1 0; Rest 1300
$a = [L]::Seen((Find "DUNE Library")); $x = $a[2] + 3; $y = 520; At $x $y; Rest 200
Mark "line"; Down; Start-Sleep -Milliseconds 300; Hand $x $y ($x - 200) $y 450; Hand ($x - 200) $y ($x - 60) $y 350; Up; Rest 500
Mark "new"; Page "DUNE Notes" 600 300 700 500; Rest 900
$a = [L]::Seen((Find "DUNE Library")); $b = [L]::Seen((Find "DUNE Weather")); $x = ($a[0] + $a[2]) / 2; $y = $a[1] + 12; At $x $y; Rest 150
Mark "swap"; Down; Start-Sleep -Milliseconds 300; Hand $x $y (($b[0] + $b[2]) / 2) ($b[1] + 90) 600; Rest 100; Up; Rest 900; At 1700 1000
Mark "centre"; Tiling 1 1; Rest 1000
Mark "rows"; Tiling 1 2; Rest 1000
Mark "off"; Tiling 0 2; Rest 1100
Mark "end"; $film.StandardInput.Write("q"); $film.WaitForExit(20000) | Out-Null
& $ffmpeg -loglevel error -y -i "$PWD\beside.mkv" -vf "scale=1280:-2:flags=lanczos" -c:v libx264 -preset slow -crf 20 -pix_fmt yuv420p "$PWD\beside.mp4"
"film $((Get-Item "$PWD\beside.mp4").Length)"
[L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x8006, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 1; Get-Content "$env:DOCKT_FOLDER\state.txt" | Where-Object { $_ -match "^(glide|tile )" }
"FILM beside " + [Convert]::ToBase64String([IO.File]::ReadAllBytes("$PWD\beside.mp4"))
Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force
exit 0
