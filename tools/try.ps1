# Starts the bar on a real Windows desktop, uses it as a person would, kills it, and checks every time that Windows'
# own taskbar is back. Pictures of the screen go into the log as text: SHOT <name> <base64 png>.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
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
function Settings($text) { [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", $text) }
function Start-Bar { Start-Process $Exe; Wait { (Bar) -ne 0 } | Out-Null; Start-Sleep 3 }

$env:DOCKT_FOLDER = "$PWD\own"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
"Windows " + [Environment]::OSVersion.Version
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
Check ((Tray) -ne 0) "this machine has a taskbar to begin with"
Check (TrayShows) "and it shows"
$stateBefore = [W]::TaskbarState(); $areaBefore = [W]::WorkArea()
"taskbar state $stateBefore, work area $($areaBefore.l) $($areaBefore.t) $($areaBefore.r) $($areaBefore.b) of $($screen.Width) x $($screen.Height)"
$map = Start-Process charmap.exe -PassThru; Start-Sleep 3
Shot "before"

# ---- the bar comes up and the taskbar goes (first the bar alone, at the bottom, with the programs on it)
Settings "top=0`r`ndock=0`r`n"; Start-Bar
Settings "look=Sand`r`ndark=0`r`ntop=1`r`nseconds=1`r`n"; Start-Bar
[W]::GetWindowRect((Bar), [ref]$r) | Out-Null
Check ($r.t -eq 0) "the bar can lie along the top: $($r.l) $($r.t) $($r.r) $($r.b)"
Check (-not (TrayShows)) "the taskbar stays away through all of this"
Check (@(Get-Process Dockt).Count -le 3) "old runs have ended: $(@(Get-Process Dockt).Count) left"
Shot "look-Sand-top"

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
Settings "look=Mint`r`nmeters=0`r`nmore=date,hijri,week,year,memory,address,ping,bin`r`nrate=usd sar`r`n"; Start-Bar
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
Check (($state | Where-Object { $_ -match "^widget \d+ week Week \d+$" }).Count -eq 1) "the number of the week"
Check (($state | Where-Object { $_ -match "^widget \d+ year Year \d+%" }).Count -eq 1) "how much of the year has passed"
Check (($state | Where-Object { $_ -match "^widget \d+ memory Memory \d+\.\d GB" }).Count -eq 1) "memory in use"
Check (($state | Where-Object { $_ -match "^widget \d+ ping Ping (\d+ ms|no answer)" }).Count -eq 1) "how fast the internet answers"
Check (($state | Where-Object { $_ -match "^widget \d+ bin " }).Count -eq 1) "the Recycle Bin"
Check (($state | Where-Object { $_ -match "^widget \d+ hijri Hijri \S" }).Count -eq 1) "the Hijri date"
"week by Windows: $(Get-Date -UFormat %V)"
Shot "widgets-more"
$z = ($state | Where-Object { $_ -match "^zone \d+ \d+ Widget\(0\)" }) -split " "
if ($z -and -not $env:DOCKT_COVERED) { Click $z[1] $z[2] 1500; Shot "shelf-open"; Click $z[1] $z[2] 1000 }
# ---- "Make it yours": every press changes the bar at once
if (-not $env:DOCKT_COVERED) {
  $edit = [W]::FindWindowW("DocktEdit", [NullString]::Value)
  function Edit {
    Remove-Item "$env:DOCKT_FOLDER\edit.txt" -ErrorAction SilentlyContinue
    [W]::PostMessageW($edit, 0x803D, 0, 0) | Out-Null
    Wait { Test-Path "$env:DOCKT_FOLDER\edit.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
    Get-Content "$env:DOCKT_FOLDER\edit.txt" -ErrorAction SilentlyContinue
  }
  function Press($what) {
    $z = (Edit | Where-Object { $_ -like "zone * $what" } | Select-Object -First 1) -split " "
    if ($z) { Click $z[1] $z[2] 1500 } else { Check $false "the window has $what to press" }
  }
  [W]::PostMessageW($edit, 0x803C, 0, 0) | Out-Null; Start-Sleep 2
  Check ([W]::IsWindowVisible($edit)) "the window to make it yours opens"
  Shot "make-it-yours"
  Check ((Edit | Select-Object -First 1) -eq "more rate,date,hijri,week,year,memory,address,ping,bin") "it lists what is on the bar"
  Press "Look(1)"; Check ((State | Where-Object { $_ -eq "look Mac" }).Count -eq 1) "a press on a look changes the bar at once"
  Press "Off(0)"; Check ((Edit | Select-Object -First 1) -eq "more date,hijri,week,year,memory,address,ping,bin") "the cross takes a widget off"
  Press "Add(2)"; Check ((Edit | Select-Object -First 1) -like "more date,*,bin,world") "a press adds one"
  Press "Side(0)"; Check ((Edit | Where-Object { $_ -eq "left date" }).Count -eq 1) "a widget can be kept on the left"
  # Pulling the first line down by two puts it third.
  $a = (Edit | Where-Object { $_ -like "zone * Row(0)" }) -split " "; $b = (Edit | Where-Object { $_ -like "zone * Row(2)" }) -split " "
  [W]::SetCursorPos($a[1], $a[2]) | Out-Null; Start-Sleep -Milliseconds 300; [W]::mouse_event(2,0,0,0,0); Start-Sleep -Milliseconds 300
  [W]::SetCursorPos($a[1], ([int]$a[2] + 20)) | Out-Null; Start-Sleep -Milliseconds 300
  [W]::SetCursorPos($b[1], $b[2]) | Out-Null; Start-Sleep -Milliseconds 300; [W]::mouse_event(4,0,0,0,0); Start-Sleep 1
  Check ((Edit | Select-Object -First 1) -like "more hijri,week,date,*") "pulling a line moves it in the order"
  State | Where-Object { $_ -match "^widget" }
  Shot "make-it-yours-after"
  Press "Close"; Check (-not [W]::IsWindowVisible($edit)) "and it closes"
}
Remove-Item "$env:DOCKT_FOLDER\shelf.txt", "$env:DOCKT_FOLDER\todo.txt" -ErrorAction SilentlyContinue
foreach ($look in "Sunset", "Mint", "Coffee", "Glass", "Terminal", "Wallpaper", "Wall glass", "Pure black", "Black glass", "White glass", "Frost", "Sequoia", "GNOME", "Nord", "Catppuccin") { Settings "look=$look`r`nworld=Tokyo`r`ndisk=1`r`n"; Start-Bar; Shot "look-$look" }

# ---- the words of a song come from LRCLIB (only their number is written down)
Start-Process $Exe "--lyrics `"Queen`" `"Bohemian Rhapsody`"" -Wait
$words = Get-Content "$env:DOCKT_FOLDER\lyrics.txt" -ErrorAction SilentlyContinue; "lyrics: $words"
Check ($words -match "^lines [1-9]\d+ until second [1-9]\d\d") "the words of a song are found, each with its time"

# ---- the sun, the prayers, the moon and the rest
Settings "look=Ocean`r`nmeters=0`r`ntown=Riyadh`r`nmore=sun,prayer,moon,day,screen,volume`r`n"; Start-Bar
$sun = Wait { (State | Where-Object { $_ -match "^widget \d+ sun (Sunrise|Sunset) \d\d:\d\d" }).Count -eq 1 } 25
Check $sun "sunrise and sunset come with the weather"
$state = State; $state | Where-Object { $_ -match "^widget" }
Check (($state | Where-Object { $_ -match "^widget \d+ prayer (Fajr|Dhuhr|Asr|Maghrib|Isha) \d\d:\d\d" }).Count -eq 1) "the next prayer of the town"
Check (($state | Where-Object { $_ -match "^widget \d+ moon  \S+" }).Count -eq 1) "the moon"
Check (($state | Where-Object { $_ -match "^widget \d+ day Day \d+%" }).Count -eq 1) "how much of the day has passed"
Check (($state | Where-Object { $_ -match "^widget \d+ screen Screen \d+h \d\dm" }).Count -eq 1) "time at the screen"
Shot "widgets-sky"

# ---- may a plain program read notifications? (only finding out)
$notes = Start-Process $Exe "--notes" -PassThru; if (-not $notes.WaitForExit(20000)) { "notes: no answer in 20 s"; $notes.Kill() }
Get-Content "$env:DOCKT_FOLDER\notes.txt" -ErrorAction SilentlyContinue | ForEach-Object { "notes $_" }

# ---- a notification with a login code shows in the pill (where Windows lets the program read them)
Settings "look=Windows`r`n"; Start-Bar; Start-Sleep 3
$toast = @'
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType = WindowsRuntime] | Out-Null
$x = New-Object Windows.Data.Xml.Dom.XmlDocument
$x.LoadXml('<toast><visual><binding template="ToastGeneric"><text>Sign in</text><text>Your verification code is 482913</text></binding></visual></toast>')
$id = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($id).Show((New-Object Windows.UI.Notifications.ToastNotification $x))
'@
powershell.exe -NoProfile -Command $toast
$came = Wait { (State | Where-Object { $_ -match 'note Some.*code: "482913"' }).Count -eq 1 } 10
"notification read: $came"; State | Where-Object { $_ -match "^note" }
if ($came) { Shot "note-code" } else { "skipped: this Windows does not hand notifications to the program" }

# ---- Arabic: the words, and everything the other way round
Settings "language=ar`r`nmeters=0`r`nmore=date,week,disk`r`n"; Start-Bar
$z = (State | Where-Object { $_ -match "^zone \d+ \d+ Start" }) -split " "
Check ([int]$z[1] -gt $screen.Width / 2) "in Arabic the bar starts at the right: $($z[1])"
Shot "arabic-bar"
if (-not $env:DOCKT_COVERED) {
  Click $z[1] $z[2] 1500
  $f = [W]::FindWindowW("DocktFind", [NullString]::Value)
  Check ([W]::IsWindowVisible($f)) "and a press lands where it is drawn"
  Shot "arabic-search"; Tap 0x1B; Start-Sleep 1
  $e = [W]::FindWindowW("DocktEdit", [NullString]::Value); [W]::PostMessageW($e, 0x803C, 0, 0) | Out-Null; Start-Sleep 2
  Shot "arabic-make-it-yours"; [W]::PostMessageW($e, 0x10, 0, 0) | Out-Null
  # ---- the arrow lets the icons by the clock of Windows out for a moment, then the taskbar goes again
  $z = (State | Where-Object { $_ -match "^zone \d+ \d+ Tray" }) -split " "
  Click $z[1] $z[2] 2000
  Check ((TrayShows) -and -not [W]::IsWindowVisible((Bar))) "the arrow shows the taskbar of Windows for its icons, and the bar steps aside"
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
Settings "look=Glass`r`n"; Start-Bar
function DockState {
  Remove-Item "$env:DOCKT_FOLDER\dock.txt" -ErrorAction SilentlyContinue
  [W]::PostMessageW([W]::FindWindowW("DocktDock", [NullString]::Value), 0x8047, 0, 0) | Out-Null
  Wait { Test-Path "$env:DOCKT_FOLDER\dock.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
  Get-Content "$env:DOCKT_FOLDER\dock.txt" -ErrorAction SilentlyContinue
}
$note = Start-Process notepad.exe -PassThru; Start-Sleep 4
$d = DockState; $d
Check (($d | Where-Object { $_ -eq "visible 1" }).Count -eq 1) "the dock is there"
Check (($d | Where-Object { $_ -match "^item \d+ \d+ Task" }).Count -ge 1 -and ($d | Where-Object { $_ -match "^item \d+ \d+ Bin" }).Count -eq 1) "with the programs and the Recycle Bin on it"
Check ((State | Where-Object { $_ -match "^zone \d+ \d+ Task" }).Count -eq 0) "and the bar shows no program twice"
$r = New-Object W+RECT; [W]::GetWindowRect((Bar), [ref]$r) | Out-Null; $area = [W]::WorkArea()
Check ($r.t -eq 0 -and $area.t -ge $r.b -and $area.b -le $screen.Height - 50) "bar at the top, dock at the bottom, windows between them: $($area.t) to $($area.b)"
Shot "dock"
if (-not $env:DOCKT_COVERED) {
  $i = ($d | Where-Object { $_ -match "^item \d+ \d+ Task" } | Select-Object -First 1) -split " "
  [W]::SetCursorPos([int]$i[1] - 3, [int]$i[2]) | Out-Null; Start-Sleep -Milliseconds 300; [W]::SetCursorPos($i[1], $i[2]) | Out-Null; Start-Sleep 2
  $big = (DockState | Where-Object { $_ -match "^item \d+ \d+ Task" } | ForEach-Object { [int](($_ -split " ")[4]) } | Measure-Object -Maximum).Maximum
  Check ($big -ge 60) "a sign grows under the mouse: $big"
  Shot "dock-grown"
  $last = (DockState | Where-Object { $_ -match "^item \d+ \d+ Task" } | Select-Object -Last 1) -split " "
  [W]::SetCursorPos([int]$last[1] - 3, [int]$last[2]) | Out-Null; Start-Sleep -Milliseconds 300; [W]::SetCursorPos($last[1], $last[2]) | Out-Null; Start-Sleep 2
  Check ([W]::IsWindowVisible([W]::FindWindowW("DocktPeek", [NullString]::Value))) "resting on a program in the dock shows its windows"
  Shot "dock-peek"
  # a folder on the dock opens as a stack of its newest things
  $down = (New-Object -ComObject Shell.Application).NameSpace("shell:Downloads").Self.Path
  "notes.txt", "plan.txt", "list.txt" | ForEach-Object { Set-Content (Join-Path $down $_) "for the test" }
  [W]::SetCursorPos(300, 300) | Out-Null; Start-Sleep 1
  $f = (DockState | Where-Object { $_ -match "^item \d+ \d+ Downloads" }) -split " "
  Click $f[1] $f[2] 1800
  $stack = [W]::FindWindowW("DocktStack", [NullString]::Value)
  Remove-Item "$env:DOCKT_FOLDER\stack.txt" -ErrorAction SilentlyContinue
  [W]::PostMessageW($stack, 0x8070, 0, 0) | Out-Null; Wait { Test-Path "$env:DOCKT_FOLDER\stack.txt" } 5 | Out-Null; Start-Sleep -Milliseconds 200
  $st = Get-Content "$env:DOCKT_FOLDER\stack.txt" -ErrorAction SilentlyContinue
  Check (($st -contains "visible 1") -and @($st | Where-Object { $_ -match "^thing " }).Count -ge 3) "a press on Downloads opens it as a stack: $(@($st | Where-Object { $_ -match '^thing ' }).Count) things"
  Shot "dock-stack"; Tap 0x1B; Start-Sleep 1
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
    WallPress "Tile(0)" 1200
    Check (@(WallState | Where-Object { $_ -eq "open 0" }).Count -eq 1) "a press on a picture opens it"
    Shot "walls-one"
    $folder = Join-Path ([Environment]::GetFolderPath("MyPictures")) "Dockt wallpapers"
    WallPress "Do(FullHd)" 500
    $saved = Wait { @(WallState | Where-Object { $_ -match "^note Saved" }).Count -gt 0 } 90
    $file = Get-ChildItem $folder -Filter "*1920x1080.jpg" -ErrorAction SilentlyContinue | Select-Object -First 1
    $size = if ($file) { $i = [Drawing.Image]::FromFile($file.FullName); "$($i.Width)x$($i.Height)"; $i.Dispose() } else { "none" }
    Check ($saved -and $size -eq "1920x1080") "it is saved as Full HD, filled to that shape: $size"
    WallPress "Do(Set)" 500
    $set = Wait { @(WallState | Where-Object { $_ -match "^note It is on the desktop" }).Count -gt 0 } 90
    $now = (Get-ItemProperty "HKCU:\Control Panel\Desktop").WallPaper
    Check ($set -and $now -like "*Dockt wallpapers*") "it is put on the desktop"
    Shot "walls-set"
    Tap 0x1B; Start-Sleep -Milliseconds 400
    Shot "walls-desktop"
  } else { Shot "walls-none"; WallState | Select-Object -First 9 | ForEach-Object { "walls $_" } }
  if (-not $env:DOCKT_PICK) { Tap 0x1B; Tap 0x1B; Start-Sleep 1 }
}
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
foreach ($scene in "aurora", "datums", "datums light", "drift", "tide", "ember") {
  Settings "look=Black glass`r`nlive=$scene`r`n"; Start-Bar; Start-Sleep 3
  $ls = LiveState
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
Stop-Process -Id $map.Id -Force -ErrorAction SilentlyContinue
if ($fails) { "$fails FAILED"; exit 1 }
"all good"
