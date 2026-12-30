# The dock is taken between two signs and dragged: to the left edge, to the right, onto the other screen and back to the
# bottom. Everywhere it keeps the same distance from its edge, the windows get exactly the room that is left, the edge it
# came from gives its room back, and pinned it stays where it is.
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
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, byte[] m, IntPtr h, uint f, IntPtr l);
  public static int Size(string d, int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsExW(d, m, IntPtr.Zero, 1, IntPtr.Zero); }
}
"@
[M]::SetProcessDPIAware() | Out-Null
. "$PSScriptRoot\second.ps1"
$nul = [NullString]::Value; $none = [IntPtr]::Zero; $script:fails = 0
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
"sizes: $([M]::Size($other.DeviceName, 1920, 1080)) $([M]::Size([Windows.Forms.Screen]::PrimaryScreen.DeviceName, 1920, 1080))"; Start-Sleep 5
function Screens { $c = [Windows.Forms.Screen].GetField("s_screens", "NonPublic,Static"); if ($c) { $c.SetValue($null, $null) }; $c = [Windows.Forms.Screen].GetField("s_desktopChangedCount", "NonPublic,Static"); [Windows.Forms.Screen]::AllScreens }
$one = (Screens | Where-Object Primary).Bounds; $two = (Screens | Where-Object { -not $_.Primary } | Select-Object -First 1).Bounds; "first $one, second $two"
$whole = [Windows.Forms.SystemInformation]::VirtualScreen
function Say($name) { $shot = New-Object Drawing.Bitmap $whole.Width, $whole.Height; $g = [Drawing.Graphics]::FromImage($shot); $g.CopyFromScreen($whole.Left, $whole.Top, 0, 0, $shot.Size); $s = New-Object Drawing.Bitmap $shot, 1920, ([int](1920 * $shot.Height / $shot.Width)); $m = New-Object IO.MemoryStream; $s.Save($m, $jpeg, $null); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace '(..)', '$1.'); $g.Dispose(); $shot.Dispose(); $s.Dispose() }
function State { [M]::PostMessageW([M]::FindWindowW("DocktDock", $nul), 0x8047, $none, $none) | Out-Null; Start-Sleep -Milliseconds 500; Get-Content "$env:DOCKT_FOLDER\dock.txt" }
function Check($good, $words) { if ($good) { "ok      $words" } else { "FAILED  $words"; $script:fails++ } }
$env:DOCKT_FOLDER = "$PWD\moved"; $env:KASHKOOL_STYLE = "$PWD\moved-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Liquid Glass`r`ndark=1`r`ndock=1`r`ncursors=0`r`n"); [M]::SetCursorPos(900, 500) | Out-Null; Start-Process $Exe; Start-Sleep 10
# The middle between the second and the third sign, on the screen: `item` lines count from there already.
function Between { $i = State | Where-Object { $_ -match '^item (-?\d+) (-?\d+)' } | ForEach-Object { , @([int]$Matches[1], [int]$Matches[2]) }; , @([int](($i[1][0] + $i[2][0]) / 2), [int](($i[1][1] + $i[2][1]) / 2)) }
function Drag($from, $to, $name) {
  [M]::SetCursorPos($from[0], $from[1] ) | Out-Null; Start-Sleep -Milliseconds 400
  # The signs may have grown: once more into the middle between them.
  $b = Between; [M]::SetCursorPos($b[0], $b[1]) | Out-Null; Start-Sleep -Milliseconds 300; [M]::mouse_event(2, 0, 0, 0, $none); Start-Sleep -Milliseconds 80
  for ($n = 1; $n -le 40; $n++) { [M]::SetCursorPos([int]($b[0] + ($to[0] - $b[0]) * $n / 40), [int]($b[1] + ($to[1] - $b[1]) * $n / 40)) | Out-Null; Start-Sleep -Milliseconds 12; if ($n -in 14, 22, 30) { Say "$name-$n" } }
  Start-Sleep -Milliseconds 400; [M]::mouse_event(4, 0, 0, 0, $none); Start-Sleep -Milliseconds 1500; Say "$name-there"
  [M]::SetCursorPos($one.Left + 900, $one.Top + 500) | Out-Null; Start-Sleep -Milliseconds 900
}
$first = State; $first | Select-Object -First 9
$line = $first | Where-Object { $_ -match '^shelf ' }; $foot = $one.Bottom - [int]($line -split ' ')[4]; "at the bottom it stands $foot px from the edge"
function Look($side, $on, $free, $name) {
  $s = State; $r = [int[]](($s | Where-Object { $_ -match '^shelf ' }) -split ' ')[1..4]; $says = ($s | Where-Object { $_ -match '^side ' }) -replace 'side '
  $gap = switch ($side) { "Bottom" { $on.Bottom - $r[3] } "Left" { $r[0] - $on.Left } "Right" { $on.Right - $r[2] } }
  Check ($says -eq $side -and [Math]::Abs($gap - $foot) -le 1) "$name stands $says, $gap px from the edge, shelf $($r -join ' ')"
  $middle = if ($side -eq "Bottom") { ($r[0] + $r[2]) / 2 - ($on.Left + $on.Right) / 2 } else { ($r[1] + $r[3]) / 2 - ($on.Top + $on.Bottom) / 2 }; Check ([Math]::Abs($middle) -le 2) "$name in the middle of the edge ($middle)"
  foreach ($k in Screens) { $w = $k.WorkingArea; $b = $k.Bounds; $here = $b.Left -eq $on.Left -and $b.Top -eq $on.Top
    $left = $w.Left - $b.Left; $right = $b.Right - $w.Right; $under = $b.Bottom - $w.Bottom
    $want = if ($here) { $foot + [Math]::Max($r[2] - $r[0], 0) * [int]($side -ne "Bottom") + ($r[3] - $r[1]) * [int]($side -eq "Bottom") + 4 } else { 0 }
    $got = switch ($side) { "Bottom" { $under } "Left" { $left } "Right" { $right } }; $rest = $left + $right + $under - $got
    Check ([Math]::Abs($got - $want) -le 2 -and $rest -eq 0) "$name, screen at $($b.Left): $got px kept at its edge, $want wanted, $rest at the others" }
}
Look "Bottom" $one 0 "first"
Drag (Between) @(($one.Left + 60), ($one.Top + 520)) "left"; Look "Left" $one 0 "left"
# Its name beside a sign, and the menu.
$i = State | Where-Object { $_ -match '^item (-?\d+) (-?\d+) Downloads' } | ForEach-Object { , @([int]$Matches[1], [int]$Matches[2]) }
[M]::SetCursorPos($i[0][0], $i[0][1]) | Out-Null; Start-Sleep 1; Say "left-name"; [M]::mouse_event(2, 0, 0, 0, $none); [M]::mouse_event(4, 0, 0, 0, $none); Start-Sleep 2; Say "left-stack"; [M]::mouse_event(2, 0, 0, 0, $none); [M]::mouse_event(4, 0, 0, 0, $none); Start-Sleep 1
[M]::mouse_event(8, 0, 0, 0, $none); [M]::mouse_event(16, 0, 0, 0, $none); Start-Sleep 1; Say "left-menu"; [M]::SetCursorPos(1000, 700) | Out-Null; [M]::mouse_event(2, 0, 0, 0, $none); [M]::mouse_event(4, 0, 0, 0, $none); Start-Sleep 1
Drag (Between) @(($one.Right - 60), ($one.Top + 520)) "right"; Look "Right" $one 0 "right"
Drag (Between) @(($two.Left + 960), ($two.Bottom - 50)) "other"; Look "Bottom" $two 0 "other screen"
Drag (Between) @(($two.Right - 50), ($two.Top + 500)) "other-right"; Look "Right" $two 0 "other screen, right"
Drag (Between) @(($one.Left + 960), ($one.Bottom - 40)) "back"; Look "Bottom" $one 0 "back"
# A press on a sign is still a press, and pinned nothing moves it.
[M]::PostMessageW([M]::FindWindowW("DocktDock", $nul), 0x8049, [IntPtr]33, $none) | Out-Null; Start-Sleep 2
Drag (Between) @(($one.Left + 60), ($one.Top + 520)) "pinned"; Look "Bottom" $one 0 "pinned"
[M]::PostMessageW([M]::FindWindowW("Dockt", $nul), 0x10, $none, $none) | Out-Null; Start-Sleep 4
foreach ($k in Screens) { Check ($k.WorkingArea.Width -eq $k.Bounds.Width) "after Dockt has gone nothing is kept at the sides of the screen at $($k.Bounds.Left)" }
"$fails failed"; if ($fails) { exit 1 }
