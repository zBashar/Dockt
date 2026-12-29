# The Recycle Bin's panel: choosing, putting back, taking that back, deleting after a question, and carrying things out.
param([string]$Exe = ".\Dockt.exe")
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
Add-Type -AssemblyName Microsoft.VisualBasic
$box = "$env:USERPROFILE\from"; $desk = [Environment]::GetFolderPath("Desktop"); New-Item -ItemType Directory -Force $box | Out-Null; Clear-RecycleBin -Force -ErrorAction SilentlyContinue
$files = "numo_zoom_names.jsx", "numo_v5.jsx", "numo_v4.jsx", "hf_20261229_150533467fa.png", "Day 3 Short 3 Hide the well.mp4", "KSA_New_Items_Info (1).xlsx", "add_macro_circles.jsx", "065dd1bc-5a31-4d3a-9f00-aae458.tmp", "averylongwordwithoutanybreaksatall.txt", "two.txt", "one.txt"
foreach ($n in $files) { Set-Content "$box\$n" "this is $n"; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile("$box\$n", 'OnlyErrorDialogs', 'SendToRecycleBin'); Start-Sleep -Milliseconds 60 }
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Liquid Glass`r`ndark=1`r`ndock=1`r`n")
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1; Start-Process $Exe; Start-Sleep 9
$bin = (Ask "DocktDock" 0x8047 "dock.txt" | Where-Object { $_ -match "^item \d+ \d+ Bin" }) -split " "
function Open-It { if (-not (Is "visible 1")) { To $bin[1] $bin[2]; Start-Sleep -Milliseconds 300; Down; Up; Start-Sleep 2 } }
function Press($name) { $s = Spot $name; To $s[0] $s[1]; Start-Sleep -Milliseconds 120; Down; Start-Sleep -Milliseconds 40; Up; Start-Sleep -Milliseconds 250 }
function Button($name) { $t = (Panel | Where-Object { $_ -match "^button \S+ \S+ $name$" } | Select-Object -First 1) -split " "; if ($t.Count -lt 4) { return $false }; $r = [L]::Where([L]::FindWindowW("DocktStack", [NullString]::Value)); To ($r[0] + [int]$t[1]) ($r[1] + [int]$t[2]); Start-Sleep -Milliseconds 200; Down; Up; Start-Sleep -Milliseconds 300; $true }
function Foot { (Panel | Where-Object { $_ -match "^foot" }) }
function Back { @($files | Where-Object { Test-Path "$box\$_" }) }
Open-It; Picture "bin-open"; Check ((Names).Count -eq 11 -and (Foot) -eq "foot 11 items") "the bin shows what is in it: $(Foot)"; Check (-not ((Panel) -match "^button .* restore$")) "nothing chosen, no button to restore"
# ---- a press, two presses and Enter never restore
Press "numo_v5.jsx"; Check ((Is "chosen 1") -and (Foot) -eq "foot 1 selected") "a press chooses one"; Picture "bin-one"
$s = Spot "numo_v5.jsx"; Down; Up; Down; Up; Start-Sleep 1; Key 0x0D; Key 0x0D $true; Start-Sleep 1; Check (-not (Back) -and (Is "visible 1")) "neither two presses nor Enter restore anything"
# ---- choosing: Ctrl, Shift, arrows, all, a box, empty ground
Key 0x11; Press "two.txt"; Key 0x11 $true; Check (Is "chosen 2") "Ctrl adds one"
$all = Names; Press $all[0]; Key 0x10; Press $all[5]; Key 0x10 $true; Check (Is "chosen 6") "Shift chooses all between"
Press $all[0]; Key 0x27; Key 0x27 $true; Key 0x28; Key 0x28 $true; $w = Panel; Check (Is "chosen 1") "the arrows move the choice"
Key 0x11; Key 0x41; Key 0x41 $true; Key 0x11 $true; Check (Is "chosen 11") "Ctrl and A choose all"; Picture "bin-all"
$r = [L]::Where([L]::FindWindowW("DocktStack", [NullString]::Value)); $s = Spot $all[0]; $t = Spot $all[5]; To ($r[0] + 6) ($r[1] + 42); Down; Go ($r[0] + 6) ($r[1] + 42) $t[0] $t[1]; Start-Sleep -Milliseconds 300; Picture "bin-box"; Up; Start-Sleep -Milliseconds 300; Check (Is "chosen 4") "a box chooses what it touches"
To ($r[2] - 60) ($r[3] - 70); Down; Up; Start-Sleep -Milliseconds 400; Check (Is "chosen 0") "a press on empty ground clears the choice"
# ---- restore two, and take it back
Press "one.txt"; Key 0x11; Press "two.txt"; Key 0x11 $true; $ok = Button "restore"; Picture "bin-leaving"; Start-Sleep 1
Check ($ok -and ("$(Back)" -eq "two.txt one.txt") -and (Get-Content "$box\one.txt") -eq "this is one.txt" -and (Foot) -eq "foot 2 restored") "the button puts both back: $(Back), $(Foot)"; Picture "bin-restored"
$ok = Button "undo"; Start-Sleep 2; Check ($ok -and -not (Back) -and (Names).Count -eq 11) "Undo takes them back into the bin: $((Names).Count)"
# ---- one that is there again is never written over
Set-Content "$box\numo_v4.jsx" "newer"; Press "numo_v4.jsx"; Button "restore" | Out-Null; Start-Sleep 1; Check ((Get-Content "$box\numo_v4.jsx") -eq "newer" -and (Names) -contains "numo_v4.jsx") "a file that is there already is left alone: $(Foot)"; Picture "bin-there"
# ---- deleting asks first
Press "add_macro_circles.jsx"; Button "delete" | Out-Null; Check ((Is "sure 1") -and (Names) -contains "add_macro_circles.jsx") "deleting asks first"; Picture "bin-sure"; Press "numo_v5.jsx"; Check (Is "sure 0") "another choice takes the question away"
Press "add_macro_circles.jsx"; Button "delete" | Out-Null; Button "delete" | Out-Null; Start-Sleep 1
$left = @((New-Object -ComObject Shell.Application).NameSpace(10).Items() | ForEach-Object { $_.Name }); Check (((Names) -notcontains "add_macro_circles.jsx") -and $left.Count -eq 10) "the second press deletes that one and nothing else: $($left.Count) left"
# ---- the menu of the right button
$s = Spot "numo_v5.jsx"; To $s[0] $s[1]; [L]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 1; Picture "bin-menu"; Key 0x1B; Key 0x1B $true; Start-Sleep 1
# ---- carried onto the desktop
Open-It; $s = Spot "numo_v5.jsx"; To $s[0] $s[1]; Down; Go $s[0] $s[1] 420 120; Start-Sleep -Milliseconds 600; Picture "bin-carried"; Up; Start-Sleep 3
Check (Test-Path "$desk\numo_v5.jsx") "carried onto the desktop it lies there under its own name: $((Get-ChildItem $desk).Name -join ', ')"; Open-It; Check ((Names) -notcontains "numo_v5.jsx") "and is gone from the bin"
Key 0x1B; Key 0x1B $true; [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3
# ---- in Arabic, light
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=0`r`ndock=1`r`nlanguage=ar`r`n"); Start-Process $Exe; Start-Sleep 9
$bin = (Ask "DocktDock" 0x8047 "dock.txt" | Where-Object { $_ -match "^item \d+ \d+ Bin" }) -split " "; Open-It; Press "one.txt"; Key 0x11; Press "two.txt"; Key 0x11 $true; Picture "bin-arabic"
"$fails failed"; if ($fails) { exit 1 }
