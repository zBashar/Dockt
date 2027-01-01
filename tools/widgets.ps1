# The widgets of the desktop: they stand at one distance with their edges in line, one that grows pushes the others on,
# everything on them can be pressed and typed on, carrying one is never a press, and a picture of all in every style.
# In parts that run beside each other: column, answers, grow, moons, timer, page, styles.
param([string]$Exe = ".\Dockt.exe", [string]$Part = "column")
$ErrorActionPreference = "Continue"
# "widgets pressed: answers" in the commit's message runs only that part.
if ("$env:SAID" -match "widgets pressed: " -and "$env:SAID" -notmatch "widgets pressed: [a-z ]*$Part") { "left out"; exit 0 }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] m, uint f);
  public static int Size(int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsW(m, 0); }
}
"@
[L]::SetProcessDPIAware() | Out-Null; "size $([L]::Size(1920, 1080))"; Start-Sleep 3; $fails = 0; $none = [IntPtr]::Zero
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
$fine = New-Object Drawing.Imaging.EncoderParameters 1; $fine.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 86L
# A picture of a part of the screen, into the log.
function Say($name, $x = 800, $y = 0, $w = 1120, $h = 1040) { $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x, $y, 0, 0, $b.Size); $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $fine); $g.Dispose(); $b.Dispose(); Write-Host ("LOOK $name " + [Convert]::ToBase64String($m.ToArray())) }
function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
function State { $f = "$env:DOCKT_FOLDER\desk-state.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW([L]::FindWindowW("DocktDesk", [NullString]::Value), 0x806E, $none, $none) | Out-Null; foreach ($n in 1..30) { Start-Sleep -Milliseconds 50; if (Test-Path $f) { break } }; Start-Sleep -Milliseconds 40; Get-Content $f -ErrorAction SilentlyContinue }
function Boxes { $o = [ordered]@{}; foreach ($l in (State) -match "^widget ") { $p = $l -split " "; $o[$p[1]] = @([int]$p[2], [int]$p[3], [int]$p[4], [int]$p[5]) }; $o }
function Told($name) { (State) -match "^card $name " | Select-Object -First 1 }
function To($x, $y) { [L]::SetCursorPos($x, $y) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); [L]::mouse_event(1, -1, 0, 0, $none); Start-Sleep -Milliseconds 120 }
function Click { [L]::mouse_event(2, 0, 0, 0, $none); Start-Sleep -Milliseconds 40; [L]::mouse_event(4, 0, 0, 0, $none); Start-Sleep -Milliseconds 350 }
function Zone($name, $what) { (State) -match "^zone $name $([regex]::Escape($what)) " | Select-Object -First 1 }
# Presses what a card shows under this name. A thing that shows only under the mouse is looked for again once it is there.
function Press($name, $what) { $z = Zone $name $what; if (-not $z) { Check $false "${name}: there is no $what"; return }; $p = $z -split " "; To ([int]$p[4]) ([int]$p[5]); Click }
function Write-Keys($t) { try { [Windows.Forms.SendKeys]::SendWait($t) } catch { "keys ${t}: $($_.Exception.InnerException)" }; Start-Sleep -Milliseconds 300 }
function File($name) { Get-Content "$env:DOCKT_FOLDER\$name" -Raw -Encoding utf8 -ErrorAction SilentlyContinue }
function Clear-Way { foreach ($i in 1..2) { (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep -Milliseconds 900 } }
# No two nearer than the gap, neighbours exactly at it.
function Even($gap, $what) {
  $b = Boxes; $names = @($b.Keys); $bad = @(); $near = 0
  for ($i = 0; $i -lt $names.Count; $i++) { for ($j = $i + 1; $j -lt $names.Count; $j++) { $p = $b[$names[$i]]; $q = $b[$names[$j]]
    $dx = [Math]::Max($q[0] - $p[2], $p[0] - $q[2]); $dy = [Math]::Max($q[1] - $p[3], $p[1] - $q[3])
    if ($dx -lt $gap -and $dy -lt $gap) { $bad += "$($names[$i]) and $($names[$j]): $dx, $dy" }
    if ($dx -lt 0 -and $dy -eq $gap) { $near++ } } }
  Check ($bad.Count -eq 0 -and $names.Count -gt 1) "${what}: none on another or nearer than $gap$(if ($bad) { ': ' + ($bad -join '; ') })"; "        $near stand exactly $gap under another; $(($names | ForEach-Object { "$_ $($b[$_] -join ',')" }) -join ' | ')"
}
function InLine($names, $side, $what) { $b = Boxes; $v = @($names | ForEach-Object { $b[$_][$side] } | Select-Object -Unique); Check ($v.Count -eq 1) "${what}: $($v -join ', ')" }

$env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; New-Item -ItemType Directory -Force $env:KASHKOOL_STYLE | Out-Null
$paper = New-Object Drawing.Bitmap 1920, 1080; $p = [Drawing.Graphics]::FromImage($paper)
$sky = New-Object Drawing.Drawing2D.LinearGradientBrush (New-Object Drawing.Rectangle 0, 0, 1920, 1080), ([Drawing.Color]::FromArgb(38, 60, 104)), ([Drawing.Color]::FromArgb(196, 120, 110)), 60; $p.FillRectangle($sky, 0, 0, 1920, 1080)
foreach ($n in 0..14) { $p.FillEllipse((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(60, 255, 255, 255))), 700 + $n * 90, 60 + ($n * 173) % 900, 140, 140) }
$p.Dispose(); $paper.Save("$PWD\plain.bmp", [Drawing.Imaging.ImageFormat]::Bmp); Set-ItemProperty "HKCU:\Control Panel\Desktop" WallPaper "$PWD\plain.bmp"; rundll32.exe user32.dll, UpdatePerUserSystemParameters 1, True
function Begin($name, $more, $desk, $look) {
  $env:DOCKT_FOLDER = "$PWD\widgets-$name"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "dark=1`r`ndock=1`r`ncursors=0`r`ntown=Riyadh`r`n$more"); [IO.File]::WriteAllText("$env:DOCKT_FOLDER\desk.txt", ($desk -join "`r`n")); if ($look) { [IO.File]::WriteAllText("$env:DOCKT_FOLDER\desk-look.txt", ($look -join "`r`n")) }
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\todo.txt", "Call the printer`r`nSend the DUNE menu`r`n$([char]0x2713) Book the studio`r`nPick the packaging paper"); [IO.File]::WriteAllText("$env:DOCKT_FOLDER\note.txt", "Ideas for DUNE`r`nWarm sand, one deep green.`r`nCups first, bags after."); [IO.File]::WriteAllText("$env:DOCKT_FOLDER\photo.txt", "$PWD\plain.bmp")
  Clear-Way; To 300 700; Start-Process $Exe; Start-Sleep 8; Clear-Way
}
function End { [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, $none, $none) | Out-Null; Start-Sleep 2; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force }
function Window($title) { [L]::FindWindowW("DocktDesk", "Dockt $title") }

