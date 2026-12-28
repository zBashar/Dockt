# An open panel that goes from pill to pill: it stays, slides and takes the next one's size and content, in every look.
param([string]$Exe = ".\Dockt.exe", [int]$Part = 0, [int]$Parts = 1)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr LoadKeyboardLayoutW(string k, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int s);
  public static int[] Seen(IntPtr h) { R r; if (DwmGetWindowAttribute(h, 9, out r, 16) != 0) GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
  [DllImport("user32.dll")] static extern bool SystemParametersInfoW(uint a, uint b, IntPtr c, uint d);
  // Windows shown while they are pulled, as on everybody's PC; a server draws only an outline.
  public static void Whole() { SystemParametersInfoW(37, 1, IntPtr.Zero, 2); }
  // Two windows that take each other's place: how often neither was there, the largest step of what is there, from where to where.
  public static string Pair(IntPtr a, IntPtr b, int time) {
    var w = System.Diagnostics.Stopwatch.StartNew(); int none = 0, most = 0; int? old = null, first = null;
    while (w.ElapsedMilliseconds < time) { bool x = IsWindowVisible(a), y = IsWindowVisible(b); if (!x && !y) none++; else { R r; GetWindowRect(x ? a : b, out r); if (first == null) first = r.l; if (old != null) most = Math.Max(most, Math.Abs(r.l - old.Value)); old = r.l; } System.Threading.Thread.Sleep(1); }
    return string.Format("{0} {1} {2} {3}", none, most, first, old);
  }
  // Follows a window that slides: every place it had, whether it was ever away, the largest step and the longest pause.
  public static string Slide(IntPtr h, int time) {
    var w = System.Diagnostics.Stopwatch.StartNew(); R old; GetWindowRect(h, out old); int start = old.l, away = 0, most = 0, back = 0, steps = 0, way = 0; double last = 0, end = 0;
    while (w.ElapsedMilliseconds < time) { R r; GetWindowRect(h, out r); if (!IsWindowVisible(h)) away++; if (r.l != old.l) { int d = r.l - old.l; double at = w.Elapsed.TotalMilliseconds; if (way == 0) way = Math.Sign(d); if (Math.Sign(d) != way) back++; if (Math.Abs(d) > most) most = Math.Abs(d); steps++; last = at; end = at; old = r; } System.Threading.Thread.Sleep(1); }
    return string.Format("{0} {1} {2} {3} {4} {5:0} {6}", start, old.l, away, most, back, end, steps);
  }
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
  public static int Size(int w, int h) { var m = Mode(); BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsW(m, 0); }
}
"@
function Key($k, $up = $false) { [L]::keybd_event($k, 0, $(if ($up) { 2 } else { 0 }), [UIntPtr]::Zero); Start-Sleep -Milliseconds 120 }
function Tap($k) { Key $k; Key $k $true }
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
$env:DOCKT_FOLDER = "$PWD\own-slide"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"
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


