# What a person sees when something of Dockt moves: every picture the screen really showed (Dockt.exe --eye), for the
# version people have and for this one, idle and with a busy PC. And what Dockt itself was busy with (frames.txt).
param([string]$Exe = ".\Dockt.exe", [string]$Old = "", [switch]$Stills, [switch]$Again)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
}
"@
$watcher = (Resolve-Path $Exe).Path
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $middle = [int]($screen.Width / 2)
"screen $($screen.Width)x$($screen.Height), cores $([Environment]::ProcessorCount)"
$env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; $env:KASHKOOL_STYLE = "$PWD\motion-style"; New-Item -ItemType Directory -Force $env:KASHKOOL_STYLE | Out-Null
function Now { [Diagnostics.Stopwatch]::GetTimestamp() * 1000.0 / [Diagnostics.Stopwatch]::Frequency }
function Mouse($x, $y) { [L]::SetCursorPos($x, $y) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero) }
function Post($class, $message, $w) { [L]::PostMessageW([L]::FindWindowW($class, [NullString]::Value), $message, [IntPtr]$w, [IntPtr]::Zero) | Out-Null }
# Dockt's made-up things: 1 a song plays, 0 none does, 13 the sound was changed.
function Tell($what, $with = 0) { [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x8044, [IntPtr]$what, [IntPtr]$with) | Out-Null }
function Win { [L]::keybd_event(0x5B, 0, 1, [IntPtr]::Zero); [L]::keybd_event(0x5B, 0, 3, [IntPtr]::Zero) }
$dock = { $r = New-Object L+R; [L]::GetWindowRect([L]::FindWindowW("DocktDock", [NullString]::Value), [ref]$r) | Out-Null; $r }
$moves = @(
  @("notch opens", { Mouse $middle 14 }), @("notch closes", { Mouse 200 500 }),
  @("Start opens", { Win }), @("Start closes", { Win }),
  @("settings open", { Post "DocktEdit" 0x803C 1 }), @("settings turn", { Post "DocktEdit" 0x803C 3 }), @("settings close", { Post "DocktEdit" 0x10 0 }),
  @("menu opens", { Mouse $middle 14; [L]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero) }), @("menu closes", { [L]::keybd_event(0x1B, 0, 0, [IntPtr]::Zero); [L]::keybd_event(0x1B, 0, 2, [IntPtr]::Zero); Mouse 200 500 }),
  @("over the dock", { $r = & $dock; foreach ($n in 0..55) { Mouse ([int]($middle - 220 + 8 * $n)) ([int]($r.b - 40)); Start-Sleep -Milliseconds 8 }; Mouse 200 500 }),
  @("song comes", { Tell 1 }), @("volume grows", { Tell 13 60 }, 2050), @("volume goes", { }), @("song goes", { Tell 0 })
)
function Watch-It($what) {
  $all = @{}
  foreach ($round in 1..3) {
    Remove-Item eye.txt -ErrorAction SilentlyContinue
    $eye = Start-Process $watcher "--eye", "eye.txt", "28" -PassThru; Start-Sleep -Milliseconds 900
    $marks = foreach ($m in $moves) { $t = Now; & $m[1]; Start-Sleep -Milliseconds $(if ($m[2]) { $m[2] } else { 1500 }); , @($m[0], $t) }
    $eye.WaitForExit(40000) | Out-Null
    $seen = Get-Content eye.txt -ErrorAction SilentlyContinue
    if ($round -eq 1) { $seen | Select-Object -First 1 }
    $times = @($seen | Where-Object { $_ -match "^\d" } | ForEach-Object { $f = $_ -split " "; [pscustomobject]@{ t = [double]$f[0]; n = [int]$f[1]; w = ([int]$f[4] - [int]$f[2]); h = ([int]$f[5] - [int]$f[3]) } })
    foreach ($m in $marks) {
      # What moves is larger than a blinking line or the clock.
      $own = @($times | Where-Object { $_.t -ge $m[1] -and $_.t -lt $m[1] + 900 -and $_.w * $_.h -gt 900 })
      if (-not $all[$m[0]]) { $all[$m[0]] = @() }
      # The large windows picture by picture: when each came, and how large the part was that changed.
      if ($round -eq 2 -and $m[0] -match "^(settings|menu)") { "way   {0,-22} {1,-15} {2}" -f $what, $m[0], (@($own | ForEach-Object { "{0:0}:{1}x{2}" -f ($_.t - $m[1]), $_.w, $_.h }) -join " ") }
      # Where the longest wait lies: from when to when, and what came at its end. After the way itself it is only the next thing on the screen.
      if ($Again -and $own.Count -gt 1) { $w = 1..($own.Count - 1) | Sort-Object { $own[$_ - 1].t - $own[$_].t } | Select-Object -First 1; "wait  {0,-22} {1,-15} round {2}: {3:0} ms, from {4:0} to {5:0} after the start, then {6}x{7}" -f $what, $m[0], $round, ($own[$w].t - $own[$w - 1].t), ($own[$w - 1].t - $m[1]), ($own[$w].t - $m[1]), $own[$w].w, $own[$w].h }
      if ($own.Count -gt 1) { $all[$m[0]] += , @(($own[0].t - $m[1]), @(for ($i = 1; $i -lt $own.Count; $i++) { $own[$i].t - $own[$i - 1].t })) } else { $all[$m[0]] += , @(-1, @()) }
    }
  }
  foreach ($m in $moves) {
    $gaps = @($all[$m[0]] | ForEach-Object { $_[1] } | Where-Object { $_ -lt 300 } | Sort-Object)
    if (-not $gaps.Count) { "seen  {0,-22} {1,-15} nothing moved" -f $what, $m[0]; continue }
    "seen  {0,-22} {1,-15} first after {2,5:0} ms  pictures {3,4:0}  usual {4,5:0.0} ms  worst of twenty {5,5:0.0}  longest {6,6:0.0}  over 25 ms: {7}" -f $what, $m[0], (($all[$m[0]] | ForEach-Object { $_[0] } | Measure-Object -Average).Average), ($gaps.Count / 3), $gaps[[int][Math]::Floor($gaps.Count / 2)], $gaps[[int][Math]::Floor($gaps.Count * 0.95)], $gaps[-1], @($gaps | Where-Object { $_ -gt 25 }).Count
  }
}
function With($file, $what, $style, $more = "", $busily = $true) {
  $env:DOCKT_FOLDER = "$PWD\motion-$([Guid]::NewGuid().ToString('N').Substring(0, 6))"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=$style`r`ndock=1`r`ndark=1`r`n$more"); Start-Process $file; Start-Sleep 9; Tell 0
  function Told { Remove-Item "$env:DOCKT_FOLDER\frames.txt" -ErrorAction SilentlyContinue; Post "Dockt" 0x8006 0; Start-Sleep 1; Get-Content "$env:DOCKT_FOLDER\frames.txt" -ErrorAction SilentlyContinue | ForEach-Object { "      $_" } }
  Told | Out-Null; Watch-It "$what, $style"; Told
  if ($busily) {
  $busy = foreach ($n in 1..([Environment]::ProcessorCount)) { Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-Command", 'while ($true) { $x = 1; foreach ($i in 1..100000) { $x += $i } }' -PassThru }
  Start-Sleep 3; Watch-It "$what, $style, busy"; Told
  $busy | Stop-Process -Force
  }
  Get-Content "$env:DOCKT_FOLDER\motion.txt" -ErrorAction SilentlyContinue | ForEach-Object { "own   $what, ${style}: $_" }
  Post "Dockt" 0x10 0; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
}
# The same ways ten times as slow, to look at them picture by picture.
function Still($name, $count) {
  foreach ($n in 1..$count) {
    $b = New-Object Drawing.Bitmap $screen.Width, 700; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose()
    $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg); $b.Dispose(); "LOOK $name-$n " + [Convert]::ToBase64String($m.ToArray()); Start-Sleep -Milliseconds 520
  }
}
[L]::keybd_event(0x5B, 0, 2, [IntPtr]::Zero); (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
if ($Stills) { foreach ($style in "Liquid Glass", "Windows", "Frosted") {
  $env:DOCKT_SLOW = "10"; $env:DOCKT_FOLDER = "$PWD\still-$($style -replace ' ')"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=$style`r`ndock=1`r`ndark=1`r`n"); Mouse 200 500; Start-Process $Exe; Start-Sleep 12; Tell 0; Start-Sleep 9
  $s = $style -replace ' '
  Mouse $middle 14; Start-Sleep -Milliseconds 1500; Still "$s-opens" 9; Start-Sleep 5; Still "$s-open" 1; Mouse 200 600; Start-Sleep 3; Still "$s-shuts" 7; Start-Sleep 5
  Win; Start-Sleep -Milliseconds 300; Still "$s-start" 9; Start-Sleep 5; Still "$s-started" 1; Win; Start-Sleep -Milliseconds 300; Still "$s-back" 7; Start-Sleep 4; Still "$s-small" 1
  # The sound while a song plays: out of the pill of the song, and back into it.
  Tell 1; Start-Sleep 12; Still "$s-song" 1; Tell 13 60; Start-Sleep -Milliseconds 300; Still "$s-loud" 9; Start-Sleep 15; Still "$s-quiet" 12; Start-Sleep 5; Still "$s-again" 1; Win; Start-Sleep -Milliseconds 300; Still "$s-songstart" 5; Win; Start-Sleep 8; Still "$s-songback" 4; Start-Sleep 4; Mouse $middle 14; Start-Sleep -Milliseconds 1500; Still "$s-songopens" 5; Mouse 200 600; Start-Sleep 9; Tell 14 10; Start-Sleep -Milliseconds 300; Still "$s-timer" 6; Start-Sleep 3; Tell 0; Start-Sleep 12; Still "$s-songgoes" 6; Tell 14 0; Start-Sleep 5; Start-Sleep 9
  Post "Dockt" 0x10 0; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
} }
$env:DOCKT_SLOW = $null; Mouse 200 500
if ($Again) {
  foreach ($turn in 1, 2) { foreach ($c in @("Liquid Glass", $true), @("Windows", $false)) { With $Old "before" $c[0] "" $c[1]; With $Exe "now" $c[0] "" $c[1] } }
  exit 0
}
foreach ($style in "Liquid Glass", "Windows") {
  if ($Old -and (Test-Path $Old)) { With $Old "before" $style }
  With $Exe "now" $style
}
# With a moving wallpaper behind it all, as many people have one.
if ($Old -and (Test-Path $Old)) { With $Old "before, moving wallpaper" "Liquid Glass" "live=drift`r`n" $false }
With $Exe "now, moving wallpaper" "Liquid Glass" "live=drift`r`n" $false
