# What the reviewer found in 1.0.1, tried again: keys that belong to Windows' taskbar, menus of the dock, alarms, cards.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] public static extern uint GetDpiForSystem();
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr o);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, byte[] m, IntPtr h, uint f, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  delegate bool E(IntPtr h, IntPtr l); [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(uint f, out uint p, out uint m);
  [DllImport("user32.dll")] static extern int QueryDisplayConfig(uint f, ref uint p, byte[] paths, ref uint m, byte[] modes, IntPtr t);
  [DllImport("user32.dll")] static extern int DisplayConfigGetDeviceInfo(byte[] b);
  [DllImport("user32.dll")] static extern int DisplayConfigSetDeviceInfo(byte[] b);
  public static int Size(int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsExW(null, m, IntPtr.Zero, 0, IntPtr.Zero); }
  static readonly int[] Steps = { 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500 };
  // The scale of the first screen, as the settings of Windows change it.
  public static string Scale(int percent) {
    uint p, m; GetDisplayConfigBufferSizes(2, out p, out m); var paths = new byte[72 * p]; var modes = new byte[64 * m]; int q = QueryDisplayConfig(2, ref p, paths, ref m, modes, IntPtr.Zero); if (q != 0) return "query " + q;
    var g = new byte[32]; BitConverter.GetBytes(-3).CopyTo(g, 0); BitConverter.GetBytes(32).CopyTo(g, 4); Array.Copy(paths, 0, g, 8, 12); int a = DisplayConfigGetDeviceInfo(g); int min = BitConverter.ToInt32(g, 20), cur = BitConverter.ToInt32(g, 24), max = BitConverter.ToInt32(g, 28);
    int want = Array.IndexOf(Steps, percent) + min; if (want > max) return "at most " + Steps[Math.Max(0, max - min)];
    var s = new byte[24]; BitConverter.GetBytes(-4).CopyTo(s, 0); BitConverter.GetBytes(24).CopyTo(s, 4); Array.Copy(paths, 0, s, 8, 12); BitConverter.GetBytes(want).CopyTo(s, 20); int b = DisplayConfigSetDeviceInfo(s); return b == 0 ? "ok" : "get " + a + " set " + b + " (" + min + "," + cur + "," + max + ")";
  }
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool i, int id); [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr h, uint code);
  public static bool End(int id, uint code) { return TerminateProcess(OpenProcess(1, false, id), code); }
  public static string Ours() { var o = new List<string>(); EnumWindows((h, l) => { var c = new StringBuilder(99); GetClassNameW(h, c, 99); if (IsWindowVisible(h) && (c.ToString().StartsWith("Dockt") || c.ToString().Contains("TrayWnd"))) { R r; GetWindowRect(h, out r); o.Add(c + " " + r.l + "," + r.t + "," + r.r + "," + r.b); } return true; }, IntPtr.Zero); return string.Join("; ", o); }
}
"@
[void][W]::SetProcessDpiAwarenessContext([IntPtr]-4); [void][W]::SetThreadDpiAwarenessContext([IntPtr]-4)
$fails = 0; $nul = [NullString]::Value; $none = [IntPtr]::Zero; $jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
function Window($c) { [W]::FindWindowW($c, $nul) }
function Rect($c) { $r = New-Object W+R; [void][W]::GetWindowRect((Window $c), [ref]$r); $r }
function Mouse($x, $y) { [void][W]::SetCursorPos([int]$x, [int]$y); [W]::mouse_event(1, 1, 0, 0, $none) }
function Picture($name) { $w = [W]::GetSystemMetrics(0); $h = [W]::GetSystemMetrics(1); $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose(); $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $null); $b.Dispose(); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace "(.{40})", '$1.') }

