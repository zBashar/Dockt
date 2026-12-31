# Window tiling with real windows and a real mouse: on by the tile of the quick panel, a new window, a window pulled over
# another, a gap pulled, the other layouts, one put away and brought back, and off again: everything is where it was.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr LoadKeyboardLayoutW(string k, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int s);
  public static int[] Seen(IntPtr h) { R r; if (DwmGetWindowAttribute(h, 9, out r, 16) != 0) GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
  [DllImport("user32.dll")] static extern bool SystemParametersInfoW(uint a, uint b, IntPtr c, uint d);
  // Windows shown while they are pulled, as on everybody's PC; a server draws only an outline.
  public static void Whole() { SystemParametersInfoW(37, 1, IntPtr.Zero, 2); }
  // Follows one window for a while: when it first moved, when it last did, in how many steps, the longest pause between two of them.
  public static string Follow(IntPtr h, int time) {
    var w = System.Diagnostics.Stopwatch.StartNew(); R old; GetWindowRect(h, out old); double first = 0, last = 0, pause = 0; int steps = 0;
    while (w.ElapsedMilliseconds < time) { R r; GetWindowRect(h, out r); if (r.l != old.l || r.t != old.t || r.r != old.r || r.b != old.b) { double at = w.Elapsed.TotalMilliseconds; if (steps == 0) first = at; else if (at - last > pause) pause = at - last; last = at; steps++; old = r; } System.Threading.Thread.Sleep(1); }
    return string.Format("from {0:0} to {1:0} ms, {2} steps, longest pause {3:0} ms", first, last, steps, pause);
  }
  // DEVMODEW as plain bytes: its size stands at 68, what is set at 72, width and height at 172 and 176.
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string d, int n, byte[] m);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] m, uint f);
  static byte[] Mode() { var m = new byte[220]; m[68] = 220; return m; }
  public static int[][] Sizes() {
    var all = new System.Collections.Generic.List<int[]>();
    for (int n = 0; ; n++) { var m = Mode(); if (!EnumDisplaySettingsW(null, n, m)) break; int w = BitConverter.ToInt32(m, 172), h = BitConverter.ToInt32(m, 176); if (!all.Exists(s => s[0] == w && s[1] == h)) all.Add(new int[] { w, h }); }
    return all.ToArray();
  }
  // How many of the points of a picture (every fourth in both directions) have this colour, nearly.
  public static int Count(byte[] b, int stride, int w, int h, int red, int green, int blue) {
    int n = 0; for (int y = 0; y < h; y += 4) for (int x = 0; x < w; x += 4) { int i = y * stride + x * 4; if (Math.Abs(b[i] - blue) < 40 && Math.Abs(b[i + 1] - green) < 40 && Math.Abs(b[i + 2] - red) < 40) n++; } return n;
  }
  public static int Size(int w, int h) { var m = Mode(); BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsW(m, 0); }
}
"@
function Key($k, $up = $false) { [L]::keybd_event($k, 0, $(if ($up) { 2 } else { 0 }), [UIntPtr]::Zero); Start-Sleep -Milliseconds 120 }
function Tap($k) { Key $k; Key $k $true }
function Win($k) { Key 0x5B; Tap $k; Key 0x5B $true }
function Bar { [L]::FindWindowW("Dockt", [NullString]::Value) }
# The largest screen size this machine lets itself be set to, up to 2560x1440.
$sizes = @([L]::Sizes() | Sort-Object { $_[0] * $_[1] } -Descending)
"sizes: $(($sizes | ForEach-Object { "$($_[0])x$($_[1])" }) -join ' ')"
foreach ($size in $sizes) { if ($size[0] -le 2560 -and [L]::Size($size[0], $size[1]) -eq 0) { break } }
Start-Sleep 3
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
"screen $($screen.Width)x$($screen.Height)"
function Grab {
  $b = New-Object Drawing.Bitmap $screen.Width, $screen.Height
  $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose(); $b
}
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Say($name, $b) {
  $q = New-Object Drawing.Imaging.EncoderParameters 1
  $q.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 82L
  $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $q)
  "LOOK $name " + [Convert]::ToBase64String($m.ToArray())
}

