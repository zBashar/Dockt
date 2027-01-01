# Starts the bar on a real Windows desktop, uses it as a person would, kills it, and checks every time that Windows'
# own taskbar is back. Pictures of the screen go into the log as text: SHOT <name> <base64 png>.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
# A thing outside the person's own folders, for the search of the whole PC.
New-Item -ItemType Directory -Force "C:\dockt-far" | Out-Null; Set-Content "C:\dockt-far\farawaything.txt" "for the test"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] public struct BAR { public int size; public IntPtr hwnd; public uint msg; public uint edge; public RECT rc; public IntPtr lParam; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint id);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SystemParametersInfoW(uint a, uint b, out RECT r, uint c);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("shell32.dll")] public static extern IntPtr SHAppBarMessage(uint m, ref BAR d);
  public static int TaskbarState() { BAR d = new BAR(); d.size = Marshal.SizeOf(d); return (int)SHAppBarMessage(4, ref d); }
  public static RECT WorkArea() { RECT r; SystemParametersInfoW(48, 0, out r, 0); return r; }
}
"@
[W]::SetProcessDPIAware() | Out-Null
$fails = 0
function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
function Shot($name) {
  $name = $name -replace ' ', '-'
  $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $b = New-Object Drawing.Bitmap $s.Width, $s.Height
  $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size)
  $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Png)
  "SHOT $name " + [Convert]::ToBase64String($m.ToArray())
}
function Click($x, $y, $wait = 1200) { [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 150; [W]::mouse_event(2,0,0,0,0); [W]::mouse_event(4,0,0,0,0); Start-Sleep -Milliseconds $wait }
function Key($k, $up = $false) { [W]::keybd_event($k, 0, $(if ($up) { 2 } else { 0 }), 0); Start-Sleep -Milliseconds 120 }
function Tap($k) { Key $k; Key $k $true }
function Cards { $c = [W]::FindWindowW("DocktSwitch", [NullString]::Value); ($c -ne 0) -and [W]::IsWindowVisible($c) }
function Tray { [W]::FindWindowW("Shell_TrayWnd", [NullString]::Value) }
function TrayShows { [W]::IsWindowVisible((Tray)) }
function Bar { [W]::FindWindowW("Dockt", [NullString]::Value) }
function Wait($test, $seconds = 8) { foreach ($n in 1..($seconds * 4)) { if (& $test) { return $true }; Start-Sleep -Milliseconds 250 }; return $false }
function State {
  Remove-Item "$env:DOCKT_FOLDER\state.txt" -ErrorAction SilentlyContinue
  [W]::PostMessageW((Bar), 0x8006, 0, 0) | Out-Null
  Wait { Test-Path "$env:DOCKT_FOLDER\state.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
  Get-Content "$env:DOCKT_FOLDER\state.txt" -ErrorAction SilentlyContinue
}
# Every settings file of the tests says that the move to the starting look has happened, so each keeps the look it names.
function Settings($text) { [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=0`r`n" + $text) }
function Start-Bar { Start-Process $Exe; Wait { (Bar) -ne 0 } | Out-Null; Start-Sleep 3 }

$env:DOCKT_FOLDER = "$PWD\own"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null; $env:DOCKT_FULL_TEST = "1"
"Windows " + [Environment]::OSVersion.Version
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
# How well text reads on its ground, in every look, light and dark: counted, not judged by eye.
Start-Process $Exe "--contrast" -Wait
$contrast = @(Get-Content "$env:DOCKT_FOLDER\contrast.txt" -ErrorAction SilentlyContinue); $contrast
$low = @($contrast | Where-Object { $_ -match "text ([\d.]+) dim ([\d.]+)" -and (([double]$Matches[1] -lt 4.5) -or ([double]$Matches[2] -lt 4.5)) })
Check (($contrast.Count -ge 16) -and ($low.Count -eq 0)) "text reads at 4.5 to 1 or better in every look: $($low.Count) of $($contrast.Count) lines below"
Check ((Tray) -ne 0) "this machine has a taskbar to begin with"
Check (TrayShows) "and it shows"
$stateBefore = [W]::TaskbarState(); $areaBefore = [W]::WorkArea()
"taskbar state $stateBefore, work area $($areaBefore.l) $($areaBefore.t) $($areaBefore.r) $($areaBefore.b) of $($screen.Width) x $($screen.Height)"
$map = Start-Process charmap.exe -PassThru; Start-Sleep 3
# A file on the desktop for the search to find later (the search reads the folders when the bar starts).
$paper = Join-Path ([Environment]::GetFolderPath("Desktop")) "Dockt card paper.txt"
[IO.File]::WriteAllText($paper, "for the search")
Shot "before"

# ---- the bar comes up and the taskbar goes (first the bar alone, at the bottom, with the programs on it)
Settings "top=0`r`ndock=0`r`n"; Start-Bar
Check ((Bar) -ne 0) "the bar opens"
Check (Wait { -not (TrayShows) } 15) "the taskbar of Windows is put away"  # a slow machine takes a moment at its first start
Check (Test-Path "$env:DOCKT_FOLDER\taskbar.txt") "what it was set to is written down first"
$r = New-Object W+RECT; [W]::GetWindowRect((Bar), [ref]$r) | Out-Null
Check ($r.b -eq $screen.Height -and $r.l -eq 0 -and $r.r -eq $screen.Width -and ($r.b - $r.t) -ge 40) "the bar lies along the bottom: $($r.l) $($r.t) $($r.r) $($r.b)"
$area = [W]::WorkArea(); Check ($area.b -le $r.t) "windows keep clear of it: the work area ends at $($area.b)"
Wait { (State | Where-Object { $_ -match "^now cpu=\d+ ram=[1-9]" }).Count -eq 1 } 15 | Out-Null
$state = State; $state
$task = $state | Where-Object { $_ -match "^task \d+ \d+ 1 (charmap|Character Map)" } | Select-Object -First 1
Check ($null -ne $task) "an open program is on the bar"
Check (($state | Where-Object { $_ -match "^now cpu=\d+ ram=[1-9]" }).Count -eq 1) "the meters read the PC"
Shot "bar"
if ($env:DOCKT_COVERED) { "skipped the clicks: a welcome screen of Windows covers this desktop" } elseif ($task) {
  $x, $y = ($task -split " ")[1, 2]
  $map.Refresh(); $h = $map.MainWindowHandle
  [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
  Click $x $y; Check ([W]::IsIconic($h)) "a click on the program in front puts it down"
  Click $x $y; Check ((-not [W]::IsIconic($h)) -and [W]::GetForegroundWindow() -eq $h) "another click brings it back to the front"
}

# ---- Alt+Tab: cards, the window before, and a name typed
if (-not $env:DOCKT_COVERED) {
  $cmd = Start-Process cmd.exe "/k title Second window" -PassThru; Start-Sleep 3
  $map.Refresh(); $h = $map.MainWindowHandle; $cmd.Refresh()
  [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
  $first = [W]::GetForegroundWindow()
  Key 0x12; Tap 0x09; Start-Sleep 1
  Check (Cards) "Alt+Tab opens the cards"
  Shot "alt-tab"
  Key 0x12 $true; Start-Sleep 1
  Check (-not (Cards)) "letting go of Alt closes them"
  $second = [W]::GetForegroundWindow()
  Check ($second -ne $first -and $second -ne 0) "and goes to the window used before"
  Key 0x12; Tap 0x09; Tap 0x43; Tap 0x48; Tap 0x41; Start-Sleep 1; Shot "alt-tab-typed"
  Key 0x12 $true; Start-Sleep 1
  Check ([W]::GetForegroundWindow() -eq $h) "typing a few letters of a name goes to that window"
  Key 0x12; Tap 0x09; Tap 0x1B; Key 0x12 $true; Start-Sleep 1
  Check ([W]::GetForegroundWindow() -eq $h) "Esc leaves everything as it was"
  # ---- the cards lie in a row just above the bar; a number goes straight to a window; Del closes one and the cards stay
  Key 0x12; Tap 0x09; Start-Sleep 1
  $sr = New-Object W+RECT; $br = New-Object W+RECT
  [W]::GetWindowRect([W]::FindWindowW("DocktSwitch", [NullString]::Value), [ref]$sr) | Out-Null; [W]::GetWindowRect((Bar), [ref]$br) | Out-Null
  $mid = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
  $off = [Math]::Abs(($sr.t + $sr.b) / 2 - ($mid.Top + $mid.Bottom) / 2)
  Check ((Cards) -and $off -le 40) "the cards sit in the middle of the screen: $off away from it"
  Shot "alt-tab-row"
  Tap 0x32; Start-Sleep 1; Key 0x12 $true; Start-Sleep 1
  $now = [W]::GetForegroundWindow()
  Check ((-not (Cards)) -and $now -ne $h -and $now -ne 0) "a number goes straight to that window"
  [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
  $away = Start-Process cmd.exe "/k title Throwaway" -PassThru; Start-Sleep 3
  [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
  Key 0x12; Tap 0x09; Tap 0x54; Tap 0x48; Tap 0x52; Tap 0x4F; Tap 0x57; Start-Sleep 1
  Tap 0x2E; $gone = Wait { $away.Refresh(); $away.HasExited } 6
  Check $gone "Del closes the chosen window"
  Check (Cards) "and the cards stay open"
  Tap 0x1B; Key 0x12 $true; Start-Sleep 1
  Check (-not (Cards)) "Esc puts them away again"
  if (-not $away.HasExited) { Stop-Process -Id $away.Id -Force -ErrorAction SilentlyContinue }
  [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
  # ---- windows that are put down keep their picture, as in Windows' own Alt+Tab
  $cmd.Refresh(); [W]::ShowWindow($h, 6) | Out-Null; [W]::ShowWindow($cmd.MainWindowHandle, 6) | Out-Null; Start-Sleep 2
  Key 0x12; Tap 0x09; Start-Sleep 1; Shot "alt-tab-put-down"; Tap 0x1B; Key 0x12 $true; Start-Sleep 1
  # ---- resting on a program shows its windows, also while they are put down
  $t = (State | Where-Object { $_ -match "^task \d+ \d+ 1 (charmap|Character Map)" } | Select-Object -First 1) -split " "
  [W]::SetCursorPos($t[1], $t[2]) | Out-Null; Start-Sleep 2
  Check ((State | Where-Object { $_ -eq "peek 1" }).Count -eq 1) "resting on a program shows its window"
  Shot "peek-put-down"
  [W]::SetCursorPos(300, 300) | Out-Null; Start-Sleep 2
  Check ((State | Where-Object { $_ -eq "peek 0" }).Count -eq 1) "moving away takes the pictures down"
  [W]::ShowWindow($h, 9) | Out-Null; Start-Sleep 1
  [W]::SetCursorPos($t[1], $t[2]) | Out-Null; Start-Sleep 2; Shot "peek"
  $p = [W]::FindWindowW("DocktPeek", [NullString]::Value); $pr = New-Object W+RECT; [W]::GetWindowRect($p, [ref]$pr) | Out-Null
  [W]::ShowWindow($h, 6) | Out-Null; Start-Sleep 1
  Click ([int](($pr.l + $pr.r) / 2)) ([int](($pr.t + $pr.b) / 2)) 1500
  Check ((-not [W]::IsIconic($h)) -and [W]::GetForegroundWindow() -eq $h) "a press on a picture brings that window forward"
  [W]::SetCursorPos(300, 300) | Out-Null; Start-Sleep 1
  # ---- the Windows key: search, sums, a timer
  function Finder { [W]::FindWindowW("DocktFind", [NullString]::Value) }
  function Found {
    Remove-Item "$env:DOCKT_FOLDER\find.txt" -ErrorAction SilentlyContinue
    [W]::PostMessageW((Finder), 0x8022, 0, 0) | Out-Null
    Wait { Test-Path "$env:DOCKT_FOLDER\find.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
    Get-Content "$env:DOCKT_FOLDER\find.txt" -ErrorAction SilentlyContinue
  }
  function Keys($k, $wait = 900) { [Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds $wait }
  Tap 0x5B; Start-Sleep 2
  Check ([W]::IsWindowVisible((Finder))) "the Windows key opens the search"
  Check ([W]::GetForegroundWindow() -eq (Finder)) "and it has the keyboard"
  Shot "menu"
  $f = Found
  Check (($f | Where-Object { $_ -match "^home 1 zones (\d+)" -and [int]$Matches[1] -ge 15 }).Count -eq 1) "before anything is typed the menu shows tiles, programs, folders and buttons"
  $z = ($f | Where-Object { $_ -match "^zone Every" }) -split " "; $fr = New-Object W+RECT; [W]::GetWindowRect((Finder), [ref]$fr) | Out-Null
  Click ($fr.l + [int]$z[2]) ($fr.t + [int]$z[3]) 1000
  Check ((Found | Where-Object { $_ -match "every 1" }).Count -eq 1) "a press on All programs shows them all"
  Shot "menu-all-programs"
  Click ($fr.l + [int]$z[2]) ($fr.t + [int]$z[3]) 800
  foreach ($sum in @("18{%} of 240", "= 43.2"), @("2{+}3*4", "= 14"), @("{(}1{+}2{)}/4", "= 0.75")) {
    Keys "^a{BS}" 300; Keys $sum[0]
    $f = Found; Check (($f | Where-Object { $_ -like "found $($sum[1])`t*" }).Count -eq 1) "a sum: $($sum[0]) $($sum[1])"
  }
  Shot "search-sum"
  Keys "^a{BS}" 300; Keys "char"; $f = Found; $f
  Check (($f | Where-Object { $_ -like "found Character Map`tApp*" }).Count -eq 1) "a program is found by the start of its name"
  Shot "search-program"
  Check (($f | Where-Object { $_ -eq "card Character Map" }).Count -eq 1) "the chosen result has a card of its own"
  Check ((($f | Where-Object { $_ -match "^action 0 Enter \d+ \d+ Open$" }).Count -eq 1) -and (($f | Where-Object { $_ -match "^action \d+ Admin " }).Count -eq 1)) "the card of a program offers to open it, also as administrator"
  # The line of text: Ctrl+A takes all of it, the mouse puts the caret, Ctrl+P pins the chosen result to the menu.
  Keys "^a" 400; $f = Found
  Check (($f | Where-Object { $_ -eq "selected char" }).Count -eq 1) "Ctrl+A selects what was typed"
  $ln = ($f | Where-Object { $_ -match "^line " }) -split " "
  Click ($fr.l + [int]$ln[1] + 1) ($fr.t + [int]$ln[3]) 500; Keys "x" 500; $f = Found
  Check (($f | Where-Object { $_ -eq "typed xchar" }).Count -eq 1) "a press in the line puts the caret there"
  Keys "^a{BS}" 300; Keys "char"
  Keys "^p" 600; $f = Found
  Check (($f | Where-Object { $_ -match "^pins .*charmap" }).Count -eq 1) "Ctrl+P pins the chosen program to the menu"
  Check (($f | Where-Object { $_ -match "^action \d+ Pin \d+ \d+ Unpin from the menu$" }).Count -eq 1) "and its card offers to unpin it"
  Keys "^p" 600
  Check (@(Found | Where-Object { $_ -match "^pins .*charmap" }).Count -eq 0) "Ctrl+P again takes it off"
  # The whole PC is searched, not only the person's own folders. Its names are gathered a little after the start.
  $far = $false
  foreach ($try in 1..24) {
    Keys "^a{BS}" 300; Keys "farawayth" 700
    if ((Found | Where-Object { $_ -eq "card farawaything.txt" }).Count -eq 1) { $far = $true; break }
    Start-Sleep 5
  }
  Check $far "the search finds a file anywhere on the PC (try $try)"
  # Lock, sleep, restart and shut down ask first. Only the question is tried, never the answer.
  Keys "^a{BS}" 600; $f = Found
  $z = ($f | Where-Object { $_ -match "^zone Power\(0\)" }) -split " "
  if ($z.Count -gt 3) {
    Click ($fr.l + [int]$z[2]) ($fr.t + [int]$z[3]) 900
    Check ((Found | Where-Object { $_ -match "^ask 0 " }).Count -eq 1) "a press on Lock asks first, with what will happen in words"
    Shot "ask-lock"; Tap 0x1B; Start-Sleep 1
    Check (((Found | Where-Object { $_ -match "^ask " }).Count -eq 0) -and [W]::IsWindowVisible((Finder))) "Escape leaves the question, and the menu stays"
  }
  Keys "char"
  # A file: where it lies, and its path for the clipboard. (The press for an administrator is never tried: Windows would ask.)
  Keys "^a{BS}" 300; Keys "card paper"; $f = Found
  if (($f | Where-Object { $_ -like "card Dockt card paper*" }).Count -eq 1) {
    Check ((($f | Where-Object { $_ -match "^action \d+ Where " }).Count -eq 1) -and (($f | Where-Object { $_ -match "^action \d+ Path " }).Count -eq 1)) "the card of a file offers its place and its path"
    $z = ($f | Where-Object { $_ -match "^action \d+ Path " } | Select-Object -First 1) -split " "
    Set-Clipboard "nothing yet"
    Click ($fr.l + [int]$z[3]) ($fr.t + [int]$z[4]) 1000
    Check ((Get-Clipboard -Raw) -eq $paper) "a press on Copy path puts the path on the clipboard"
    Shot "search-card"
    [W]::SetCursorPos(300, 300) | Out-Null
  } else { "the file on the desktop was not listed, so its card was not tried"; $f | Select-Object -First 8; Shot "search-card" }
  Keys "^a{BS}" 300; Keys "display"; $f = Found
  Check (($f | Where-Object { $_ -like "found Display`tSettings*" }).Count -eq 1) "a page of the settings is found"
  Keys "^a{BS}" 300; Keys "timer 10 min"; Shot "search-timer"; Keys "{ENTER}" 1500
  Check (-not [W]::IsWindowVisible((Finder))) "Enter does the first one and the search closes"
  $st = State
  Check (($st | Where-Object { $_ -eq "timer 1" }).Count -eq 1) "timer 10 min starts a timer"
  Check ((($st | Where-Object { $_ -match "^zone \d+ \d+ Card" }).Count -eq 1) -and (($st | Where-Object { $_ -match "^zone \d+ \d+ Pill" }).Count -eq 0)) "it shows in the small card by the clock, and the pill stays away: that one is for a song"
  Shot "timer-card"
  # With the switch for it, the pill takes timers and notifications too.
  Settings "top=0`r`ndock=0`r`npill_all=1`r`n"; [W]::PostMessageW((Bar), 0x800b, 0, 0) | Out-Null; Start-Sleep 2
  $st = State
  Check ((($st | Where-Object { $_ -match "^zone \d+ \d+ Pill" }).Count -eq 1) -and (($st | Where-Object { $_ -match "^zone \d+ \d+ Card" }).Count -eq 0)) "with the switch on, the timer is in the pill"
  Shot "timer-in-pill"
  # ---- a thing to do is typed into the search, shows on the bar, and is ticked off in the pill
  Tap 0x5B; Start-Sleep 1; Keys "todo buy milk"; Shot "search-todo"; Keys "{ENTER}" 1500
  Check ((Get-Content "$env:DOCKT_FOLDER\todo.txt" -ErrorAction SilentlyContinue) -eq "buy milk") "todo buy milk is written down"
  $state = State
  Check (($state | Where-Object { $_ -match "^widget 0 todo  1 to do" }).Count -eq 1) "and counted on the bar"
  $z = ($state | Where-Object { $_ -match "^zone \d+ \d+ Widget\(0\)" }) -split " "
  if ($z) {
    Click $z[1] $z[2] 1500
    Check ((State | Where-Object { $_ -eq "panel 1" }).Count -eq 1) "a press on it opens the list"
    Shot "todo-open"
    Click $z[1] $z[2] 1500
    Check ((State | Where-Object { $_ -eq "panel 0" }).Count -eq 1) "a second press folds it up"
  } else { Check $false "the to-do widget has a place on the bar" }
  Tap 0x5B; Start-Sleep 1; Keys "{ESC}"; Check (-not [W]::IsWindowVisible((Finder))) "Esc closes the search"
  Tap 0x5B; Start-Sleep 1
  $z = (Found | Where-Object { $_ -match "^esc \d+ \d+$" } | Select-Object -First 1) -split " "
  if ($z) {
    [W]::GetWindowRect((Finder), [ref]$fr) | Out-Null
    Click ($fr.l + [int]$z[1]) ($fr.t + [int]$z[2]) 1000
    Check (-not [W]::IsWindowVisible((Finder))) "a press on the esc chip closes the search too"
  } else { Check $false "the search has an esc chip" }
  if ([W]::IsWindowVisible((Finder))) { Keys "{ESC}" }
  Key 0x5B; Tap 0x44; Key 0x5B $true; Start-Sleep 2
  Check (-not [W]::IsWindowVisible((Finder))) "the Windows key with another key is left to Windows"
  Key 0x5B; Tap 0x44; Key 0x5B $true; Start-Sleep 1
  # Windows+A and Windows+N open the bar's own panels, Windows+Q its search
  $sheetW = [W]::FindWindowW("DocktSheet", [NullString]::Value)
  Key 0x5B; Tap 0x41; Key 0x5B $true; Start-Sleep 2
  Check ([W]::IsWindowVisible($sheetW) -and -not [W]::IsWindowVisible((Finder))) "Windows+A opens the bar's own quick controls"
  Shot "win-a"
  Key 0x5B; Tap 0x41; Key 0x5B $true; Start-Sleep 2
  Check (-not [W]::IsWindowVisible($sheetW)) "and again sends them away"
  Key 0x5B; Tap 0x51; Key 0x5B $true; Start-Sleep 2
  Check ([W]::IsWindowVisible((Finder))) "Windows+Q opens the search"
  Keys "{ESC}"
  # Windows+S opens the search too, and Windows+E never does: it belongs to the file explorer
  Key 0x5B; Tap 0x53; Key 0x5B $true; Start-Sleep 2
  Check ([W]::IsWindowVisible((Finder))) "Windows+S opens the search"
  Keys "{ESC}"
  Key 0x5B; Tap 0x45; Key 0x5B $true; Start-Sleep 3
  Check (-not [W]::IsWindowVisible((Finder))) "Windows+E does not open the search"
  foreach ($round in 1..5) { $e = [W]::FindWindowW("CabinetWClass", [NullString]::Value); if ($e -eq [IntPtr]::Zero) { break }; [W]::PostMessageW($e, 0x10, 0, 0) | Out-Null; Start-Sleep -Milliseconds 700 }
  if ([W]::IsWindowVisible((Finder))) { Keys "{ESC}" }
  # The Windows key alone still opens the search after all that, and closes it again
  Tap 0x5B; Start-Sleep 2
  Check ([W]::IsWindowVisible((Finder))) "the Windows key alone still opens the search"
  Tap 0x5B; Start-Sleep 2
  Check (-not [W]::IsWindowVisible((Finder))) "and pressed again closes it"
  # Pressed twice, quickly or slowly or while the search is still opening: the search opens and closes, and Windows'
  # own Start or search never comes instead
  Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Front {
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  public static string Name() { uint p; GetWindowThreadProcessId(GetForegroundWindow(), out p); try { return System.Diagnostics.Process.GetProcessById((int)p).ProcessName; } catch { return ""; } }
  public static void Twice(int held, int between) { for (int n = 0; n < 2; n++) { keybd_event(0x5B, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(held); keybd_event(0x5B, 0, 2, UIntPtr.Zero); if (n == 0) System.Threading.Thread.Sleep(between); } }
}
"@
  $own = 0; $shut = 0; $rounds = 0
  foreach ($gap in 15, 40, 80, 150, 300, 600, 15, 40, 80, 150) {
    [Front]::Twice(20, $gap); Start-Sleep -Milliseconds 1500; $rounds++
    $front = [Front]::Name()
    if ($front -match "StartMenuExperienceHost|SearchHost|SearchApp|ShellExperienceHost") { $own++; "twice with $gap ms: Windows' own came ($front)"; Tap 0x1B; Start-Sleep 1 }
    if (-not [W]::IsWindowVisible((Finder))) { $shut++ } else { "twice with $gap ms: the search stayed open"; Keys "{ESC}" }
  }
  Check ($own -eq 0) "the Windows key pressed twice never brings Windows' own Start or search: $own of $rounds"
  Check ($shut -eq $rounds) "and twice opens and closes the search each time: $shut of $rounds"
  # ---- the pill opens when the mouse rests on it
  $z = (State | Where-Object { $_ -match "^zone \d+ \d+ Pill" }) -split " "
  [W]::SetCursorPos($z[1], $z[2]) | Out-Null; Start-Sleep 2
  Check ((State | Where-Object { $_ -eq "panel 0" }).Count -eq 1) "resting on the pill does not open it"
  Click $z[1] $z[2] 1500
  Check ((State | Where-Object { $_ -eq "panel 1" }).Count -eq 1) "a press on the pill opens it"
  Shot "dashboard"
  # Each card opens in place of the others, and a way back leads to them again.
  $dash = [W]::FindWindowW("DocktPanel", [NullString]::Value)
  # The card of the weather offers the towns of where the clock is set.
  $zoneWas = (tzutil /g); tzutil /s "Arab Standard Time"
  foreach ($card in 1..5) {
    [W]::PostMessageW($dash, 0x802A, 500 + $card, 0) | Out-Null; Start-Sleep -Milliseconds 900
    Shot "card-$card"
    [W]::PostMessageW($dash, 0x802A, 510, 0) | Out-Null; Start-Sleep -Milliseconds 500
  }
  tzutil /s $zoneWas
  Check ([W]::IsWindowVisible($dash)) "the cards of the dashboard open in place and lead back"
  # A task is typed in the to-do card itself and added with Enter.
  [W]::PostMessageW($dash, 0x802A, 502, 0) | Out-Null; Start-Sleep -Milliseconds 900
  foreach ($c in "water the palms".ToCharArray()) { [W]::PostMessageW($dash, 0x0102, [int]$c, 0) | Out-Null }
  Start-Sleep -Milliseconds 400; Shot "todo-typed"
  [W]::PostMessageW($dash, 0x0100, 0x0D, 0) | Out-Null; Start-Sleep -Milliseconds 800
  Check ((Get-Content "$env:DOCKT_FOLDER\todo.txt" -Raw -ErrorAction SilentlyContinue) -match "water the palms") "a task typed in the to-do card is added"
  Check ([W]::IsWindowVisible($dash)) "and the card stays open for the next one"
  [W]::PostMessageW($dash, 0x802A, 510, 0) | Out-Null; Start-Sleep -Milliseconds 500
  Click 300 300 1500
  Check ((State | Where-Object { $_ -eq "panel 0" }).Count -eq 1) "a press elsewhere folds it up"
  # What the islands open: the bar's own panels for the PC and for the day.
  foreach ($zone in "Status", "Clock") {
    $z = (State | Where-Object { $_ -match "^zone \d+ \d+ $zone" }) -split " "
    if ($z) {
      Click $z[1] $z[2] 2500
      $sheet = [W]::FindWindowW("DocktSheet", [NullString]::Value)
      Check ([W]::IsWindowVisible($sheet)) "a press on $zone opens the bar's own panel"
      Shot "opens-$zone"
      if ($zone -eq "Status") {
        $pr = New-Object W+RECT
        # The buttons below open their small page in the same panel, and Esc leads back out of it.
        function SheetState { Remove-Item "$env:DOCKT_FOLDER\sheet.txt" -ErrorAction SilentlyContinue; [W]::PostMessageW($sheet, 0x8052, 0, 0) | Out-Null; Wait { Test-Path "$env:DOCKT_FOLDER\sheet.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200; Get-Content "$env:DOCKT_FOLDER\sheet.txt" }
        foreach ($page in 5, 0, 4, 2) {
          $st = SheetState
          $b = ($st | Where-Object { $_ -match "^zone Page\($page\) " }) -split " "
          [W]::GetWindowRect($sheet, [ref]$pr) | Out-Null
          if ($b) {
            Click ($pr.l + [int]$b[2]) ($pr.t + [int]$b[3]) 1200
            $st = SheetState
            Check ([W]::IsWindowVisible($sheet) -and ($st -notcontains "sub 0")) "button $page of the quick panel opens its small page in the panel"
            Shot "small-page-$page"
            Tap 0x1B; Start-Sleep -Milliseconds 700
            Check ([W]::IsWindowVisible($sheet) -and ((SheetState) -contains "sub 0")) "and Esc leads back to the panel"
          } else { Check $false "the quick panel has its button $page" }
        }
      }
      Tap 0x1B; Start-Sleep 1
      Check (-not [W]::IsWindowVisible($sheet)) "and Esc sends it back"
    }
  }
  Stop-Process -Id $cmd.Id -Force -ErrorAction SilentlyContinue
}

# ---- other looks and the top of the screen. A second start takes the place of the first.
foreach ($look in "Mac", "Liquid Glass", "Aero", "Kashkool") {
  Settings "look=$look`r`ndark=1`r`n"; Start-Bar; Shot "look-$look"
}
Settings "look=Windows`r`ndark=0`r`ntop=1`r`nseconds=1`r`n"; Start-Bar
[W]::GetWindowRect((Bar), [ref]$r) | Out-Null
Check ($r.t -eq 0) "the bar can lie along the top: $($r.l) $($r.t) $($r.r) $($r.b)"
Check (-not (TrayShows)) "the taskbar stays away through all of this"
Check (Wait { @(Get-Process Dockt).Count -le 3 } 15) "old runs have ended: $(@(Get-Process Dockt).Count) left"
Shot "look-top"

# ---- widgets, and the newer looks
Settings "look=Neon`r`nnetwork=1`r`ndisk=1`r`nuptime=1`r`nworld=London`r`ntown=London`r`n"; Start-Bar
$state = State
Check (($state | Where-Object { $_ -match "^widget \d+ world London \d+:\d\d" }).Count -eq 1) "a second clock tells the time of another town"
Check (($state | Where-Object { $_ -match "^widget \d+ disk Disk [1-9]\d* GB free" }).Count -eq 1) "the disk widget reads the free room"
Check (($state | Where-Object { $_ -match "^widget \d+ network Net " }).Count -eq 1) "the network widget is there"
$sky = Wait { (State | Where-Object { $_ -match 'weather Weather \{ town: "London", degrees: -?\d' }).Count -eq 1 } 20
Check $sky "the weather of a town is read from Open-Meteo"
State | Where-Object { $_ -match "^(widget|weather)" }
Shot "widgets-Neon"

# ---- more widgets, the rate of money, and a file on the shelf
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\shelf.txt", "$Exe`r`n")
Settings "look=Mint`r`nmeters=0`r`nmore=date,hijri,week,year,day,memory,address,ping,bin`r`nrate=usd sar`r`n"; Start-Bar
$money = Wait { (State | Where-Object { $_ -match 'rate Rate \{ pair: "usd sar", worth: 3\.7' }).Count -eq 1 } 20
Check $money "what a dollar is worth in riyals is read"
Start-Sleep 3; $state = State
$state | Where-Object { $_ -match "^(widget|rate)" }
if (-not $state) {
  "no answer from the bar. running: $(@(Get-Process Dockt -ErrorAction SilentlyContinue).Count), window: $(Bar)"
  Get-Content "$env:DOCKT_FOLDER\crash.txt" -ErrorAction SilentlyContinue
  Get-WinEvent -FilterHashtable @{ LogName = "Application"; Level = 2 } -MaxEvents 3 -ErrorAction SilentlyContinue | ForEach-Object { ($_.Message -split "`n" | Select-Object -First 8) -join " | " }
}
Check (($state | Where-Object { $_ -match "^widget \d+ shelf  1 file" }).Count -eq 1) "a file on the shelf is counted"
Check (($state | Where-Object { $_ -match "^widget \d+ date  .* \d+$" }).Count -eq 1) "the date, with the number of the week"
Check (($state | Where-Object { $_ -match "^widget \d+ year Day · Year \d+% · \d+%" }).Count -eq 1) "how much of the day and of the year has passed, in one widget"
Check (@($state | Where-Object { $_ -match "^widget \d+ (week|day|memory|volume) " }).Count -eq 0) "widgets that showed the same thing twice are gone: old names lead to the merged ones"
Check (($state | Where-Object { $_ -match "^widget \d+ ping Ping (\d+ ms|no answer)" }).Count -eq 1) "how fast the internet answers"
Check (($state | Where-Object { $_ -match "^widget \d+ bin " }).Count -eq 1) "the Recycle Bin"
Check (($state | Where-Object { $_ -match "^widget \d+ hijri Hijri \S" }).Count -eq 1) "the Hijri date"
"week by Windows: $(Get-Date -UFormat %V)"
Shot "widgets-more"
$z = ($state | Where-Object { $_ -match "^zone \d+ \d+ Widget\(0\)" }) -split " "
if ($z -and -not $env:DOCKT_COVERED) { Click $z[1] $z[2] 1500; Shot "shelf-open"; Click $z[1] $z[2] 1000 }
# ---- "Dockt settings": every press changes the bar at once
if (-not $env:DOCKT_COVERED) {
  $edit = [W]::FindWindowW("DocktEdit", [NullString]::Value)
  function Edit {
    Remove-Item "$env:DOCKT_FOLDER\edit.txt" -ErrorAction SilentlyContinue
    [W]::PostMessageW($edit, 0x803D, 0, 0) | Out-Null
    Wait { Test-Path "$env:DOCKT_FOLDER\edit.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
    Get-Content "$env:DOCKT_FOLDER\edit.txt" -ErrorAction SilentlyContinue
  }
  function Press($what) {
    # A long section scrolls: what is not in sight is looked for further down, then the section goes back up.
    foreach ($try in 0..11) {
      $z = (Edit | Where-Object { $_ -like "zone * $what" } | Select-Object -First 1) -split " "
      if ($z) { break }
      [W]::PostMessageW($edit, 0x020A, $(if ($try -lt 6) { -7864320 } else { 7864320 }), 0) | Out-Null; Start-Sleep -Milliseconds 600
    }
    if ($z) { Click $z[1] $z[2] 1500 } else { Check $false "the window has $what to press" }
  }
  [W]::PostMessageW($edit, 0x803C, 0, 0) | Out-Null; Start-Sleep 2
  Check ([W]::IsWindowVisible($edit)) "the window to make it yours opens"
  Shot "make-it-yours"
  Check ((Edit | Select-Object -First 1) -eq "more rate,date,hijri,year,address,ping,bin") "it lists what is on the bar"
  Press "Look(1)"; Check ((State | Where-Object { $_ -eq "look Mac" }).Count -eq 1) "a press on a look changes the bar at once"
  foreach ($n in 1,2,3,5,6,7) { Press "Section($n)"; Shot "yours-$n" }
  # The search above the sections: typed words find a setting and lead to its section.
  foreach ($c in "spacing".ToCharArray()) { [W]::PostMessageW($edit, 0x0102, [int]$c, 0) | Out-Null }
  Start-Sleep -Milliseconds 600
  Check ((Edit | Where-Object { $_ -like "zone * Found(0)" }).Count -eq 1) "typing in the settings finds a setting"
  Shot "settings-search"
  Press "Found(0)"
  Check ((Edit | Where-Object { $_ -eq "page 2" }).Count -eq 1) "and a press on it leads to its section"
  Shot "settings-led"
  Press "Section(1)"; Press "Fixed(6)"
  Check ((State | Where-Object { $_ -match "^zone \d+ \d+ Clock" }).Count -eq 1) "with the clock taken off the date still stands"
  Press "Fixed(5)"
  Check ((State | Where-Object { $_ -match "^zone \d+ \d+ Clock" }).Count -eq 0) "and with the date off too, the island is gone"
  Press "Fixed(6)"; Press "Fixed(5)"
  Check ((State | Where-Object { $_ -match "^zone \d+ \d+ Clock" }).Count -eq 1) "a press brings them back"
  $was = [int](((State | Where-Object { $_ -match "^zone \d+ \d+ Clock" }) -split " ")[1])
  Press "Switch(17)"
  $is = [int](((State | Where-Object { $_ -match "^zone \d+ \d+ Clock" }) -split " ")[1])
  Check ($is -lt $was - 300) "the clock alone goes to the left side: from $was to $is"
  Shot "clock-left"; Press "Switch(17)"
  Press "Section(4)"
  Press "Off(0)"; Check ((Edit | Select-Object -First 1) -eq "more date,hijri,year,address,ping,bin") "the cross takes a widget off"
  Press "Add(2)"; Check ((Edit | Select-Object -First 1) -like "more date,*,bin,world") "a press adds one"
  Press "Side(0)"; Check ((Edit | Where-Object { $_ -eq "left date" }).Count -eq 1) "a widget can be kept on the left"
  # Pulling the first line down by two puts it third.
  $a = (Edit | Where-Object { $_ -like "zone * Row(0)" }) -split " "; $b = (Edit | Where-Object { $_ -like "zone * Row(2)" }) -split " "
  [W]::SetCursorPos($a[1], $a[2]) | Out-Null; Start-Sleep -Milliseconds 300; [W]::mouse_event(2,0,0,0,0); Start-Sleep -Milliseconds 300
  [W]::SetCursorPos($a[1], ([int]$a[2] + 20)) | Out-Null; Start-Sleep -Milliseconds 300
  [W]::SetCursorPos($b[1], $b[2]) | Out-Null; Start-Sleep -Milliseconds 300; [W]::mouse_event(4,0,0,0,0); Start-Sleep 1
  Check ((Edit | Select-Object -First 1) -like "more hijri,year,date,*") "pulling a line moves it in the order"
  State | Where-Object { $_ -match "^widget" }
  Shot "make-it-yours-after"
  Press "Close"; Check (-not [W]::IsWindowVisible($edit)) "and it closes"
}
Remove-Item "$env:DOCKT_FOLDER\shelf.txt", "$env:DOCKT_FOLDER\todo.txt" -ErrorAction SilentlyContinue
foreach ($look in "Windows", "Mac", "Liquid Glass", "Aero", "Clear", "Linux", "Kashkool", "Frosted") { Settings "look=$look`r`nworld=Tokyo`r`ndisk=1`r`n"; Start-Bar; Shot "look-$look" }

# ---- the words of a song come from LRCLIB (only their number is written down)
Start-Process $Exe "--lyrics `"Queen`" `"Bohemian Rhapsody`"" -Wait
$words = Get-Content "$env:DOCKT_FOLDER\lyrics.txt" -ErrorAction SilentlyContinue; "lyrics: $words"
Check ($words -match "^lines [1-9]\d+ until second [1-9]\d\d") "the words of a song are found, each with its time"

# ---- the sun, the prayers, the moon and the rest
Settings "look=Windows`r`nmeters=0`r`ntown=Riyadh`r`nmore=sun,prayer,moon,screen`r`n"; Start-Bar
$sun = Wait { (State | Where-Object { $_ -match "^widget \d+ sun (Sunrise|Sunset) \d+:\d\d" }).Count -eq 1 } 40
Check $sun "sunrise and sunset come with the weather"
$state = State; $state | Where-Object { $_ -match "^widget" }
Check (($state | Where-Object { $_ -match "^widget \d+ prayer (Fajr|Dhuhr|Asr|Maghrib|Isha)( . Calculated)? \d+:\d\d" }).Count -eq 1) "the next prayer of the town"
Check (($state | Where-Object { $_ -match "^widget \d+ moon  \S+" }).Count -eq 1) "the moon"
Check (($state | Where-Object { $_ -match "^widget \d+ screen Screen (\d+h \d\dm|\d+m)" }).Count -eq 1) "time at the screen"
Shot "widgets-sky"

# ---- may a plain program read notifications? (only finding out)
$notes = Start-Process $Exe "--notes" -PassThru; if (-not $notes.WaitForExit(20000)) { "notes: no answer in 20 s"; $notes.Kill() }
Get-Content "$env:DOCKT_FOLDER\notes.txt" -ErrorAction SilentlyContinue | ForEach-Object { "notes $_" }

# ---- a notification with a login code shows in the pill (where Windows lets the program read them)
Settings "look=Windows`r`npops=0`r`n"; Start-Bar; Start-Sleep 3
$toast = @'
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType = WindowsRuntime] | Out-Null
$x = New-Object Windows.Data.Xml.Dom.XmlDocument
$x.LoadXml('<toast><visual><binding template="ToastGeneric"><text>Sign in</text><text>Your verification code is 482913</text></binding></visual></toast>')
$id = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($id).Show((New-Object Windows.UI.Notifications.ToastNotification $x))
'@
powershell.exe -NoProfile -Command $toast
$came = Wait { (State | Where-Object { $_ -match "^note true" }).Count -eq 1 } 10
"notification read: $came"; State | Where-Object { $_ -match "^note" }
if ($came) { Shot "note-code" } else { "skipped: this Windows does not hand notifications to the program" }

# ---- Arabic: the words, and everything the other way round
Settings "language=ar`r`nmeters=0`r`nmore=date,week,disk`r`n"; Start-Bar
$z = (State | Where-Object { $_ -match "^zone \d+ \d+ Clock" }) -split " "
Check ([int]$z[1] -lt $screen.Width / 2) "in Arabic the bar starts at the right, so the clock is on the left: $($z[1])"
Check ((State | Where-Object { $_ -match "^zone \d+ \d+ Start" }).Count -eq 0) "and no search island stands at its start"
Shot "arabic-bar"
if (-not $env:DOCKT_COVERED) {
  Click $z[1] $z[2] 1500
  Check ([W]::IsWindowVisible([W]::FindWindowW("DocktSheet", [NullString]::Value))) "and a press lands where it is drawn"
  Click $z[1] $z[2] 1200
  $f = [W]::FindWindowW("DocktFind", [NullString]::Value)
  [W]::PostMessageW($f, 0x801E, 0, 0) | Out-Null; Start-Sleep 2
  Shot "arabic-search"; Tap 0x1B; Start-Sleep 1
  $e = [W]::FindWindowW("DocktEdit", [NullString]::Value); [W]::PostMessageW($e, 0x803C, 0, 0) | Out-Null; Start-Sleep 2
  Shot "arabic-make-it-yours"; [W]::PostMessageW($e, 0x10, 0, 0) | Out-Null
  # ---- the arrow lets the icons by the clock of Windows out for a moment, then the taskbar goes again
  $z = (State | Where-Object { $_ -match "^zone \d+ \d+ Tray" }) -split " "
  Click $z[1] $z[2] 2500
  $sheet = [W]::FindWindowW("DocktSheet", [NullString]::Value)
  Check ([W]::IsWindowVisible($sheet) -and -not (TrayShows)) "the arrow opens the bar's own list of what runs in the background, and the taskbar stays away"
  Shot "background"; Tap 0x1B; Start-Sleep 1
  # the panels for the time at the screen and for the sky
  [W]::PostMessageW($sheet, 0x8050, 4, 0) | Out-Null; Start-Sleep 3
  Check ([W]::IsWindowVisible($sheet)) "the panel for the time at the screen opens"
  Shot "screen-time"; Tap 0x1B; Start-Sleep 1
  [W]::PostMessageW($sheet, 0x8050, 5, 0) | Out-Null; Start-Sleep 3
  Check ([W]::IsWindowVisible($sheet)) "the panel for the sky opens"
  Shot "sky"; Tap 0x1B; Start-Sleep 1
  $z = (State | Where-Object { $_ -match "^zone \d+ \d+ Meters" }) -split " "
  if ($z.Count -gt 2) {
    Click $z[1] $z[2] 2500
    Check ([W]::IsWindowVisible($sheet) -and -not (Get-Process taskmgr -ErrorAction SilentlyContinue)) "the meters open the bar's own list of programs, not Task Manager"
    Shot "programs"; Tap 0x1B; Start-Sleep 1
  }
  [W]::PostMessageW((Bar), 0x800F, 0, 0) | Out-Null; Start-Sleep 2
  Check ((TrayShows) -and -not [W]::IsWindowVisible((Bar))) "asked for, the taskbar of Windows comes for its icons, and the bar steps aside"
  Shot "tray-out"
  [W]::SetCursorPos(300, 300) | Out-Null; Tap 0x1B; [W]::SetForegroundWindow((Get-Process charmap | Select-Object -First 1).MainWindowHandle) | Out-Null
  Check (Wait { -not (TrayShows) -and [W]::IsWindowVisible((Bar)) } 12) "then the taskbar goes and the bar is back by itself"
}

# ---- killed without a word: the taskbar must come back by itself
$id = 0; [W]::GetWindowThreadProcessId((Bar), [ref]$id) | Out-Null
Stop-Process -Id $id -Force
Check (Wait { (TrayShows) -and -not (Test-Path "$env:DOCKT_FOLDER\taskbar.txt") }) "killed: the taskbar of Windows is back"
Check ([W]::TaskbarState() -eq $stateBefore) "and set as it was: $([W]::TaskbarState())"
Check (-not (Test-Path "$env:DOCKT_FOLDER\taskbar.txt")) "the note is gone"
Start-Sleep 2; $area = [W]::WorkArea()
Check ($area.b -eq $areaBefore.b -and $area.t -eq $areaBefore.t) "the work area is as before: $($area.t) to $($area.b)"
Shot "after-kill"

# ---- quit as a person does
# ---- the dock: the programs in a shelf at the bottom, the bar at the top without them
Settings "look=Liquid Glass`r`n"; Start-Bar
function DockState {
  Remove-Item "$env:DOCKT_FOLDER\dock.txt" -ErrorAction SilentlyContinue
  [W]::PostMessageW([W]::FindWindowW("DocktDock", [NullString]::Value), 0x8047, 0, 0) | Out-Null
  Wait { Test-Path "$env:DOCKT_FOLDER\dock.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
  Get-Content "$env:DOCKT_FOLDER\dock.txt" -ErrorAction SilentlyContinue
}
$note = Start-Process notepad.exe -PassThru; Start-Sleep 4
$d = DockState; $d
Check (($d | Where-Object { $_ -eq "visible 1" }).Count -eq 1) "the dock is there"
Get-Content "$env:DOCKT_FOLDER\full.txt" -ErrorAction SilentlyContinue | Sort-Object -Unique | Select-Object -First 40
Check (($d | Where-Object { $_ -match "^item \d+ \d+ Task" }).Count -ge 1 -and ($d | Where-Object { $_ -match "^item \d+ \d+ Bin" }).Count -eq 1) "with the programs and the Recycle Bin on it"
Check ((State | Where-Object { $_ -match "^zone \d+ \d+ Task" }).Count -eq 0) "and the bar shows no program twice"
$r = New-Object W+RECT; [W]::GetWindowRect((Bar), [ref]$r) | Out-Null; $area = [W]::WorkArea()
Check ($r.t -eq 0 -and $area.t -ge $r.b -and $area.b -le $screen.Height - 50) "bar at the top, dock at the bottom, windows between them: $($area.t) to $($area.b)"
Shot "dock"
# Windows+D shows the desktop: the dock and the bar belong to it and stay
Key 0x5B; Key 0x44; Key 0x44 $true; Key 0x5B $true; Start-Sleep 4
$d = DockState
Check (($d | Where-Object { $_ -eq "visible 1" }).Count -eq 1 -and ($d | Where-Object { $_ -eq "covered 0" }).Count -eq 1) "after Windows+D the dock is still there, above the desktop"
Shot "show-desktop"
Key 0x5B; Key 0x44; Key 0x44 $true; Key 0x5B $true; Start-Sleep 2
if (-not $env:DOCKT_COVERED) {
  $i = ($d | Where-Object { $_ -match "^item \d+ \d+ Task" } | Select-Object -First 1) -split " "
  [W]::SetCursorPos([int]$i[1] - 3, [int]$i[2]) | Out-Null; Start-Sleep -Milliseconds 300; [W]::SetCursorPos($i[1], $i[2]) | Out-Null; Start-Sleep 2
  $big = (DockState | Where-Object { $_ -match "^item \d+ \d+ Task" } | ForEach-Object { [int](($_ -split " ")[4]) } | Measure-Object -Maximum).Maximum
  Check ($big -ge 60) "a sign grows under the mouse: $big"
  Shot "dock-grown"
  $last = (DockState | Where-Object { $_ -match "^item \d+ \d+ Task" } | Select-Object -Last 1) -split " "
  # Twice: the signs beside the mouse make room, so the first move changes where the sign is.
  foreach ($n in 1..2) {
    # One that has a window: a pinned program without one shows only its name.
    $last = (DockState | Where-Object { $_ -match "^item \d+ \d+ Task.*notepad" } | Select-Object -Last 1) -split " "
    [W]::SetCursorPos([int]$last[1] - 3, [int]$last[2]) | Out-Null; Start-Sleep -Milliseconds 300; [W]::SetCursorPos($last[1], $last[2]) | Out-Null; Start-Sleep 2
  }
  if (-not [W]::IsWindowVisible([W]::FindWindowW("DocktPeek", [NullString]::Value))) { "aimed at: $($last -join ' ')"; DockState; Shot "dock-rest" }
  Check ([W]::IsWindowVisible([W]::FindWindowW("DocktPeek", [NullString]::Value))) "resting on a program in the dock shows its windows"
  Shot "dock-peek"
  # a folder on the dock opens as a stack of its newest things
  $down = (New-Object -ComObject Shell.Application).NameSpace("shell:Downloads").Self.Path
  "notes.txt", "plan.txt", "list.txt" | ForEach-Object { Set-Content (Join-Path $down $_) "for the test" }
  # A PDF shows its first page: a blue band and two words.
  [IO.File]::WriteAllBytes((Join-Path $down "paper.pdf"), [Convert]::FromBase64String("JVBERi0xLjQKMSAwIG9iago8PCAvVHlwZSAvQ2F0YWxvZyAvUGFnZXMgMiAwIFIgPj4KZW5kb2JqCjIgMCBvYmoKPDwgL1R5cGUgL1BhZ2VzIC9LaWRzIFszIDAgUl0gL0NvdW50IDEgPj4KZW5kb2JqCjMgMCBvYmoKPDwgL1R5cGUgL1BhZ2UgL1BhcmVudCAyIDAgUiAvTWVkaWFCb3ggWzAgMCAzMDAgNDAwXSAvQ29udGVudHMgNCAwIFIgL1Jlc291cmNlcyA8PCAvRm9udCA8PCAvRjEgNSAwIFIgPj4gPj4gPj4KZW5kb2JqCjQgMCBvYmoKPDwgL0xlbmd0aCA4NCA+PgpzdHJlYW0KMC4xIDAuNCAwLjkgcmcgMCAzMDAgMzAwIDEwMCByZSBmIDAgMCAwIHJnIEJUIC9GMSAyOCBUZiAzMCAyMDAgVGQgKEZpcnN0IHBhZ2UpIFRqIEVUCmVuZHN0cmVhbQplbmRvYmoKNSAwIG9iago8PCAvVHlwZSAvRm9udCAvU3VidHlwZSAvVHlwZTEgL0Jhc2VGb250IC9IZWx2ZXRpY2EgPj4KZW5kb2JqCnhyZWYKMCA2CjAwMDAwMDAwMDAgNjU1MzUgZiAKMDAwMDAwMDAwOSAwMDAwMCBuIAowMDAwMDAwMDU4IDAwMDAwIG4gCjAwMDAwMDAxMTUgMDAwMDAgbiAKMDAwMDAwMDI0MSAwMDAwMCBuIAowMDAwMDAwMzc1IDAwMDAwIG4gCnRyYWlsZXIKPDwgL1NpemUgNiAvUm9vdCAxIDAgUiA+PgpzdGFydHhyZWYKNDQ1CiUlRU9GCg=="))
  [W]::SetCursorPos(300, 300) | Out-Null; Start-Sleep 1
  $f = (DockState | Where-Object { $_ -match "^item \d+ \d+ Downloads" }) -split " "
  Click $f[1] $f[2] 1800
  $stack = [W]::FindWindowW("DocktStack", [NullString]::Value)
  # The folder is read beside the drawing: on a slow PC its things come a moment after the panel.
  foreach ($try in 1..6) {
    Remove-Item "$env:DOCKT_FOLDER\stack.txt" -ErrorAction SilentlyContinue
    [W]::PostMessageW($stack, 0x8070, 0, 0) | Out-Null; Wait { Test-Path "$env:DOCKT_FOLDER\stack.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
    $st = Get-Content "$env:DOCKT_FOLDER\stack.txt" -ErrorAction SilentlyContinue
    if (@($st | Where-Object { $_ -match "^thing " }).Count -ge 3) { break }
    Start-Sleep 1
  }
  Check (($st -contains "visible 1") -and @($st | Where-Object { $_ -match "^thing " }).Count -ge 3) "a press on Downloads opens it as a stack: $(@($st | Where-Object { $_ -match '^thing ' }).Count) things"
  Shot "dock-stack"
  # A file is carried out of the panel and let go on the bin of the dock: it is gone from the folder.
  $thing = ($st | Where-Object { $_ -match "^thing \d+ \d+ notes.txt" }) -split " "
  $bin = (DockState | Where-Object { $_ -match "^item \d+ \d+ Bin" }) -split " "
  if ($thing -and $bin) {
    $sr = New-Object W+RECT; [W]::GetWindowRect($stack, [ref]$sr) | Out-Null
    $fx = $sr.l + [int]$thing[1]; $fy = $sr.t + [int]$thing[2]
    [W]::SetCursorPos($fx, $fy) | Out-Null; Start-Sleep -Milliseconds 300
    [W]::mouse_event(2,0,0,0,0); Start-Sleep -Milliseconds 200
    foreach ($i in 1..12) {
      [W]::SetCursorPos($fx + ([int]$bin[1] - $fx) * $i / 12, $fy + ([int]$bin[2] - $fy) * $i / 12) | Out-Null
      [W]::mouse_event(1,1,0,0,0); Start-Sleep -Milliseconds 120
      if ($i -eq 6) { Shot "drag-midway" }
    }
    # Resting there with the file in the hand opens the bin's own panel.
    Start-Sleep -Milliseconds 1500; Shot "drag-sprung"; [W]::mouse_event(4,0,0,0,0); Wait { -not (Test-Path (Join-Path $down "notes.txt")) } 10 | Out-Null; Start-Sleep 1
    Check (-not (Test-Path (Join-Path $down "notes.txt"))) "a file carried from the panel to the bin of the dock leaves its folder"
    Remove-Item "$env:DOCKT_FOLDER\stack.txt" -ErrorAction SilentlyContinue
    [W]::PostMessageW($stack, 0x8070, 0, 0) | Out-Null; Wait { Test-Path "$env:DOCKT_FOLDER\stack.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
    $sprung = Get-Content "$env:DOCKT_FOLDER\stack.txt" -ErrorAction SilentlyContinue
    Check (@($sprung | Where-Object { $_ -match "^folder .*RecycleBin" }).Count -eq 1) "resting on the bin with a file in the hand opens the bin's panel"
  } else { Check $false "the panel lists the file to carry and the dock has its bin" }
  Tap 0x1B; Start-Sleep 1
  # ---- a right press opens Dockt's own short menu, in its look
  $f = (DockState | Where-Object { $_ -match "^item \d+ \d+ Bin" }) -split " "
  [W]::SetCursorPos($f[1], $f[2]) | Out-Null; Start-Sleep -Milliseconds 300; [W]::mouse_event(8,0,0,0,0); [W]::mouse_event(0x10,0,0,0,0); Start-Sleep -Milliseconds 900
  $own = [W]::FindWindowW("DocktMenu", [NullString]::Value)
  Remove-Item "$env:DOCKT_FOLDER\menu-state.txt" -ErrorAction SilentlyContinue
  [W]::PostMessageW($own, 0x8083, 0, 0) | Out-Null; Wait { Test-Path "$env:DOCKT_FOLDER\menu-state.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
  $ms = Get-Content "$env:DOCKT_FOLDER\menu-state.txt" -ErrorAction SilentlyContinue
  Check (($ms -contains "visible 1") -and @($ms | Where-Object { $_ -match "Dock options" }).Count -eq 1) "a right press on the bin opens its own menu, with the way to the dock's: $($ms -join '; ')"
  Shot "own-menu"; Tap 0x1B; Start-Sleep 1
  [W]::PostMessageW($own, 0x8083, 0, 0) | Out-Null; Start-Sleep -Milliseconds 500
  Check ((Get-Content "$env:DOCKT_FOLDER\menu-state.txt") -contains "visible 0") "Esc closes it"
  # ---- the first run asks Windows for what is pinned to its Start menu
  $b = Wait { Test-Path "$env:DOCKT_FOLDER\brought.txt" } 60
  Check $b "the Start menu's pins were brought over on the first run: $(Get-Content "$env:DOCKT_FOLDER\brought.txt" -ErrorAction SilentlyContinue) came, the menu keeps $(@(Get-Content "$env:DOCKT_FOLDER\menu.txt" -ErrorAction SilentlyContinue).Count)"
  # ---- the Recycle Bin opens the same way, and a button puts what is chosen back where it was
  Add-Type -AssemblyName Microsoft.VisualBasic
  $gone = Join-Path $down "thrown-away.txt"; Set-Content $gone "for the test"
  [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($gone, 'OnlyErrorDialogs', 'SendToRecycleBin')
  $f = (DockState | Where-Object { $_ -match "^item \d+ \d+ Bin" }) -split " "
  Click $f[1] $f[2] 2200
  Remove-Item "$env:DOCKT_FOLDER\stack.txt" -ErrorAction SilentlyContinue
  [W]::PostMessageW($stack, 0x8070, 0, 0) | Out-Null; Wait { Test-Path "$env:DOCKT_FOLDER\stack.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
  $st = Get-Content "$env:DOCKT_FOLDER\stack.txt" -ErrorAction SilentlyContinue
  $t = @($st | Where-Object { $_ -match "^thing \d+ \d+ thrown-away.txt" })
  Check (($st -contains "visible 1") -and $t.Count -eq 1 -and -not (Test-Path $gone)) "a press on the Recycle Bin shows what was thrown away"
  Shot "dock-bin"
  if ($t.Count -eq 1) {
    $r = New-Object W+RECT; [W]::GetWindowRect($stack, [ref]$r) | Out-Null
    $c = $t[0] -split " "
    Click ($r.l + [int]$c[1]) ($r.t + [int]$c[2]) 1500
    Check (-not (Test-Path $gone)) "a press on a thing in it only chooses it"
    Remove-Item "$env:DOCKT_FOLDER\stack.txt" -ErrorAction SilentlyContinue
    [W]::PostMessageW($stack, 0x8070, 0, 0) | Out-Null; Wait { Test-Path "$env:DOCKT_FOLDER\stack.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
    $c = "$(Get-Content "$env:DOCKT_FOLDER\stack.txt" -ErrorAction SilentlyContinue | Where-Object { $_ -match "^button .* restore$" })" -split " "
    if ($c.Count -ge 4) { Click ($r.l + [int]$c[1]) ($r.t + [int]$c[2]) 1500 }
  }
  Check (Test-Path $gone) "the button Restore puts it back where it was"
  Tap 0x1B; Start-Sleep 1
  [W]::SetCursorPos(300, 300) | Out-Null; Start-Sleep 1
  # ---- a sign is pulled to another place: it stays there, and a program that was not kept is kept from now on
  $items = @(DockState | Where-Object { $_ -match "^item \d+ \d+ Task" })
  $first = $items[0] -split " ", 6; $last = $items[-1] -split " ", 6
  [W]::SetCursorPos($last[1], $last[2]) | Out-Null; Start-Sleep -Milliseconds 400; [W]::mouse_event(2,0,0,0,0); Start-Sleep -Milliseconds 300
  foreach ($step in 1..12) { [W]::SetCursorPos([int]$last[1] + ([int]$first[1] - [int]$last[1]) * $step / 12, [int]$last[2]) | Out-Null; Start-Sleep -Milliseconds 120 }
  Start-Sleep -Milliseconds 500; [W]::mouse_event(4,0,0,0,0); Start-Sleep 1
  $now = (DockState | Where-Object { $_ -match "^item \d+ \d+ Task" } | Select-Object -First 1) -split " ", 6
  Check ($now[5] -eq $last[5] -and $items.Count -gt 1) "a sign pulled to the front of the dock stays there: $($now[5])"
  $kept = @(Get-Content "$env:DOCKT_FOLDER\pins.txt" -ErrorAction SilentlyContinue)
  Check ($kept.Count -gt 0 -and ($kept[0] -split "`t")[1] -eq $last[5]) "and it is kept there for the next time"
  Shot "dock-pulled"
  [W]::SetCursorPos(300, 300) | Out-Null; Start-Sleep 1
  # ---- a folder of one's own stands on the dock and opens as a stack too
  $mine = Join-Path $env:TEMP "Dockt sketches"; New-Item -ItemType Directory -Force $mine | Out-Null
  "one.txt", "two.txt", "three.txt", "four.txt" | ForEach-Object { Set-Content (Join-Path $mine $_) "for the test" }
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\folders.txt", "$mine`r`n"); [W]::PostMessageW((Bar), 0x800b, 0, 0) | Out-Null; Start-Sleep 3
  $f = (DockState | Where-Object { $_ -match "^item \d+ \d+ Folder\(0\)" }) -split " "
  Check ($f.Count -ge 5) "a folder of one's own has its sign on the dock"
  if ($f.Count -ge 5) {
    Click $f[1] $f[2] 1800
    Remove-Item "$env:DOCKT_FOLDER\stack.txt" -ErrorAction SilentlyContinue
    [W]::PostMessageW($stack, 0x8070, 0, 0) | Out-Null; Wait { Test-Path "$env:DOCKT_FOLDER\stack.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
    $st = Get-Content "$env:DOCKT_FOLDER\stack.txt" -ErrorAction SilentlyContinue
    Check (($st -contains "visible 1") -and @($st | Where-Object { $_ -match "^thing " }).Count -eq 4) "and opens as a stack of what is in it: $(@($st | Where-Object { $_ -match '^thing ' }).Count) things"
    Shot "dock-folder"; Tap 0x1B; Start-Sleep 1
  }
  Remove-Item "$env:DOCKT_FOLDER\folders.txt" -ErrorAction SilentlyContinue
  [W]::SetCursorPos(300, 300) | Out-Null; Start-Sleep 1
  $i = (DockState | Where-Object { $_ -match "^item \d+ \d+ Sign" }) -split " "
  Click $i[1] $i[2] 1500
  Check ([W]::IsWindowVisible([W]::FindWindowW("DocktFind", [NullString]::Value))) "the sign on the dock opens the menu"
  Shot "dock-menu"; Tap 0x1B; Start-Sleep 1
  [W]::SetCursorPos(300, 300) | Out-Null; Start-Sleep 2
}
# ---- wallpapers: looked for at the free places, opened, saved as Full HD, put on the desktop
if (-not $env:DOCKT_COVERED) {
  $walls = [W]::FindWindowW("DocktWalls", [NullString]::Value)
  function WallState {
    Remove-Item "$env:DOCKT_FOLDER\walls.txt" -ErrorAction SilentlyContinue
    [W]::PostMessageW($walls, 0x805E, 0, 0) | Out-Null
    Wait { Test-Path "$env:DOCKT_FOLDER\walls.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
    Get-Content "$env:DOCKT_FOLDER\walls.txt" -ErrorAction SilentlyContinue
  }
  function WallPress($name, $wait = 800) {
    $z = (WallState | Where-Object { $_ -like "zone $name *" } | Select-Object -First 1) -split " "
    $wr = New-Object W+RECT; [W]::GetWindowRect($walls, [ref]$wr) | Out-Null
    Click ($wr.l + [int]$z[2]) ($wr.t + [int]$z[3]) $wait
  }
  [W]::PostMessageW($walls, 0x805A, 0, 0) | Out-Null
  $came = Wait { @(WallState | Where-Object { $_ -match "^found (\d+)" -and [int]$Matches[1] -gt 0 }).Count -gt 0 } 60
  Check $came "wallpapers come back from the free places"
  if ($came) {
    Wait { @(WallState | Where-Object { $_ -match "^small (\d+)" -and [int]$Matches[1] -ge 6 }).Count -gt 0 } 30 | Out-Null
    WallState | Where-Object { $_ -match "^(asked|found|small|wall) " } | ForEach-Object { "walls $_" }
    Shot "walls"
    # The kind drawn by Dockt itself: nothing is fetched for it.
    WallPress "Kind(14)" 1500
    $macs = Wait { @(WallState | Where-Object { $_ -match "^small (\d+)" -and [int]$Matches[1] -ge 6 }).Count -gt 0 } 30
    Check ($macs -and @(WallState | Where-Object { $_ -match "^wall .*Made by Dockt" }).Count -eq 6) "the Mac style kind opens on six pictures drawn here"
    Shot "walls-mac"
    WallPress "Tile(1)" 1200
    Shot "walls-mac-one"
    [W]::PostMessageW($walls, 0x805F, 12, 0) | Out-Null; Start-Sleep -Milliseconds 500
    $made = Wait { @(WallState | Where-Object { $_ -match "^note Saved" }).Count -gt 0 } 60
    Check $made "a drawn picture is saved as Full HD"
    WallPress "Back" 800
    WallPress "Kind(1)" 1500
    Wait { @(WallState | Where-Object { $_ -match "^small (\d+)" -and [int]$Matches[1] -ge 6 }).Count -gt 0 } 30 | Out-Null
    WallPress "Tile(0)" 1200
    Check (@(WallState | Where-Object { $_ -eq "open 0" }).Count -eq 1) "a press on a picture opens it"
    Shot "walls-one"
    $folder = Join-Path ([Environment]::GetFolderPath("MyPictures")) "Dockt wallpapers"
    [W]::PostMessageW($walls, 0x805F, 12, 0) | Out-Null; Start-Sleep -Milliseconds 500
    $saved = Wait { @(WallState | Where-Object { $_ -match "^note Saved" }).Count -gt 0 } 90
    $file = Get-ChildItem $folder -Filter "*1920x1080.jpg" -ErrorAction SilentlyContinue | Select-Object -First 1
    $size = if ($file) { $i = [Drawing.Image]::FromFile($file.FullName); "$($i.Width)x$($i.Height)"; $i.Dispose() } else { "none" }
    Check ($saved -and $size -eq "1920x1080") "it is saved as Full HD, filled to that shape: $size"
    WallPress "Put" 500
    $set = Wait { @(WallState | Where-Object { $_ -match "^note Wallpaper applied" }).Count -gt 0 } 90
    $now = (Get-ItemProperty "HKCU:\Control Panel\Desktop").WallPaper
    Check ($set -and $now -like "*Dockt wallpapers*") "it is put on the desktop"
    Shot "walls-set"
    Tap 0x1B; Start-Sleep -Milliseconds 400
    Shot "walls-desktop"
  } else { Shot "walls-none"; WallState | Select-Object -First 9 | ForEach-Object { "walls $_" } }
  if (-not $env:DOCKT_PICK) { Tap 0x1B; Tap 0x1B; Start-Sleep 1 }
}
# ---- a copy with a look that is no longer offered moves to the nearest one and keeps all else
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "notch=0`r`nlook=Island`r`nmore=date,ping`r`ndock=1`r`n"); Start-Bar
$kept = Get-Content "$env:DOCKT_FOLDER\settings.txt"
Check ((State | Where-Object { $_ -eq "look Liquid Glass" }).Count -eq 1) "a copy from before gets the nearest look"
Check ($kept -contains "more=date,ping") "and keeps the widgets"
Shot "look-Island"
if (-not $env:DOCKT_COVERED) {
  Tap 0x5B; Start-Sleep 2; Shot "island-search"
  if ([W]::IsWindowVisible((Finder))) { Keys "{ESC}" }
  Key 0x12; Tap 0x09; Start-Sleep 1; Shot "island-alt-tab"; Tap 0x1B; Key 0x12 $true; Start-Sleep 1
}
Settings "look=Aero`r`nmore=date,ping`r`n"; Start-Bar
Check ((State | Where-Object { $_ -eq "look Aero" }).Count -eq 1) "and a look chosen afterwards stays"
# ---- frosted glass, over the picture that was just put on the desktop
Settings "look=Frosted`r`ndock=1`r`nworld=Tokyo`r`n"; Start-Bar; Start-Sleep 1; Shot "glass-Frosted"
Check ((State | Where-Object { $_ -eq "look Frosted" }).Count -eq 1) "the frosted glass look is there"
# An older choice that is no longer offered moves to the nearest look that is.
Settings "look=Neon glass`r`ndock=1`r`n"; Start-Bar; Start-Sleep 1
$moved = (State | Where-Object { $_ -match "^look " })
Check ($moved -and $moved -ne "look Neon glass") "a look that is no longer offered moves to the nearest one: $moved"
# ---- memory: the panels are opened and closed many times, and the program must not keep growing.
if (-not $env:DOCKT_COVERED) {
  function Mem { $p = Get-Process Dockt -ErrorAction SilentlyContinue | Sort-Object PrivateMemorySize64 | Select-Object -Last 1; if ($p) { $p.Refresh(); [int]($p.PrivateMemorySize64 / 1MB) } else { 0 } }
  # Once round first, so that what is made once (fonts, pictures of icons) is not counted as growth.
  foreach ($round in 1..3) { Key 0x5B; Tap 0x41; Key 0x5B $true; Start-Sleep -Milliseconds 500; Tap 0x1B; Start-Sleep -Milliseconds 300; Tap 0x5B; Start-Sleep -Milliseconds 500; Tap 0x1B; Start-Sleep -Milliseconds 300; Key 0x12; Tap 0x09; Start-Sleep -Milliseconds 400; Tap 0x1B; Key 0x12 $true; Start-Sleep -Milliseconds 300 }
  $before = Mem
  $steps = @(); foreach ($round in 1..25) { if ($round % 5 -eq 0) { $steps += Mem }; Key 0x5B; Tap 0x41; Key 0x5B $true; Start-Sleep -Milliseconds 400; Tap 0x1B; Start-Sleep -Milliseconds 250; Tap 0x5B; Start-Sleep -Milliseconds 400; Tap 0x1B; Start-Sleep -Milliseconds 250; Key 0x12; Tap 0x09; Start-Sleep -Milliseconds 350; Tap 0x1B; Key 0x12 $true; Start-Sleep -Milliseconds 250 }
  # What an open panel draws with is kept for some seconds after it closed and then let go, and the count before was taken
  # at rest: so this one is too, as soon as it is let go, and after 50 seconds at the latest. What leaks stays and is seen.
  Start-Sleep 2; $busy = Mem; $after = $busy; $wait = [Diagnostics.Stopwatch]::StartNew()
  while (($after - $before) -ge 12 -and $wait.Elapsed.TotalSeconds -lt 50) { Start-Sleep 2; $after = Mem }
  Check (($before -gt 0) -and (($after - $before) -lt 12)) "75 openings of panels, Start and Alt+Tab do not make it grow: $before MB before, $busy MB right after, $after MB after $([int]$wait.Elapsed.TotalSeconds) seconds of rest, on the way $($steps -join ' ')"
  if ([W]::IsWindowVisible((Finder))) { Keys "{ESC}" }
}
# ---- an update from the last published version: its settings file, pins and lists as that version wrote them all stay.
$pinsOld = Get-Content "$env:DOCKT_FOLDER\pins.txt" -Raw -ErrorAction SilentlyContinue
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\pins.txt", "c:\windows\system32\charmap.exe`tCharacter Map`tC:\Windows\System32\charmap.exe`r`nc:\windows\system32\mspaint.exe`tPaint`tC:\Windows\System32\mspaint.exe`r`n")
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\todo.txt", "buy milk`r`n")
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=0`r`nbefore=`r`ntop=1`r`ndock=1`r`ndock_zoom=1`r`ndock_size=52`r`nreplace=1`r`nlook=Liquid Glass`r`ndark=1`r`nseconds=1`r`nalt_tab=1`r`nwin_key=1`r`npill_small=5`r`ndock_sign=dockt`r`nlanguage=en`r`nmore=moon,date`r`nmotion=1`r`n")
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\version.txt", "0.0.9-test.1")
Start-Bar
Check ((State | Where-Object { $_ -like "note Updated to*" }).Count -eq 1) "after an update a note by the clock says so"
Shot "updated-note"
$after = Get-Content "$env:DOCKT_FOLDER\settings.txt"
$pinsNow = Get-Content "$env:DOCKT_FOLDER\pins.txt" -Raw
Check (($pinsNow -match "charmap") -and ($pinsNow -match "mspaint")) "after an update the pins are kept"
Check (($after -contains "dock_size=52") -and ($after -contains "dock_sign=dockt") -and ($after -contains "more=moon,date") -and ($after -contains "seconds=1")) "and the settings: $(($after | Where-Object { $_ -match '^(dock_size|dock_sign|more|seconds)=' }) -join ' ')"
Check ((State | Where-Object { $_ -eq "look Liquid Glass" }).Count -eq 1) "and the look"
Check ((Get-Content "$env:DOCKT_FOLDER\todo.txt" -Raw) -match "buy milk") "and the list of things to do"
Remove-Item "$env:DOCKT_FOLDER\todo.txt" -ErrorAction SilentlyContinue
if ($pinsOld) { [IO.File]::WriteAllText("$env:DOCKT_FOLDER\pins.txt", $pinsOld) } else { Remove-Item "$env:DOCKT_FOLDER\pins.txt" -ErrorAction SilentlyContinue }
# ---- liquid glass over a colourful desktop picture, for the eye: bar, dock and a panel
Add-Type -Name Desk -Namespace D -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);'
$was = (Get-ItemProperty "HKCU:\Control Panel\Desktop").WallPaper
$sz = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$pic = New-Object Drawing.Bitmap $sz.Width, $sz.Height
$gr = [Drawing.Graphics]::FromImage($pic); $gr.SmoothingMode = "AntiAlias"; $gr.Clear([Drawing.Color]::FromArgb(40, 80, 150))
$blobs = @(@(0.15, 0.25, 0.5, 255, 120, 60), @(0.75, 0.2, 0.45, 255, 60, 140), @(0.5, 0.75, 0.6, 60, 200, 255), @(0.9, 0.85, 0.4, 250, 220, 80), @(0.1, 0.9, 0.4, 120, 60, 220), @(0.5, 0.05, 0.35, 80, 230, 150))
foreach ($b in $blobs) {
  $rad = [int]($b[2] * $sz.Height); $cx = [int]($b[0] * $sz.Width); $cy = [int]($b[1] * $sz.Height)
  $path = New-Object Drawing.Drawing2D.GraphicsPath; $path.AddEllipse($cx - $rad, $cy - $rad, 2 * $rad, 2 * $rad)
  $br = New-Object Drawing.Drawing2D.PathGradientBrush $path
  $br.CenterColor = [Drawing.Color]::FromArgb(255, $b[3], $b[4], $b[5]); $br.SurroundColors = @([Drawing.Color]::FromArgb(0, $b[3], $b[4], $b[5]))
  $gr.FillPath($br, $path)
}
$pen = New-Object Drawing.Pen ([Drawing.Color]::FromArgb(230, 255, 255, 255)), 3
for ($i = 0; $i -lt 40; $i++) { $gr.DrawLine($pen, $i * $sz.Width / 20, 0, $i * $sz.Width / 20 - $sz.Height, $sz.Height) }
$file = "$env:TEMP\dockt-colours.png"; $pic.Save($file, [Drawing.Imaging.ImageFormat]::Png)
[D.Desk]::SystemParametersInfoW(20, 0, $file, 3) | Out-Null; Start-Sleep 2
foreach ($look in "Liquid Glass", "Mac") {
  Settings "look=$look`r`ndock=1`r`nmore=date,weather`r`ntown=Riyadh`r`n"; Start-Bar; Start-Sleep 4
  Key 0x5B; Tap 0x41; Key 0x5B $true; Start-Sleep 2
  Shot "glass7-$look"; Tap 0x1B; Start-Sleep 1
}
# The same with no window open: the pieces of glass right over the colours.
$shell = New-Object -ComObject Shell.Application; $shell.MinimizeAll(); Start-Sleep 2
Key 0x5B; Tap 0x41; Key 0x5B $true; Start-Sleep 2
Shot "glass7-bare"; Tap 0x1B; Start-Sleep 1
$shell.UndoMinimizeAll(); Start-Sleep 2
if ($was) { [D.Desk]::SystemParametersInfoW(20, 0, $was, 3) | Out-Null } else { [D.Desk]::SystemParametersInfoW(20, 0, "", 3) | Out-Null }
# ---- an installed copy: the setup's task puts a newer program in place, and the bar starts anew by itself
$env:DOCKT_INSTALLED = "1"
Settings "look=Windows`r`n"; Start-Bar
$was = 0; [W]::GetWindowThreadProcessId((Bar), [ref]$was) | Out-Null
(Get-Item $Exe).LastWriteTime = (Get-Date).AddMinutes(-3)
$new = Wait { $now = 0; [W]::GetWindowThreadProcessId((Bar), [ref]$now) | Out-Null; $now -ne 0 -and $now -ne $was } 25
Check $new "an installed bar starts anew when its program was replaced"
Check (Wait { -not (TrayShows) -and [W]::IsWindowVisible((Bar)) } 12) "and the taskbar is away again under the new one"
Remove-Item Env:DOCKT_INSTALLED; Start-Sleep 2
# ---- wallpapers that move: behind the icons of the desktop, drawn as they go
function LiveState {
  Remove-Item "$env:DOCKT_FOLDER\live.txt" -ErrorAction SilentlyContinue
  [W]::PostMessageW((Bar), 0x8006, 0, 0) | Out-Null
  Wait { Test-Path "$env:DOCKT_FOLDER\live.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
  Get-Content "$env:DOCKT_FOLDER\live.txt" -ErrorAction SilentlyContinue
}
$shell = New-Object -ComObject Shell.Application
foreach ($scene in "aurora", "datums", "datums light", "drift", "galaxy", "nebula", "tide", "ember") {
  Settings "look=Black glass`r`nlive=$scene`r`n"; Start-Bar; Start-Sleep 3
  $ls = LiveState
  # A start can be slow (the program file was just touched, and Windows looks it over again): the pictures get time.
  if ($scene -eq "aurora") { Wait { $script:ls = LiveState; [int]((($script:ls | Where-Object { $_ -match "^drawn " }) -split " ")[1]) -gt 10 } 15 | Out-Null; $ls = $script:ls }
  "live: " + ($ls -join "; ")
  if ($scene -eq "aurora") {
    $drawn = [int]((($ls | Where-Object { $_ -match "^drawn " }) -split " ")[1])
    Check (($ls -contains "behind 1") -and ($ls -contains "visible 1") -and $drawn -gt 10) "a moving wallpaper lies behind the icons and is drawn: $drawn pictures"
  }
  $shell.MinimizeAll(); Start-Sleep 2; Shot "live-$scene"; $shell.UndoMinimizeAll(); Start-Sleep 1
}
Settings "look=Windows`r`n"; Start-Bar; Start-Sleep 2
Check ((LiveState) -contains "visible 0") "without one the desktop is as it was"
# ---- a look at every kind of wallpaper, to choose the good ones by eye (only when asked for)
# How long each step of what moves took, by window (milliseconds; "late" = longer than a picture at 120 a second).
State | Out-Null; Get-Content "$env:DOCKT_FOLDER\frames.txt" -ErrorAction SilentlyContinue | ForEach-Object { "frames $_" }
Stop-Process -Id $note.Id -ErrorAction SilentlyContinue
Settings "look=Windows`r`n"; Start-Bar
Check (-not (TrayShows)) "started again: the taskbar is away"
[W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null
Check (Wait { TrayShows }) "quit: the taskbar is back"
Check (Wait { @(Get-Process Dockt -ErrorAction SilentlyContinue).Count -eq 0 } 6) "nothing of the program is left running"

# ---- the guard killed too, then the bar: the next start or --restore puts it right
Start-Bar
$id = 0; [W]::GetWindowThreadProcessId((Bar), [ref]$id) | Out-Null
Get-Process Dockt | Where-Object { $_.Id -ne $id } | Stop-Process -Force; Start-Sleep 1
Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
"taskbar showing after both were killed: $(TrayShows)"
Start-Process $Exe "--restore" -Wait; Start-Sleep 2
Check (TrayShows) "--restore brings the taskbar back when nothing else could"
Check ([W]::TaskbarState() -eq $stateBefore) "and set as it was: $([W]::TaskbarState())"

# ---- left on: the taskbar is not touched at all
Settings "replace=0`r`n"; Start-Bar
Check (TrayShows) "with the switch off the taskbar stays"
Shot "beside-the-taskbar"
[W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2
Check (TrayShows) "and is still there after quitting"
# ---- while pictures are chosen for the kinds of wallpaper: each line of tools\asks.txt is asked for, shown and listed
$asks = @(Get-Content "$PSScriptRoot\asks.txt" -ErrorAction SilentlyContinue | Where-Object { $_ })
if ($asks.Count -gt 0 -and -not $env:DOCKT_COVERED -and -not $fails) {
  $env:DOCKT_PICK = "1"; Settings "look=Windows`r`ndock=0`r`n"; Start-Bar
  $walls = [W]::FindWindowW("DocktWalls", [NullString]::Value)
  function WS {
    Remove-Item "$env:DOCKT_FOLDER\walls.txt" -ErrorAction SilentlyContinue
    [W]::PostMessageW($walls, 0x805E, 0, 0) | Out-Null
    Wait { Test-Path "$env:DOCKT_FOLDER\walls.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
    Get-Content "$env:DOCKT_FOLDER\walls.txt" -ErrorAction SilentlyContinue
  }
  [W]::PostMessageW($walls, 0x805A, 0, 0) | Out-Null; Start-Sleep 5
  $n = 0
  foreach ($ask in $asks) {
    [IO.File]::WriteAllText("$env:DOCKT_FOLDER\ask.txt", "cm:$ask"); WS | Out-Null
    Wait { @(WS | Where-Object { $_ -match "^small (\d+)" -and [int]$Matches[1] -ge 20 }).Count -gt 0 } 30 | Out-Null
    $wr = New-Object W+RECT; [W]::GetWindowRect($walls, [ref]$wr) | Out-Null
    foreach ($part in "a", "b", "c") {
      [W]::SetCursorPos(20, 400) | Out-Null; Start-Sleep -Milliseconds 300
      Shot "ask-$n-$part"
      [W]::SetCursorPos($wr.l + 500, $wr.t + 300) | Out-Null
      [W]::mouse_event(0x0800, 0, 0, -480, 0); Start-Sleep -Milliseconds 1300
    }
    WS | Where-Object { $_ -match "^pick |^found |^note " } | ForEach-Object { "PICK $n $_" }
    $n++
  }
  Remove-Item Env:DOCKT_PICK
  [W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 3
}
function Snap($name, $x = 0, $y = 0, $w = 0, $h = 0) {
  $name = $name -replace ' ', '-'
  $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  if ($w -eq 0) { $w = $s.Width; $h = $s.Height }
  $b = New-Object Drawing.Bitmap $w, $h
  $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x, $y, 0, 0, $b.Size)
  $m = New-Object IO.MemoryStream
  $enc = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
  $ep = New-Object Drawing.Imaging.EncoderParameters 1
  $ep.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 72L
  $b.Save($m, $enc, $ep)
  "SHOT $name " + [Convert]::ToBase64String($m.ToArray())
}
# ---- a kept program whose pin points at a file that is gone (it was updated while it ran): found again where it is
# installed, at its place past the line, with its file set right for good. And it is not running.
if ($env:PROCESSOR_ARCHITECTURE -ne "ARM64") {
  [W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2
  $home2 = "$env:ProgramFiles\Kept"; $made = -not (Test-Path $home2)
  if ($made) {
    New-Item -ItemType Directory $home2 | Out-Null; Copy-Item "$env:WINDIR\System32\charmap.exe" "$home2\Kept.exe"
    $pinsWere = Get-Content "$env:DOCKT_FOLDER\pins.txt" -Raw -ErrorAction SilentlyContinue
    [IO.File]::WriteAllText("$env:DOCKT_FOLDER\pins.txt", "c:\gone\kept.exe.old77`tKept`tC:\gone\Kept.exe.old77`r`n")
    Settings "dock=1`r`n"; Start-Bar; Start-Sleep 2
    $d = DockState
    $line = ($d | Select-String "^item .* Line ").LineNumber
    $items = @($d | Where-Object { $_ -match "^item " -and $_ -notmatch "^item \S+ \S+ Line " })
    $xs = @($items | ForEach-Object { [int]($_ -split " ")[1] })
    $k = -1; for ($i = 0; $i -lt $items.Count; $i++) { if ($items[$i] -match " (Kept|Character Map)$") { $k = $i } }
    $items | ForEach-Object { "dock: $_" }
    # It stands right before the folders, and the line lies between it and the programs: a wider step than between those.
    Check ($k -ge 2 -and $items[$k + 1] -match " (Downloads|Folder) " -and ($xs[$k] - $xs[$k - 1]) -gt ($xs[$k - 1] - $xs[$k - 2]) + 6) "a kept program with a dead pin stands past the line, where it belongs, while it does not run"
    Check ((Get-Content "$env:DOCKT_FOLDER\pins.txt" -Raw) -match [regex]::Escape("$home2\Kept.exe")) "and its pin is set right for good"
    Shot "kept-closed"
    [W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2
    # Well known programs wear their logo as a drawing: sharp also when it grows under the mouse.
    $lines = ""
    foreach ($n in "WhatsApp", "Telegram", "brave", "Photoshop", "Code", "Slack", "7zFM", "TeamViewer") {
      Copy-Item "$env:WINDIR\System32\charmap.exe" "$home2\$n.exe"
      $lines += "$("$home2\$n.exe".ToLower())`t$n`t$home2\$n.exe`r`n"
    }
    [IO.File]::WriteAllText("$env:DOCKT_FOLDER\pins.txt", $lines)
    Start-Bar; Start-Sleep 3
    $dk = [W]::FindWindowW("DocktDock", [NullString]::Value); $dr = New-Object W+RECT; [W]::GetWindowRect($dk, [ref]$dr) | Out-Null
    Snap "logos" $dr.l ($dr.t - 40) ($dr.r - $dr.l) ($dr.b - $dr.t + 40)
    [W]::SetCursorPos([int](($dr.l + $dr.r) / 2) - 60, $dr.b - 30) | Out-Null; Start-Sleep -Milliseconds 900
    Snap "logos-grown" $dr.l ($dr.t - 40) ($dr.r - $dr.l) ($dr.b - $dr.t + 40)
    [W]::SetCursorPos(20, 400) | Out-Null
    # Every icon style, on the same row.
    $plain = [IO.File]::ReadAllText("$env:DOCKT_FOLDER\settings.txt")
    foreach ($style in "tile", "glass", "mono", "tint", "pastel", "line", "pixel") {
      [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", $plain + "`r`npack=$style`r`n")
      [W]::PostMessageW((Bar), 0x800B, 0, 0) | Out-Null; Start-Sleep 3
      Snap "pack-$style" $dr.l ($dr.t - 10) ($dr.r - $dr.l) ($dr.b - $dr.t + 10)
    }
    [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", $plain)
    [W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2
    Remove-Item $home2 -Recurse -Force -ErrorAction SilentlyContinue
    if ($pinsWere) { [IO.File]::WriteAllText("$env:DOCKT_FOLDER\pins.txt", $pinsWere) } else { Remove-Item "$env:DOCKT_FOLDER\pins.txt" -ErrorAction SilentlyContinue }
    Start-Bar
  } else { Start-Bar }
}
# ---- the review: every look over a dark, a white and a busy ground, and how things open, frame by frame.
# Nothing is checked here: the pictures are looked at by eye.
function Frames($name, $count = 9, $gap = 0, $fx = -1, $fy = 0, $fw = 0, $fh = 0) {
  # As quickly as the screen can be copied: about thirty times a second.
  $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $w = [int]($s.Width / 2); $h = $s.Height; $x0 = [int]($s.Width / 2); $y0 = 0
  # Only the part of the screen where the thing moves, when that is given.
  if ($fx -ge 0) { $x0 = $fx; $y0 = $fy; $w = $fw; $h = $fh }
  $all = @(); $clock = [Diagnostics.Stopwatch]::StartNew(); $at = @()
  for ($i = 0; $i -lt $count; $i++) {
    $b = New-Object Drawing.Bitmap $w, $h
    $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x0, $y0, 0, 0, $b.Size)
    $all += $b; $at += $clock.ElapsedMilliseconds
    if ($gap) { Start-Sleep -Milliseconds $gap }
  }
  # One strip, the frames side by side at a third of their size.
  $tw = [int]($w / 2); $th = [int]($h / 2)
  $strip = New-Object Drawing.Bitmap ($tw * $count), $th
  $sg = [Drawing.Graphics]::FromImage($strip)
  for ($i = 0; $i -lt $count; $i++) { $sg.DrawImage($all[$i], $i * $tw, 0, $tw, $th) }
  $m = New-Object IO.MemoryStream; $strip.Save($m, [Drawing.Imaging.ImageFormat]::Png)
  "FRAMES $name at " + ($at -join ",")
  "SHOT frames-$name " + [Convert]::ToBase64String($m.ToArray())
}
# ---- the slim bar of another screen. This PC has one screen, so for the test the first screen counts as another:
# the strip lies at the edge the bar does not use.
[W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2
$env:DOCKT_SECOND_TEST = "1"
Settings "look=Liquid Glass`r`ndock=0`r`n"; Start-Bar; Start-Sleep 3
function SecondState {
  Remove-Item "$env:DOCKT_FOLDER\second.txt" -ErrorAction SilentlyContinue
  [W]::PostMessageW([W]::FindWindowW("DocktSecond", [NullString]::Value), 0x8073, 0, 0) | Out-Null
  Wait { Test-Path "$env:DOCKT_FOLDER\second.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
  Get-Content "$env:DOCKT_FOLDER\second.txt" -ErrorAction SilentlyContinue
}
$sec = SecondState
Check ($sec -contains "strips 1") "another screen gets its slim bar: $($sec -join ' | ')"
if ($env:PROCESSOR_ARCHITECTURE -ne "ARM64") { Snap "second-bar" }
Settings "look=Liquid Glass`r`ndock=0`r`nsecond=0`r`n"; [W]::PostMessageW((Bar), 0x800B, 0, 0) | Out-Null; Start-Sleep 2
Check ([W]::FindWindowW("DocktSecond", [NullString]::Value) -eq 0) "and its switch takes it away"
[W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2
Remove-Item Env:DOCKT_SECOND_TEST
Start-Bar
# ---- widgets on the desktop itself: they come from their file, lie under the windows, and are carried to a new place
[W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\desk.txt", "clock`t60`t120`t1`r`ncalendar`t60`t300`t1`r`nweather`t380`t120`t1`r`nsong`t380`t300`t0`r`npc`t380`t440`t1`r`ntodo`t700`t120`t2`r`n")
Settings "look=Mac`r`ndock=1`r`ntown=Riyadh`r`nmore=weather`r`n"; Start-Bar; Start-Sleep 3
function DeskState {
  Remove-Item "$env:DOCKT_FOLDER\desk-state.txt" -ErrorAction SilentlyContinue
  [W]::PostMessageW([W]::FindWindowW("DocktDesk", [NullString]::Value), 0x806E, 0, 0) | Out-Null
  Wait { Test-Path "$env:DOCKT_FOLDER\desk-state.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
  Get-Content "$env:DOCKT_FOLDER\desk-state.txt" -ErrorAction SilentlyContinue
}
$desk = DeskState
Check (@($desk | Where-Object { $_ -match "^widget " }).Count -eq 6) "six widgets stand on the desktop: $(@($desk).Count)"
if ($env:PROCESSOR_ARCHITECTURE -ne "ARM64") {
  (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 3
  Snap "desk-widgets"
  $c = ($desk | Where-Object { $_ -match "^widget clock " }) -split " "
  if ($c) {
    $cx = ([int]$c[2] + [int]$c[4]) / 2; $cy = ([int]$c[3] + [int]$c[5]) / 2
    [W]::SetCursorPos($cx, $cy) | Out-Null; Start-Sleep -Milliseconds 300; [W]::mouse_event(2,0,0,0,0); Start-Sleep -Milliseconds 200
    foreach ($n in 1..30) { [W]::mouse_event(1, 4, 9, 0, 0); Start-Sleep -Milliseconds 25 }
    Start-Sleep -Milliseconds 200; [W]::mouse_event(4,0,0,0,0); Start-Sleep 2
    $d = (DeskState | Where-Object { $_ -match "^widget clock " }) -split " "
    "desk: clock from $($c[2]),$($c[3]) to $($d[2]),$($d[3])"
    Check (([int]$d[3] - [int]$c[3]) -gt 100) "a widget of the desktop is carried to a new place and stays there"
    # The widget may still be settling on its line: the place is read again until what is kept says the same.
    $kept = Wait { $script:d = (DeskState | Where-Object { $_ -match "^widget clock " }) -split " "; (Get-Content "$env:DOCKT_FOLDER\desk.txt" | Where-Object { $_ -match "^clock`t$($d[2])`t$($d[3])`t" }).Count -eq 1 } 6
    Check $kept "and its place is kept"
    # Again and again: once in many times it was left lying where the mouse let go of it.
    $lost = 0
    foreach ($round in 1..8) {
      $side = if ($round % 2) { -1 } else { 1 }
      $cx = ([int]$script:d[2] + [int]$script:d[4]) / 2; $cy = ([int]$script:d[3] + [int]$script:d[5]) / 2
      [W]::SetCursorPos($cx, $cy) | Out-Null; Start-Sleep -Milliseconds 200; [W]::mouse_event(2,0,0,0,0); Start-Sleep -Milliseconds 100
      foreach ($n in 1..9) { [W]::mouse_event(1, (3 * $side), (5 * $side), 0, 0); Start-Sleep -Milliseconds 15 }
      [W]::mouse_event(4,0,0,0,0); Start-Sleep -Milliseconds 900
      if (-not (Wait { $script:d = (DeskState | Where-Object { $_ -match "^widget clock " }) -split " "; (Get-Content "$env:DOCKT_FOLDER\desk.txt" | Where-Object { $_ -match "^clock`t$($d[2])`t$($d[3])`t" }).Count -eq 1 } 4)) { $lost++ }
    }
    Check ($lost -eq 0) "carried eight times more it always glides to its place: $lost left beside it"
    Snap "desk-carried"
  }
  # A window opened over them lies above them.
  $pad = Start-Process notepad.exe -PassThru; Start-Sleep 3
  Snap "desk-under-window"
  Stop-Process $pad -ErrorAction SilentlyContinue
}
Remove-Item "$env:DOCKT_FOLDER\desk.txt" -ErrorAction SilentlyContinue
# Something that fills the whole screen without a border (a film, a game): the bar goes, and comes back with its end.
$film = 'Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.FormBorderStyle = [Windows.Forms.FormBorderStyle]::None; $f.StartPosition = [Windows.Forms.FormStartPosition]::Manual; $f.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $f.BackColor = [Drawing.Color]::Black; $t = New-Object Windows.Forms.Timer; $t.Interval = 5000; $t.add_Tick({ $f.Close() }); $t.Start(); [void]$f.ShowDialog()'
$gone = 0; $back = 0
foreach ($round in 1..4) {
  $p = Start-Process powershell.exe -ArgumentList "-NoProfile", "-WindowStyle", "Hidden", "-Command", $film -PassThru
  foreach ($wait in 1..40) { Start-Sleep -Milliseconds 300; if (-not [W]::IsWindowVisible((Bar))) { $gone++; break } }
  if ($round -eq 1) { Shot "full-screen" }
  $p.WaitForExit(9000) | Out-Null; Start-Sleep -Milliseconds 900
  if ([W]::IsWindowVisible((Bar))) { $back++ }
}
Check ($gone -eq 4) "something filling the whole screen hides the bar: $gone of 4"
Get-Content "$env:DOCKT_FOLDER\full.txt" -ErrorAction SilentlyContinue | Sort-Object -Unique | Select-Object -First 40
Check ($back -eq 4) "and its end brings the bar back: $back of 4"
# A recording tool's clear frame over the whole screen, on top of everything and never in front, is no film.
$veil = 'Add-Type -AssemblyName System.Windows.Forms; Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition "public class V : System.Windows.Forms.Form { protected override bool ShowWithoutActivation { get { return true; } } protected override System.Windows.Forms.CreateParams CreateParams { get { var c = base.CreateParams; c.ExStyle |= 0x080800A8; return c; } } }"; $f = New-Object V; $f.FormBorderStyle = "None"; $f.StartPosition = "Manual"; $f.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $f.Opacity = 0.02; $f.Text = "a frame"; $t = New-Object Windows.Forms.Timer; $t.Interval = 14000; $t.add_Tick({ $f.Close() }); $t.Start(); [void]$f.ShowDialog()'
$p = Start-Process powershell.exe -ArgumentList "-NoProfile", "-WindowStyle", "Hidden", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($veil))) -PassThru
$there = $false; foreach ($n in 1..60) { if ([W]::FindWindowW([NullString]::Value, "a frame") -ne 0) { $there = $true; break }; Start-Sleep -Milliseconds 250 }
Start-Sleep 1; $seen = 0
foreach ($n in 1..3) { Key 0x5B; Tap 0x41; Key 0x5B $true; foreach ($i in 1..5) { Start-Sleep -Milliseconds 300; $seen += [int][W]::IsWindowVisible((Bar)) } }
Tap 0x1B; Start-Sleep -Milliseconds 500
Check ($there -and $seen -eq 15) "while the screen is recorded the bar stays, also with a panel open: $seen of 15"
Stop-Process $p -Force -ErrorAction SilentlyContinue
if ($env:PROCESSOR_ARCHITECTURE -ne "ARM64") {
  # A widget of the bar is carried past its neighbour: the two change places, and the new order is kept.
  [W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2
  Settings "look=Liquid Glass`r`ndock=1`r`nmore=date,moon`r`n"; Start-Bar; Start-Sleep 2
  $st = State
  $names = @{}; $st | Where-Object { $_ -match "^widget (\d+) (\w+)" } | ForEach-Object { $null = $_ -match "^widget (\d+) (\w+)"; $names[$Matches[2]] = $Matches[1] }
  $spot = @{}; $st | Where-Object { $_ -match "^zone (-?\d+) (-?\d+) Widget\((\d+)\)" } | ForEach-Object { $null = $_ -match "^zone (-?\d+) (-?\d+) Widget\((\d+)\)"; $spot[$Matches[3]] = @([int]$Matches[1], [int]$Matches[2]) }
  $from = $spot[$names["date"]]; $to = $spot[$names["moon"]]
  if ($from -and $to) {
    [W]::SetCursorPos($from[0], $from[1]) | Out-Null; Start-Sleep -Milliseconds 300; [W]::mouse_event(2,0,0,0,0); Start-Sleep -Milliseconds 200
    $way = if ($to[0] -gt $from[0]) { 1 } else { -1 }
    $far = [Math]::Abs($to[0] - $from[0]) + 30
    foreach ($n in 1..[int]($far / 6)) { [W]::mouse_event(1, 6 * $way, 0, 0, 0); Start-Sleep -Milliseconds 30 }
    Snap "pill-carried"
    Start-Sleep -Milliseconds 300; [W]::mouse_event(4,0,0,0,0); Start-Sleep 2
    $after = @{}; State | Where-Object { $_ -match "^zone (-?\d+) (-?\d+) Widget\((\d+)\)" } | ForEach-Object { $null = $_ -match "^zone (-?\d+) (-?\d+) Widget\((\d+)\)"; $after[$Matches[3]] = [int]$Matches[1] }
    $kept = Get-Content "$env:DOCKT_FOLDER\settings.txt" | Where-Object { $_ -match "^order=" }
    "pills: date $($from[0]) moon $($to[0]) kept $kept"
    Check ([Math]::Sign($after[$names["moon"]] - $after[$names["date"]]) -eq -$way -and [Math]::Sign("$kept".IndexOf("moon") - "$kept".IndexOf("date")) -ne 0 -and "$kept" -match "moon") "a widget carried past its neighbour on the bar takes its place, and the order is kept"
    Snap "pill-dropped"
  } else { Check $false "the date and the moon stand on the bar to be carried" }
}
if ($fails -le 3 -and $env:PROCESSOR_ARCHITECTURE -ne "ARM64") {
  # The test machine sometimes shows a note of its own about its paging file: it does not belong in the pictures.
  Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  $shell = New-Object -ComObject Shell.Application; $shell.MinimizeAll(); Start-Sleep 2
  foreach ($ground in "busy", "dark", "white") {
    $form = $null
    if ($ground -ne "busy") {
      $form = New-Object Windows.Forms.Form
      $form.FormBorderStyle = "None"; $form.WindowState = "Maximized"; $form.ShowInTaskbar = $false
      $form.BackColor = if ($ground -eq "dark") { [Drawing.Color]::FromArgb(18, 18, 20) } else { [Drawing.Color]::White }
      $form.Show(); [Windows.Forms.Application]::DoEvents(); Start-Sleep 1
    }
    foreach ($look in "Mac", "Liquid Glass", "Frosted", "Kashkool") {
      [W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2
      Settings "look=$look`r`ndock=1`r`nmore=date,weather`r`ntown=Riyadh`r`n"; Start-Bar; Start-Sleep 3
      if ($form) { [Windows.Forms.Application]::DoEvents() }
      Key 0x5B; Tap 0x41; Key 0x5B $true; Start-Sleep 2
      Snap "review-$ground-$look-quick"; Tap 0x1B; Start-Sleep 1
      Key 0x5B; Tap 0x4E; Key 0x5B $true; Start-Sleep 2
      Snap "review-$ground-$look-day"; Tap 0x1B; Start-Sleep 1
      Key 0x5B; Key 0x5B $true; Start-Sleep 2
      Snap "review-$ground-$look-start"
      if ($look -eq "Mac") { Tap 0x4E; Tap 0x4F; Start-Sleep 2; Snap "review-$ground-$look-find" }
      Tap 0x1B; Start-Sleep 1
    }
    if ($ground -eq "busy") {
      # How things come: the quick panel, the day, the Start menu, each from the press on.
      # Time passes six times slower for these, so that the copies of the screen can follow what moves.
      [W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2
      Settings "look=Mac`r`ndock=1`r`nmore=date,weather`r`ntown=Riyadh`r`n"
      $env:DOCKT_SLOW = "6"; $env:DOCKT_DEMO = "1"; Start-Bar; Start-Sleep 3
      # Esc without a wait after it, so that the first copy of the screen is the start of the going.
      function EscNow { [W]::keybd_event(0x1B, 0, 0, 0); [W]::keybd_event(0x1B, 0, 2, 0) }
      # Opened by a press on its pill, so that it is seen growing out of it.
      $z = (State | Where-Object { $_ -match "^zone \d+ \d+ Status" } | Select-Object -First 1) -split " "
      if ($z) { Click $z[1] $z[2] 0 } else { Key 0x5B; Tap 0x41; Key 0x5B $true }
      Frames "quick-opens" 12 90 512 0 512 440; Start-Sleep 2
      $qs = [W]::FindWindowW("DocktSheet", [NullString]::Value)
      Remove-Item "$env:DOCKT_FOLDER\sheet.txt" -ErrorAction SilentlyContinue; [W]::PostMessageW($qs, 0x8052, 0, 0) | Out-Null; Start-Sleep 1
      "quick panel: from the asking to its first picture, real milliseconds: " + ((Get-Content "$env:DOCKT_FOLDER\sheet.txt" -ErrorAction SilentlyContinue | Where-Object { $_ -match "^took" }) -join "")
      EscNow; Frames "quick-closes" 12 70 512 0 512 440; Start-Sleep 2
      # The same once more: a first opening after the start also makes what later ones find ready.
      if ($z) {
        Click $z[1] $z[2] 3000
        Remove-Item "$env:DOCKT_FOLDER\sheet.txt" -ErrorAction SilentlyContinue; [W]::PostMessageW($qs, 0x8052, 0, 0) | Out-Null; Start-Sleep 1
        "quick panel, second opening, real milliseconds: " + ((Get-Content "$env:DOCKT_FOLDER\sheet.txt" -ErrorAction SilentlyContinue | Where-Object { $_ -match "^took" }) -join "")
        Tap 0x1B; Start-Sleep 2
      }
      # The song's panel, out of its pill and back into it.
      $z = (State | Where-Object { $_ -match "^zone \d+ \d+ Pill" } | Select-Object -First 1) -split " "
      if ($z) {
        Click $z[1] $z[2] 0; Frames "song-opens" 12 90 256 0 512 520; Start-Sleep 2
        EscNow; Frames "song-closes" 12 70 256 0 512 520; Start-Sleep 2
      }
      Key 0x5B; Key 0x5B $true; Frames "start-opens" 12 90 152 80 720 640; Start-Sleep 2; EscNow; Frames "start-closes" 12 70 152 80 720 640; Start-Sleep 2
      Key 0x12; Tap 0x09; Frames "alt-tab-opens" 9 70; Start-Sleep 2; Tap 0x1B; Key 0x12 $true; Start-Sleep 2
      Remove-Item Env:DOCKT_SLOW; Start-Bar
    }
    if ($ground -eq "busy") {
      # What a PC in use shows, which this machine does not have: a song with its cover, sound, Wi-Fi, Bluetooth,
      # notifications. Made up for these pictures only.
      $env:DOCKT_DEMO = "1"
      foreach ($look in "Mac", "Liquid Glass") {
        [W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2
        Settings "look=$look`r`ndock=1`r`nmore=date,weather`r`ntown=Riyadh`r`npill_small=5`r`n"; Start-Bar; Start-Sleep 3
        Snap "demo-$look-pill"
        # Under the mouse the pill opens: cover, title, artist.
        $z = (State | Where-Object { $_ -match "^zone \d+ \d+ Pill" } | Select-Object -First 1) -split " "
        if ($z) { [W]::SetCursorPos($z[1], $z[2]) | Out-Null; Start-Sleep 2; Snap "demo-$look-pill-open"; [W]::SetCursorPos(600, 500) | Out-Null; Start-Sleep 1 }
        $z = (State | Where-Object { $_ -match "^zone \d+ \d+ Pill" } | Select-Object -First 1) -split " "
        if ($z) { Click $z[1] $z[2] 2500; Snap "demo-$look-song-open"; Tap 0x1B; Start-Sleep 1 }
        [W]::SetCursorPos(600, 500) | Out-Null; Start-Sleep 7; Snap "demo-$look-pill-small"
        Key 0x5B; Tap 0x4E; Key 0x5B $true; Start-Sleep 2; Snap "demo-$look-notifications"; Tap 0x1B; Start-Sleep 1
        Key 0x5B; Tap 0x41; Key 0x5B $true; Start-Sleep 2; Snap "demo-$look-quick"
        $sheet = [W]::FindWindowW("DocktSheet", [NullString]::Value)
        foreach ($page in 0, 1, 3, 4) {
          [W]::PostMessageW($sheet, 0x8063, $page, 0) | Out-Null; Start-Sleep 2; Snap "demo-$look-page-$page"
          Tap 0x1B; Start-Sleep 1
          if (-not [W]::IsWindowVisible($sheet)) { Key 0x5B; Tap 0x41; Key 0x5B $true; Start-Sleep 2 }
        }
        if ([W]::IsWindowVisible($sheet)) { Tap 0x1B; Start-Sleep 1 }
      }
      # A long title: it travels in the open pill and is cut softly in the panel.
      $env:DOCKT_DEMO = "2"
      [W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2; Start-Bar; Start-Sleep 3
      $z = (State | Where-Object { $_ -match "^zone \d+ \d+ Pill" } | Select-Object -First 1) -split " "
      if ($z) {
        [W]::SetCursorPos($z[1], $z[2]) | Out-Null; Start-Sleep 2; Snap "demo-long-pill-open"
        Click $z[1] $z[2] 2500; Snap "demo-long-song-open"; Tap 0x1B; Start-Sleep 1
      }
      # The bar at the bottom: every panel lies above its pill, none over the bar.
      [W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2
      $env:DOCKT_DEMO = "1"
      Settings "look=Mac`r`ndock=0`r`ntop=0`r`nmore=date,weather`r`ntown=Riyadh`r`n"; Start-Bar; Start-Sleep 3
      $z = (State | Where-Object { $_ -match "^zone \d+ \d+ Pill" } | Select-Object -First 1) -split " "
      if ($z) { Click $z[1] $z[2] 2500; Snap "demo-bottom-song-open"; Tap 0x1B; Start-Sleep 1 }
      foreach ($zone in "Status", "Clock") {
        $z = (State | Where-Object { $_ -match "^zone \d+ \d+ $zone" } | Select-Object -First 1) -split " "
        if ($z) { Click $z[1] $z[2] 2000; Snap "demo-bottom-$zone"; Tap 0x1B; Start-Sleep 1 }
      }
      Remove-Item Env:DOCKT_DEMO
      [W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2; Start-Bar
    }
    if ($form) { $form.Close(); $form.Dispose() }
  }
  $shell.UndoMinimizeAll(); Start-Sleep 1
  [W]::PostMessageW((Bar), 0x10, 0, 0) | Out-Null; Start-Sleep 2
}
Stop-Process -Id $map.Id -Force -ErrorAction SilentlyContinue
Remove-Item $paper -ErrorAction SilentlyContinue
if ($fails) { "$fails FAILED"; exit 1 }
"all good"
