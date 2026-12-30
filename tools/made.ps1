# The page of the styles: a part gets a style of its own, a knob moves it while it is in the hand, it is kept under a
# name, copied and deleted, given to all of Dockt and to every program, and every step can be taken back.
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
}
"@
[M]::SetProcessDPIAware() | Out-Null
$nul = [NullString]::Value; $none = [IntPtr]::Zero; $script:fails = 0
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Set-DisplayResolution -Width 1920 -Height 1080 -Force -ErrorAction SilentlyContinue; Start-Sleep 3
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; "screen $screen"; $x = [int]($screen.Width / 2); $y = [int]($screen.Height / 2)
function Say($name) { $shot = New-Object Drawing.Bitmap $screen.Width, $screen.Height; $g = [Drawing.Graphics]::FromImage($shot); $g.CopyFromScreen(0, 0, 0, 0, $shot.Size); $m = New-Object IO.MemoryStream; $shot.Save($m, $jpeg, $null); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace '(..)', '$1.'); $g.Dispose(); $shot.Dispose() }
function Check($good, $words) { if ($good) { "ok      $words" } else { "FAILED  $words"; $script:fails++ } }
$env:DOCKT_FOLDER = "$PWD\made"; $env:KASHKOOL_STYLE = "$PWD\made-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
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
Page 1; Say "top"; foreach ($k in 1..3) { Wheel -120; Wheel -120; Wheel -120; Say "down-$k" }
# The notch alone.
Click "Part(2)"; Click "Look(7)"; Check ((Kept "wears_notch") -match "base=Frosted" -and (Kept "look") -match "Windows") "the notch wears its own style, the rest keeps Dockt's: $(Kept 'wears_notch')"
Pull "Knob(0)" 160 "notch-see-through-held"; Check ((Kept "wears_notch") -match "clear=") "what the knob set is kept: $(Kept 'wears_notch')"
# The dock: another base, a colour for its ground, round corners.
Click "Part(1)"; Click "Look(1)"; Click "Pick(2)"; $w = Place "Wheel"; [M]::SetCursorPos($w[0] + 40, $w[1] - 20) | Out-Null; [M]::mouse_event(2, 0, 0, 0, $none); Start-Sleep -Milliseconds 300; Say "dock-ground-held"; [M]::mouse_event(4, 0, 0, 0, $none); Start-Sleep -Milliseconds 900
Check ((Kept "wears_dock") -match "ground=") "the dock has a ground of its own: $(Kept 'wears_dock')"
Pull "Knob(4)" 120 "dock-corners-held"; Pull "Knob(8)" 160 "dock-glow-held"; Pull "Knob(5)" 100 "dock-line-held"
# Kept, copied, deleted.
Click "Keep"; Check ((Own) -match "name=My style;") "kept under a name: $(Own)"; Click "Twin"; Check ((Own) -match "name=My style 2;") "and copied"; Say "kept"; Click "Forget"; Check ((Own) -notmatch "My style 2" -and (Own) -match "name=My style;") "only the copy was deleted"; Click "Mine(0)"; Say "mine"
# All of Dockt, and back.
$dock = Kept "wears_dock"; $notch = Kept "wears_notch"; Click "Everywhere"; Check ((Kept "made") -match "ground=" -and -not (Kept "wears_dock") -and -not (Kept "wears_notch")) "all of Dockt wears it: $(Kept 'made')"; Say "everywhere"
Click "Undo"; Check ((Kept "wears_dock") -eq $dock -and (Kept "wears_notch") -eq $notch -and -not (Kept "made")) "Undo brings back what every part wore"
function Shared { "$(Get-Content "$env:KASHKOOL_STYLE\style.txt" -ErrorAction SilentlyContinue | Out-String)" }
$was = Shared; Click "Universal"; $now = Shared; Check ($now -ne $was -and $now -match "ground=") "all the programs are told: $now"; Say "universal"
Click "Undo"; $again = Shared; Check ($again -notmatch "ground=" -and $again -match "Windows") "and told again after Undo: $again"
Page 3; Say "dock-page"; Click "Dress(0)"; Say "from-the-dock"
"$($script:fails) failed"; if ($script:fails) { exit 1 }
