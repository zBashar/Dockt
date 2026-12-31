# What stands on the pages and in the search, in English and in Arabic: whole names, the usual folders found by both
# their names, a long text that shows its end and its caret, one caret at a time, and an icon's own short menu.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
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
function Search($typed) { Keys "^a"; Keys $typed; Start-Sleep 2 }
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
foreach ($language in "en", "ar") {
  $env:DOCKT_FOLDER = "$PWD\tour-$language"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndock=1`r`ndark=1`r`nlanguage=$language`r`n"); Mouse 200 500; Start-Process $Exe; Start-Sleep 9
  Start-Process $Exe "--search"; Start-Sleep 3
  # The Arabic names, by their letters: this file is read in more than one way.
  $arabic = @{ Documents = "0627 0644 0645 0633 062A 0646 062F 0627 062A"; Downloads = "0627 0644 062A 0646 0632 064A 0644 0627 062A"; Pictures = "0627 0644 0635 0648 0631" }
  foreach ($name in "Documents", "Downloads", "Pictures", "Music", "Videos", "Desktop") {
    Search $name.ToLower(); $path = switch ($name) { "Downloads" { "$HOME\Downloads" } "Documents" { [Environment]::GetFolderPath("MyDocuments") } default { [Environment]::GetFolderPath("My$name") } }; if ($name -eq "Desktop") { $path = [Environment]::GetFolderPath("DesktopDirectory") }
    Check ((Found).Contains($path + '"')) "${language}: $name is found"
    if ($arabic[$name]) { Search (-join ($arabic[$name] -split " " | ForEach-Object { [char][Convert]::ToInt32($_, 16) })); Check ((Found).Contains($path + '"')) "${language}: $name is found by its Arabic name" }
  }
  Picture "tour-$language-folder" "DocktFind"
  Search "dune"; Picture "tour-$language-short" "DocktFind"
  Search "dune poster final version for the opening of the new shop in the harbour with the blue lights and the long table, last"; Picture "tour-$language-long" "DocktFind"
  Keys "{HOME}"; Start-Sleep 1; Picture "tour-$language-home" "DocktFind"
  Keys "+{END}"; Start-Sleep 1; Picture "tour-$language-chosen" "DocktFind"
  Keys "{ESC}"; Start-Sleep 1; Keys "{ESC}"; Start-Sleep 1
  foreach ($page in @(9, "cursors"), @(5, "notch-widgets"), @(6, "windows"), @(13, "desk"), @(3, "dock"), @(14, "behaviour")) {
    [L]::PostMessageW((Window "DocktEdit"), 0x803C, [IntPtr]$page[0], [IntPtr]::Zero) | Out-Null; Start-Sleep 2
    if ($page[1] -in "cursors", "behaviour", "dock") { $at = [L]::Where((Window "DocktEdit")); Mouse ([int](($at[0] + $at[2]) / 2)) ([int](($at[1] + $at[3]) / 2)); foreach ($k in 1..30) { [L]::mouse_event(0x0800, 0, 0, -120, [IntPtr]::Zero); Start-Sleep -Milliseconds 60 }; Start-Sleep 1 }
    Picture "tour-$language-$($page[1])" "DocktEdit"
  }
  Mouse 200 500; Keys "{ESC}"; Start-Sleep 1
  # The menu of an app, and the dock's own one step further.
  [L]::PostMessageW((Window "DocktDock"), 0x8047, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 1
  $item = (Get-Content "$env:DOCKT_FOLDER\dock.txt" -ErrorAction SilentlyContinue | Where-Object { $_ -match "^item (-?\d+) (-?\d+) Task" } | Select-Object -First 1) -split " "
  if ($item.Count -gt 3) {
    Mouse ([int]$item[1]) ([int]$item[2]); Start-Sleep 1; [L]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 1
    Check ([L]::IsWindowVisible((Window "DocktMenu"))) "${language}: the app's menu is there"; Picture "tour-$language-app-menu" "DocktMenu"; $menu = [L]::Where((Window "DocktMenu")); $tall = $menu[3] - $menu[1]
    Keys "{UP}"; Start-Sleep -Milliseconds 300; Keys "{ENTER}"; Start-Sleep 2
    $next = [L]::Where((Window "DocktMenu")); Check ([L]::IsWindowVisible((Window "DocktMenu")) -and $next[3] - $next[1] -gt $tall) "${language}: its last line opens the dock's own menu"; Picture "tour-$language-dock-menu" "DocktMenu"; Keys "{ESC}"; Start-Sleep 1
  } else { Check $false "${language}: there is an app in the dock" }
  [L]::PostMessageW((Window "Dockt"), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
}
"$fails failed"; exit $(if ($fails) { 1 } else { 0 })
