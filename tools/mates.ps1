# Dockt beside the real Kept: Kept stands on the dock in the place of File Explorer, once, and gives the place back; the
# menu of the dock and the previews keep clear of each other; what our other programs ask for on the command line; the
# search for the file explorer; the language chosen in another program, and the Arabic pages.
param([string]$Exe = ".\Dockt.exe", [string]$Setup)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool RegisterHotKey(IntPtr h, int i, uint m, uint k);
  [DllImport("user32.dll")] public static extern bool UnregisterHotKey(IntPtr h, int i);
  public static int[] Where(IntPtr h) { R r; GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
}
"@
[L]::SetProcessDPIAware() | Out-Null
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; "screen $($screen.Width)x$($screen.Height)"
$fails = 0; function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Picture($name) {
  $b = New-Object Drawing.Bitmap $screen.Width, $screen.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $null)
  "LOOK $name " + [Convert]::ToBase64String($m.ToArray()); $g.Dispose(); $b.Dispose()
}
function To($x, $y) { [L]::SetCursorPos([int]$x, [int]$y) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero) }
function Down { [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero) }
function Up { [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
function Go([double]$x, [double]$y, [double]$tx, [double]$ty, $steps = 14) { foreach ($i in 1..$steps) { To ($x + ($tx - $x) * $i / $steps) ($y + ($ty - $y) * $i / $steps); Start-Sleep -Milliseconds 25 } }
function Key($k, $up = $false) { [L]::keybd_event($k, 0, $(if ($up) { 2 } else { 0 }), [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 }
$env:DOCKT_FOLDER = "$PWD\own-mates"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
function Ask($class, $message, $file) {
  $file = "$env:DOCKT_FOLDER\$file"; Remove-Item $file -ErrorAction SilentlyContinue
  [L]::PostMessageW([L]::FindWindowW($class, [NullString]::Value), $message, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
  foreach ($n in 1..20) { if (Test-Path $file) { break }; Start-Sleep -Milliseconds 100 }
  Start-Sleep -Milliseconds 100; Get-Content $file -ErrorAction SilentlyContinue
}
function Window($c) { [L]::FindWindowW($c, [NullString]::Value) }
function Shown($c) { [L]::IsWindowVisible((Window $c)) }
function Dock { Ask "DocktDock" 0x8047 "dock.txt" }
function Items { @(Dock | Where-Object { $_ -match "^item \d+ \d+ Task" } | ForEach-Object { ($_ -split " ", 6)[5] }) }
function Item($name) { $n = (Dock | Where-Object { $_ -match "^item \d+ \d+ Task.* $name$" } | Select-Object -First 1) -split " "; @([int]$n[1], [int]$n[2]) }
function Right { [L]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero) }
function Escape { Key 0x1B; Key 0x1B $true }
function Page($n) { [L]::PostMessageW((Window "DocktEdit"), 0x803C, [IntPtr]$n, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 1500 }

$p = Start-Process $Setup "/quiet" -PassThru; $p.WaitForExit(120000) | Out-Null; Start-Sleep 5; $k = "$env:ProgramFiles\Kept\Kept.exe"; "Kept: $((Get-Item $k).VersionInfo.FileVersion)"
function Stands { (Get-ItemProperty "HKCU:\Software\Kept" -ErrorAction SilentlyContinue).Program }
Start-Process $k "--default off"; Start-Sleep 6; "Kept stands in: '$(Stands)'"
Get-Process Kept -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { $_.CloseMainWindow() | Out-Null }
$files = "$env:SystemRoot\explorer.exe"; $own = $env:DOCKT_FOLDER
[IO.File]::WriteAllText("$own\settings.txt", "look=Liquid Glass`r`ndark=1`r`ndock=1`r`nlanguage=en`r`n")
$lnk = "$env:USERPROFILE\File Explorer.lnk"; $made = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk); $made.TargetPath = $files; $made.Save()
[IO.File]::WriteAllText("$own\menu.txt", "$lnk`r`nshell:AppsFolder\Microsoft.Windows.Explorer`r`n"); [IO.File]::WriteAllText("$own\brought.txt", "0")
[IO.File]::WriteAllText("$own\pins.txt", "$($files.ToLower())`tFile Explorer`t$files`r`n$($k.ToLower())`tKept`t$k`r`n")
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1; Start-Process $Exe; Start-Sleep 9

# ---- one sign for the file explorer
$i = Items; Check ($i -contains "File Explorer" -and $i -contains "Kept") "Kept doesn't stand in: both pins are there: $($i -join ', ')"
Start-Process $k "--default on"; Start-Sleep 6; "Kept stands in: '$(Stands)'"
Start-Process $k; Start-Sleep 7
$i = Items; Check (@($i | Where-Object { $_ -eq "Kept" }).Count -eq 1 -and $i -notcontains "File Explorer") "Kept stands in, with a window open: one sign: $($i -join ', ')"
Check ((Get-Content "$own\pins.txt") -match "File Explorer") "the pin of File Explorer is still written down"

# ---- the menu and the previews
$at = Item "Kept"; To $at[0] $at[1]; Start-Sleep 2; $peek = Shown "DocktPeek"; Check $peek "the preview of Kept's window is there"; Right; Start-Sleep 2
$menu = [L]::Where((Window "DocktMenu")); $shelf = ((Dock) -match "^shelf ") -split " "
Check (Shown "DocktMenu") "the menu is there"; Check (-not (Shown "DocktPeek")) "the preview has gone for it"; Picture "mates-menu"
Check ($menu[3] -le [int]$shelf[2]) "the menu ends at $($menu[3]), above the dock at $($shelf[2])"
To ($at[0] + 2) $at[1]; Start-Sleep 2; Check (-not (Shown "DocktPeek")) "no preview comes over the open menu"; Escape; Start-Sleep 1
To ($at[0] - 1) $at[1]; Start-Sleep 2; Check (Shown "DocktPeek") "after the menu the preview comes again"; To 300 300; Start-Sleep 1

New-Item -ItemType Directory -Force "$([Environment]::GetFolderPath("MyDocuments"))\Sample" | Out-Null
# ---- asked for by another program
$before = (Get-Process Dockt).Id; Start-Process $Exe "--search"; Start-Sleep 2; Check (Shown "DocktFind") "--search opens the search"
Check ("$((Get-Process Dockt).Id)" -eq "$before") "the Dockt that ran goes on, alone"
$shown = @((Ask "DocktFind" 0x8022 "find.txt") -match "^shown "); Check (@($shown -eq "shown Kept").Count -eq 1 -and $shown -notcontains "shown File Explorer") "Kept once among the pinned apps: $($shown -join ', ')"; Picture "mates-pinned"
foreach ($typed in "file explorer", "files", "explorer") {
  foreach ($c in $typed.ToCharArray()) { [L]::PostMessageW((Window "DocktFind"), 0x102, [IntPtr][int]$c, [IntPtr]::Zero) | Out-Null }; Start-Sleep -Milliseconds 900
  $found = @((Ask "DocktFind" 0x8022 "find.txt") -match "^found "); Check ($found[0] -match "^found Kept`t") "'$typed' finds: $($found[0])"; if ($typed -eq "file explorer") { Picture "mates-search" }
  foreach ($c in $typed.ToCharArray()) { [L]::PostMessageW((Window "DocktFind"), 0x100, [IntPtr]8, [IntPtr]::Zero) | Out-Null }; Start-Sleep -Milliseconds 300
}
foreach ($c in "sample".ToCharArray()) { [L]::PostMessageW((Window "DocktFind"), 0x102, [IntPtr][int]$c, [IntPtr]::Zero) | Out-Null }; Start-Sleep 1; Picture "mates-folder"; Escape; Escape; Start-Sleep 1
Start-Process $Exe "--settings"; Start-Sleep 2; Check (Shown "DocktEdit") "--settings opens the settings"
Page 1; Picture "mates-styles"; Page 4; Picture "mates-music"

# ---- its window closed while the mouse rests on its sign
$at = Item "Kept"; To $at[0] $at[1]; Start-Sleep 2; Check (Shown "DocktPeek") "the preview is there"
Get-Process Kept | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { $_.CloseMainWindow() | Out-Null }; Start-Sleep 2
Check (-not (Shown "DocktPeek")) "the preview goes with the window"; Picture "mates-closed"; To 300 300; Start-Sleep 1

# ---- Kept gives the place back
Start-Process $k "--default off"; Start-Sleep 6; $i = Items; Check ($i -contains "File Explorer") "File Explorer is back: $($i -join ', ')"
Start-Process $Exe "--search"; Start-Sleep 2; foreach ($c in "file explorer".ToCharArray()) { [L]::PostMessageW((Window "DocktFind"), 0x102, [IntPtr][int]$c, [IntPtr]::Zero) | Out-Null }; Start-Sleep 1
$found = @((Ask "DocktFind" 0x8022 "find.txt") -match "^found "); Check ($found[0] -match "^found File Explorer`t") "and the search finds it again: $($found[0])"; Escape; Escape; Start-Process $Exe "--settings"; Start-Sleep 2

# ---- the language another program was given
[IO.File]::WriteAllText("$env:KASHKOOL_STYLE\language.txt", "language=ar`r`nstamp=77`r`nby=Kept`r`n"); Start-Sleep 6
$s = Get-Content "$own\settings.txt"; Check ($s -contains "language=ar" -and $s -contains "language_seen=77") "Dockt takes over the language: $(($s -match '^language') -join ', ')"
Page 1; Picture "mates-ar-styles"; Page 8; Picture "mates-ar-about"; Page 10; Picture "mates-ar-tiling"
# English is chosen here: the others are told.
Page 7; $z = (Ask "DocktEdit" 0x803D "edit.txt") -match " Language\(1\)$" | Select-Object -First 1; $n = $z -split " "; To $n[1] $n[2]; Down; Up; Start-Sleep 1
$t = Get-Content "$env:KASHKOOL_STYLE\language.txt"; Check ($t -contains "language=en" -and $t -contains "by=Dockt") "a language chosen here is told: $($t -join ', ')"

# ---- none runs: it starts, and opens what was asked for
[L]::PostMessageW((Window "Dockt"), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
# Its keys for showing and hiding the dock belong to another program meanwhile, this one.
"these keys are ours: $([L]::RegisterHotKey([IntPtr]::Zero, 5, 3, 0x44))"; Add-Content "$own\ways.txt" "key=1"
Start-Process $Exe "--settings"; Start-Sleep 9; Check (Shown "DocktEdit") "--settings starts Dockt where none runs, with the settings open"
Check ((Dock) -contains "taken 1") "Dockt knows that its keys are taken"; Page 14; $r = [L]::Where((Window "DocktEdit")); To (($r[0] + $r[2]) / 2 + 60) (($r[1] + $r[3]) / 2)
foreach ($n in 1..4) { foreach ($k in 1..4) { [L]::mouse_event(0x800, 0, 0, -120, [IntPtr]::Zero); Start-Sleep -Milliseconds 80 }; Start-Sleep -Milliseconds 700; Picture "mates-keys$n" }
[L]::UnregisterHotKey([IntPtr]::Zero, 5) | Out-Null
Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Process $Exe "--restore"; Start-Sleep 2
"$fails failed"; if ($fails) { exit 1 }
