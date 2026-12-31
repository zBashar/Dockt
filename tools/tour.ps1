# What stands on the pages and in the search, in English and in Arabic: whole names, the usual folders found by both
# their names, a long text that shows its end and its caret, one caret at a time, and an icon's own short menu.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  public static int[] Where(IntPtr h) { R r; GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
}
"@
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $fails = 0
$env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; $env:KASHKOOL_STYLE = "$PWD\tour-style"; New-Item -ItemType Directory -Force $env:KASHKOOL_STYLE | Out-Null
function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
function Window($class) { [L]::FindWindowW($class, [NullString]::Value) }
function Mouse($x, $y) { [L]::SetCursorPos($x, $y) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero) }
function Keys($what) { [Windows.Forms.SendKeys]::SendWait($what) }
function Picture($name, $class, $above = 0) {
  $at = [L]::Where((Window $class)); $x = [Math]::Max(0, $at[0]); $y = [Math]::Max(0, $at[1] - $above); $w = [Math]::Min($screen.Width, $at[2]) - $x; $h = [Math]::Min($screen.Height, $at[3]) - $y
  if ($w -lt 8 -or $h -lt 8) { "nothing to picture for $name"; return }
  $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x, $y, 0, 0, $b.Size); $g.Dispose()
  $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg); $b.Dispose(); "LOOK $name " + [Convert]::ToBase64String($m.ToArray())
}
function Found {
  Remove-Item "$env:DOCKT_FOLDER\find.txt" -ErrorAction SilentlyContinue; [L]::PostMessageW((Window "DocktFind"), 0x8022, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 700
  (Get-Content "$env:DOCKT_FOLDER\find.txt" -Encoding UTF8 -ErrorAction SilentlyContinue | Out-String).Replace("\\", "\")
}
function Parts($class) { @([Windows.Automation.AutomationElement]::FromHandle((Window $class)).FindAll("Children", [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { "$($_.Current.ControlType.ProgrammaticName -replace "ControlType.") $($_.Current.Name)" }) }
function Ring { [L]::PostMessageW((Window "DocktEdit"), 0x803D, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 300; (Get-Content "$env:DOCKT_FOLDER\edit.txt" | Where-Object { $_ -match "^(ring|keyboard|page)" }) -join " " }
function Search($typed) { Keys "^a"; Keys $typed; Start-Sleep 2 }
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
foreach ($language in "en", "ar") {
  $env:DOCKT_FOLDER = "$PWD\tour-$language"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndock=1`r`ndark=1`r`nlanguage=$language`r`n"); [IO.File]::WriteAllText("$env:DOCKT_FOLDER\desk.txt", "calendar`t660`t60`t1`r`nclock`t660`t420`t1`r`n"); Mouse 200 500; Start-Process $Exe; Start-Sleep 9
  Start-Process $Exe "--search"; Start-Sleep 3
  # The very first paste, right after something was copied.
  Set-Clipboard "downloads"; Keys "^v"; Start-Sleep 2; Check ((Found).Contains("$HOME\Downloads" + '"')) "${language}: the first paste arrives"
  # The Arabic names, by their letters: this file is read in more than one way.
  $arabic = @{ Documents = "0627 0644 0645 0633 062A 0646 062F 0627 062A"; Downloads = "0627 0644 062A 0646 0632 064A 0644 0627 062A"; Pictures = "0627 0644 0635 0648 0631" }
  foreach ($name in "Documents", "Downloads", "Pictures", "Music", "Videos", "Desktop") {
    Search $name.ToLower(); $path = switch ($name) { "Downloads" { "$HOME\Downloads" } "Documents" { [Environment]::GetFolderPath("MyDocuments") } "Desktop" { [Environment]::GetFolderPath("DesktopDirectory") } default { [Environment]::GetFolderPath("My$name") } }
    Check ((Found).Contains($path + '"')) "${language}: $name is found"
    if ($arabic[$name]) { Search (-join ($arabic[$name] -split " " | ForEach-Object { [char][Convert]::ToInt32($_, 16) })); Check ((Found).Contains($path + '"')) "${language}: $name is found by its Arabic name" }
  }
  Picture "tour-$language-folder" "DocktFind"
  Search "dune"; Check ((Found) -notmatch "found Downloads") "${language}: only what begins with it is a folder found"; Picture "tour-$language-short" "DocktFind"
  Search "dune poster final version for the opening of the new shop in the harbour with the blue lights and the long table, last"; Picture "tour-$language-long" "DocktFind"
  Keys "{HOME}"; Start-Sleep 1; Picture "tour-$language-home" "DocktFind"
  Keys "+{END}"; Start-Sleep 1; Picture "tour-$language-chosen" "DocktFind"
  Keys "{ESC}"; Start-Sleep 1; Keys "{ESC}"; Start-Sleep 1
  foreach ($page in @(9, "cursors"), @(5, "notch-widgets"), @(6, "windows"), @(13, "desk"), @(3, "dock"), @(14, "behaviour")) {
    [L]::PostMessageW((Window "DocktEdit"), 0x803C, [IntPtr]$page[0], [IntPtr]::Zero) | Out-Null; Start-Sleep 2
    if ($page[1] -in "cursors", "behaviour", "dock") { $at = [L]::Where((Window "DocktEdit")); Mouse ([int](($at[0] + $at[2]) / 2)) ([int](($at[1] + $at[3]) / 2)); foreach ($k in 1..30) { [L]::mouse_event(0x0800, 0, 0, -120, [IntPtr]::Zero); Start-Sleep -Milliseconds 60 }; Start-Sleep 1 }
    Picture "tour-$language-$($page[1])" "DocktEdit"
  }
  # Without the mouse: Tab from thing to thing with a ring, the arrows move a knob, Space presses.
  Mouse 200 500; [L]::PostMessageW((Window "DocktEdit"), 0x803C, [IntPtr]3, [IntPtr]::Zero) | Out-Null; Start-Sleep 2; $before = Get-Content "$env:DOCKT_FOLDER\settings.txt" -Raw; $steps = 0
  Keys "{TAB}"; Start-Sleep -Milliseconds 400; Picture "tour-$language-ring-section" "DocktEdit"
  while ($steps -lt 20 -and (Get-Content "$env:DOCKT_FOLDER\settings.txt" -Raw) -eq $before) { Keys "{TAB}"; Start-Sleep -Milliseconds 200; Keys $(if ($language -eq "ar") { "{LEFT}" } else { "{RIGHT}" }); Start-Sleep -Milliseconds 700; $steps++; "$language ring: $(Ring)" }
  Check ((Get-Content "$env:DOCKT_FOLDER\settings.txt" -Raw) -ne $before) "${language}: Tab and an arrow move a knob, after $steps"; Picture "tour-$language-ring-knob" "DocktEdit"
  [L]::PostMessageW((Window "DocktEdit"), 0x803C, [IntPtr]2, [IntPtr]::Zero) | Out-Null; Start-Sleep 2; Keys "{TAB}"; Keys "{DOWN}"; Keys " "; Start-Sleep 1; Picture "tour-$language-ring-pressed" "DocktEdit"
  # The list of a hot corner, with the keys alone.
  [L]::PostMessageW((Window "DocktEdit"), 0x803C, [IntPtr]11, [IntPtr]::Zero) | Out-Null; Start-Sleep 2; foreach ($n in 1..30) { Keys "{TAB}"; Start-Sleep -Milliseconds 150; if ((Ring) -match "Corner\(") { break } }
  $was = (Get-Content "$env:DOCKT_FOLDER\settings.txt" | Where-Object { $_ -like "corner*" }) -join " "; Keys "{ENTER}"; Start-Sleep -Milliseconds 600; Keys "{DOWN}{DOWN}{DOWN}"; Start-Sleep -Milliseconds 600; "corner list: $(Ring)"; Picture "tour-$language-corner-list" "DocktEdit"
  Keys "{ENTER}"; Start-Sleep 1; $now = (Get-Content "$env:DOCKT_FOLDER\settings.txt" | Where-Object { $_ -like "corner*" }) -join " "; Check ($now -ne $was -and (Ring) -match "Corner\(") "${language}: the list of a corner is used with the keys alone: $(Ring)"
  Mouse 200 500; Keys "{ESC}"; Start-Sleep 1
  # The menu of an app, and the dock's own one step further.
  [L]::PostMessageW((Window "DocktDock"), 0x8047, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 1
  $item = (Get-Content "$env:DOCKT_FOLDER\dock.txt" -ErrorAction SilentlyContinue | Where-Object { $_ -match "^item (-?\d+) (-?\d+) Task" } | Select-Object -First 1) -split " "
  if ($item.Count -gt 3) {
    Mouse ([int]$item[1]) ([int]$item[2]); Start-Sleep 1; [L]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 1
    Check ([L]::IsWindowVisible((Window "DocktMenu"))) "${language}: the app's menu is there"; Picture "tour-$language-app-menu" "DocktMenu" 0; Picture "tour-$language-app-menu-dock" "DocktDock" 200; $menu = [L]::Where((Window "DocktMenu")); $tall = $menu[3] - $menu[1]
    Keys "{UP}"; Start-Sleep -Milliseconds 300; Keys "{ENTER}"; Start-Sleep 2
    $next = [L]::Where((Window "DocktMenu")); Check ([L]::IsWindowVisible((Window "DocktMenu")) -and $next[3] - $next[1] -gt $tall) "${language}: its last line opens the dock's own menu"; Picture "tour-$language-dock-menu" "DocktMenu"; Keys "{ESC}"; Start-Sleep 1
  } else { Check $false "${language}: there is an app in the dock" }
  # The notch opened: its board has names too.
  Parts "DocktNotch" | Out-Null; Start-Sleep 1; Mouse ([int]($screen.Width / 2)) 14; Start-Sleep 3; $names = Parts "DocktNotch"; "$language open notch: $($names -join ' | ')"; Check ($names.Count -ge 8) "${language}: $($names.Count) named parts in the open notch"; $slider = @([Windows.Automation.AutomationElement]::FromHandle((Window "DocktNotch")).FindAll("Children", (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Slider)))) | Select-Object -Last 1
  if ($slider) { $r = $slider.Current.BoundingRectangle; $got = foreach ($part in 0.3, 0.5, 0.7) { Mouse ([int]($r.X + $r.Width * $part)) ([int]($r.Y + $r.Height / 2)); Start-Sleep -Milliseconds 300; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 500; $now = @([Windows.Automation.AutomationElement]::FromHandle((Window "DocktNotch")).FindAll("Children", (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Slider)))) | Select-Object -Last 1; [int]($now.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value -replace "\D") }
    "$language brightness at three places: $($got -join ", ")"; Check ($(if ($language -eq "ar") { $got[0] -gt $got[1] -and $got[1] -gt $got[2] } else { $got[0] -lt $got[1] -and $got[1] -lt $got[2] })) "${language}: the brightness goes where it is pressed" } else { Check $false "${language}: a slider is found" }
  Mouse 200 500; Start-Sleep 2
  # What a screen reader finds: names in every window, and a press that does what the mouse does.
  foreach ($what in @("DocktDock", 2), @("DocktNotch", 1)) { $names = Parts $what[0]; "$language $($what[0]): $(($names | Select-Object -First 14) -join ' | ')"; Check ($names.Count -ge $what[1]) "${language}: $($names.Count) named parts in $($what[0])" }
  Start-Process $Exe "--search"; Start-Sleep 2; Parts "DocktFind" | Out-Null; Search "documents"; $names = Parts "DocktFind"; "$language search: $(($names | Select-Object -First 8) -join ' | ')"; Check ($names.Count -ge 3) "${language}: $($names.Count) named parts in the search"; Keys "{ESC}"; Start-Sleep 1; Keys "{ESC}"; Start-Sleep 1
  [L]::PostMessageW((Window "DocktEdit"), 0x803C, [IntPtr]4, [IntPtr]::Zero) | Out-Null; Start-Sleep 2; $names = Parts "DocktEdit"; "$language settings: $($names -join ' | ')"; Check ($names.Count -ge 20) "${language}: $($names.Count) named parts in the settings"
  $switch = [Windows.Automation.AutomationElement]::FromHandle((Window "DocktEdit")).FindFirst("Children", (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::CheckBox)))
  if ($switch) { $toggle = $switch.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern); $was = $toggle.Current.ToggleState; $toggle.Toggle(); Start-Sleep 1; $is = $switch.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Current.ToggleState; Check ($was -ne $is) "${language}: '$($switch.Current.Name)' goes from $was to $is" } else { Check $false "${language}: a switch is found" }
  # The widgets on the desktop and the wallpapers have names too.
  $cards = @([Windows.Automation.AutomationElement]::RootElement.FindAll("Children", (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ClassNameProperty, "DocktDesk"))))
  $names = @($cards | ForEach-Object { $_.FindAll("Children", [Windows.Automation.Condition]::TrueCondition) } | ForEach-Object { $_.Current.Name }); "$language widgets: $($names -join ' | ')"; Check ($cards.Count -eq 2 -and $names.Count -ge 30) "${language}: $($names.Count) named parts in $($cards.Count) widgets"
  [L]::PostMessageW((Window "Dockt"), 0x800B, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 2; [L]::PostMessageW((Window "DocktWalls"), 0x805A, [IntPtr]2, [IntPtr]::Zero) | Out-Null; Start-Sleep 4
  Parts "DocktWalls" | Out-Null; Start-Sleep 1; $names = Parts "DocktWalls"; "$language wallpapers: $($names -join ' | ')"; Check ($names.Count -ge 15) "${language}: $($names.Count) named parts in the wallpapers"; Picture "tour-$language-walls" "DocktWalls"
  [L]::PostMessageW((Window "Dockt"), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
}
# The styles where something was once hard to read: the notch open over widgets, the chosen line of the search, a switch.
foreach ($style in $(foreach ($look in "Windows", "Mac", "Liquid Glass", "Aero", "Clear", "Linux", "Kashkool", "Frosted") { , @($look, 0); , @($look, 1) })) {
  $name = "$($style[0] -replace " ")-$(if ($style[1]) { "dark" } else { "light" })"; $env:DOCKT_FOLDER = "$PWD\tour-$name"; $env:KASHKOOL_STYLE = "$PWD\tour-$name-style"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=$($style[0])`r`ndock=1`r`ndark=$($style[1])`r`nlanguage=en`r`n"); [IO.File]::WriteAllText("$env:DOCKT_FOLDER\desk.txt", "calendar`t660`t60`t1`r`nclock`t380`t60`t1`r`n")
  Mouse 200 700; Start-Process $Exe; Start-Sleep 7; $whole = $name -in "Aero-light", "Clear-light", "Clear-dark", "Kashkool-light", "Mac-light", "Linux-dark"
  if ($whole) { Mouse ([int]($screen.Width / 2)) 14; Start-Sleep 3; Picture "tour-$name-notch" "DocktNotch"; Mouse 200 700; Start-Sleep 2; Picture "tour-$name-after" "DocktDesk"
  Start-Process $Exe "--search"; Start-Sleep 3; Search "documents"; Picture "tour-$name-search" "DocktFind"; Keys "{ESC}"; Start-Sleep 1; Keys "{ESC}"; Start-Sleep 1 }
  [L]::PostMessageW((Window "DocktDock"), 0x8047, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; [L]::PostMessageW((Window "DocktEdit"), 0x803C, [IntPtr]14, [IntPtr]::Zero) | Out-Null; Start-Sleep 2; $at = [L]::Where((Window "DocktEdit")); Mouse ([int](($at[0] + $at[2]) / 2 + 60)) ([int](($at[1] + $at[3]) / 2)); foreach ($k in 1..8) { [L]::mouse_event(0x0800, 0, 0, -120, [IntPtr]::Zero); Start-Sleep -Milliseconds 60 }; Start-Sleep 1; Picture "tour-$name-switches" "DocktEdit"
  [L]::PostMessageW((Window "Dockt"), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
}
"$fails failed"; exit $(if ($fails) { 1 } else { 0 })
