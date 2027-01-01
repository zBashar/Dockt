# Files carried by hand: out of the panel of a folder on the dock into another program and onto the desktop, one and
# several; into it from another program, also when it is closed; onto a folder in it; and from one place in it to another.
param([string]$Exe = ".\Dockt.exe", [string]$Kept)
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
$env:DOCKT_FOLDER = "$PWD\own-drag"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
function Ask($class, $message, $file) {
  $file = "$env:DOCKT_FOLDER\$file"; Remove-Item $file -ErrorAction SilentlyContinue
  [L]::PostMessageW([L]::FindWindowW($class, [NullString]::Value), $message, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
  foreach ($n in 1..20) { if (Test-Path $file) { break }; Start-Sleep -Milliseconds 100 }
  Start-Sleep -Milliseconds 100; Get-Content $file -ErrorAction SilentlyContinue
}
function Panel { Ask "DocktStack" 0x8070 "stack.txt" }
function Names { @(Panel | Where-Object { $_ -match "^thing " } | ForEach-Object { ($_ -split " ", 4)[3] }) }
function Spot($name) { $t = (Panel | Where-Object { $_ -match "^thing \S+ \S+ $([regex]::Escape($name))$" } | Select-Object -First 1) -split " "; $r = [L]::Where([L]::FindWindowW("DocktStack", [NullString]::Value)); @(($r[0] + [int]$t[1]), ($r[1] + [int]$t[2])) }
function Is($line) { (Panel) -contains $line }
$down = (New-Object -ComObject Shell.Application).NameSpace("shell:Downloads").Self.Path; $desk = [Environment]::GetFolderPath("Desktop"); $box = "$env:USERPROFILE\from"
Get-ChildItem $down | Remove-Item -Recurse -Force; New-Item -ItemType Directory -Force $box, "$down\Sub" | Out-Null
$i = 0; foreach ($n in "eight", "seven", "six", "five", "four", "three", "two", "one") { Set-Content "$down\$n.txt" $n; (Get-Item "$down\$n.txt").LastWriteTime = (Get-Date).AddMinutes(-60 + 5 * $i); $i++ }
(Get-Item "$down\Sub").LastWriteTime = (Get-Date).AddMinutes(-90)
"in1", "in2", "in3", "in4", "in5" | ForEach-Object { Set-Content "$box\$_.txt" $_; (Get-Item "$box\$_.txt").LastWriteTime = (Get-Date).AddDays(-30) }
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Liquid Glass`r`ndark=1`r`ndock=1`r`n")
# A small program on the dock that writes down what it is opened with.
Set-Content "$PWD\Taker.cs" 'class T { static void Main(string[] a) { System.IO.File.WriteAllLines(System.IO.Path.Combine(System.AppDomain.CurrentDomain.BaseDirectory, "taken.txt"), a); } }'; & "$env:SystemRoot\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe "/out:$PWD\Taker.exe" "$PWD\Taker.cs" 
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\pins.txt", "$("$PWD\Taker.exe".ToLower())`tTaker`t$PWD\Taker.exe`r`n")
if ($Kept) {
  # The real Kept from its public page: it does the copying and moving, and has to say so.
  $p = Start-Process $Kept "/quiet" -PassThru; $p.WaitForExit(120000) | Out-Null; Start-Sleep 6; $k = "$env:ProgramFiles\Kept\Kept.exe"; if (-not (Test-Path $k)) { $k = (Get-ChildItem "$env:ProgramFiles", "$env:LOCALAPPDATA\Programs" -Recurse -Filter Kept.exe -ErrorAction SilentlyContinue | Select-Object -First 1).FullName }
  "Kept: $k $((Get-Item $k).VersionInfo.FileVersion)"; if ([L]::FindWindowW("KeptHome", [NullString]::Value) -eq [IntPtr]::Zero) { Start-Process $k; Start-Sleep 20 }; Get-Process Kept -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { $_.CloseMainWindow() | Out-Null }; Start-Sleep 3
  "its window: $([L]::FindWindowW("KeptHome", [NullString]::Value))"
}
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1; Start-Process $Exe; Start-Sleep 9
# Another program: files let go on it are written down, and pressed it hands out what stands in "give.txt".
$form = @'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $d = "FOLDER"
$f = New-Object Windows.Forms.Form; $f.Text = "Other program"; $f.StartPosition = "Manual"; $f.Bounds = New-Object Drawing.Rectangle 30, 80, 300, 260; $f.BackColor = [Drawing.Color]::SteelBlue; $f.AllowDrop = $true
$f.Add_DragEnter({ $_.Effect = "Copy" }); $f.Add_DragOver({ $_.Effect = "Copy" })
$f.Add_DragDrop({ [IO.File]::WriteAllLines("$d\got.txt", [string[]]$_.Data.GetData("FileDrop")) })
$f.Add_MouseDown({ $o = New-Object Windows.Forms.DataObject; $o.SetData("FileDrop", [string[]](Get-Content "$d\give.txt")); $e = $f.DoDragDrop($o, "Copy, Move, Link"); Set-Content "$d\done.txt" "$e" })
[void]$f.ShowDialog()
'@ -creplace "FOLDER", $PWD
Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-STA", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($form)))
foreach ($n in 1..60) { if ([L]::FindWindowW([NullString]::Value, "Other program") -ne [IntPtr]::Zero) { break }; Start-Sleep 1 }; Start-Sleep 4
$ox = 180; $oy = 220
function Got { foreach ($n in 1..15) { if (Test-Path "$PWD\got.txt") { break }; Start-Sleep -Milliseconds 100 }; $g = @(Get-Content "$PWD\got.txt" -ErrorAction SilentlyContinue | ForEach-Object { Split-Path $_ -Leaf }); Remove-Item "$PWD\got.txt" -ErrorAction SilentlyContinue; $g }
# Asked every time: the dock moves aside when a program comes or goes.
function Sign { $script:folder = (Ask "DocktDock" 0x8047 "dock.txt" | Where-Object { $_ -match "^item \d+ \d+ Downloads" }) -split " " }; Sign; "on the dock: $folder"
function Open-It { if (-not (Is "visible 1")) { Sign; To $folder[1] $folder[2]; Start-Sleep -Milliseconds 300; Down; Up; Start-Sleep 2 } }
Open-It; $first = Names; "things: $($first -join ', ')"; Check ($first[0] -eq "one.txt" -and $first.Count -eq 9) "the panel opens, newest first"; Picture "drag-open"

# ---- out: one with a single quick pull, then two chosen with Ctrl, then onto the desktop
$s = Spot "two.txt"; To $s[0] $s[1]; Start-Sleep -Milliseconds 250; Down; Start-Sleep -Milliseconds 40; To $ox $oy; Start-Sleep -Milliseconds 300; To ($ox + 5) $oy; Start-Sleep -Milliseconds 400; Picture "drag-out"; Up
$g = Got; Check ("$g" -eq "two.txt") "a quick pull carries a file into another program: $g"; Start-Sleep 1
# The first with a plain press, which leaves what the pull had chosen, the second with Ctrl.
Open-It; foreach ($n in "three.txt", "five.txt") { if ($n -eq "five.txt") { Key 0x11 }; $s = Spot $n; To $s[0] $s[1]; Start-Sleep -Milliseconds 150; Down; Up; Start-Sleep -Milliseconds 200 }; Key 0x11 $true
Check (Is "chosen 2") "Ctrl chooses two files"; $s = Spot "five.txt"; To $s[0] $s[1]; Down; Go $s[0] $s[1] $ox $oy; Start-Sleep -Milliseconds 400; Picture "drag-two"; Up
$g = Got; Check (("$($g | Sort-Object)") -eq "five.txt three.txt") "both are carried together: $g"; Start-Sleep 1
Open-It; $s = Spot "eight.txt"; To $s[0] $s[1]; Down; Go $s[0] $s[1] 420 120; Start-Sleep -Milliseconds 500; Up; Start-Sleep 2
Check ((Test-Path "$desk\eight.txt") -and -not (Test-Path "$down\eight.txt")) "let go on the desktop a file moves there"

# ---- about in the panel: the others make room while it is carried, and it takes the place
Open-It; $before = Names; $s = Spot $before[0]; $t = Spot $before[2]; To $s[0] $s[1]; Down; Go $s[0] $s[1] $t[0] $t[1] 18; Start-Sleep -Milliseconds 700; $mid = Panel; Picture "drag-inside"
Check (($mid -contains "gap 2") -and ($mid -contains "carried 1")) "while it is carried its new place is free: $(($mid | Where-Object { $_ -match '^(gap|carried|into)' }) -join ', ')"; Up; Start-Sleep -Milliseconds 60; Picture "drag-lands"; Start-Sleep 1
$want = @($before[1], $before[2], $before[0]) + $before[3..($before.Count - 1)]; $now = Names; Check (("$now" -eq "$want") -and (Is "visible 1")) "it lies where it was let go: $($now -join ', ')"
[L]::PostMessageW([L]::FindWindowW("DocktStack", [NullString]::Value), 0x100, [IntPtr]0x1B, [IntPtr]::Zero) | Out-Null; Start-Sleep 1; Open-It; $now = Names; Check ("$now" -eq "$want") "opened again the order is still there"
Set-Content "$down\fresh.txt" "new"; Start-Sleep 2; $now = Names; Check ($now[0] -eq "fresh.txt") "a new file comes in at the front by itself: $($now -join ', ')"

# ---- onto a folder in the panel
$s = Spot "fresh.txt"; $t = Spot "Sub"; To $s[0] $s[1]; Down; Go $s[0] $s[1] $t[0] $t[1] 18; Start-Sleep -Milliseconds 500; Check (Is "into Sub") "the folder under it lights up"; Picture "drag-folder"; Up; Start-Sleep 2
Check (Test-Path "$down\Sub\fresh.txt") "let go on a folder in the panel it goes into that folder"

# ---- in: from another program onto the open panel, at a place of its own; with Ctrl it is copied
function Give($files) { [IO.File]::WriteAllLines("$PWD\give.txt", [string[]]($files | ForEach-Object { "$box\$_" })); Remove-Item "$PWD\done.txt" -ErrorAction SilentlyContinue }
Open-It; $t = Spot (Names)[1]; Give "in1.txt", "in2.txt"; To $ox $oy; Start-Sleep -Milliseconds 200; Down; Start-Sleep -Milliseconds 500; Check (Is "visible 1") "the panel stays while something is taken in another window"
Go $ox $oy $t[0] $t[1] 20; Start-Sleep -Milliseconds 600; $mid = Panel; Picture "drag-in"; Check ($mid -contains "gap 1") "the others make room for files from outside"; Up; Start-Sleep 3; $now = Names; Picture "drag-in-done"; Panel | Where-Object { $_ -match "^(visible|by kept)" }
Check ((Test-Path "$down\in1.txt") -and (Test-Path "$down\in2.txt") -and -not (Test-Path "$box\in1.txt")) "files from another program move into the folder"
Check (("$($now[1..2] | Sort-Object)" -eq "in1.txt in2.txt") -and (Is "visible 1")) "and take the place they were let go at: $($now -join ', ')"
Open-It; $t = Spot (Names)[0]; Give "in3.txt"; To $ox $oy; Start-Sleep -Milliseconds 200; Down; Start-Sleep -Milliseconds 300; Go $ox $oy $t[0] $t[1]; Key 0x11; To ($t[0] + 3) $t[1]; Start-Sleep -Milliseconds 500; Up; Start-Sleep -Milliseconds 300; Key 0x11 $true; Start-Sleep 2
Check ((Test-Path "$down\in3.txt") -and (Test-Path "$box\in3.txt")) "with Ctrl it is copied"
# ---- in while it is closed: resting on the folder's sign opens it; and straight onto the sign
[L]::PostMessageW([L]::FindWindowW("DocktStack", [NullString]::Value), 0x100, [IntPtr]0x1B, [IntPtr]::Zero) | Out-Null; Start-Sleep 1; To $ox $oy; Down; Up; Start-Sleep 1
Sign; Give "in4.txt"; To $ox $oy; Start-Sleep -Milliseconds 200; Down; Start-Sleep -Milliseconds 300; Go $ox $oy $folder[1] $folder[2] 20; foreach ($n in 1..15) { To ([int]$folder[1] + $n % 2) $folder[2]; Start-Sleep -Milliseconds 100 }
Check (Is "visible 1") "resting on the folder's sign opens it"; $t = Spot (Names)[2]; Go $folder[1] $folder[2] $t[0] $t[1]; Start-Sleep -Milliseconds 500; Picture "drag-sprung"; Up; Start-Sleep 2; Check (Test-Path "$down\in4.txt") "and it can be let go in it"
Give "in5.txt"; To $ox $oy; Down; Up; Start-Sleep 1; Sign; Give "in5.txt"; To $ox $oy; Down; Start-Sleep -Milliseconds 300; Go $ox $oy $folder[1] $folder[2] 20; Start-Sleep -Milliseconds 200; Up; Start-Sleep 2; Check (Test-Path "$down\in5.txt") "let go on the sign itself it goes into the folder"
# ---- onto a program it is opened with it, at the edge of its sign it is pinned, and on the notch it goes on the shelf
function App { (Ask "DocktDock" 0x8047 "dock.txt" | Where-Object { $_ -match "^item \d+ \d+ Task.* Taker" }) -split " " }
To $ox $oy; Start-Sleep 1; Set-Content "$box\a menu.txt" "menu"; Set-Content "$box\pinned.txt" "pin"; Set-Content "$box\shelved.txt" "shelf"; $app = App; "the program: $app"
Give "a menu.txt"; To $ox $oy; Start-Sleep -Milliseconds 200; Down; Start-Sleep -Milliseconds 300; Go $ox $oy $app[1] $app[2] 20; Start-Sleep -Milliseconds 600; $app = App; To ([int]$app[1] + 1) $app[2]; Start-Sleep -Milliseconds 300; Picture "drag-onto-app"; Up; Start-Sleep 3
$got = Get-Content "$PWD\taken.txt" -ErrorAction SilentlyContinue; Check ("$got" -eq "$box\a menu.txt") "a file let go on a program is opened with it: $got"
Check (-not ((Get-Content "$env:DOCKT_FOLDER\pins.txt") -match "a menu")) "and it is not pinned beside it"
$m = [int]($screen.Width / 2); Give "shelved.txt"; To $ox $oy; Start-Sleep -Milliseconds 200; Down; Start-Sleep -Milliseconds 300; Go $ox $oy $m 12 20; Start-Sleep -Milliseconds 300; To ($m + 1) 12; Start-Sleep -Milliseconds 300; Picture "drag-onto-notch"; Up; Start-Sleep 2; Picture "drag-shelf"
Check ((Get-Content "$env:DOCKT_FOLDER\shelf.txt" -ErrorAction SilentlyContinue) -match "shelved") "a file let go on the notch lies on the shelf"
$at = [L]::Where([L]::FindWindowW("DocktPanel", [NullString]::Value)); "the shelf: $at"; Check ([Math]::Abs(($at[0] + $at[2]) / 2 - $m) -lt 30 -and $at[3] -gt $at[1]) "and the shelf opens under the notch"
To 400 400; Start-Sleep -Milliseconds 300; Down; Up; Start-Sleep 1
# ---- let go on nothing, the panel that opened for it goes again; Escape leaves all as it was
Open-It; $before = Names; $s = Spot $before[0]; $t = Spot $before[3]; To $s[0] $s[1]; Down; Go $s[0] $s[1] $t[0] $t[1]; Start-Sleep -Milliseconds 500; Key 0x1B; Key 0x1B $true; Start-Sleep -Milliseconds 300; Up; Start-Sleep 1
Open-It; $now = Names; Check ("$now" -eq "$before") "Escape leaves the order as it was"
# ---- newest first again
$r = [L]::Where([L]::FindWindowW("DocktStack", [NullString]::Value)); Check (Is "ordered 1") "the folder has its own order"; Picture "drag-ordered"
$scale = ($r[2] - $r[0]) / 444; To ($r[2] - 166 * $scale) ($r[1] + 22 * $scale); Start-Sleep -Milliseconds 300; Down; Up; Start-Sleep 2; $now = Names; Check ((Is "ordered 0") -and ([array]::IndexOf($now, "one.txt") -lt [array]::IndexOf($now, "seven.txt"))) "one press brings back newest first: $($now -join ', ')"; Picture "drag-newest"
$by = [int](((Panel) -match "^by kept " | Select-Object -First 1) -replace "\D"); "Kept did $by of them"; if ($Kept) { Check ($by -ge 5) "Kept did the copying and moving" } else { Check ($by -eq 0) "Windows did it by itself" }
Remove-Item "$desk\eight.txt" -ErrorAction SilentlyContinue
"$fails failed"; if ($fails) { exit 1 }
