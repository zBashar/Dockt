# How the dock behaves as a person set it: clicks, commands, separators, names, one's own icons, hiding, the shortcut, an
# app that calls; the alarms, and the backup with its reset. And a look at every new page of the settings.
param([string]$Exe = ".\Dockt.exe", [string]$Style = "Windows", [string]$Dark = "1", [string]$Language = "en", [switch]$OnlyPages)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool FlashWindow(IntPtr h, bool on);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  public static int[] Where(IntPtr h) { R r; GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
}
"@
[W]::SetProcessDPIAware() | Out-Null
$nul = [NullString]::Value; $none = [IntPtr]::Zero; $script:fails = 0; $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
$fine = New-Object Drawing.Imaging.EncoderParameters 1; $fine.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 80L
function Window($class) { [W]::FindWindowW($class, $nul) }
function Look($name, $x, $y, $w, $h) { $x = [Math]::Max($x, 0); $y = [Math]::Max($y, 0); $w = [Math]::Min($w, $screen.Width - $x); $h = [Math]::Min($h, $screen.Height - $y); $shot = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($shot); $g.CopyFromScreen($x, $y, 0, 0, $shot.Size); $m = New-Object IO.MemoryStream; $shot.Save($m, $jpeg, $fine); "LOOK $Style-$Language-$name " + ([Convert]::ToBase64String($m.ToArray()) -replace '(..)', '$1.'); $g.Dispose(); $shot.Dispose() }
function Look-Window($name, $class) { $r = [W]::Where((Window $class)); Look $name $r[0] $r[1] ($r[2] - $r[0]) ($r[3] - $r[1]) }
function Look-Foot($name) { Look $name 0 ($screen.Height - 260) $screen.Width 260 }
function Check($good, $words) { if ($good) { "ok      $words" } else { "FAILED  $words"; $script:fails++ } }
function Mouse($x, $y) { [W]::SetCursorPos($x, $y) | Out-Null; [W]::mouse_event(1, 1, 0, 0, $none); Start-Sleep -Milliseconds 350 }
function Click($down = 2, $up = 4) { [W]::mouse_event($down, 0, 0, 0, $none); Start-Sleep -Milliseconds 40; [W]::mouse_event($up, 0, 0, 0, $none) }
function Key($keys) { foreach ($k in $keys) { [W]::keybd_event($k, 0, 0, $none) }; Start-Sleep -Milliseconds 60; foreach ($k in $keys[($keys.Count - 1)..0]) { [W]::keybd_event($k, 0, 2, $none) }; Start-Sleep -Milliseconds 300 }
function State { [W]::PostMessageW([W]::FindWindowW("DocktDock", "Dockt"), 0x8047, $none, $none) | Out-Null; Start-Sleep -Milliseconds 450; Get-Content "$env:DOCKT_FOLDER\dock.txt" }
function Items { State | Where-Object { $_ -match '^item (-?\d+) (-?\d+) (\S+) (\S+) (.*)$' } | ForEach-Object { [pscustomobject]@{ x = [int]$Matches[1]; y = [int]$Matches[2]; what = $Matches[3]; name = $Matches[5] } } }
function Away { Mouse 300 300; Start-Sleep -Milliseconds 700 }
function On($name) { Away; $i = Items | Where-Object { $_.name -eq $name } | Select-Object -First 1; if ($i) { Mouse $i.x $i.y; Start-Sleep -Milliseconds 500; $i = Items | Where-Object { $_.name -eq $name } | Select-Object -First 1; Mouse $i.x $i.y } else { "FAILED  no $name on the dock"; $script:fails++ } }
function Zones { [W]::PostMessageW((Window "DocktEdit"), $script:edit, $none, $none) | Out-Null; Start-Sleep -Milliseconds 400; Get-Content "$env:DOCKT_FOLDER\edit.txt" }
function Press($hit) { $z = Zones | Where-Object { $_ -match '^zone (-?\d+) (-?\d+) (.*)$' -and $Matches[3] -eq $hit } | Select-Object -First 1; if ($z -match '^zone (-?\d+) (-?\d+) ') { Mouse ([int]$Matches[1]) ([int]$Matches[2]); Click; Start-Sleep -Milliseconds 700 } else { "FAILED  nothing to press: $hit"; $script:fails++ } }
function Page($n) { [W]::PostMessageW((Window "DocktEdit"), 0x803C, [IntPtr]$n, $none) | Out-Null; Start-Sleep -Milliseconds 1500 }
function Wheel($clicks) { $r = [W]::Where((Window "DocktEdit")); Mouse ([int](($r[0] + $r[2]) / 2 + 60)) ([int](($r[1] + $r[3]) / 2)); for ($k = 0; $k -lt $clicks; $k++) { [W]::mouse_event(0x800, 0, 0, -120, $none); Start-Sleep -Milliseconds 40 }; Start-Sleep -Milliseconds 900 }
function Quit { [W]::PostMessageW((Window "Dockt"), 0x10, $none, $none) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1 }
$script:edit = 0x803D
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
$env:DOCKT_FOLDER = "$PWD\ways-$($Style -replace ' ')-$Language"; $env:KASHKOOL_STYLE = "$PWD\ways-style"; $env:DOCKT_QUIET = "1"
New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, "$env:DOCKT_FOLDER\icons", $env:KASHKOOL_STYLE | Out-Null
$f = $env:DOCKT_FOLDER; $pad = "$env:SystemRoot\System32\charmap.exe"; $paint = "$env:SystemRoot\System32\msinfo32.exe"
[IO.File]::WriteAllText("$f\settings.txt", "look=$Style`r`ndark=$Dark`r`ndock=1`r`ncursors=0`r`nlanguage=$Language`r`n")
[IO.File]::WriteAllText("$f\pins.txt", "$($pad.ToLower())`tCharacter Map`t$pad`r`n$($paint.ToLower())`tSystem Information`t$paint`r`ncmd:lock`tLock`tcmd:lock`r`ncmd:play`tPlay or pause`tcmd:play`r`ncmd:dockt`tDockt settings`tcmd:dockt`r`n")
# A picture of one's own for the second app, twice as wide as it is high, and another name.
$own = New-Object Drawing.Bitmap 256, 128; $g = [Drawing.Graphics]::FromImage($own); $g.Clear([Drawing.Color]::OrangeRed); $g.Dispose(); $own.Save("$f\icons\00aa.img", [Drawing.Imaging.ImageFormat]::Png)
[IO.File]::WriteAllText("$f\own.txt", "$($paint.ToLower())`t00aa.img`tDUNE`t`t0`t0`t0`r`n")
[IO.File]::WriteAllText("$f\order.txt", "sign`r`n$($pad.ToLower())`r`nrule:1`r`n$($paint.ToLower())`r`ncmd:lock`r`ncmd:play`r`ncmd:dockt`r`nline`r`ndownloads`r`nbin`r`n")
$soon = (Get-Date).AddMinutes(5); [IO.File]::WriteAllText("$f\alarms.txt", "1`t$($soon.Hour * 60 + $soon.Minute)`t0`tCoffee at DUNE`t$pad`r`n0`t435`t62`tMorning`t`r`n")
# A second dock on the right, free of its edge and without a ground, and a third one on the left that is still empty.
[IO.File]::WriteAllText("$f\dock-2.txt", "on=1`r`nside=2`r`nbare=1`r`nsize=52`r`nalong=0.6`r`naway=0.2`r`napp=$pad`tCharacter Map`r`napp=cmd:mute`tMute`r`napp=cmd:lock`tLock`r`nfolder=$env:SystemRoot\Fonts`r`n")
[IO.File]::WriteAllText("$f\dock-3.txt", "on=1`r`nside=1`r`nsize=40`r`n")
Away; Start-Process $Exe; Start-Sleep 9
State | Select-Object -First 40; Look-Foot "dock"
Check ((Items | Where-Object name -eq "DUNE") -ne $null) "the second app has its own name"
Check ((Items | Where-Object what -like "Rule*").Count -eq 1 -or (Items | Where-Object what -like "Rule*") -ne $null) "a separator stands where it was put"
function State-Of($n) { [W]::PostMessageW([W]::FindWindowW("DocktDock", "Dockt $n"), 0x8047, $none, $none) | Out-Null; Start-Sleep -Milliseconds 450; Get-Content "$f\dock-$n-shown.txt" }
function Items-Of($n) { State-Of $n | Where-Object { $_ -match '^item (-?\d+) (-?\d+) (\S+) (\S+) (.*)$' } | ForEach-Object { [pscustomobject]@{ x = [int]$Matches[1]; y = [int]$Matches[2]; what = $Matches[3]; name = $Matches[5] } } }
$two = @(Items-Of 2); $two | Format-Table | Out-String; Check ($two.Count -eq 4 -and [Math]::Abs($two[0].x - $two[3].x) -le 2 -and $two[0].x -lt $screen.Width * 0.85) "the second dock holds its four things, off its edge: $($two.Count) at $($two[0].x)"
Mouse $two[0].x $two[0].y; Start-Sleep -Milliseconds 700; Look "docks" 0 0 $screen.Width $screen.Height
$three = @(Items-Of 3); Check ($three.Count -eq 1 -and $three[0].what -eq "Add") "an empty dock offers to add apps"
On "DUNE"; Look-Foot "own-icon"
Away
foreach ($p in @(14, "behavior"), @(15, "apps"), @(16, "alarms"), @(17, "backup"), @(18, "docks"), @(3, "dock")) { Page $p[0]; Look-Window "$($p[1])" "DocktEdit"; if ($p[0] -in 14, 15, 16, 18) { foreach ($more in 1..$(if ($p[0] -eq 14) { 4 } else { 1 })) { Wheel 5; Look-Window "$($p[1])-$more" "DocktEdit" } } }
# ---- Start: resting on an app says what the other mouse button does, and that is what it does
Key @(0x1B); Start-Sleep 1; [W]::PostMessageW((Window "DocktFind"), 0x801E, $none, $none) | Out-Null; Start-Sleep 2
function Start-State { [W]::PostMessageW((Window "DocktFind"), 0x8022, $none, $none) | Out-Null; Start-Sleep -Milliseconds 450; Get-Content "$f\find.txt" }
$r = [W]::Where((Window "DocktFind")); $z = Start-State | Where-Object { $_ -match '^zone Grid\(2\) (\d+) (\d+)' } | Select-Object -First 1
if ($z -match '^zone Grid\(2\) (\d+) (\d+)') {
  $x = [int]$Matches[1]; $y = [int]$Matches[2]; $o = ((Start-State | Where-Object { $_ -like "origin *" }) -split " "); $x += [int]$o[1]; $y += [int]$o[2]; if ($Language -eq "ar") { $x = $r[2] - $r[0] - $x }; $x += $r[0]; $y += $r[1]
  Mouse $x $y; Start-Sleep 1; Look-Window "start-pin" "DocktFind"; $before = (Start-State | Where-Object { $_ -like "pins *" }).Length
  Click 8 16; Start-Sleep 1; Look-Window "start-unpin" "DocktFind"; Check ((Start-State | Where-Object { $_ -like "pins *" }).Length -ne $before) "a right click in Start pins the app or lets it go"
  $z = Start-State | Where-Object { $_ -match '^zone Grid\(\d+\) (\d+) (\d+)' } | Select-Object -Last 1; if ($z -match '^zone Grid\(\d+\) (\d+) (\d+)') { $x = [int]$Matches[1] + [int]$o[1]; $y = [int]$Matches[2] + [int]$o[2]; if ($Language -eq "ar") { $x = $r[2] - $r[0] - $x }; Mouse ($x + $r[0]) ($y + $r[1]); Start-Sleep 1; Look-Window "start-last" "DocktFind" }
} else { "FAILED  no apps in Start"; $script:fails++ }
Key @(0x1B); Start-Sleep 1
if ($OnlyPages) { Page 6; Wheel 4; Look-Window "windows" "DocktEdit"; Quit; "$fails failed"; if ($fails) { exit 1 }; exit 0 }
# ---- the page of the behaviour changes the dock
Page 14; Press "Way(To(1, 1))"; Check ((Get-Content "$f\ways.txt") -contains "middle=1") "a middle click brings to the front now"
Wheel 60; Press "Way(Usual)"
# ---- the further docks: taken away, one app less, and carried to another place by hand
Page 18; Press "Way(DockOf(2))"; Wheel 40; Press "Way(DockGone)"; Check ((Get-Content "$f\dock-3.txt") -contains "on=0") "the third dock is gone"
Page 18; Press "Way(DockApp(0))"; Check (@(Items-Of 2).Count -eq 3) "an app less on the second dock"; Press "Way(DockApp(0))"; Check (@(Items-Of 2).Count -eq 4) "and there again"
Key @(0x1B); Start-Sleep 1; $s = State-Of 2 | Where-Object { $_ -like "shelf *" }; $r = $s.Substring(6).Split(" ") | ForEach-Object { [int]$_ }
function Between-Of { $i = @(Items-Of 2); [int]$i[1].x; [int](($i[1].y + $i[2].y) / 2) }
$b = Between-Of; Mouse $b[0] $b[1]; $b = Between-Of; Mouse $b[0] $b[1]; [W]::mouse_event(2, 0, 0, 0, $none); foreach ($k in 1..20) { [W]::SetCursorPos($b[0] - $k * 12, $b[1] + $k * 2) | Out-Null; [W]::mouse_event(1, 1, 0, 0, $none); Start-Sleep -Milliseconds 30 }; Start-Sleep -Milliseconds 900; Look "docks-carried" 0 0 $screen.Width $screen.Height; [W]::mouse_event(4, 0, 0, 0, $none); Start-Sleep 2; Away
$n = State-Of 2 | Where-Object { $_ -like "shelf *" }; Look "docks-let-go" 0 0 $screen.Width $screen.Height; Get-Content "$f\dock-2.txt" | Select-Object -First 10; Check ($n -ne $s) "it stays where it was let go: $s, then $n"
$two = @(Items-Of 2) | Where-Object name -eq "Character Map"; Mouse $two.x $two.y; Click 8 16; Start-Sleep 1; Look "docks-menu" 0 0 $screen.Width $screen.Height; Key @(0x1B); Start-Sleep 1
[IO.File]::WriteAllText("$f\dock-2.txt", "on=0`r`n")
# ---- clicks
function Apps { @(Get-Process charmap -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0) }
Get-Process charmap -ErrorAction SilentlyContinue | Stop-Process -Force
On "Character Map"; Click; Start-Sleep 4; Check ((Apps).Count -eq 1) "a click opens it: $((Apps).Count)"
On "Character Map"; Click 0x20 0x40; Start-Sleep 4; $two = (Apps).Count; Check ($two -eq 2) "a middle click opens another: $two"
On "Character Map"; Click 8 16; Start-Sleep 1; Look-Foot "menu"; Look "menu-whole" 0 ($screen.Height - 700) 900 700; Key @(0x1B); Start-Sleep 1
Quit; [IO.File]::WriteAllText("$f\ways.txt", "left=0`r`ndouble=7`r`nright=5`r`nnames=1`r`nname-size=2`r`nname-plate=0`r`nshadow=1`r`nmirror=1`r`nopacity=70`r`nalign=0`r`nkey=1`r`n"); Start-Process $Exe; Start-Sleep 8
On "Character Map"; Look-Foot "names-shadow-start"; $x = (Items | Select-Object -First 1).x; Check ($x -lt 200) "the dock stands at the start: $x"
$all = Apps; On "Character Map"; Click 8 16; Start-Sleep 2; Check (@($all | Where-Object { [W]::IsIconic($_.MainWindowHandle) }).Count -eq $all.Count) "a right click puts all its windows away"
Key @(0x11, 0x12, 0x44); Start-Sleep 1; $s = State; Check ($s -contains "out 0" -and ($s | Where-Object { $_ -match '^shown 0\.0' })) "the shortcut puts the dock away"; Mouse 100 ($screen.Height - 2); Start-Sleep 1; Check ((State) -contains "out 0") "and the mouse does not bring it"
Check ([Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Bottom -ge $screen.Bottom - 1) "its room is given to the windows"
Key @(0x11, 0x12, 0x44); Start-Sleep 1; Check ((State) -contains "out 1") "the shortcut brings it back"
On "Character Map"; Click; Start-Sleep -Milliseconds 90; Click; Start-Sleep 3; Check ((Apps).Count -eq 0) "a double click closes all of them: $((Apps).Count) left"
# ---- hiding: after its own wait, back after its own wait, and out for an app that calls
Quit; $t = Get-Content "$f\settings.txt" | Where-Object { $_ -notmatch '^dock_hide' }; [IO.File]::WriteAllLines("$f\settings.txt", @($t) + "dock_hide=1"); [IO.File]::WriteAllText("$f\ways.txt", "hide-delay=1500`r`nshow-delay=600`r`nhide-how=2`r`nlevel=0`r`n")
Away; $p = Start-Process $pad -PassThru; Start-Sleep 2; Start-Process $Exe; Start-Sleep 9; Check ((State) -contains "out 0") "it hides"
Mouse ([int]($screen.Width / 2)) ($screen.Height - 1); $early = (State) -contains "out 0"; Start-Sleep 1; [W]::mouse_event(1, 1, 0, 0, $none); $late = (State) -contains "out 1"; Check ($early -and $late) "it comes after its wait ($early $late)"; Look-Foot "came"
Mouse 300 300; Start-Sleep -Milliseconds 500; $still = (State) -contains "out 1"; Start-Sleep 2; Check ($still -and (State) -contains "out 0") "it goes after its wait"
$p.Refresh(); $w = $p.MainWindowHandle; (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1; for ($k = 0; $k -lt 3; $k++) { [W]::FlashWindow($w, $true) | Out-Null; Start-Sleep -Milliseconds 300 }
$s = State; $s | Where-Object { $_ -match '^(calls|out)' }; Check ($s -contains "calls 1" -and $s -contains "out 1") "an app that calls brings the dock out"; Look-Foot "calls"
Get-Process charmap -ErrorAction SilentlyContinue | Stop-Process -Force
# ---- the alarm rings and opens its app
while ((Get-Date) -lt $soon.AddSeconds(4 - $soon.Second)) { Start-Sleep 1 }
Look "alarm" 0 0 $screen.Width 260; Start-Sleep 2; Check ((Apps).Count -ge 1) "the alarm opened its app"; Check ((Get-Content "$f\alarms.txt" | Select-Object -First 1) -like "0*") "an alarm that rings once is off afterwards"
# ---- reset and back
Page 17; Press "Way(Reset(0))"; Check ((Get-Process Dockt).Count -ge 1 -and (Test-Path "$f\ways.txt")) "one press resets nothing"; Look-Window "sure" "DocktEdit"
Press "Way(Reset(0))"; Start-Sleep 9; Check (-not (Test-Path "$f\ways.txt") -and -not (Test-Path "$f\own.txt")) "the second press resets the dock"; $made = @(Get-ChildItem "$f\backups" -ErrorAction SilentlyContinue); Check ($made.Count -eq 1) "a backup was made before: $($made.Name)"
Check ((Get-Content "$f\settings.txt") -match "^language=$Language") "the rest of the settings stayed"
Page 17; Press "Way(Own(0))"; Press "Way(Own(0))"; Start-Sleep 9; Check ((Get-Content "$f\ways.txt" -ErrorAction SilentlyContinue) -contains "hide-how=2" -and (Test-Path "$f\icons\00aa.img")) "the backup brings all of it back"
Check (Get-Process Dockt -ErrorAction SilentlyContinue) "Dockt runs again"
if (Test-Path "$f\crash.txt") { "FAILED  it stopped: $(Get-Content "$f\crash.txt")"; $script:fails++ }
Quit; "$fails failed"; if ($fails) { exit 1 }