if ($Part -eq "column") {
# ---- as the person had them: a column at the right, unevenly, in the older file
Begin "column" "look=Windows`r`n" @("clock`t1626`t60`t1", "weather`t1626`t214`t1", "song`t1626`t366`t1", "pc`t1626`t520`t1", "todo`t1626`t680`t1")
$right = @("clock", "weather", "song", "pc", "todo"); Say "column"
Even 16 "the old places"; InLine $right 2 "their right edges are one line"
[L]::PostMessageW((Window "Music player"), 0x806F, [IntPtr]3, $none) | Out-Null; Start-Sleep -Milliseconds 90; Say "growing"; Start-Sleep 1; Say "grown"
Even 16 "one made large pushes the others"; $b = Boxes; $song = $b["song"]; Check (($song[2] - $song[0]) -eq 336) "it is large: $($song[2] - $song[0])"; InLine @("clock", "weather", "song", "pc") 2 "the right edges are still one line"
[L]::PostMessageW((Window "Music player"), 0x806F, [IntPtr]2, $none) | Out-Null; Start-Sleep 1; Even 16 "and back"; InLine $right 2 "and all in line again"

# ---- one is carried: the others make way while it is held, and it is not pressed by that
$b = Boxes; $c = $b["clock"]; $page = Told "clock"; To ([int](($c[0] + $c[2]) / 2)) ([int](($c[1] + $c[3]) / 2)); [L]::mouse_event(2, 0, 0, 0, $none); Start-Sleep -Milliseconds 80
foreach ($n in 1..30) { [L]::mouse_event(1, -2, 11, 0, $none); Start-Sleep -Milliseconds 16 }; Start-Sleep -Milliseconds 400; Say "carried"
[L]::mouse_event(4, 0, 0, 0, $none); Start-Sleep 1; Say "let-go"; Even 16 "let go between others"; InLine $right 2 "it joined their line"; Check ((Told "clock") -eq $page) "carrying is no press"; $now = Boxes; Check ($now["clock"][1] -gt $c[1] + 100) "it stands lower: $($now['clock'][1])"
End
}

