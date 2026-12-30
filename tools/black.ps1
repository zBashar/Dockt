# A browser stops drawing at once when its window is put away. Its picture must not go black while it is on the way: with
# Windows+D and back, into the dock and out of it, the build of the update page beside this one. Windows of Edge in plain
# orange over a plain teal desktop: every picture of the screen is searched for black that was not there at rest.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "", [int]$Slow = 4)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int t, bool b);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  public static int Black(IntPtr scan, int stride, int w, int h) { int n = 0; for (int y = 40; y < h - 90; y += 6) for (int x = 4; x < w - 4; x += 6) { int c = Marshal.ReadInt32(scan, y * stride + x * 4) & 0xFFFFFF; if (((c >> 16) & 255) < 14 && ((c >> 8) & 255) < 14 && (c & 255) < 14) n++; } return n; }
}
"@
[L]::SetProcessDPIAware() | Out-Null; $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $wide = $screen.Width; $tall = $screen.Height
$wall = New-Object Drawing.Bitmap $wide, $tall; $g = [Drawing.Graphics]::FromImage($wall); $g.Clear([Drawing.Color]::Teal); $g.Dispose(); $wall.Save("$PWD\teal.bmp", [Drawing.Imaging.ImageFormat]::Bmp); [L]::SystemParametersInfoW(20, 0, "$PWD\teal.bmp", 3) | Out-Null
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"; $pages = "Orange One", "Orange Two", "Orange Three"
function Find($n) { [L]::FindWindowW([NullString]::Value, $n) }
function Page($n) { $f = "$PWD\$($n -replace ' ').html"; [IO.File]::WriteAllText($f, "<!doctype html><title>$n</title><body style='margin:0;background:#f08020;font:40px Segoe UI'><p>$n"); Start-Process $edge "--app=file:///$($f -replace '\\', '/')", "--user-data-dir=$PWD\edge", "--no-first-run", "--no-default-browser-check"; foreach ($i in 1..80) { if ((Find $n) -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 } }
$shot = New-Object Drawing.Bitmap $wide, $tall, ([Drawing.Imaging.PixelFormat]::Format32bppRgb); $pen = [Drawing.Graphics]::FromImage($shot); $area = New-Object Drawing.Rectangle 0, 0, $wide, $tall
function Black { $pen.CopyFromScreen(0, 0, 0, 0, $shot.Size); $d = $shot.LockBits($area, 1, $shot.PixelFormat); $n = [L]::Black($d.Scan0, $d.Stride, $wide, $tall); $shot.UnlockBits($d); $n }
function Picture($name) { $m = New-Object IO.MemoryStream; $kept.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg); "LOOK $name " + [Convert]::ToBase64String($m.ToArray()) }
$fails = 0; $env:DOCKT_QUIET = "1"; $env:DOCKT_SLOW = "$Slow"
function Watch($turn, $what, $rest) {
  $end = [Diagnostics.Stopwatch]::StartNew(); $looks = 0; $bad = 0; $most = 0; $script:kept = $shot.Clone()
  while ($end.ElapsedMilliseconds -lt 700 * $Slow) { $n = Black; $looks++; if ($n -gt $rest + 60) { $bad++ }; if ($n -gt $most) { $most = $n; $script:kept.Dispose(); $script:kept = $shot.Clone() } }
  $line = "$turn, ${what}: black in $bad of $looks looks, most $most, at rest $rest"; if ($bad -eq 0 -and $looks -gt 5) { "ok      $line" } elseif ($turn -like "now*") { "FAILED  $line"; $script:fails++ } else { "        $line" }
  if ($bad) { Picture "$($turn -replace '\W+', '-')-$($what -replace ' ', '-')" }
}
function WinD { [L]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); [L]::keybd_event(0x44, 0, 0, [UIntPtr]::Zero); [L]::keybd_event(0x44, 0, 2, [UIntPtr]::Zero); [L]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero) }
function Press { [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
# At its real speed too: a browser has less time there to draw itself anew.
foreach ($turn in @(@($Old, "before", 4, 2), @($Exe, "now", 4, 2), @($Old, "before, real speed", 1, 8), @($Exe, "now, real speed", 1, 8)) | Where-Object { $_[0] }) {
  $Slow = $turn[2]; $env:DOCKT_SLOW = "$Slow"
  $env:DOCKT_FOLDER = "$PWD\black-$($turn[1] -replace '\W')"; $env:KASHKOOL_STYLE = "$PWD\own-style"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=0`r`ndock=1`r`ntile_used=1`r`ncursors=0`r`n"); Start-Process $turn[0]; Start-Sleep 10
  foreach ($n in $pages) { Page $n }; Start-Sleep 4; $at = 60
  foreach ($n in $pages) { [L]::MoveWindow((Find $n), $at, 60 + $at / 2, 420, 380, $true) | Out-Null; [L]::SetForegroundWindow((Find $n)) | Out-Null; $at += 230; Start-Sleep -Milliseconds 400 }; [L]::SetCursorPos(10, 300) | Out-Null; Start-Sleep 2
  foreach ($round in 1..$turn[3]) {
    $rest = Black; WinD; Watch $turn[1] "Windows+D $round" $rest; Start-Sleep 3
    "        away: $(@($pages | Where-Object { [L]::IsIconic((Find $_)) }).Count) of 3"; $aside = Black
    if ($aside -gt $rest + 40) { if ($turn[1] -like "now*") { "FAILED  black at the edge while they are aside: $aside, at first $rest"; $fails++; Picture "edge-$round" } else { "        black at the edge: $aside, at first $rest" } }; WinD; Watch $turn[1] "and back $round" $rest; Start-Sleep 3
    if ($turn[1] -like "now*" -and @($pages | Where-Object { [L]::IsIconic((Find $_)) }).Count) { "FAILED  not all are back"; $fails++ }
  }
  # One window alone, so that its sign on the dock puts it away and brings it back.
  foreach ($n in $pages[0, 1]) { [L]::PostMessageW((Find $n), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }; Start-Sleep 3; $one = Find $pages[2]; [L]::SetForegroundWindow($one) | Out-Null; Start-Sleep 1
  $f = "$env:DOCKT_FOLDER\dock.txt"; [L]::PostMessageW([L]::FindWindowW("DocktDock", [NullString]::Value), 0x8047, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 1
  $item = (Get-Content $f | Where-Object { $_ -match "^item .*(Edge|Orange)" } | Select-Object -First 1) -split " "; "        on the dock: $($item -join ' ')"
  foreach ($round in 1..$turn[3]) {
    [L]::SetCursorPos([int]$item[1], [int]$item[2]) | Out-Null; Start-Sleep 3; $rest = Black; Press; Watch $turn[1] "into the dock $round" $rest; Start-Sleep 3
    if ($turn[1] -like "now*" -and -not [L]::IsIconic($one)) { "FAILED  it is not put away"; $fails++ }
    $rest = [Math]::Max($rest, (Black)); Press; Watch $turn[1] "out of the dock $round" $rest; Start-Sleep 3
    if ($turn[1] -like "now*" -and [L]::IsIconic($one)) { "FAILED  it is not back"; $fails++ }
  }
  # Pressed twice in quick succession it turns round and stays open.
  foreach ($gap in 150, 250, 330, 330, 360, 400, 400, 450, 500, 700) {
    Press; Start-Sleep -Milliseconds $gap; Press; Start-Sleep 3; $gone = [L]::IsIconic($one); $line = "pressed twice, $gap ms between, it stays open"
    if (-not $gone) { "ok      $($turn[1]): $line" } else { if ($turn[1] -like "now*") { "FAILED  $line"; $fails++ } else { "        before: put away with $gap ms between" }; Press; Start-Sleep 3 }
  }
  [L]::PostMessageW($one, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 5; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force
}
"$fails failed"; exit $fails