$fails = 0
function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
$env:DOCKT_FOLDER = "$PWD\own-tiles"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"
New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
function Ask($class, $message, $file) {
  $file = "$env:DOCKT_FOLDER\$file"; Remove-Item $file -ErrorAction SilentlyContinue
  [L]::PostMessageW([L]::FindWindowW($class, [NullString]::Value), $message, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
  foreach ($n in 1..20) { if (Test-Path $file) { break }; Start-Sleep -Milliseconds 200 }
  Start-Sleep -Milliseconds 150; Get-Content $file -ErrorAction SilentlyContinue
}
function State { Ask "Dockt" 0x8006 "state.txt" }
function DockState { Ask "DocktDock" 0x8047 "dock.txt" }
function Start-Dockt { Start-Process $Exe; foreach ($n in 1..30) { Start-Sleep -Milliseconds 400; if ((Bar) -ne [IntPtr]::Zero) { break } }; Start-Sleep 3 }
function Stop-Dockt {
  [L]::PostMessageW((Bar), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
  foreach ($n in 1..20) { Start-Sleep -Milliseconds 300; if (-not (Get-Process Dockt -ErrorAction SilentlyContinue)) { break } }
  Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 500
}
function Pull($x, $y, $to, $at = $null) {
  [L]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 150
  foreach ($n in 1..20) { [L]::SetCursorPos([int]($x + ($to - $x) * $n / 20), $y) | Out-Null; Start-Sleep -Milliseconds 30 }
  Start-Sleep -Milliseconds 400; if ($at) { $script:held = Grab }
  [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 700
}

Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
[L]::Whole(); (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
# Ordinary windows with a title, each its own program.
$form = 'Add-Type -AssemblyName System.Windows.Forms, System.Drawing; Add-Type -Name D -Namespace D -MemberDefinition ''[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();''; [D.D]::SetProcessDPIAware() | Out-Null; [Windows.Forms.Application]::EnableVisualStyles(); $f = New-Object Windows.Forms.Form; $f.Text = "Window NAME"; $f.StartPosition = "Manual"; $f.Bounds = New-Object Drawing.Rectangle X, Y, 760, 520; $f.BackColor = [Drawing.Color]::COLOR; $f.TopMost = $false; [void]$f.ShowDialog()'
function Window($name, $x, $y, $colour) {
  $code = $form -creplace "NAME", $name -creplace "\bX\b", $x -creplace "\bY\b", $y -creplace "COLOR", $colour
  Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code)))
}
function Find($name) { [L]::FindWindowW([NullString]::Value, "Window $name") }
function Wait-Window($name) { foreach ($n in 1..80) { if ((Find $name) -ne [IntPtr]::Zero) { return }; Start-Sleep -Milliseconds 250 } }
function Rects { $all = [ordered]@{}; foreach ($n in $names) { $all[$n] = [L]::Seen((Find $n)) }; $all }
function Text($r) { ($r.Keys | ForEach-Object { "$_ $($r[$_] -join ',')" }) -join "; " }
function Clear-Apart($r) {
  $bad = 0; $k = @($r.Keys)
  for ($i = 0; $i -lt $k.Count; $i++) { for ($j = $i + 1; $j -lt $k.Count; $j++) { $a = $r[$k[$i]]; $b = $r[$k[$j]]; if ($a[0] -lt $b[2] -and $b[0] -lt $a[2] -and $a[1] -lt $b[3] -and $b[1] -lt $a[3]) { $bad++ } } }
  $bad -eq 0
}
function Tiles { @(State | Where-Object { $_ -match "^(tiling|tile) " }) }
function Picture($name) { $b = Grab; $s = New-Object Drawing.Bitmap $b, ([int]($screen.Width / 2)), ([int]($screen.Height / 2)); Say $name $s; $b.Dispose(); $s.Dispose() }
function Set-Tiling($on, $layout) {
  $f = "$env:DOCKT_FOLDER\settings.txt"; $s = @(Get-Content $f | Where-Object { $_ -notmatch "^(tiling|layout)=" }) + "tiling=$on", "layout=$layout"
  [IO.File]::WriteAllLines($f, $s); [L]::PostMessageW((Bar), 0x800b, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
}
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=0`r`nlook=Liquid Glass`r`ndock=1`r`n")
# The keys tiling has at first: none of them may be another's.
Add-Type 'using System; using System.Runtime.InteropServices; public static class H { [DllImport("user32.dll")] public static extern bool RegisterHotKey(IntPtr h, int i, uint m, uint k); [DllImport("user32.dll")] public static extern bool UnregisterHotKey(IntPtr h, int i); }'
"letters with Windows and Alt that Windows leaves free: $(-join (65..90 | Where-Object { $f = [H]::RegisterHotKey([IntPtr]::Zero, 76, 9, $_); [H]::UnregisterHotKey([IntPtr]::Zero, 76) | Out-Null; $f } | ForEach-Object { [char]$_ }))"
$mine = @(0x25, 0x26, 0x27, 0x28 | ForEach-Object { , @(11, $_); , @(13, $_) }) + @(0x4F, 0x4E, 0x5A, 0x24, 0xBB, 0xBD | ForEach-Object { , @(9, $_) }) + , @(11, 0x44)
$taken = @($mine | Where-Object { $free = $false; foreach ($t in 1..4) { if ([H]::RegisterHotKey([IntPtr]::Zero, 77, $_[0], $_[1])) { $free = $true; break }; "  $($_[0])+$('{0:X}' -f $_[1]) try ${t}: another has it" | Out-Host; Start-Sleep 2 }; [H]::UnregisterHotKey([IntPtr]::Zero, 77) | Out-Null; -not $free } | ForEach-Object { "$($_[0])+$('{0:X}' -f $_[1])" })
Check ($taken.Count -eq 0) "every key of tiling is free: $($mine.Count) keys, taken: $taken"
# One that another program has from the start (this one, all the way): Dockt says which.
"next layout held here: $([H]::RegisterHotKey([IntPtr]::Zero, 78, 9, 0x4E))"
Start-Dockt
$names = "One", "Two", "Three", "Four"
Window "Four" 900 420 "DarkOliveGreen"; Wait-Window "Four"; Window "Three" 700 90 "SaddleBrown"; Wait-Window "Three"; Window "Two" 150 380 "SteelBlue"; Wait-Window "Two"; Window "One" 420 200 "DarkSlateGray"; Wait-Window "One"; Start-Sleep 2
$before = Rects; Check (@($names | Where-Object { (Find $_) -eq [IntPtr]::Zero }).Count -eq 0) "the four windows are there"; "before: $(Text $before)"; Picture "tiles-before"
function Glides { @(State | Where-Object { $_ -match "^glide " }) | ForEach-Object { "  $_" } }
function Close-To($a, $b, $by = 3) { @(0..3 | Where-Object { [Math]::Abs($a[$_] - $b[$_]) -gt $by }).Count -eq 0 }
# ---- on, by the tile in the quick panel
Key 0x5B; Tap 0x41; Key 0x5B $true; Start-Sleep 2; Picture "tiles-panel"
$sheet = [L]::FindWindowW("DocktSheet", [NullString]::Value)
$z = @(Ask "DocktSheet" 0x8052 "sheet.txt" | Where-Object { $_ -match "^zone Tiling " })[0]
Check ($null -ne $z) "the quick panel has its tile: $z"
if ($z) {
  $z = $z -split " "; $p = New-Object L+R; [L]::GetWindowRect($sheet, [ref]$p) | Out-Null
  [L]::SetCursorPos($p.l + [int]$z[2], $p.t + [int]$z[3]) | Out-Null; Start-Sleep -Milliseconds 200; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero)
  "One goes: $([L]::Follow((Find "One"), 1400))"
} else { Tap 0x1B; Set-Tiling 1 0; Start-Sleep 2 }
$r = Rects; Tiles
Check ((Clear-Apart $r) -and (Tiles) -match "^tiling [1-9]") "the windows lie side by side: $(Text $r)"
Picture "tiles-desk"
# ---- a new window takes its place
Window "Five" 300 300 "Indigo"
# Looked at again and again from the moment it shows: it may never be gone from sight again, nor get smaller.
$looks = @(); $clock = [Diagnostics.Stopwatch]::StartNew(); $since = 0
while ($clock.ElapsedMilliseconds -lt 25000 -and ($since -eq 0 -or $clock.ElapsedMilliseconds -lt $since + 2500)) {
  $b = Grab; $lock = $b.LockBits((New-Object Drawing.Rectangle 0, 0, $b.Width, $b.Height), "ReadOnly", "Format32bppArgb"); $bytes = New-Object byte[] ($lock.Stride * $b.Height)
  [Runtime.InteropServices.Marshal]::Copy($lock.Scan0, $bytes, 0, $bytes.Length); $b.UnlockBits($lock); $n = [L]::Count($bytes, $lock.Stride, $b.Width, $b.Height, 75, 0, 130); $b.Dispose()
  if ($since -eq 0 -and $n -gt 300) { $since = $clock.ElapsedMilliseconds }
  if ($since) { $looks += , @(($clock.ElapsedMilliseconds - $since), $n) }
}
"a new window, seen at: " + (($looks | ForEach-Object { "$($_[0]):$($_[1])" }) -join " ")
Check ($looks.Count -gt 20 -and @($looks | Where-Object { $_[1] -lt 300 }).Count -eq 0) "a new window never leaves sight: gone in $(@($looks | Where-Object { $_[1] -lt 300 }).Count) of $($looks.Count) looks"
Wait-Window "Five"; Start-Sleep 1
$names += "Five"; $r = Rects
Check (Clear-Apart $r) "a new window gets a place of its own: $(Text $r)"
Picture "tiles-five"
# ---- pulled over another by its title, the two change places
$a = $r["One"]; $b = $r["Two"]
$x = [int](($a[0] + $a[2]) / 2); $y = $a[1] + 14; $tx = [int](($b[0] + $b[2]) / 2); $ty = [int](($b[1] + $b[3]) / 2)
[L]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 150
foreach ($n in 1..25) { [L]::SetCursorPos([int]($x + ($tx - $x) * $n / 25), [int]($y + ($ty - $y) * $n / 25)) | Out-Null; Start-Sleep -Milliseconds 20 }
# Still in the hand: the other has already gone to the free place.
Start-Sleep -Milliseconds 1100; Picture "tiles-pulled"; $r1 = Rects
Check (Close-To $r1["Two"] $a) "while it is still in the hand, the other is in the free place: Two $($r1['Two'] -join ',')"
# To and fro without letting go: it comes back, and turns round halfway.
foreach ($n in 1..12) { [L]::SetCursorPos([int]($tx + ($x - $tx) * $n / 12), [int]($ty + ($y + 60 - $ty) * $n / 12)) | Out-Null; Start-Sleep -Milliseconds 16 }
Start-Sleep -Milliseconds 1100; $r1 = Rects; Check (Close-To $r1["Two"] $b) "carried back over its own place, the other goes home: Two $($r1['Two'] -join ',')"
foreach ($t in 1..3) {
  foreach ($n in 1..6) { [L]::SetCursorPos([int]($x + ($tx - $x) * $n / 6), [int]($y + 60 + ($ty - $y - 60) * $n / 6)) | Out-Null; Start-Sleep -Milliseconds 16 }; Start-Sleep -Milliseconds 130; Picture "tiles-turn-$t"
  if ($t -lt 3) { foreach ($n in 1..6) { [L]::SetCursorPos([int]($tx + ($x - $tx) * $n / 6), [int]($ty + ($y + 60 - $ty) * $n / 6)) | Out-Null; Start-Sleep -Milliseconds 16 }; Start-Sleep -Milliseconds 110 }
}
[L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1500
$r2 = Rects
Check (([Math]::Abs($r2["One"][0] - $b[0]) -le 3) -and ([Math]::Abs($r2["Two"][0] - $a[0]) -le 3) -and ([Math]::Abs($r2["Two"][1] - $a[1]) -le 3) -and (Clear-Apart $r2)) "pulled over another the two change places: $(Text $r2)"; Glides
# Escape in the middle of it: all as before.
$a = $r2["One"]; $b = $r2["Two"]; $x = [int](($a[0] + $a[2]) / 2); $y = $a[1] + 14; $tx = [int](($b[0] + $b[2]) / 2); $ty = [int](($b[1] + $b[3]) / 2)
[L]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 150
foreach ($n in 1..15) { [L]::SetCursorPos([int]($x + ($tx - $x) * $n / 15), [int]($y + ($ty - $y) * $n / 15)) | Out-Null; Start-Sleep -Milliseconds 20 }
Start-Sleep -Milliseconds 700; Tap 0x1B; Start-Sleep -Milliseconds 300; [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1200; $r3 = Rects
Check ((Close-To $r3["One"] $a) -and (Close-To $r3["Two"] $b)) "Escape puts everything back: $(Text $r3)"
# Windows' own strip at the top edge stays away while a window is pulled there.
[L]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 150
foreach ($n in 1..15) { [L]::SetCursorPos([int]($x + ($screen.Width / 2 - $x) * $n / 15), [int]($y + (90 - $y) * $n / 15)) | Out-Null; Start-Sleep -Milliseconds 30 }
Start-Sleep -Milliseconds 700; Picture "tiles-top"; Tap 0x1B; [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1200; $r2 = Rects
# ---- the gaps by number: 24 between, 40 at the top, 12 right, 30 at the foot, 8 left, measured from the notch and the dock
# as they are seen, which end 7 and 4 before their strips; and a place that stays empty
function Set-Lines($lines) { $names = $lines | ForEach-Object { ($_ -split "=")[0] }; $f = "$env:DOCKT_FOLDER\settings.txt"; $s = @(Get-Content $f | Where-Object { ($_ -split "=")[0] -notin $names }) + $lines; [IO.File]::WriteAllLines($f, $s); [L]::PostMessageW((Bar), 0x800b, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }
$w = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea; Set-Lines "tile_pads=0:24,40,12,30,8"; Start-Sleep 2; $g = Rects
$l = ($g.Values | ForEach-Object { $_[0] } | Measure-Object -Minimum).Minimum - $w.Left; $t = ($g.Values | ForEach-Object { $_[1] } | Measure-Object -Minimum).Minimum - $w.Top; $e = $w.Right - ($g.Values | ForEach-Object { $_[2] } | Measure-Object -Maximum).Maximum; $o = $w.Bottom - ($g.Values | ForEach-Object { $_[3] } | Measure-Object -Maximum).Maximum
Check (([Math]::Abs($l - 8) -le 2) -and ([Math]::Abs($t - 33) -le 2) -and ([Math]::Abs($e - 12) -le 2) -and ([Math]::Abs($o - 26) -le 2) -and (Clear-Apart $g)) "each edge has its own gap: left $l top $t right $e foot $o"; Picture "tiles-pads"
[L]::PostMessageW([L]::FindWindowW("DocktEdit", [NullString]::Value), 0x803C, [IntPtr]10, [IntPtr]::Zero) | Out-Null; Start-Sleep 2; Picture "tiles-page"; [L]::PostMessageW([L]::FindWindowW("DocktEdit", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 1
Set-Lines "tile_pads=0:10,10,10,10,10", "tile_fill=0"; Start-Sleep 2; $g = Rects; [L]::ShowWindow((Find "Three"), 6) | Out-Null; Start-Sleep 2; $k = Rects
Check (@("One", "Two", "Four", "Five" | Where-Object { -not (Close-To $k[$_] $g[$_]) }).Count -eq 0) "a place can stay empty: $(Text $k)"
[L]::ShowWindow((Find "Three"), 9) | Out-Null; Start-Sleep 2; $k = Rects; Check (Close-To $k["Three"] $g["Three"]) "and its window comes back to it"; Set-Lines "tile_fill=1"; Start-Sleep 2; $r2 = Rects
# ---- the gap pulled: both sides go with it
$left = $r2["Two"]; $next = $names | Where-Object { [Math]::Abs($r2[$_][0] - $left[2] - 10) -le 3 } | Select-Object -First 1; $x = $left[2] + 3; $y = [int](($left[1] + $left[3]) / 2)
[L]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 400; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 150
foreach ($n in 1..25) { [L]::SetCursorPos($x - 8 * $n, $y) | Out-Null; Start-Sleep -Milliseconds 20 }
Start-Sleep -Milliseconds 700; $live = Rects; Picture "tiles-gap"
[L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 1; $r3 = Rects
Check (($left[2] - $live["Two"][2]) -gt 150 -and $next -and ($r2[$next][0] - $live[$next][0]) -gt 150) "while the gap is pulled both sides follow: $(Text $live)"
Check ((Clear-Apart $r3) -and ($left[2] - $r3["Two"][2]) -gt 150 -and $next -and ($r2[$next][0] - $r3[$next][0]) -gt 150) "and it stays there: $(Text $r3)"
# ---- the other layouts
Set-Tiling 1 1; "One goes: $([L]::Follow((Find "One"), 1300))"; $r = Rects; Picture "tiles-rails"; Check ((Clear-Apart $r) -and (Tiles) -contains "tiling 2") "centre and rails: $(Text $r)"
Set-Tiling 1 2; Start-Sleep -Milliseconds 350; Picture "tiles-on-the-way"; Start-Sleep 1; $r = Rects; Picture "tiles-rows"; Check ((Clear-Apart $r) -and (Tiles) -contains "tiling 3") "rows: $(Text $r)"
# ---- put away and brought back
[L]::ShowWindow((Find "Three"), 6) | Out-Null; Start-Sleep 2; $names = "One", "Two", "Four", "Five"; $r4 = Rects; Tiles
Check ((Clear-Apart $r4) -and (Text $r4) -ne (Text $r)) "one put away: the others take its room: $(Text $r4)"
[L]::ShowWindow((Find "Three"), 9) | Out-Null; Start-Sleep 2; $names = "One", "Two", "Three", "Four", "Five"; $r5 = Rects
Check (Clear-Apart $r5) "brought back it has a place again: $(Text $r5)"
# ---- the page with the layouts, then off
Key 0x5B; Tap 0x41; Key 0x5B $true; Start-Sleep 2
[L]::PostMessageW($sheet, 0, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
$z = @(Ask "DocktSheet" 0x8052 "sheet.txt" | Where-Object { $_ -match "^zone Page\(6\) " })[0]
if ($z) {
  $z = $z -split " "; $p = New-Object L+R; [L]::GetWindowRect($sheet, [ref]$p) | Out-Null
  [L]::SetCursorPos($p.l + [int]$z[2], $p.t + [int]$z[3]) | Out-Null; Start-Sleep -Milliseconds 200; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 1
  Picture "tiles-page"
}
Check ($null -ne $z) "the arrow opens the page of the layouts"
Tap 0x1B; Start-Sleep -Milliseconds 500; Tap 0x1B; Start-Sleep -Milliseconds 500
Set-Tiling 0 2; "One goes: $([L]::Follow((Find "One"), 1300))"; $names = "One", "Two", "Three", "Four"; $after = Rects; Picture "tiles-off"
$off = @($names | Where-Object { $n = $_; @(0..3 | Where-Object { [Math]::Abs($before[$n][$_] - $after[$n][$_]) -gt 2 }).Count -gt 0 })
Check ($off.Count -eq 0) "off: every window is back where it was: $(Text $after)"

"glides, the pictures shown on the way:"; Glides
# ---- keys: the keyboard goes to the window beside it, a window changes its place, floats, comes back
function Chord($keys) { foreach ($k in $keys) { [L]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }; Start-Sleep -Milliseconds 60; foreach ($k in $keys[($keys.Count - 1)..0]) { [L]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }; Start-Sleep -Milliseconds 900 }
function Front { $f = [L]::GetForegroundWindow(); @($names | Where-Object { (Find $_) -eq $f })[0] }
$names = "One", "Two", "Three", "Four", "Five"; Set-Tiling 1 0; Start-Sleep 2; $r = Rects
Check ([bool](State | Where-Object { $_ -match "^others 512$" })) "the shortcut another program has is known: $(State | Where-Object { $_ -match '^others' })"
$big = @($names | Sort-Object { ($r[$_][2] - $r[$_][0]) * ($r[$_][3] - $r[$_][1]) } -Descending)[0]
$t = $r[$big]; [L]::SetCursorPos([int](($t[0] + $t[2]) / 2), $t[1] + 14) | Out-Null; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 600
$go, $come = if ($t[0] -lt 60) { 0x27, 0x25 } else { 0x25, 0x27 }
$one = Front; Chord 0x5B, 0x11, 0x12, $go; $two = Front; Check ($one -eq $big -and $two -and $two -ne $one) "Win+Ctrl+Alt+arrow goes from $one to $two"
Chord 0x5B, 0x12, 0x10, $come; $k = Rects; Check ((Clear-Apart $k) -and (Close-To $k[$two] $r[$one])) "Win+Alt+Shift+arrow puts $two in the place of ${one}: $(Text $k)"
Chord 0x11, 0x12, 0x46; Start-Sleep 1; Check (Clear-Apart (Rects)) "Ctrl+Alt+F is left to the programs"
Chord 0x5B, 0x12, 0x4F; Start-Sleep 1; $k = Rects; Picture "tiles-float"; $rest = [ordered]@{}; $names | Where-Object { $_ -ne $two } | ForEach-Object { $rest[$_] = $k[$_] }
Check ((Clear-Apart $rest) -and -not (Clear-Apart $k)) "Win+Alt+O lets $two float over the others: $(Text $k)"
Chord 0x5B, 0x12, 0x4F; Start-Sleep 1; $k = Rects; Check (Clear-Apart $k) "and takes it back: $(Text $k)"
Check (-not ([L]::IsWindowVisible([L]::FindWindowW("DocktFind", [NullString]::Value)))) "and no search came with the keys"
Chord 0x5B, 0x12, 0x5A; Start-Sleep 2; Check ([bool](State | Where-Object { $_ -match "^tiling 0" })) "Win+Alt+Z turns tiling off"; Chord 0x5B, 0x12, 0x5A; Start-Sleep 3; $k = Rects; Check ((Clear-Apart $k) -and (State | Where-Object { $_ -match "^tiling [1-9]" })) "and on again: $(Text $k)"
# ---- every layout, and one of one's own
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\layouts.txt", "1`t|30(1 -70(0 |50(2 3)))`tDUNE`r`n")
foreach ($l in 3, 4, 5, 6, 7, 1001) { Set-Tiling 1 $l; Start-Sleep -Milliseconds 1500; $k = Rects; Check (Clear-Apart $k) "layout ${l}: $(Text $k)"; Picture "tiles-layout-$l" }
Set-Tiling 1 0; Start-Sleep 2
# ---- Windows+D: aside, back, turned round halfway, a strip clicked, a program opened meanwhile
$home1 = Rects
Win 0x44; Start-Sleep -Milliseconds 130; Picture "aside-half"; Start-Sleep -Milliseconds 1300; Picture "aside"; State | Where-Object { $_ -match "^away" }
Check (@($names | Where-Object { [L]::IsIconic((Find $_)) }).Count -gt 0 -or (State | Where-Object { $_ -match "^away 1" })) "Windows+D moves the windows aside"
Win 0x44; Start-Sleep 2; $k = Rects; Picture "aside-back"; Check (@($names | Where-Object { -not (Close-To $k[$_] $home1[$_]) }).Count -eq 0) "Windows+D again: every one is exactly where it was: $(Text $k)"
Win 0x44; Start-Sleep -Milliseconds 180; Win 0x44; Start-Sleep 2; $k = Rects; Check (@($names | Where-Object { -not (Close-To $k[$_] $home1[$_]) }).Count -eq 0) "turned round halfway they are where they were: $(Text $k)"
Win 0x44; Start-Sleep -Milliseconds 1500; [L]::SetCursorPos(3, [int]($screen.Height / 2)) | Out-Null; Start-Sleep -Milliseconds 200; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 2; $k = Rects
Check ((State | Where-Object { $_ -match "^away 0" }) -and @($names | Where-Object { -not (Close-To $k[$_] $home1[$_]) }).Count -eq 0) "a click on a strip brings them back"; Picture "aside-strip"
Win 0x44; Start-Sleep -Milliseconds 1500; Window "Six" 500 260 "Teal"; Wait-Window "Six"; Start-Sleep 3; Picture "aside-new"; $names += "Six"; $k = Rects; State | Where-Object { $_ -match "^(away|tile )" }; "a program opened meanwhile: $(Text $k)"
if (State | Where-Object { $_ -match "^away 1" }) { Win 0x44; Start-Sleep 2 }; $k = Rects; Check (@($names | Where-Object { [L]::IsIconic((Find $_)) }).Count -eq 0 -and (Clear-Apart $k)) "then all of them are open and side by side: $(Text $k)"
# ---- Dockt is ended while the windows are aside: Windows' own Win+D has them
Win 0x44; Start-Sleep -Milliseconds 1500; Get-Process Dockt | Stop-Process -Force; Start-Sleep 2; Start-Dockt; foreach ($n in $names) { [L]::ShowWindow((Find $n), 9) | Out-Null }; Start-Sleep 2; $k = Rects
Check (@($names | Where-Object { $r0 = $k[$_]; [L]::IsIconic((Find $_)) -or $r0[2] -lt 60 -or $r0[0] -gt $screen.Width - 60 }).Count -eq 0) "Dockt killed while they are aside: each can be opened at its place: $(Text $k)"
Set-Tiling 1 0; Start-Sleep 3
# ---- a corner of the screen
$f = "$env:DOCKT_FOLDER\settings.txt"; $s = @(Get-Content $f | Where-Object { $_ -notmatch "^corners=" }) + "corners=1,0,0,0"; [IO.File]::WriteAllLines($f, $s); [L]::PostMessageW((Bar), 0x800b, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 1
function Corner { foreach ($n in 6..0) { [L]::SetCursorPos($n * 40, $n * 30) | Out-Null; [L]::mouse_event(1, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 25 }; Start-Sleep -Milliseconds 1500 }
Corner; Check ([bool](State | Where-Object { $_ -match "^away 1" })) "the corner at the top left shows the desktop"; Start-Sleep 1; Check ([bool](State | Where-Object { $_ -match "^away 1" })) "and acts once while the mouse stays there"
[L]::SetCursorPos(500, 400) | Out-Null; Start-Sleep -Milliseconds 500; Corner; Check ([bool](State | Where-Object { $_ -match "^away 0" })) "reached again it brings them back"; [L]::SetCursorPos(500, 400) | Out-Null; Start-Sleep 1
# ---- the dock: the program in front goes down into its sign, and comes back
[L]::PostMessageW((Bar), 0x8006, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
$items = @(DockState | Where-Object { $_ -match "^item " }); $items
$f1 = Find "One"
[L]::ShowWindow($f1, 6) | Out-Null; Start-Sleep -Milliseconds 110; Picture "down-button"; Start-Sleep 1; Picture "down-after"; Check ([L]::IsIconic($f1)) "put away by its button"
[L]::ShowWindow($f1, 9) | Out-Null; Start-Sleep -Milliseconds 130; Picture "up-button"; Start-Sleep 1; Set-Tiling 0 0; Start-Sleep 2
[L]::ShowWindow($f1, 6) | Out-Null; Start-Sleep -Milliseconds 110; Picture "down-plain"; Start-Sleep 1; [L]::ShowWindow($f1, 9) | Out-Null; Start-Sleep 1; Set-Tiling 1 0; Start-Sleep 2; Glides
# ---- windows that do not do as they are told: smallest size, fixed size, filling the screen, slow to draw
foreach ($n in $names) { Get-Process | Where-Object { $_.MainWindowTitle -eq "Window $n" } | Stop-Process -Force }; Start-Sleep 1
$plain = $form
$form = $plain -creplace [regex]::Escape('$f.TopMost = $false;'), '$f.MinimumSize = New-Object Drawing.Size 900, 500;'; Window "Wide" 100 100 "Maroon"; Wait-Window "Wide"
$form = $plain -creplace [regex]::Escape('$f.TopMost = $false;'), '$f.FormBorderStyle = "FixedSingle"; $f.MaximizeBox = $false;'; Window "Fixed" 300 200 "Olive"; Wait-Window "Fixed"; Start-Sleep 1; $asked = [L]::Seen((Find "Fixed")); $asked = @(($asked[2] - $asked[0]), ($asked[3] - $asked[1]), $asked[0])
$form = $plain -creplace [regex]::Escape('$f.TopMost = $false;'), '$f.WindowState = "Maximized";'; Window "Full" 200 150 "Navy"; Wait-Window "Full"
$form = $plain -creplace [regex]::Escape('$f.TopMost = $false;'), '$f.Add_Resize({ [Threading.Thread]::Sleep(70) }); $f.Add_Paint({ [Threading.Thread]::Sleep(70) });'; Window "Slow" 400 250 "Purple"; Wait-Window "Slow"; $form = $plain
Start-Sleep 3; $names = "Wide", "Fixed", "Full", "Slow"; $k = Rects; Picture "tiles-stubborn"; Tiles
$some = [ordered]@{}; "Wide", "Full", "Slow" | ForEach-Object { $some[$_] = $k[$_] }
Check (Clear-Apart $some) "a window that stays wide, one that filled the screen and a slow one lie side by side: $(Text $k)"
Check ([Math]::Abs($k["Fixed"][2] - $k["Fixed"][0] - $asked[0]) -le 2 -and [Math]::Abs($k["Fixed"][3] - $k["Fixed"][1] - $asked[1]) -le 2 -and $k["Fixed"][0] -eq $asked[2]) "a small one of one size is left where it was, as large as it was: $($k["Fixed"])"
# One that is an ordinary window at first and says a moment later that it is a small one.
$form = $plain -creplace [regex]::Escape('$f.TopMost = $false;'), '$w = New-Object Windows.Forms.Timer; $w.Interval = 1800; $w.Add_Tick({ $w.Stop(); $f.MaximizeBox = $false }); $w.Start(); $f.TopMost = $false;'; Window "Late" 320 220 "Teal"; Wait-Window "Late"; $form = $plain; Start-Sleep 5; $late = [L]::Seen((Find "Late")); Picture "tiles-late"; $room = $late[2] - $late[0]
Check ($room -le 762 -and $late[3] - $late[1] -le 522) "one that turns into a small one is small again: $($late -join ' ')"; Get-Process | Where-Object { $_.MainWindowTitle -eq "Window Late" } | Stop-Process -Force; Start-Sleep 2; $k = Rects
Check ($k["Wide"][2] - $k["Wide"][0] -ge 880) "the wide one keeps its smallest size and the others make room"
foreach ($l in 6, 3, 1, 0) { Set-Tiling 1 $l; Start-Sleep -Milliseconds 200; if ($l -eq 6) { Picture "tiles-stubborn-half" }; Start-Sleep -Milliseconds 1600 }; "with a slow program:"; Glides
# ---- a line pulled beside a slow program, to and fro
$k = Rects; $w = $k["Slow"]; $n2 = @("Wide", "Full" | Where-Object { [Math]::Abs($k[$_][2] - $w[0]) -lt 40 })[0]
if ($n2) {
  $x = $w[0] - 3; $y = [int](($w[1] + $w[3]) / 2); [L]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 100
  foreach ($n in 1..150) { [L]::SetCursorPos([int]($x + 160 * [Math]::Sin($n / 12)), $y) | Out-Null; Start-Sleep -Milliseconds 10; if ($n -eq 60) { Picture "tiles-line-slow" } }
  [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 1; "a line pulled beside a slow program:"; Glides
} else { "no line beside the slow one: $(Text $k)" }
# ---- the pages of the settings
foreach ($page in 10, 11) { [L]::PostMessageW([L]::FindWindowW("DocktEdit", [NullString]::Value), 0x803C, [IntPtr]$page, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 1800; $b = Grab; Say "settings-$page" $b; $b.Dispose() }
Tap 0x1B; Start-Sleep -Milliseconds 600; Tap 0x1B
Stop-Dockt
# ---- the same moves the way it was before: the windows themselves moved step by step
$env:DOCKT_BARE = "1"; Start-Dockt; foreach ($l in 6, 3, 1, 0) { Set-Tiling 1 $l; Start-Sleep -Milliseconds 1800 }; "with a slow program, the old way:"; Glides; Stop-Dockt; $env:DOCKT_BARE = $null
"$fails failed"
exit $(if ($fails) { 1 } else { 0 })
