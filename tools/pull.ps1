# In every look, with a real mouse: pieces of the bar and signs of the dock are pulled to other places and stay there
# after a new start; a running program let go at the far right of the dock is pinned there; a piece answers the mouse
# in its own shape; the keyboard's language changes with a press; and a style made universal reaches the shared file
# and comes back from it. Pictures go into the log as LOOK lines.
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
$env:DOCKT_FOLDER = "$PWD\own-pull"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"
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
# Where the middle of a piece of the bar is, by its name in the state: x and y.
function Piece($name) { $s = State; $m = @($s | Where-Object { $_ -match "^zone \d+ \d+ $name$" })[0]; if ($m) { $p = $m -split " "; [int]$p[1]; [int]$p[2] } }
function Widget($which) { $s = State; $m = @($s | Where-Object { $_ -match "^widget \d+ $which " })[0]; if ($m) { $i = ($m -split " ")[1]; $p = @($s | Where-Object { $_ -match "^zone \d+ \d+ Widget\($i\)$" })[0] -split " "; [int]$p[1]; [int]$p[2] } }
function Signs { @(DockState | Where-Object { $_ -match "^item " }) }
function Part($b, $x, $y, $w, $h) { $b.Clone((New-Object Drawing.Rectangle ([Math]::Max(0, $x)), ([Math]::Max(0, $y)), ([Math]::Min($w, $b.Width)), ([Math]::Min($h, $b.Height))), $b.PixelFormat) }
# English and Arabic, as on a PC in Riyadh.
[L]::LoadKeyboardLayoutW("00000401", 0x80) | Out-Null; [L]::LoadKeyboardLayoutW("00000409", 0x81) | Out-Null
$map = Start-Process charmap.exe -PassThru; Start-Sleep 3
$looks = "Mac", "Liquid", "Island", "Windows", "Aero", "Midnight", "Terminal", "Kashkool", "Wallpaper", "Pure black", "Pure white", "Frosted", "GNOME", "Plasma", "Tiling"
$looks = @(0..($looks.Count - 1) | Where-Object { $_ % $Parts -eq $Part } | ForEach-Object { $looks[$_] })
$half = $screen.Width / 2
foreach ($look in $looks) {
  Remove-Item "$env:DOCKT_FOLDER\*.txt" -ErrorAction SilentlyContinue
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=0`r`nlook=$look`r`ndock=1`r`nmore=date,moon`r`n")
  Start-Dockt
  "---- $look"
  # ---- the bar
  $c = Piece "Clock"; $m = Piece "Meters"; $d = Widget "date"
  Check ($c -and $d) "$look the clock and the date have a place: clock $c, meters $m, date $d"
  if (-not $c -or -not $d) { State; Stop-Dockt; continue }
  Pull $d[0] $d[1] ($screen.Width - 6)
  $d2 = Widget "date"; $c2 = Piece "Clock"
  Check ($d2[0] -gt $c2[0]) "$look the date pulled to the far right stands right of the clock: $($d2[0]) and $($c2[0])"
  Pull $c2[0] $c2[1] 40 $true
  if ($held) { Say "pull-$($look -replace ' ', '')" (Part $held 0 0 $screen.Width 60); $held.Dispose(); $held = $null }
  $c3 = Piece "Clock"
  Check ($c3[0] -lt $half) "$look the clock pulled to the left side stays there: $($c3[0])"
  $s = Piece "Status"; Pull $s[0] $s[1] 200; $s2 = Piece "Status"
  Check ($s2[0] -lt $half) "$look so does the status: $($s2[0])"
  [L]::SetCursorPos($s2[0], $s2[1]) | Out-Null; Start-Sleep -Milliseconds 700; $b = Grab; $p = Part $b 0 0 $screen.Width 60; Say "hover-$($look -replace ' ', '')" $p; $b.Dispose(); $p.Dispose()
  [L]::SetCursorPos([int]$half, [int]($screen.Height / 2)) | Out-Null; Start-Sleep -Milliseconds 600
  # ---- the dock: a running program that is not pinned goes to the far right
  $all = Signs; $x = @($all | Where-Object { $_ -match "Task.*(Character Map|charmap)" })[0]; $end = $all[-1] -split " "
  if ($x) {
    $p = $x -split " "; Pull ([int]$p[1]) ([int]$p[2]) ([int]$end[1] + 60)
    [L]::SetCursorPos([int]$half, [int]($screen.Height / 2)) | Out-Null; Start-Sleep 1
    $all = Signs; Check ($all[-1] -match "Character Map|charmap") "$look a running program let go at the far right stands there: $($all[-1])"
    Check (@(Get-Content "$env:DOCKT_FOLDER\pins.txt" -ErrorAction SilentlyContinue | Where-Object { $_ -match "charmap" }).Count -eq 1) "$look and is pinned"
    $bin = @($all | Where-Object { $_ -match " Bin" })[0] -split " "; $first = @($all | Where-Object { $_ -match " Task" })[0] -split " "
    Pull ([int]$bin[1]) ([int]$bin[2]) ([int]$first[1] - 20)
    [L]::SetCursorPos([int]$half, [int]($screen.Height / 2)) | Out-Null; Start-Sleep 1
    $all = Signs; $at = @(0..($all.Count - 1) | Where-Object { $all[$_] -match " Bin" })[0]
    Check ($at -le 1) "$look the Recycle Bin goes to the front as well: place $at"
  } else { Check $false "$look the running program is on the dock"; $all }
  # ---- all of it after a new start
  Stop-Dockt; Start-Dockt
  $c4 = Piece "Clock"; $s4 = Piece "Status"; $d4 = Widget "date"; $all = Signs
  Check ($c4[0] -lt $half -and $s4[0] -lt $half -and $d4[0] -gt $half) "$look the bar is the same after a new start: clock $($c4[0]), status $($s4[0]), date $($d4[0])"
  Check ($all[-1] -match "Character Map|charmap") "$look and the dock too: $($all[-1])"
  if ($look -eq "Mac") {
    # ---- the language of the keyboard came by itself, since there are two
    Start-Process notepad; Start-Sleep 3
    $k = Widget "keyboard"; $before = @(State | Where-Object { $_ -match "^widget \d+ keyboard " })[0]
    Check ($null -ne $k) "the keyboard's language is on the bar by itself: $before"
    if ($k) {
      [L]::SetCursorPos($k[0], $k[1]) | Out-Null; Start-Sleep -Milliseconds 200; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1200
      $after = @(State | Where-Object { $_ -match "^widget \d+ keyboard " })[0]
      Check ($after -and $after -ne $before) "a press on it changes the language: $before, then $after"
      $b = Grab; $p = Part $b 0 0 $screen.Width 60; Say "keyboard" $p; $b.Dispose(); $p.Dispose()
      Key 0x5B; Tap 0x20; Key 0x5B $true; Start-Sleep 2
      $third = @(State | Where-Object { $_ -match "^widget \d+ keyboard " })[0]
      Check ($third -and $third -ne $after) "and Windows+Space is followed: $third"
    }
    Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
  }
  # ---- the shared style
  $shared = @(Get-Content "$env:KASHKOOL_STYLE\style.txt" -ErrorAction SilentlyContinue)
  Check ($shared -contains "look=$look") "$look is told to the other programs: $($shared -join ' ')"
  if ($look -eq "Mac") {
    [IO.File]::WriteAllText("$env:KASHKOOL_STYLE\style.txt", "look=Midnight`r`ntone=0`r`ndark=1`r`naccent=`r`nstamp=99`r`nby=Kept`r`n"); Start-Sleep 3
    Check ((State) -contains "look Midnight") "a style made universal in another program is taken"
    Remove-Item "$env:KASHKOOL_STYLE\style.txt"
  }
  Stop-Dockt
}
Stop-Process $map -Force -ErrorAction SilentlyContinue
"$fails failed"
exit $(if ($fails) { 1 } else { 0 })
