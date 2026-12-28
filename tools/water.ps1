# The style Liquid, looked at in whole pictures: every surface over a photograph and over a page that is half white and half
# black, dark and light, the knob of a slider under the finger, and how long the steps of what moves take.
param([string]$Exe = ".\Dockt.exe")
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
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int s);
  // Do Not Disturb, as Windows keeps it for the session: on for a fresh server, off on most PCs.
  [DllImport("ntdll.dll")] static extern int NtUpdateWnfStateData(ref ulong n, ref uint d, int l, IntPtr t, IntPtr s, uint m, uint c);
  public static int Disturb(uint how) { ulong n = 0x0D83063EA3BF1C75; return NtUpdateWnfStateData(ref n, ref how, 4, IntPtr.Zero, IntPtr.Zero, 0, 0); }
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
  $q.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 92L
  $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $q)
  "LOOK water-$name " + [Convert]::ToBase64String($m.ToArray())
}

$env:DOCKT_FOLDER = "$PWD\own-water"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"
New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
# Photographs that anybody may use (CC0 or public domain), from the list of wallpapers.
$photos = "$PWD\Photos"; New-Item -ItemType Directory -Force $photos | Out-Null; $all = Get-Content "$PSScriptRoot\..\src\picks.txt"
$want = [ordered]@{ "Lofoten" = 162; "Hong Kong" = 141 }
foreach ($name in $want.Keys) {
  $p = $all[$want[$name] - 1] -split "`t"; $u = $p[7] -replace "/500px-", "/1920px-"; $f = "$photos\$name.jpg"
  foreach ($n in 1..4) { try { Invoke-WebRequest $u -OutFile $f -UseBasicParsing -UserAgent "Dockt-pictures/1.0"; break } catch { "$name $n $($_.Exception.Message)"; Start-Sleep 20 } }; Start-Sleep 3
}
Get-ChildItem $photos | ForEach-Object { "$($_.Name) $($_.Length)" }
[L]::SystemParametersInfoW(20, 0, "$photos\Lofoten.jpg", 3) | Out-Null
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" AppsUseLightTheme 0 -Type DWord; Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" SystemUsesLightTheme 0 -Type DWord
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" HideIcons 1 -Type DWord; Stop-Process -Name explorer -Force; Start-Sleep 8
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
function Ask($class, $message, $file) {
  $file = "$env:DOCKT_FOLDER\$file"; Remove-Item $file -ErrorAction SilentlyContinue
  [L]::PostMessageW([L]::FindWindowW($class, [NullString]::Value), $message, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
  foreach ($n in 1..20) { if (Test-Path $file) { break }; Start-Sleep -Milliseconds 200 }
  Start-Sleep -Milliseconds 150; Get-Content $file -ErrorAction SilentlyContinue
}
function State { Ask "Dockt" 0x8006 "state.txt" }
function Sheet { [L]::FindWindowW("DocktSheet", [NullString]::Value) }
function Spot($what) { $z = @(State | Where-Object { $_ -match "^zone -?\d+ -?\d+ $what" })[0]; if ($z) { $z = $z -split " "; [int]$z[1], [int]$z[2] } }
# Where something lies on the open panel, on the screen.
function On-Sheet($what) { $z = @(Ask "DocktSheet" 0x8052 "sheet.txt" | Where-Object { $_ -match "^zone $what " })[0]; if ($z) { $z = $z -split " "; $r = [L]::Seen((Sheet)); ($r[0] + [int]$z[-2]), ($r[1] + [int]$z[-1]) } }
function Press-At($p) { if (-not $p) { "nothing to press"; return }; [L]::SetCursorPos($p[0], $p[1]) | Out-Null; Start-Sleep -Milliseconds 60; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
function With-Win($k) { Key 0x5B; Tap $k; Key 0x5B $true }
function Look-At($name) { Start-Sleep -Milliseconds 1500; $b = Grab; Say $name $b; $b.Dispose() }
"do not disturb off: $([L]::Disturb(0))"
$k = "HKCU:\Software\Classes\AppUserModelId\Dockt.Film"; New-Item -Force $k | Out-Null; Set-ItemProperty $k DisplayName "Messages"
$note = '<toast launch="open=1"><visual><binding template="ToastGeneric"><text>Layla</text><text>The light in Diriyah was perfect tonight. Sending you the photos now.</text></binding></visual></toast>'
function Send($xml, $id) {
  $c = "`$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; `$null = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]; `$x = New-Object Windows.Data.Xml.Dom.XmlDocument; `$x.LoadXml('$xml'); [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('$id').Show([Windows.UI.Notifications.ToastNotification]::new(`$x))"
  powershell -NoProfile -EncodedCommand ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($c))) 2>&1 | Select-Object -First 3
}
# A page with small words, black on white to the left and light on black to the right, with some colour.
$lines = (1..70 | ForEach-Object { "Line $_ of a page with small words on it, as a web page or a terminal has them." }) -join "<br>"
$page = "$PWD\half.html"; [IO.File]::WriteAllText($page, "<!doctype html><meta charset=utf-8><title>Half</title><style>body{margin:0;display:flex;height:100vh;overflow:hidden;font:14px/20px 'Segoe UI';white-space:nowrap}div{overflow:hidden;padding:20px;height:100vh;box-sizing:border-box}</style><div style='flex:0 0 88%;background:#fff;color:#111;columns:3'>$lines $lines<p style='background:#f05a28;height:90px'></p></div><div style='flex:1;background:#0b0b0b;color:#9fe870'>$lines</div>")
foreach ($ground in "photo", "page") {
  if ($ground -eq "page") { Start-Process $edge "--app=file:///$($page -replace '\\', '/' -replace ' ', '%20')", "--no-first-run", "--no-default-browser-check", "--user-data-dir=$env:TEMP\half", "--start-maximized"; Start-Sleep 7 }
  foreach ($mode in "dark", "light") {
    [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=0`r`nlook=Liquid Glass`r`ndark=$([int]($mode -eq "dark"))`r`ndock=1`r`nmore=date,moon,weather,screen`r`ntown=Riyadh`r`ncursors=0`r`n")
    Start-Process $Exe; foreach ($n in 1..30) { Start-Sleep -Milliseconds 400; if ((Bar) -ne [IntPtr]::Zero) { break } }; Start-Sleep 4
    $t = "$ground-$mode"; [L]::SetCursorPos(500, 800) | Out-Null
    foreach ($n in 1..3) { [L]::keybd_event(0xAE, 0, 0, [UIntPtr]::Zero); [L]::keybd_event(0xAE, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 }; Start-Sleep -Milliseconds 500; $b = Grab; Say "$t-volume" $b; $b.Dispose(); Start-Sleep 3
    Send $note "Dockt.Film"; Start-Sleep 1; With-Win 0x41; Look-At "$t-quick"
    # The knob of the sound: held, and on its way.
    $p = On-Sheet "Slider"
    if ($p) {
      [L]::SetCursorPos($p[0] - 40, $p[1]) | Out-Null; Start-Sleep -Milliseconds 200; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 400
      $r = [L]::Seen((Sheet)); $cut = New-Object Drawing.Rectangle $r[0], ($p[1] - 40), ($r[2] - $r[0]), 80; $strip = New-Object Drawing.Bitmap $cut.Width, 400; $g = [Drawing.Graphics]::FromImage($strip)
      foreach ($n in 0..4) { if ($n) { [L]::SetCursorPos($p[0] - 40 + $n * 25, $p[1]) | Out-Null; Start-Sleep -Milliseconds 25 }; if ($n -eq 4) { [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 700 }; $b = Grab; $g.DrawImage($b, (New-Object Drawing.Rectangle 0, ($n * 80), $cut.Width, 80), $cut, [Drawing.GraphicsUnit]::Pixel); $b.Dispose() }
      $g.Dispose(); Say "$t-knob" $strip; $strip.Dispose()
    } else { "no slider: $(@(Ask "DocktSheet" 0x8052 "sheet.txt") -join '; ')" }
    Press-At (On-Sheet "Page\(0\)"); Look-At "$t-sound"
    Press-At (Spot "Clock"); Look-At "$t-day"
    Press-At (Spot "Meters"); Look-At "$t-meters"
    Press-At (Spot "Pill"); Look-At "$t-dashboard"
    Tap 0x1B; Start-Sleep -Milliseconds 600; Tap 0x5B; Look-At "$t-search"; Tap 0x4E; Tap 0x4F; Look-At "$t-found"; Tap 0x1B; Start-Sleep 1
    Key 0x12; Tap 0x09; Look-At "$t-alt-tab"; Tap 0x1B; Key 0x12 $true; Start-Sleep 1
    $c = Spot "Clock"; if ($c) { [L]::SetCursorPos($c[0], $c[1]) | Out-Null; Start-Sleep -Milliseconds 200; [L]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Look-At "$t-menu"; Tap 0x1B }
    [L]::PostMessageW((Bar), 0x8006, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 1; Get-Content "$env:DOCKT_FOLDER\frames.txt" -ErrorAction SilentlyContinue | ForEach-Object { "$t $_" }
    [L]::PostMessageW((Bar), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; foreach ($n in 1..20) { Start-Sleep -Milliseconds 300; if (-not (Get-Process Dockt -ErrorAction SilentlyContinue)) { break } }; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force
  }
}
exit 0