$KEYS = @{ win = 0x5B; ctrl = 0xA2; esc = 0x1B; left = 0x25; up = 0x26; right = 0x27; down = 0x28 }
function Keys { param([byte[]]$k) foreach ($x in $k) { [W]::keybd_event($x, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40 }; [array]::Reverse($k); foreach ($x in $k) { [W]::keybd_event($x, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40 } }
function State($c, $m, $f) { Remove-Item "$env:DOCKT_FOLDER\$f" -ErrorAction SilentlyContinue; [void][W]::PostMessageW((Window $c), $m, $none, $none); foreach ($n in 1..20) { Start-Sleep -Milliseconds 150; if (Test-Path "$env:DOCKT_FOLDER\$f") { break } }; @(Get-Content "$env:DOCKT_FOLDER\$f" -ErrorAction SilentlyContinue) }
function Item($what) { $l = State "DocktDock" 0x8047 "dock.txt" | Where-Object { $_ -match "^item (-?\d+) (-?\d+) $what" } | Select-Object -First 1; if ($l) { $p = $l -split " "; , @([int]$p[1], [int]$p[2]) } }
function Press($x, $y, $right) { Mouse $x $y; Start-Sleep -Milliseconds 700; if ($right) { [W]::mouse_event(8, 0, 0, 0, $none); [W]::mouse_event(16, 0, 0, 0, $none) } else { [W]::mouse_event(2, 0, 0, 0, $none); [W]::mouse_event(4, 0, 0, 0, $none) }; Start-Sleep 1 }
function Menu { $r = Rect "DocktMenu"; [pscustomobject]@{ up = [W]::IsWindowVisible((Window "DocktMenu")); t = $r.t; b = $r.b; l = $r.l; r = $r.r } }
function Esc { Keys 0x1B; Start-Sleep -Milliseconds 700 }
function Begin($more, $desk) {
  Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ntile_used=1`r`n$more"); [IO.File]::WriteAllText("$env:DOCKT_FOLDER\desk.txt", $desk); Remove-Item "$env:DOCKT_FOLDER\desk-screens.txt", "$env:DOCKT_FOLDER\desk-look.txt" -ErrorAction SilentlyContinue
  Start-Process $Exe; Start-Sleep 9
}
$env:DOCKT_FOLDER = "$PWD\third"; $env:KASHKOOL_STYLE = "$PWD\third-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_HARMLESS = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
"size $([W]::Size(1920, 1080))"; Start-Sleep 2; (New-Object -ComObject Shell.Application).MinimizeAll()
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\todo.txt", ((1..11 | ForEach-Object { "Task number $_" }) -join "`r`n")); [IO.File]::WriteAllText("$env:DOCKT_FOLDER\note.txt", "")
Begin "language=en`r`ntiling=1`r`n" "todo`t60`t160`t1`r`nworld`t60`t560`t1`r`nclock`t1500`t160`t0`r`nweather`t1500`t360`t0`r`nnotes`t1500`t600`t0`r`n"
Mouse 960 540; Picture "third-cards"
# Two windows side by side; the arrows move the one in front.
$a = Start-Process notepad -PassThru; Start-Sleep 3; $b = Start-Process notepad -PassThru; Start-Sleep 5
$at = { param($p) $p.Refresh(); $r = New-Object W+R; [void][W]::GetWindowRect($p.MainWindowHandle, [ref]$r); $r }
$one = & $at $a; $two = & $at $b; Picture "third-tiled"; "tiled $($one.l),$($one.t) and $($two.l),$($two.t)"
$way = if ($two.l -gt $one.l) { 0x25 } else { 0x27 }; Keys 0x5B, $way; Start-Sleep 3; $now = & $at $b; $other = & $at $a
Check ([math]::Abs($now.l - $one.l) -lt 6 -and [math]::Abs($other.l - $two.l) -lt 6) "Win and an arrow change the places of two tiled windows: $($now.l),$($other.l)"; Picture "third-arrow"
$a, $b | Stop-Process -Force; Start-Sleep 2
# The keys of Windows' taskbar.
Keys 0x5B, 0x58; Start-Sleep 2; $m = Menu; $d = Rect "DocktDock"; Check ($m.up) "Win+X opens the menu"; Check ($m.b -le $d.b - 40 -and $m.t -gt 40) "it stands over the dock: $($m.l),$($m.t),$($m.r),$($m.b)"; Picture "third-win-x"; Esc
$names = @(State "DocktDock" 0x8047 "dock.txt" | Where-Object { $_ -match "^item .* Task" }); $names; $before = @(Get-Process msedge -ErrorAction SilentlyContinue).Count
Keys 0x5B, 0x31; Start-Sleep 7; Check (@(Get-Process msedge -ErrorAction SilentlyContinue).Count -gt $before) "Win+1 starts the first app"; Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
Keys 0x5B, 0x54; Start-Sleep 2; $one = State "DocktFind" 0x8022 "find.txt" | Where-Object { $_ -like "keyed *" }; Keys 0x5B, 0x54; Start-Sleep 1; $two = State "DocktFind" 0x8022 "find.txt" | Where-Object { $_ -like "keyed *" }; Check ($one -like "keyed 1*Grid(0)*" -and $two -like "keyed 1*" -and $two -ne $one) "Win+T goes through the pinned apps: $one, $two"; Picture "third-win-t"; Esc; Esc
Keys 0xA2, 0x1B; Start-Sleep 2; Check ([W]::IsWindowVisible((Window "DocktFind"))) "Ctrl+Esc opens the search"; Picture "third-ctrl-esc"; Esc; Esc
# Shut down in the menu of the Start button asks first.
Keys 0x5B, 0x58; Start-Sleep 2; $r = Rect "DocktMenu"; Press (($r.l + $r.r) / 2) ($r.b - 24) $false; Start-Sleep 2; $asks = State "DocktFind" 0x8022 "find.txt" | Where-Object { $_ -like "ask *" }; Check ($asks -like "ask 3*") "Shut down asks first: $asks"; Picture "third-asks"; Esc; Esc; Start-Sleep 1
# The menus of what stands beside the apps.
foreach ($what in "Sign", "Downloads", "Bin") { $p = Item $what; if ($p) { Press $p[0] $p[1] $true; Check (Menu).up "right press on $what"; Picture "third-menu-$what"; Esc } else { "FAILED  no $what"; $fails++ } }
# Two alarms in one minute, and a timer that ends while the notch is open.
$soon = (Get-Date).AddMinutes(1); if ($soon.Second -gt 45) { Start-Sleep 20; $soon = (Get-Date).AddMinutes(1) }; $minute = $soon.Hour * 60 + $soon.Minute
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\alarms.txt", "1`t$minute`t0`tFirst one`t`r`n1`t$minute`t0`tSecond one`t`r`n")
Begin "language=en`r`n" "notes`t60`t160`t1`r`n"; Mouse 60 700; Start-Sleep ([math]::Max(1, ($soon.Date.AddMinutes($minute) - (Get-Date)).TotalSeconds + 4)); Picture "third-alarms"
Start-Sleep 14; Mouse 960 8; Start-Sleep 3; Picture "third-alarms-notch"
# Many windows of one program: every one has its picture, or the last card says how many more there are.
$many = @(foreach ($n in 1..14) { $f = "$env:TEMP\A long name that all of them share, number $n.txt"; [IO.File]::WriteAllText($f, "$n"); Start-Process notepad $f -PassThru; Start-Sleep -Milliseconds 700 }); Start-Sleep 3; Mouse 60 700; Start-Sleep 1
$p = State "DocktDock" 0x8047 "dock.txt" | Where-Object { $_ -match "^item .*otepad" } | Select-Object -First 1; $p
if ($p) { $p = $p -split " "; Mouse $p[1] $p[2]; Start-Sleep 3; $r = Rect "DocktPeek"; Picture "third-many"; Check ([W]::IsWindowVisible((Window "DocktPeek")) -and $r.b - $r.t -gt 300 -and $r.t -ge 40) "pictures of 14 windows in rows: $($r.l),$($r.t),$($r.r),$($r.b)"
  # The cross of the first one: that window goes, the other pictures stay.
  Mouse ($r.l + 120) ($r.t + 80); Start-Sleep 1; Mouse ($r.l + 212) ($r.t + 27); Start-Sleep -Milliseconds 500; [W]::mouse_event(2, 0, 0, 0, $none); [W]::mouse_event(4, 0, 0, 0, $none); Start-Sleep 2; Picture "third-many-less"
  $left = @($many | Where-Object { -not $_.HasExited }).Count; Check ($left -eq 13 -and [W]::IsWindowVisible((Window "DocktPeek"))) "one closed by its cross, the others stay: $left" } else { "FAILED  no Notepad on the dock"; $fails++ }
$many | Stop-Process -Force -ErrorAction SilentlyContinue; Mouse 60 700; Start-Sleep 3
# A second window opens while the mouse rests on the sign: it gets its picture too.
$many = @(Start-Process notepad "$env:TEMP\A long name that all of them share, number 2.txt" -PassThru); Start-Sleep 3
$p = State "DocktDock" 0x8047 "dock.txt" | Where-Object { $_ -match "^item .*otepad" } | Select-Object -First 1
if ($p) { $p = $p -split " "; Mouse $p[1] $p[2]; Start-Sleep 3; $one = Rect "DocktPeek"; $many += Start-Process notepad "$env:TEMP\A long name that all of them share, number 3.txt" -PassThru; Start-Sleep 3; $two = Rect "DocktPeek"; Picture "third-second-window"
  Check ([W]::IsWindowVisible((Window "DocktPeek")) -and $two.r - $two.l -gt ($one.r - $one.l) + 100) "a window that opens joins the pictures: $($one.r - $one.l) wide, then $($two.r - $two.l)" } else { "FAILED  no Notepad on the dock"; $fails++ }
# The number of a program goes through its windows, and with Shift one more of it opens.
Mouse 60 700; Start-Sleep 2; $tasks = @(State "DocktDock" 0x8047 "dock.txt" | Where-Object { $_ -match "^item .* Task" }); $place = 0; for ($n = 0; $n -lt $tasks.Count; $n++) { if ($tasks[$n] -match "otepad") { $place = $n + 1 } }
if ($place -ge 1 -and $place -le 9) {
  $seen = @(foreach ($n in 1..3) { Keys 0x5B, (0x30 + $place); Start-Sleep 2; [W]::GetForegroundWindow() }); Check ($seen[0] -ne $seen[1] -and $seen[0] -eq $seen[2] -and $seen[0] -ne $none) "Win+$place goes through its two windows: $($seen -join ', ')"
  $before = @(Get-Process notepad -ErrorAction SilentlyContinue).Count; Keys 0x5B, 0x10, (0x30 + $place); Start-Sleep 4; $now = @(Get-Process notepad -ErrorAction SilentlyContinue).Count; Check ($now -eq $before + 1) "Win+Shift+$place opens one more: $before, then $now"; Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
} else { "the place of Notepad: $place of $($tasks.Count)" }
$many | Stop-Process -Force -ErrorAction SilentlyContinue; Mouse 60 700; Start-Sleep 3
# The search in the settings: words as people type them.
Start-Process $Exe "--settings"; Start-Sleep 5
foreach ($typed in "autohide", "color", "alt tab", "gap", "prayer", "zoom") {
  [Windows.Forms.SendKeys]::SendWait($typed); Start-Sleep 1; $n = @(State "DocktEdit" 0x803D "edit.txt" | Where-Object { $_ -match "^zone .*Found\(" }).Count; Check ($n -gt 0) "the settings find '$typed': $n"; if ($typed -eq "gap") { Picture "third-settings-found" }
  foreach ($k in 1..($typed.Length)) { [Windows.Forms.SendKeys]::SendWait("{BACKSPACE}") }; Start-Sleep -Milliseconds 500
}
# The search of the PC: plain things have an answer, in both languages, and an exact name comes first.
$find = Window "DocktFind"; [void][W]::PostMessageW($find, 0x801E, $none, $none); Start-Sleep 5
# Before anything is typed the arrows and Tab go through what is there, each to the thing beside it.
function Keyed { "$(@(State "DocktFind" 0x8022 "find.txt" | Where-Object { $_ -match "^keyed " })[0])" }
$went = foreach ($k in 0x28, 0x27, 0x28, 0x26, 0x25, 0x26, 0x26, 0x26) { [void][W]::PostMessageW($find, 0x100, [IntPtr]$k, $none); Start-Sleep -Milliseconds 500; (Keyed) -replace "^keyed " }
"the keys went: $($went -join ', ')"; Check ($went[0] -match "^1 Some\(Grid\(0\)\)" -and $went[1] -match "Grid\(1\)" -and $went[3] -match "Grid\(1\)" -and $went[4] -match "Grid\(0\)" -and $went[7] -match "^0 None") "the arrows go through the pinned apps and back to the line"
foreach ($k in 0x28, 0x27) { [void][W]::PostMessageW($find, 0x100, [IntPtr]$k, $none) }; Start-Sleep 1; Picture "third-find-keys"; foreach ($k in 1..3) { [void][W]::PostMessageW($find, 0x100, [IntPtr]0x26, $none); Start-Sleep -Milliseconds 300 }
# Enter held a little long asks, but does not say yes to what it asked.
foreach ($c in "shut down".ToCharArray()) { [void][W]::PostMessageW($find, 0x102, [IntPtr][int]$c, $none) }; Start-Sleep 2
[void][W]::PostMessageW($find, 0x100, [IntPtr]13, $none); foreach ($n in 1..5) { [void][W]::PostMessageW($find, 0x100, [IntPtr]13, [IntPtr]0x40000000) }; Start-Sleep 2
$asks = @(State "DocktFind" 0x8022 "find.txt" | Where-Object { $_ -match "^(ask|visible|typed|found) " }); $asks = @($asks | Where-Object { $_ -match "^(ask|visible|typed) " }) + @($asks | Where-Object { $_ -match "^found " })[0] -join "; "; Check ([W]::IsWindowVisible($find)) "Enter held on Shut down shuts nothing down: $asks"; Picture "third-find-held"
if ("$asks" -match "ask ") { Esc }; if (-not [W]::IsWindowVisible($find)) { [void][W]::PostMessageW($find, 0x801E, $none, $none); Start-Sleep 3 }; foreach ($c in 1..9) { [void][W]::PostMessageW($find, 0x100, [IntPtr]8, $none) }; Start-Sleep 1
foreach ($ask in @("recycle bin", "Recycle Bin"), @("dark mode", "Dark mode"), @("https://example.com", "https://example.com"), @("C:\Windows", "C:\Windows"), @("sleep", "Sleep"), @("0627 0644 0645 0641 0643 0631 0629", "Notepad"), @("0627 0639 062F 0627 062F 0627 062A", "Settings"), @("show desktop", "Show desktop"), @("cmd", "Command Prompt"), @("regedit", "Registry Editor"), @("charmap", "Character Map"), @("msconfig", "System Configuration"), @("taskmgr", "Task Manager"), @("services.msc", "services.msc"), @("winver", "winver.exe"), @("devmgmt", "devmgmt.msc"), @("ncpa.cpl", "ncpa.cpl")) {
  $typed = if ($ask[0] -match "^06") { -join ($ask[0] -split " " | ForEach-Object { [char][Convert]::ToInt32($_, 16) }) } else { $ask[0] }
  foreach ($c in $typed.ToCharArray()) { [void][W]::PostMessageW($find, 0x102, [IntPtr][int]$c, $none) }; Start-Sleep 2
  $got = @(State "DocktFind" 0x8022 "find.txt" | Where-Object { $_ -match "^found " })[0]; Check ("$got" -match "^found $([regex]::Escape($ask[1]))`t") "'$($ask[0])' finds first: $got"
  if ($ask[0] -in "recycle bin", "sleep", "https://example.com") { Picture "third-find-$($ask[1] -replace '[^A-Za-z]', '')" }
  foreach ($c in 1..($typed.Length)) { [void][W]::PostMessageW($find, 0x100, [IntPtr]8, $none) }; Start-Sleep -Milliseconds 600
}
foreach ($c in "notepad".ToCharArray()) { [void][W]::PostMessageW($find, 0x102, [IntPtr][int]$c, $none) }; Start-Sleep 2; $r = Rect "DocktFind"; Press (($r.l + $r.r) / 2 - 200) ($r.t + 140) $true; Start-Sleep 1; Picture "third-find-menu"
Check ([W]::IsWindowVisible((Window "DocktMenu")) -and [W]::IsWindowVisible($find)) "a right press on a result brings its menu, and the search stays"
[Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1; Check ([W]::IsWindowVisible($find) -and -not [W]::IsWindowVisible((Window "DocktMenu"))) "Escape closes that menu alone"; [Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1; Check (-not [W]::IsWindowVisible($find)) "and the next one the search"
# The page of the day in the notch: the whole month without scrolling.
Mouse 60 700; Start-Sleep 2; Mouse 960 8; Start-Sleep 2; Press 960 60 $false; Start-Sleep 1; Picture "third-month"; Esc; Mouse 60 700; Start-Sleep 2
# With nothing new, the card of the notifications leads to what there is to do: written, done and tidied there. Then the other pages, to their foot.
function Zone($hit) { $l = @(State "DocktNotch" 0x8069 "notch.txt") -match "^zone .* $([regex]::Escape($hit))$" | Select-Object -First 1; if ($l) { $p = $l -split " "; , @([int](([int]$p[1] + [int]$p[3]) / 2), [int](([int]$p[2] + [int]$p[4]) / 2)) } }
Remove-Item "$env:DOCKT_FOLDER\alarms.txt" -ErrorAction SilentlyContinue; Begin "language=en`r`n" "notes`t60`t160`t1`r`n"; [IO.File]::WriteAllText("$env:DOCKT_FOLDER\todo.txt", "Call the printer`r`nSend the DUNE menu`r`n"); Mouse 960 8; Start-Sleep 3; Picture "third-board"; $z = Zone "Note"
if ($z) {
  Press $z[0] $z[1] $false; Start-Sleep 1; Picture "third-tasks"
  if ("$(Get-Content "$env:DOCKT_FOLDER\notch.txt" -Raw)" -and [W]::IsWindowVisible((Window "DocktSheet"))) { [Windows.Forms.SendKeys]::SendWait("Buy cups{ENTER}"); Start-Sleep 1; Picture "third-tasks-more"; Check ((Get-Content "$env:DOCKT_FOLDER\todo.txt" -Raw) -match "Buy cups") "a task is written in the notch: $((Get-Content "$env:DOCKT_FOLDER\todo.txt" -Raw) -replace "`r?`n", ' / ')" } else { "FAILED  the tasks did not open"; $fails++ }
  foreach ($n in 2, 4, 5) { [void][W]::PostMessageW((Window "DocktSheet"), 0x8063, [IntPtr]$n, $none); Start-Sleep 2; Picture "third-page-$n" }
} else { "FAILED  no card of the notifications on the board"; $fails++ }
Esc; Esc; Mouse 60 700; Start-Sleep 2
# The person's own wallpaper comes back: with its file gone, a plain colour, and pictures that change by themselves.
Add-Type -ReferencedAssemblies System.Runtime.InteropServices @"
using System; using System.Runtime.InteropServices;
public static class P { [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d); public static bool Set(string f) { return SystemParametersInfoW(20, 0, f, 3); } }
"@
function Paper($which) { Remove-Item "$env:DOCKT_FOLDER\papers.txt" -ErrorAction SilentlyContinue; Start-Process $Exe "--paper", $which -Wait; Start-Sleep 3; @(Get-Content "$env:DOCKT_FOLDER\papers.txt" -ErrorAction SilentlyContinue) }
function Colour { (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2; $b = New-Object Drawing.Bitmap 1, 1; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(1700, 850, 0, 0, $b.Size); $g.Dispose(); $b.GetPixel(0, 0) }
$was = (Get-ItemProperty "HKCU:\Control Panel\Desktop").WallPaper; $mine = "$env:TEMP\my own.png"; $b = New-Object Drawing.Bitmap 1920, 1080; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::FromArgb(200, 30, 60)); $g.Dispose(); $b.Save($mine)
foreach ($kind in "kept", "gone") {
  [void][P]::Set($mine); Start-Sleep 3; if ($kind -eq "gone") { Remove-Item $mine }
  $put = Paper 0; $put; $seen = Colour; Check ("$($put[0])" -like "Wallpaper applied*" -and [math]::Abs($seen.G - 30) -gt 20) "ours is on the desktop: $seen"
  $back = Paper "back"; $back; $seen = Colour; Check ("$($back[0])" -eq "back true" -and [math]::Abs($seen.R - 200) -lt 6 -and [math]::Abs($seen.G - 30) -lt 6) "the own wallpaper is back, its file $kind`: $seen"
}
[void][P]::Set(""); Start-Sleep 2; $plain = Colour; $put = Paper 0; $put; $back = Paper "back"; $back; $seen = Colour; Check ("$($back[0])" -eq "back true" -and $seen -eq $plain) "a plain colour is back: $plain, $seen"
[void][P]::Set($was); Start-Sleep 2
# Words on small cards, Arabic, and high contrast.
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\alarms.txt", ""); Begin "language=ar`r`n" "clock`t1500`t160`t1`r`nnotes`t1500`t500`t1`r`nworld`t60`t160`t0`r`ntodo`t60`t400`t0`r`ncalendar`t400`t160`t0`r`n"
$r = Rect "DocktDesk"; Press 1600 560 $false; Picture "third-arabic"; [Windows.Forms.SendKeys]::SendWait("{ESC}")
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class H { [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct C { public uint n, f; public IntPtr s; } [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool SystemParametersInfoW(uint a, uint b, ref C c, uint d);
  public static bool Set(bool on) { var c = new C(); c.n = (uint)Marshal.SizeOf(typeof(C)); SystemParametersInfoW(0x42, c.n, ref c, 0); c.f = on ? c.f | 1u : c.f & ~1u; return SystemParametersInfoW(0x43, c.n, ref c, 2); } }
"@
"contrast $([H]::Set($true))"; Start-Sleep 9; Picture "third-contrast"; "contrast $([H]::Set($false))"; Start-Sleep 8; Picture "third-contrast-off"
# Another language while everything is open, as another of our programs tells it, and back again.
foreach ($way in "en", "ar", "en") {
  $stamp = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() + 5; [IO.File]::WriteAllText("$env:KASHKOOL_STYLE\language.txt", "language=$way`r`nstamp=$stamp`r`nby=Kept`r`n"); Start-Sleep 6; Mouse 960 8; Start-Sleep 2; Picture "third-turned-$way"; Mouse 60 700; Start-Sleep 2
  Check ((Get-Content "$env:DOCKT_FOLDER\settings.txt" -Raw) -match "language=$way") "the language $way came over while it ran"
}
# The power goes away while the settings are written: the file is there and empty.
Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2; Start-Process $Exe; Start-Sleep 6; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
[IO.File]::WriteAllBytes("$env:DOCKT_FOLDER\settings.txt", (New-Object byte[] 900)); Start-Process $Exe; Start-Sleep 7
Check ((Get-Content "$env:DOCKT_FOLDER\settings.txt" -Raw) -match "tile_used=1") "settings lost with the power come back from the last start"
Check (-not (Get-ChildItem $env:DOCKT_FOLDER -Filter *.tmp)) "nothing half written lies about"
if (Test-Path "$env:DOCKT_FOLDER\crash.txt") { "FAILED  it stopped: $(Get-Content "$env:DOCKT_FOLDER\crash.txt")"; $fails++ }
Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force
Get-Content "$env:DOCKT_FOLDER\stuck.txt" -TotalCount 260 -ErrorAction SilentlyContinue | ForEach-Object { "STUCK $_" }
"$fails failed"; if ($fails) { exit 1 }
