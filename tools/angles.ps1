# Hot corners: each screen has four of its own, set on their page, and each does what was chosen there. With pictures of
# the pages of the corners, the widgets and the notch.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class M {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, byte[] m, IntPtr h, uint f, IntPtr l);
  public static int Size(string d, int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsExW(d, m, IntPtr.Zero, 1, IntPtr.Zero); }
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
}
"@
[M]::SetProcessDPIAware() | Out-Null
. "$PSScriptRoot\second.ps1"
$nul = [NullString]::Value; $none = [IntPtr]::Zero; $script:fails = 0
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
"sizes: $([M]::Size($other.DeviceName, 1920, 1080)) $([M]::Size([Windows.Forms.Screen]::PrimaryScreen.DeviceName, 1920, 1080))"; Start-Sleep 5
$code = [Windows.Forms.Screen].GetField("s_screens", "NonPublic,Static"); if ($code) { $code.SetValue($null, $null) }
$two = ([Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | Select-Object -First 1).Bounds
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; "screen $screen"; $x = [int]($screen.Width / 2); $y = [int]($screen.Height / 2)
function Say($name) { $shot = New-Object Drawing.Bitmap $screen.Width, $screen.Height; $g = [Drawing.Graphics]::FromImage($shot); $g.CopyFromScreen(0, 0, 0, 0, $shot.Size); $m = New-Object IO.MemoryStream; $shot.Save($m, $jpeg, $null); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace '(..)', '$1.'); $g.Dispose(); $shot.Dispose() }
function Check($good, $words) { if ($good) { "ok      $words" } else { "FAILED  $words"; $script:fails++ } }
$env:DOCKT_FOLDER = "$PWD\angles"; $env:KASHKOOL_STYLE = "$PWD\angles-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ncursors=0`r`n"); [M]::SetCursorPos(900, 500) | Out-Null; Start-Process $Exe; Start-Sleep 9
function Page($n) { [M]::PostMessageW([M]::FindWindowW("DocktEdit", $nul), 0x803C, [IntPtr]$n, $none) | Out-Null; Start-Sleep -Milliseconds 1300 }
function Wheel($by) { [M]::SetCursorPos($x + 380, $y) | Out-Null; [M]::mouse_event(0x0800, 0, 0, $by, $none); Start-Sleep -Milliseconds 700 }
function Zones { $f = "$env:DOCKT_FOLDER\edit.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [M]::PostMessageW([M]::FindWindowW("DocktEdit", $nul), 0x803D, $none, $none) | Out-Null; Start-Sleep -Milliseconds 350; Get-Content $f -ErrorAction SilentlyContinue }
function Spot($hit) { $z = (Zones) -match "$([regex]::Escape($hit))$" | Select-Object -First 1; if ($z) { $n = $z -split " "; , @([int]$n[1], [int]$n[2]) } }
# From the top of the page down until it is in sight.
function Place($hit) { $a = Spot $hit; if ($a) { return , $a }; foreach ($k in 1..20) { Wheel 120 }; foreach ($k in 1..24) { $a = Spot $hit; if ($a) { Wheel -120; $b = Spot $hit; if ($b) { return , $b }; Wheel 120; return , (Spot $hit) }; Wheel -120 }; "FAILED  no $hit on the page" | Out-Host; $script:fails++ }
function Click($hit) { $a = Place $hit; if ($a) { [M]::SetCursorPos($a[0], $a[1]) | Out-Null; [M]::mouse_event(1, 1, 0, 0, $none); Start-Sleep -Milliseconds 120; [M]::mouse_event(2, 0, 0, 0, $none); [M]::mouse_event(4, 0, 0, 0, $none); Start-Sleep -Milliseconds 900 } }
function Kept($key) { $l = (Get-Content "$env:DOCKT_FOLDER\settings.txt") -match "^$key=" | Select-Object -First 1; "$l" -replace "^$key=" }
function Own { "$(Get-Content "$env:KASHKOOL_STYLE\own.txt" -ErrorAction SilentlyContinue | Out-String)" }
# Pulls a knob far to the right, with a picture while it is still held.
function Pull($hit, $by, $name) { $a = Place $hit; if (-not $a) { return }; [M]::SetCursorPos($a[0], $a[1]) | Out-Null; Start-Sleep -Milliseconds 200; [M]::mouse_event(2, 0, 0, 0, $none); foreach ($k in 1..20) { [M]::SetCursorPos($a[0] + [int]($by * $k / 20), $a[1]) | Out-Null; Start-Sleep -Milliseconds 20 }; Start-Sleep -Milliseconds 400; if ($name) { Say $name }; [M]::mouse_event(4, 0, 0, 0, $none); Start-Sleep -Milliseconds 900 }
function State { $f = "$env:DOCKT_FOLDER\state.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [M]::PostMessageW([M]::FindWindowW("Dockt", $nul), 0x8006, $none, $none) | Out-Null; Start-Sleep -Milliseconds 500; Get-Content $f -ErrorAction SilentlyContinue }
# The mouse goes into a corner step by step, as a hand moves it, stays a moment and leaves again.
function Into($cx, $cy, $dx, $dy) { foreach ($n in 8..0) { [M]::SetCursorPos($cx + $dx * $n * 30, $cy + $dy * $n * 25) | Out-Null; [M]::mouse_event(1, 0, 0, 0, $none); Start-Sleep -Milliseconds 25 }; Start-Sleep -Milliseconds 1800 }
function Leave { [M]::SetCursorPos(960, 600) | Out-Null; [M]::mouse_event(1, 1, 0, 0, $none); Start-Sleep -Milliseconds 700 }
Page 11; Say "corners-first"; Zones | Where-Object { $_ -match "Tile" } | Select-Object -First 30
Click "Tile(Corner(0))"; Say "corners-list"; Click "Tile(Does(1))"
Click "Tile(Corner(3))"; Click "Tile(Does(100))"; Start-Sleep 4; foreach ($c in "NOTEPAD".ToCharArray()) { [M]::keybd_event([byte]$c, 0, 0, $none); [M]::keybd_event([byte]$c, 0, 2, $none); Start-Sleep -Milliseconds 40 }; Start-Sleep 1; Say "corners-app"; Click "Tile(App(0))"
Click "Tile(Beside(1))"; Click "Tile(Corner(0))"; Click "Tile(Does(11))"; Say "corners-second"
"kept: $(Kept 'corners') | $(Kept 'corner_screens') | $(Kept 'corner_apps')"
Check ((Kept "corner_screens") -match ":1,0,0,100" -and (Kept "corner_screens") -match ":11,0,0,0") "each screen has its own four"
Page 5; Say "widgets-1"; foreach ($k in 2..3) { Wheel -120; Wheel -120; Wheel -120; Say "widgets-$k" }
foreach ($k in 1..20) { Wheel 120 }
Page 2; Say "notch-1"; foreach ($k in 2..4) { Wheel -120; Wheel -120; Wheel -120; Say "notch-$k" }
[M]::PostMessageW([M]::FindWindowW("DocktEdit", $nul), 0x10, $none, $none) | Out-Null; Start-Sleep 1
$note = Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-Command", "Add-Type -AssemblyName System.Windows.Forms; `$f = New-Object Windows.Forms.Form; `$f.Text = 'Angle'; `$f.ShowDialog()" -PassThru; Start-Sleep 5
Leave; Into 0 0 1 1; Say "desktop-shown"; Check ([bool]((State) -match "^away 1")) "the corner at the top left of the first screen shows the desktop"; Leave; Into 0 0 1 1; Check ([bool]((State) -match "^away 0")) "and again brings the windows back"; Leave
$had = @(Get-Process notepad -ErrorAction SilentlyContinue).Count; Into ($screen.Right - 1) ($screen.Bottom - 1) -1 -1; Start-Sleep 4; Check (@(Get-Process notepad -ErrorAction SilentlyContinue).Count -gt $had) "the corner at the bottom right opens Notepad"; Leave
Into $two.Left $two.Top 1 1; Start-Sleep 1; Check ((Kept "tiling") -eq "1") "the corner of the other screen turns tiling on: $(Kept 'tiling')"; Say "tiling-on"; Leave; Into $two.Left $two.Top 1 1; Start-Sleep 1; Check ((Kept "tiling") -ne "1") "and off: $(Kept 'tiling')"; Leave
Stop-Process $note.Id -Force -ErrorAction SilentlyContinue
"$($script:fails) failed"; if ($script:fails) { exit 1 }