if ($Part -eq "answers") {
# ---- everything answers
Begin "answers" "look=Windows`r`nlook=Mac`r`n" @("calendar`t1572`t60`t2", "todo`t1572`t430`t2", "timer`t1220`t60`t2", "stopwatch`t1220`t244`t2", "weather`t1220`t428`t2", "pc`t1220`t612`t2", "clock`t1220`t796`t2", "notes`t868`t60`t2", "world`t868`t430`t2", "song`t868`t612`t2")
Say "answers"; Even 16 "ten cards"
Press "clock" "Face 1"; Check ((Told "clock") -match "page 1 ") "the clock turns to the world: $(Told 'clock')"
Press "calendar" "Months 1"; Check ((Told "calendar") -match "month 1 ") "the calendar goes to the next month"; Press "calendar" "Now 0"; Press "calendar" "Day 15"; Check ((Told "calendar") -match "day [1-9]") "a day opens"
Press "calendar" "Add 0"; Write-Keys "14:30 Call"; Write-Keys "{ENTER}"; Check ((File "days.txt") -match "-15`t14:30 Call") "an entry is written down: $(File 'days.txt')"; Say "day" 1500 0 420 460
Press "todo" "Add 0"; Write-Keys "Buy milk"; Write-Keys "{ENTER}"; Check ((File "todo.txt") -match "Buy milk") "a task is typed on the card"
Press "todo" "Ring 0"; Start-Sleep -Milliseconds 60; Say "crossing" 1500 400 420 460; Check ((File "todo.txt") -match "$([char]0x2713) Call the printer") "a press on its ring crosses it out: $((File 'todo.txt') -replace "`r`n", ' / ')"; Start-Sleep 1; Say "crossed" 1500 400 420 460
Press "todo" "Ring 0"; Check ((File "todo.txt") -notmatch "$([char]0x2713) Call the printer") "a second one takes that back"
Press "todo" "Words 1"; Write-Keys "{END} today"; Write-Keys "{ENTER}"; Check ((File "todo.txt") -match "DUNE menu today") "its words can be changed: $((File 'todo.txt') -replace "`r`n", ' / ')"
Press "todo" "Clear 0"; Check ((File "todo.txt") -notmatch "Book the studio") "the finished ones are cleared"
$z = (Zone "todo" "Words 0") -split " "; To ([int]$z[4]) ([int]$z[5]); $z = (Zone "todo" "Grip 0") -split " "; if ($z.Count -gt 5) { To ([int]$z[4]) ([int]$z[5]); [L]::mouse_event(2, 0, 0, 0, $none); foreach ($n in 1..12) { [L]::mouse_event(1, 0, 6, 0, $none); Start-Sleep -Milliseconds 16 }; Say "sorting" 1500 400 420 460; [L]::mouse_event(4, 0, 0, 0, $none); Start-Sleep -Milliseconds 500 }; $l = (File "todo.txt") -split "`r`n"; Check ($l[0] -ne "Call the printer") "a task is pulled to another place: $($l -join ' / ')"
Press "timer" "Newquick 0"; Write-Keys "12"; Write-Keys "{ENTER}"; Press "timer" "Newquick 0"; Write-Keys "1:30"; Write-Keys "{ENTER}"; Check ((File "timer.txt") -match "quick 90000 300000 600000 720000 1500000") "two buttons of one's own: $((File 'timer.txt') -replace "`r`n", ' / ')"
$z = (Zone "timer" "Quick 1") -split " "; To ([int]$z[4]) ([int]$z[5]); Say "timer-own" 1140 40 420 360; Press "timer" "Unquick 1"; Check ((File "timer.txt") -match "quick 90000 600000 720000 1500000") "one is taken off"
Press "timer" "More 60"; Press "timer" "More 1"; Check ((File "timer.txt") -match "timer 155000 0 0") "minutes and seconds go up by themselves: $(((File 'timer.txt') -split "`r`n")[0])"; [L]::mouse_event(0x800, 0, 0, -120, $none); Start-Sleep -Milliseconds 200; Check ((File "timer.txt") -match "timer 150000 0 0") "the wheel turns the part under the mouse: $(((File 'timer.txt') -split "`r`n")[0])"
Press "timer" "Quick 1"; Press "timer" "Start 0"; Start-Sleep 1; Check ((File "timer.txt") -match "timer \d+ [1-9]") "the timer starts: $((File 'timer.txt') -replace "`r`n", ' / ')"; Say "timer" 1140 40 420 360; Press "timer" "More 1"; Press "timer" "Start 0"; Check ((File "timer.txt") -match "timer \d+ \d+ [1-9]") "and pauses"; Press "timer" "Stop 0"; Check ((File "timer.txt") -match "timer \d+ 0 0") "and stops"
Press "timer" "Length 60"; Write-Keys "0:03"; Write-Keys "{ENTER}"; Start-Sleep 5; Say "timer-up" 1140 40 420 360; Check ((State) -match "^zone timer Stop 0 ") "time is up and it says so"; Press "timer" "Stop 0"
Press "stopwatch" "Start 1"; Start-Sleep -Milliseconds 700; Press "stopwatch" "Lap 0"; Press "stopwatch" "Start 1"; Check ((File "timer.txt") -match "stopwatch 0 \d+ \d+") "the stopwatch counts: $((File 'timer.txt') -replace "`r`n", ' / ')"
Press "weather" "Face 0"; Start-Sleep -Milliseconds 300; Say "weather-hours" 1140 400 420 220; Press "weather" "Face 0"; Start-Sleep -Milliseconds 300; Say "weather-days" 1140 400 420 220; Press "weather" "Face 0"; Press "weather" "City 0"; Write-Keys "Jed"; Say "weather-city" 1140 400 420 220; Write-Keys "{ESC}"; Press "weather" "Town 1"; Start-Sleep 1; Check ((File "settings.txt") -match "town=(?!Riyadh)") "the town is changed on the card: $(((File 'settings.txt') -split "`r`n") -match '^town=')"
Press "pc" "Page 1"; Start-Sleep 3; Say "pc" 1140 600 420 220; Check ((State) -match "^zone pc App 0 ") "the PC says what uses it most"; Press "pc" "Back 0"
Press "notes" "Note 0"; Write-Keys "^{END}{ENTER}Ask about lids."; Check ((File "note.txt") -match "after.`r`nAsk about lids") "a note is written: $((File 'note.txt') -replace "`r`n", ' / ')"; Say "notes" 800 40 420 420
Write-Keys "^ax"; Check ((File "note.txt").Trim() -eq "x") "all of it written over by one letter: $((File 'note.txt'))"
Write-Keys "^z"; Check ((File "note.txt") -match "after.`r`nAsk about lids") "Ctrl+Z brings the note back: $((File 'note.txt') -replace "`r`n", ' / ')"
Write-Keys "^y"; Check ((File "note.txt").Trim() -eq "x") "Ctrl+Y goes forward again"; Write-Keys "^z"
Set-Clipboard "Ideas`r`n$([char]0x0641)$([char]0x0643)$([char]0x0631)$([char]0x0629) $([char]0x062C)$([char]0x062F)$([char]0x064A)$([char]0x062F)$([char]0x0629)`r`nThird"; [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 400; "on the clipboard: $((Get-Clipboard) -join ' / ')"; Write-Keys "^a"; Write-Keys "^v"; if ((File "note.txt") -notmatch "Third") { Start-Sleep 1; Write-Keys "^a"; Write-Keys "^v" }; Check (@((File "note.txt").Trim() -split "`r`n").Count -eq 3 -and (File "note.txt") -match "Third") "what is pasted keeps its lines"; Say "notes-mixed" 800 40 420 420
Press "world" "Face 0"; Press "world" "Zone 9"; Check ((File "world.txt") -match "Tokyo") "a town is chosen for the clocks"; Say "cities" 800 400 420 220; Press "world" "Back 0"
Say "answered"; End
}

if ($Part -eq "page") {
# ---- the page of the settings: one gap for all with a slider, and one card alone
Begin "page" "look=Windows`r`n" @("clock`t1626`t60`t1", "weather`t1626`t214`t1", "song`t1626`t366`t1", "pc`t1626`t520`t1"); $edit = [L]::FindWindowW("DocktEdit", [NullString]::Value)
function Page { $f = "$env:DOCKT_FOLDER\edit.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW($edit, 0x803D, $none, $none) | Out-Null; foreach ($n in 1..30) { Start-Sleep -Milliseconds 50; if (Test-Path $f) { break } }; Start-Sleep -Milliseconds 40; Get-Content $f }
function On($hit) { $z = (Page) -match "$([regex]::Escape($hit))$" | Select-Object -First 1; if ($z) { $n = $z -split " "; To ([int]$n[1]) ([int]$n[2]); $true } else { Check $false "the page has no $hit"; $false } }
[L]::PostMessageW($edit, 0x803C, [IntPtr]13, $none) | Out-Null; Start-Sleep 1; Say "page" 0 0 1920 1040
if (On "Desk(Knob(0))") { [L]::mouse_event(2, 0, 0, 0, $none); foreach ($n in 1..10) { [L]::mouse_event(1, 8, 0, 0, $none); Start-Sleep -Milliseconds 20 }; Say "page-gap" 0 0 1920 1040; [L]::mouse_event(4, 0, 0, 0, $none); Start-Sleep 1; $gap = [int](((State) -match "^gap ")[0] -split " ")[1]; Check ($gap -gt 24) "the slider changes the gap: $gap"; Even $gap "with the new gap"; InLine @("clock", "weather", "song", "pc") 2 "and in line" }
if (On "Desk(About(4))") { Click; if (On "Desk(Knob(1))") { [L]::mouse_event(1, 60, 0, 0, $none); Click; Start-Sleep 1; Check ((File "desk-look.txt") -match "song size") "one card alone has its own size: $((File 'desk-look.txt') -replace "`r`n", ' / ')"; Even $gap "with one of its own size" }; if (On "Desk(Colour(4))") { Click }; if (On "Desk(Knob(3))") { [L]::mouse_event(1, -40, 0, 0, $none); Click }; Start-Sleep 1; Say "page-one" 0 0 1920 1040; if (On "Desk(Reset)") { Click; Check ((File "desk-look.txt") -notmatch "song ") "and goes back to be as all" } }
End
}

if ($Part -eq "styles") {
# ---- in every style, and in Arabic
$all = @("calendar`t1572`t60`t2", "todo`t1572`t430`t2", "timer`t1220`t60`t2", "sky`t1220`t244`t2", "weather`t1220`t428`t2", "prayer`t1220`t612`t2", "clock`t1220`t796`t2", "notes`t868`t60`t2", "world`t868`t430`t2", "song`t868`t612`t2", "cells`t868`t796`t2")
foreach ($style in "Windows", "Mac", "Liquid Glass", "Aero", "Clear", "Linux", "Kashkool", "Frosted") { Begin ($style -replace ' ') "look=$style`r`n" $all; Say "style-$($style -replace ' ')"; End }
Begin "arabic" "look=Mac`r`nlanguage=ar`r`n" $all; Say "style-arabic"; End
Begin "light" "look=Mac`r`ndark=0`r`n" ($all[0..6] + "photo`t868`t430`t2" + "stopwatch`t868`t612`t2" + "pc`t868`t796`t2"); Say "style-light"; End
}

if ($Part -eq "grow") {
# ---- a card shows more right where it stands: the others make way, nothing opens in the notch, and all goes back
function Same($a, $b) { -not (@($a.Keys) | Where-Object { ($a[$_] -join ",") -ne ($b[$_] -join ",") }) }
function In-Notch { $s = [L]::FindWindowW("DocktSheet", [NullString]::Value); [V]::IsWindowVisible($s) }
Add-Type 'using System; using System.Runtime.InteropServices; public static class V { [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h); }'
$five = @("clock`t1626`t60`t1", "sky`t1626`t210`t1", "pc`t1626`t360`t1", "song`t1626`t510`t1")
Begin "grow" "look=Windows`r`n" $five; $was = Boxes; $names = @("clock", "sky", "pc", "song"); $kept = File "desk.txt"
Press "sky" "Sky 0"; Say "sky-grown" 1400 0 520 1040; $b = Boxes; Check ((($b["sky"][3] - $b["sky"][1]) -gt 270) -and ((Told "sky") -match "grown 1")) "the moon's card grows: $($b['sky'][3] - $b['sky'][1]) tall"; Start-Sleep 1; Say "sky-rest" 1400 0 520 1040
Even 16 "the others make way"; InLine $names 2 "in one line"; Check (-not (In-Notch)) "nothing opens in the notch"; Check ((File "desk.txt") -eq $kept) "the places that are kept stay as they were"
Press "sky" "Sky 0"; Start-Sleep 1; Check (Same $was (Boxes)) "pressed again all stand as before"
Press "sky" "Sky 0"; Start-Sleep 1; To 700 600; Click; Start-Sleep 1; Check (Same $was (Boxes)) "a press beside it shuts it too"
Press "pc" "Page 1"; Start-Sleep 3; Press "pc" "App 0"; Start-Sleep 2; Say "pc-grown" 1400 0 520 1040; Check ((State) -match "^zone pc App 5 ") "the PC shows more programs right there"; Check (-not (In-Notch)) "and nothing opens in the notch"; Even 16 "beside the PC"
Press "sky" "Sky 0"; Start-Sleep 1; $n = @("sky", "pc") | Where-Object { (Told $_) -match "grown 1" }; Check (($n -join " ") -eq "sky") "only one is grown at a time: $($n -join ' ')"
$z = (Boxes)["sky"]; To ([int]($z[0] + 100)) ([int]($z[3] - 30)); [L]::mouse_event(2, 0, 0, 0, $none); foreach ($k in 1..20) { [L]::mouse_event(1, -30, 5, 0, $none); Start-Sleep -Milliseconds 16 }; [L]::mouse_event(4, 0, 0, 0, $none); Start-Sleep 1; $b = Boxes; Check ((($b["sky"][3] - $b["sky"][1]) -lt 140) -and ($b["sky"][0] -lt 1400)) "carried it is small again: $($b['sky'] -join ',')"; Even 16 "after carrying"; End
# At the foot of a full screen it grows upwards; where all is full it lies over the others for a while.
Begin "foot" "look=Windows`r`n" @("clock`t1626`t780`t1", "sky`t1626`t930`t1"); $was = Boxes; Press "sky" "Sky 0"; Start-Sleep 1; Say "sky-foot" 1400 0 520 1080; $b = Boxes; Check ([Math]::Abs($b["sky"][3] - $was["sky"][3]) -le 1) "low on the screen its foot stays: $($was['sky'] -join ',') then $($b['sky'] -join ',')"; Even 16 "at the foot"; Press "sky" "Sky 0"; Start-Sleep 1; Check (Same $was (Boxes)) "and back"; End
# The same with a full column above it and room in the next one: it opens where it is, and never leaves for the other column.
$m = 0; $col = foreach ($k in "clock", "weather", "song", "pc", "sky") { "$k`t1572`t$(60 + 184 * $m)`t1"; $m++ }
Begin "column" "look=Windows`r`n" $col; $was = Boxes; Press "sky" "Sky 0"; Start-Sleep 1; Say "sky-column" 1000 0 920 1080; $b = Boxes; Check (($b["sky"][0] -eq $was["sky"][0]) -and ($b["sky"][3] -gt $was["sky"][1]) -and ((Told "sky") -match "grown 1")) "under a full column it opens where it is: $($was['sky'] -join ',') then $($b['sky'] -join ',')"; Press "sky" "Sky 0"; Start-Sleep 1; Check (Same $was (Boxes)) "and back"; End
$n = 0; $full = foreach ($k in "sky", "clock", "weather", "song", "pc", "timer", "stopwatch", "world", "prayer", "cells") { "$k`t$(1572 - 352 * [Math]::Floor($n / 5))`t$(60 + 184 * ($n % 5))`t2"; $n++ }
Begin "full" "look=Windows`r`n" $full; $was = Boxes; Press "sky" "Sky 0"; Start-Sleep 1; Say "sky-full" 400 0 1520 1080; Check ((Told "sky") -match "grown 1") "on a full desktop it grows too"; Press "sky" "Sky 0"; Start-Sleep 1; Check (Same $was (Boxes)) "and all go back"; End
}

if ($Part -eq "moons") {
# ---- the grown moon in every style and in Arabic
foreach ($style in "Mac", "Liquid Glass", "Aero", "Clear", "Linux", "Kashkool", "Frosted", "Arabic", "Light") {
  $look = if ($style -eq "Arabic") { "look=Mac`r`nlanguage=ar`r`n" } elseif ($style -eq "Light") { "look=Mac`r`ndark=0`r`n" } else { "look=$style`r`n" }
  Begin "moon-$($style -replace ' ')" $look @("sky`t1572`t60`t2", "clock`t1572`t244`t2"); Press "sky" "Sky 0"; Start-Sleep 1; To 700 700; Say "moon-$($style -replace ' ')" 1540 40 380 580; End
}
}

if ($Part -eq "timer") {
# ---- the same timer on the board of the notch, and its page there
function Told-By($class, $message, $file) { $f = "$env:DOCKT_FOLDER\$file"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW([L]::FindWindowW($class, [NullString]::Value), $message, $none, $none) | Out-Null; foreach ($n in 1..30) { Start-Sleep -Milliseconds 50; if (Test-Path $f) { break } }; Start-Sleep -Milliseconds 40; Get-Content $f -ErrorAction SilentlyContinue }
function Notch-Press($hit) { $z = (Told-By "DocktNotch" 0x8069 "notch.txt") -match "zone .* $([regex]::Escape($hit))$" | Select-Object -First 1; if (-not $z) { Check $false "the notch has no $hit"; return }; $n = $z -split " "; To ([int](([int]$n[1] + [int]$n[3]) / 2)) ([int](([int]$n[2] + [int]$n[4]) / 2)); Click; Start-Sleep -Milliseconds 700 }
foreach ($style in "Windows", "Liquid Glass", "Kashkool", "Arabic") {
  $look = if ($style -eq "Arabic") { "look=Mac`r`nlanguage=ar`r`n" } else { "look=$style`r`n" }; Begin "notch-$($style -replace ' ')" "$($look)board=music+timer|calendar+notes|weather+moon`r`n" @("timer`t1572`t60`t2")
  To 960 14; Start-Sleep 2; Say "board-$($style -replace ' ')" 380 0 1160 620
  Notch-Press "Newquick"; Say "board-new-$($style -replace ' ')" 380 0 1160 620; Write-Keys "7"; Write-Keys "{ENTER}"; Check ((File "timer.txt") -match "quick 300000 420000 600000 1500000") "${style}: a button is typed in the notch: $((File 'timer.txt') -replace "`r`n", ' / ')"; Say "board-page-$($style -replace ' ')" 380 0 1160 620
  Write-Keys "{ESC}"; Start-Sleep 1; Notch-Press "Length"; Write-Keys "2:05"; Say "board-typed-$($style -replace ' ')" 380 0 1160 620; Write-Keys "{ENTER}"; Check ((File "timer.txt") -match "timer 125000 [1-9]") "${style}: any time is typed and runs: $(((File 'timer.txt') -split "`r`n")[0])"
  Write-Keys "{ESC}"; Start-Sleep 1; Say "board-runs-$($style -replace ' ')" 380 0 1530 620; Notch-Press "Halt"; Check ((File "timer.txt") -match "timer 125000 0 0") "${style}: it stops and keeps its length"; End
}
}

Get-Content "$env:DOCKT_FOLDER\stuck.txt" -TotalCount 260 -ErrorAction SilentlyContinue | ForEach-Object { "STUCK $_" }
"$fails failed"; exit $(if ($fails) { 1 } else { 0 })