(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
function Sheet { [L]::FindWindowW("DocktSheet", [NullString]::Value) }
function Spot($what) { $z = @(State | Where-Object { $_ -match "^zone -?\d+ -?\d+ $what" })[0]; if ($z) { $z = $z -split " "; [int]$z[1], [int]$z[2] } }
function Press-At($p) { [L]::SetCursorPos($p[0], $p[1]) | Out-Null; Start-Sleep -Milliseconds 60; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
function Kind { $k = @(Ask "DocktSheet" 0x8052 "sheet.txt" | Where-Object { $_ -match "^kind " })[0]; "$k" }
$env:DOCKT_DEMO = "1" # a song, so that there is a pill in the middle
$all = "Island", "Mac", "Liquid", "Frosted", "Aero", "Kashkool", "Terminal", "GNOME", "Plasma", "Tiling", "Windows", "Midnight"
$looks = for ($i = 0; $i -lt $all.Count; $i++) { if ($i % $Parts -eq $Part) { $all[$i] } }
foreach ($look in $looks) {
  $env:DOCKT_SLOW = $null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=0`r`nlook=$look`r`ndock=1`r`nmore=date,moon,screen`r`n")
  Start-Dockt
  $clock = Spot "Clock"; $status = Spot "Status"; $meters = Spot "Meters"; $tray = Spot "Tray"
  "$look pills: clock $clock, status $status, meters $meters, tray $tray"
  Press-At $meters; Start-Sleep 1
  $from = [L]::Seen((Sheet))
  Check ([L]::IsWindowVisible((Sheet))) "${look}: the panel opens at a pill: $from"
  foreach ($name in "clock", "meters", "status") {
    $to = switch ($name) { "clock" { "clock", $clock, 1 } "meters" { "meters", $meters, 3 } "status" { "status", $status, 0 } }
    Press-At $to[1]
    $s = [L]::Slide((Sheet), 900) -split " "
    # At most a fifth of the way at once: a jump is not a slide.
    $far = [Math]::Abs([int]$s[1] - [int]$s[0]); $k = Kind
    Check ([int]$s[2] -eq 0 -and $k -eq "kind $($to[2])" -and [int]$s[4] -eq 0 -and ($far -lt 40 -or ([int]$s[6] -ge 8 -and [int]$s[3] -le $far * 0.34 + 4))) "${look}: it stays and slides to the $($to[0]): from $($s[0]) to $($s[1]), $($s[6]) steps, largest $($s[3]), done after $($s[5]) ms, away $($s[2]) times, $k"
  }
  # A third pill half way.
  Press-At $meters; Start-Sleep -Milliseconds 90; Press-At $clock; Start-Sleep -Milliseconds 90; Press-At $status
  $s = [L]::Slide((Sheet), 900) -split " "; $k = Kind
  Check ([int]$s[2] -eq 0 -and $k -eq "kind 0") "${look}: turned round half way it goes on without closing: away $($s[2]) times, largest step $($s[3]), $k"
  # The dashboard of the pill in the middle and back again: one of the two is always there, where the other was.
  $pill = Spot "Pill"
  if ($pill) {
    Press-At $pill; $w = [L]::Pair((Sheet), [L]::FindWindowW("DocktPanel", [NullString]::Value), 900) -split " "
    Check ([int]$w[0] -eq 0 -and [L]::IsWindowVisible([L]::FindWindowW("DocktPanel", [NullString]::Value)) -and -not [L]::IsWindowVisible((Sheet))) "${look}: to the panel of the pill without a gap: none there $($w[0]) times, largest step $($w[1]), from $($w[2]) to $($w[3])"
    Press-At $status; $w = [L]::Pair((Sheet), [L]::FindWindowW("DocktPanel", [NullString]::Value), 900) -split " "
    Check ([int]$w[0] -eq 0 -and [L]::IsWindowVisible((Sheet)) -and -not [L]::IsWindowVisible([L]::FindWindowW("DocktPanel", [NullString]::Value))) "${look}: and back without a gap: none there $($w[0]) times, largest step $($w[1]), from $($w[2]) to $($w[3])"
  } else { "${look}: no pill in the middle" }
  Press-At $status; Start-Sleep -Milliseconds 700
  Check (-not [L]::IsWindowVisible((Sheet))) "${look}: a press on its own pill closes it"
  Stop-Dockt
  # The way itself, six times slower, as a strip of pictures.
  $env:DOCKT_SLOW = "6"; Start-Dockt; Press-At $meters; Start-Sleep 4; Press-At $clock
  $strip = New-Object Drawing.Bitmap 960, 1200; $g = [Drawing.Graphics]::FromImage($strip)
  $shots = foreach ($n in 0..5) { Start-Sleep -Milliseconds 190; Grab }
  $n = 0; foreach ($b in $shots) { $cut = New-Object Drawing.Rectangle ($screen.Width - 960), 0, 960, 600; $g.DrawImage($b, (New-Object Drawing.Rectangle (480 * ($n % 2)), (300 * [Math]::Floor($n / 2)), 480, 300), $cut, [Drawing.GraphicsUnit]::Pixel); $b.Dispose(); $n++ }
  $g.Dispose(); Say "slide-$look" $strip; $strip.Dispose()
  Stop-Dockt
}
"$fails failed"
exit $(if ($fails) { 1 } else { 0 })
