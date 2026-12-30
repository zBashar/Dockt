# The moving wallpapers of space on a real desktop: each is drawn behind the icons, is not black, moves, and gives back
# its memory when it is taken away. Pictures of each, and of the page they are chosen on, are printed as text.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
}
"@
$fails = 0; $env:DOCKT_QUIET = "1"; $env:DOCKT_FOLDER = "$PWD\space"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
function Check($good, $what) { if ($good) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
function Tell($class, $message, $with = 0) { [L]::PostMessageW([L]::FindWindowW($class, [NullString]::Value), $message, [IntPtr]$with, [IntPtr]::Zero) | Out-Null }
function Look { $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose(); $b }
function Print($b, $name) { $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg); "SHOT $name " + ([Convert]::ToBase64String($m.ToArray()) -replace '(..)', '$1.') }
# How bright a picture is on average and at its brightest, and how much of it differs from another one.
function Bright($b) { $sum = 0; $most = 0; $n = 0; for ($y = 60; $y -lt $b.Height - 120; $y += 12) { for ($x = 200; $x -lt $b.Width; $x += 12) { $p = $b.GetPixel($x, $y); $v = ($p.R + $p.G + $p.B) / 3; $sum += $v; if ($v -gt $most) { $most = $v }; $n++ } }; @([Math]::Round($sum / $n, 1), [int]$most) }
function Differ($a, $b) { $d = 0; $n = 0; for ($y = 60; $y -lt $a.Height - 120; $y += 6) { for ($x = 200; $x -lt $a.Width; $x += 6) { $p = $a.GetPixel($x, $y); $q = $b.GetPixel($x, $y); if ([Math]::Abs($p.R - $q.R) + [Math]::Abs($p.G - $q.G) + [Math]::Abs($p.B - $q.B) -gt 12) { $d++ }; $n++ } }; [Math]::Round(100 * $d / $n, 1) }
function Live { $f = "$env:DOCKT_FOLDER\live.txt"; Remove-Item $f -ErrorAction SilentlyContinue; Tell "Dockt" 0x8006; foreach ($i in 1..30) { Start-Sleep -Milliseconds 100; if (Test-Path $f) { break } }; Start-Sleep -Milliseconds 100; $o = @{}; Get-Content $f -ErrorAction SilentlyContinue | ForEach-Object { $k, $v = $_ -split " ", 2; if (-not $o.ContainsKey($k)) { $o[$k] = $v } }; $o }
function Weight { $p = Get-Process Dockt | Sort-Object PrivateMemorySize64 | Select-Object -Last 1; $p.Refresh(); @([Math]::Round($p.PrivateMemorySize64 / 1MB, 1), $p.TotalProcessorTime.TotalSeconds) }
function Choose($live) { [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ncursors=0`r`nlive=$live`r`n") }
Choose ""; Start-Process $Exe; Start-Sleep 8; (New-Object -ComObject Shell.Application).MinimizeAll(); [L]::SetCursorPos(100, 500) | Out-Null; Start-Sleep 1
$start = (Weight)[0]; "without: $start MB"
foreach ($scene in "moon", "earth", "jupiter", "carina", "milky way") {
  Choose $scene; Tell "Dockt" 0x800B
  $since = [Diagnostics.Stopwatch]::StartNew(); do { Start-Sleep -Milliseconds 300; $s = Live } until (($s.scene -eq $scene -and ([int]$s.drawn -gt 0 -or $s.refused -eq "1")) -or $since.Elapsed.TotalSeconds -gt 25); $came = [Math]::Round($since.Elapsed.TotalSeconds, 1); Start-Sleep 2
  $a = Look; $s = Live; $before = Weight; $w = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep 6; $z = Live; $spent = $w.Elapsed.TotalSeconds; $after = Weight; $b = Look
  $rate = [Math]::Round(([int]$z.drawn - [int]$s.drawn) / $spent, 1); $light = Bright $a; $moved = Differ $a $b
  "$scene`: first picture within $came s, $rate pictures a second, $($after[0]) MB, $([Math]::Round(100 * ($after[1] - $before[1]) / $spent)) % of one processor"
  Check ($z.refused -eq "0" -and $z.behind -eq "1" -and $z.visible -eq "1" -and [int]$z.drawn -gt [int]$s.drawn) "$scene is drawn behind the icons ($($z.drawn) pictures)"
  # Some of GitHub's PCs show Windows' welcome over the whole desktop: there the wallpaper is drawn but cannot be seen.
  if ($light[0] -gt 200) { "covered: $scene cannot be looked at here"; continue }
  Check ($light[1] -gt 90 -and $light[0] -gt 2) "$scene is not black: $($light[0]) on average, $($light[1]) at most"
  Check ($moved -gt 0.5) "$scene moves: $moved % of it is different after 6 seconds"
  if (Test-Path "$env:DOCKT_FOLDER\space-error.txt") { Get-Content "$env:DOCKT_FOLDER\space-error.txt"; Remove-Item "$env:DOCKT_FOLDER\space-error.txt" }
  Print $b $scene.Replace(" ", "-")
}
# ---- chosen on the page itself, one after the other, then none: what they took goes again
function Nothing { Choose ""; Tell "Dockt" 0x800B; Start-Sleep 3; (Weight)[0] }
# What the thread of the wallpapers says at that moment is told too: one that is still busy with a picture is no leak.
$rest = @(Nothing); $high = 0
foreach ($n in 1..10) {
  foreach ($scene in "moon", "earth", "carina") { Choose $scene; Tell "Dockt" 0x800B; Start-Sleep 2 }
  $mb = Nothing; $z = Live
  if ($mb -gt $start + 40) { $said = "scene '$($z.scene)' visible '$($z.visible)'"; Start-Sleep 8; $later = (Weight)[0]; "round $n`: $mb MB at rest, $said, 8 s later $later MB"; $mb = $later; if ($later -gt $start + 40) { $high++ } }
  $rest += $mb
}
Check ($high -eq 0 -and $rest[10] - $rest[4] -lt 6) "thirty changes leave nothing behind, at rest between them: $($rest -join ' ') MB ($start before the first)"
Choose "moon"; Tell "Dockt" 0x800B; $walls = "DocktWalls"; Tell $walls 0x805A 2; Start-Sleep 3; Print (Look) "page"
Tell $walls 0x805A 0; Start-Sleep 2
$end = @(Nothing)[-1]; $z = Live
Check ($z.visible -eq "0" -or -not $z.scene) "taken away, the desktop is as it was ($end MB after the page was open too)"
"$fails failed"; exit $fails
