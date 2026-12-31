# The room inside everything Dockt shows, measured by Dockt itself (DOCKT_RULER, src/ruler.rs) and checked, with one
# enlarged picture of each: the notch, the song's card with the sound, the board, Start, the settings, a menu, a
# notification, the brightness and the dock, in every style.
param([string]$Exe = ".\Dockt.exe", [string[]]$Styles = @("Windows", "Mac", "Liquid Glass", "Aero", "Clear", "Linux", "Kashkool", "Frosted"))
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
  public static int[] Where(IntPtr h) { R r; GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
}
"@
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $middle = [int]($screen.Width / 2)
$env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; $env:DOCKT_RULER = "1"; $env:KASHKOOL_STYLE = "$PWD\ruler-style"; New-Item -ItemType Directory -Force $env:KASHKOOL_STYLE | Out-Null
function Window($class) { [L]::FindWindowW($class, [NullString]::Value) }
function Mouse($x, $y) { [L]::SetCursorPos($x, $y) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero) }
function Tell($what, $with = 0) { [L]::PostMessageW((Window "Dockt"), 0x8044, [IntPtr]$what, [IntPtr]$with) | Out-Null }
function Win { [L]::keybd_event(0x5B, 0, 1, [IntPtr]::Zero); [L]::keybd_event(0x5B, 0, 3, [IntPtr]::Zero) }
function Escape { [L]::keybd_event(0x1B, 0, 0, [IntPtr]::Zero); [L]::keybd_event(0x1B, 0, 2, [IntPtr]::Zero) }
$fails = 0
# What a window drew last: its rooms, checked, and what it shows, twice as large.
function Measure-It($name, $class, $least = 12) {
  $lines = @(Get-Content "$env:DOCKT_FOLDER\ruler-$class.txt" -ErrorAction SilentlyContinue)
  # Read in the moment it is being written it is empty: once more.
  if (-not $lines.Count) { Start-Sleep -Milliseconds 150; $lines = @(Get-Content "$env:DOCKT_FOLDER\ruler-$class.txt" -ErrorAction SilentlyContinue) }
  if (-not $lines.Count) { "FAILED  ${name}: nothing measured"; $script:fails++; return }
  $rooms = @($lines | Where-Object { $_ -match "^room " }); $rooms | Select-Object -First 40 | ForEach-Object { "$name  $_" }
  # The body: the largest of them.
  $ground = @($rooms | Sort-Object { if ($_ -match " (\d+)x(\d+) ") { -[int]$Matches[1] * [int]$Matches[2] } else { 0 } })[0]
  if ($ground -match "left ([\d.-]+) top ([\d.-]+) right ([\d.-]+) bottom ([\d.-]+)") {
    $sides = @([double]$Matches[1], [double]$Matches[2], [double]$Matches[3], [double]$Matches[4])
    $near = @($sides | Where-Object { $_ -lt $least - 0.6 })
    if ($near.Count) { "FAILED  ${name}: nearer to the rim than $least ($($sides -join ', '))"; $script:fails++ } else { "ok      ${name}: $($sides -join ', ')" }
  }
  $body = @($lines | Where-Object { $_ -match "^(Ground|Box) " } | Sort-Object { $q = $_ -split " "; -([double]$q[3] - [double]$q[1]) * ([double]$q[4] - [double]$q[2]) })[0] -split " "; $at = [L]::Where((Window $class))
  if ($body.Count -lt 5) { return }
  $x = [Math]::Max(0, [int]($at[0] + [double]$body[1] - 8)); $y = [Math]::Max(0, [int]($at[1] + [double]$body[2] - 8)); $w = [Math]::Min($screen.Width - $x, [int]([double]$body[3] - [double]$body[1] + 16)); $h = [Math]::Min($screen.Height - $y, [int]([double]$body[4] - [double]$body[2] + 16))
  if ($w -lt 8 -or $h -lt 8) { return }
  $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x, $y, 0, 0, $b.Size); $g.Dispose()
  $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg); $b.Dispose()
  "LOOK $($name -replace ' ') " + [Convert]::ToBase64String($m.ToArray())
}
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
foreach ($style in $Styles) {
  $env:DOCKT_FOLDER = "$PWD\ruler-$($style -replace ' ')"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=$style`r`ndock=1`r`ndark=1`r`n"); Mouse 200 500; Start-Process $Exe; Start-Sleep 9
  Tell 0; Start-Sleep 2; Measure-It "$style notch" "DocktNotch" 8
  Tell 1; Start-Sleep 9; Measure-It "$style notch song" "DocktNotch" 6
  Tell 13 62; Start-Sleep 2; Measure-It "$style volume song" "DocktNotch" 15; Start-Sleep 5
  Tell 0; Start-Sleep 1; Tell 13 62; Start-Sleep 2; Measure-It "$style volume" "DocktPop"; Start-Sleep 4
  Tell 10 40; Start-Sleep 2; Measure-It "$style brightness" "DocktPop"; Start-Sleep 4
  Tell 1; Start-Sleep 1; Mouse $middle 14; Start-Sleep 3; Measure-It "$style board" "DocktNotch"; Start-Sleep -Milliseconds 700; Measure-It "$style board again" "DocktNotch"; Mouse 200 500; Start-Sleep 2
  Win; Start-Sleep 3; Measure-It "$style Start" "DocktFind" -20
  # Start's parts are drawn one by one: its foot has to stand 16 from both sides of its 700.
  if (@(Get-Content "$env:DOCKT_FOLDER\ruler-DocktFind.txt" -ErrorAction SilentlyContinue | Where-Object { $_ -match "^room box 668x44" }).Count) { "ok      $style Start: 16 at both sides" } else { "FAILED  $style Start: its foot does not end 16 from the sides"; $script:fails++ }
  Escape; Start-Sleep 1; Escape; Start-Sleep 1
  Tell 11; Start-Sleep 2; Measure-It "$style notification" "DocktToast"; Start-Sleep 7
  $dock = [L]::Where((Window "DocktDock")); Measure-It "$style dock" "DocktDock" 2.5
  Mouse $middle ($dock[3] - 40); Start-Sleep 1; [L]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 2; Measure-It "$style menu" "DocktMenu" 6; Escape; Start-Sleep 1; Mouse 200 500
  foreach ($page in @(1, "style"), @(5, "bar"), @(10, "tiling")) { [L]::PostMessageW((Window "DocktEdit"), 0x803C, [IntPtr]$page[0], [IntPtr]::Zero) | Out-Null; Start-Sleep 2; Measure-It "$style settings $($page[1])" "DocktEdit" }
  Escape; Start-Sleep 1
  [L]::PostMessageW((Window "Dockt"), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
}
"$fails nearer than allowed"; exit $(if ($fails) { 1 } else { 0 })
