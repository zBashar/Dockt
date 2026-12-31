# Whole-screen pictures for the launch video and for a last look: a calm desktop with real windows, at the largest size there is.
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
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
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
  "LOOK $name " + [Convert]::ToBase64String($m.ToArray())
}

$env:DOCKT_FOLDER = "$PWD\own-film"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; $env:USERNAME = "Layla"
New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
# Photographs that anybody may use (CC0 or public domain), from the list of wallpapers.
$photos = "$PWD\Photos"; New-Item -ItemType Directory -Force $photos | Out-Null; $all = Get-Content "$PSScriptRoot\..\src\picks.txt"
$want = [ordered]@{ "Lofoten" = 162; "At-Turaif" = 94; "Glass towers" = 97; "Night road" = 88; "Old Quebec" = 115; "Hong Kong" = 141; "Flaming Star" = 56; "Arabia at night" = 54; "Tarantula" = 44 }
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
function Page($title, $body) { $f = "$PWD\$title.html"; [IO.File]::WriteAllText($f, "<!doctype html><meta charset=utf-8><title>$title</title><style>*{box-sizing:border-box}html,body{margin:0;height:100%;background:#0d0e11;color:#f3f3f5;font:15px 'Segoe UI Variable Text','Segoe UI'}</style>$body"); "file:///$($f -replace '\\', '/' -replace ' ', '%20')" }
function Photo($name) { "file:///$("$photos\$name.jpg" -replace '\\', '/' -replace ' ', '%20')" }
function Open-Page($title, $body, $x, $y) { Start-Process $edge "--app=$(Page $title $body)", "--no-first-run", "--no-default-browser-check", "--user-data-dir=$env:TEMP\film-$($title -replace ' ', '')", "--force-dark-mode", "--window-size=1000,680", "--window-position=$x,$y"; Start-Sleep 5 }
# The made-up coffee house DUNE: its pictures lie beside this script.
$dune = "$PWD\DUNE"; New-Item -ItemType Directory -Force $dune | Out-Null
$names = @{ wide = "Products"; cups = "Cups"; bag = "No. 07"; box = "Box"; poster = "Poster"; house = "House"; slow = "Slow mornings" }
foreach ($n in $names.Keys) { Copy-Item "$PSScriptRoot\film\$n.jpg" "$dune\$($names[$n]).jpg" }
function Dune($name) { "file:///$("$dune\$name.jpg" -replace '\\', '/' -replace ' ', '%20')" }
$cells = ("House", "No. 07", "Slow mornings", "Cups", "Box", "Poster" | ForEach-Object { "<div style=`"background:url('$(Dune $_)') center/cover;border-radius:10px`"></div>" }) -join ""
Open-Page "DUNE shop" "<div style=`"height:100%;background:linear-gradient(transparent 60%,#0009),url('$(Dune "Products")') center/cover;display:flex;align-items:end;padding:36px`"><div><div style='font-size:34px;font-weight:600'>Roasted in Riyadh</div><div style='opacity:.85;margin-top:6px'>Three new coffees from DUNE</div></div></div>" 120 120
Open-Page "DUNE pictures" "<div style='height:100%;padding:22px;display:flex;flex-direction:column;gap:16px'><div style='font-size:22px;font-weight:600'>Pictures</div><div style='flex:1;display:grid;grid-template-columns:repeat(auto-fit,minmax(170px,1fr));grid-auto-rows:1fr;gap:12px'>$cells</div></div>" 640 200
Open-Page "DUNE poster" "<div style=`"height:100%;background:url('$(Dune "Poster")') center/cover`"></div>" 380 300
function With-Win($k) { [L]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [L]::keybd_event($k, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [L]::keybd_event($k, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [L]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero) }
function Set-Up($look, $more = "") { [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=1`r`nlook=$look`r`ndark=1`r`ndock=1`r`nmore=date,weather`r`ntown=Riyadh`r`ncursors=0`r`n$more") }
function Start-Dockt { Start-Process $Exe; foreach ($n in 1..30) { Start-Sleep -Milliseconds 400; if ((Bar) -ne [IntPtr]::Zero) { break } }; Start-Sleep 5 }
function Stop-Dockt { [L]::PostMessageW((Bar), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; foreach ($n in 1..20) { Start-Sleep -Milliseconds 300; if (-not (Get-Process Dockt -ErrorAction SilentlyContinue)) { break } }; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 500 }
function Tile($on, $layout) { $f = "$env:DOCKT_FOLDER\settings.txt"; $s = @(Get-Content $f | Where-Object { $_ -notmatch "^(tiling|layout)=" }) + "tiling=$on", "layout=$layout"; [IO.File]::WriteAllLines($f, $s); [L]::PostMessageW((Bar), 0x800b, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 2 }
function Shot($name) { [L]::SetCursorPos(960, 1079) | Out-Null; [L]::SetCursorPos(1919, 700) | Out-Null; Start-Sleep -Milliseconds 700; $b = Grab; Say $name $b; $b.Dispose() }
function Send($xml, $id = "Dockt.Test", $tag = "") {
  $c = "`$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; `$null = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]; `$x = New-Object Windows.Data.Xml.Dom.XmlDocument; `$x.LoadXml('$xml'); `$t = [Windows.UI.Notifications.ToastNotification]::new(`$x); if ('$tag') { `$t.Tag = '$tag'; `$t.Group = 'g' }; [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('$id').Show(`$t)"
  powershell -NoProfile -EncodedCommand ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($c))) 2>&1 | Select-Object -First 3
}
"do not disturb off: $([L]::Disturb(0))"
Set-Up "Liquid Glass"; Start-Dockt
Shot "windows-before"
foreach ($l in @(0, "desk"), @(1, "rails"), @(2, "rows")) { Tile 1 $l[0]; Shot "tiling-$($l[1])-three" }
Start-Process explorer $dune; Start-Sleep 4
foreach ($l in @(2, "rows"), @(1, "rails"), @(0, "desk")) { Tile 1 $l[0]; Shot "tiling-$($l[1])-four" }
foreach ($n in 1..3) { [L]::keybd_event(0xAF, 0, 0, [UIntPtr]::Zero); [L]::keybd_event(0xAF, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 }; Start-Sleep -Milliseconds 350; Say "volume" (Grab)
Tile 0 0; Stop-Dockt
# The notch, still by still: small, with its drop of music, open, a page, Start, the brightness, a notification.
function Notch { [L]::FindWindowW("DocktNotch", [NullString]::Value) }
function Start-Window { [L]::FindWindowW("DocktFind", [NullString]::Value) }
function Toggle { [L]::PostMessageW((Start-Window), 0x801E, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 400 }
function Tell($what, $with = 0) { [L]::PostMessageW((Bar), 0x8044, [IntPtr]$what, [IntPtr]$with) | Out-Null; Start-Sleep -Milliseconds 60 }
$middle = [int]($screen.Width / 2)
function Over { [L]::SetCursorPos($middle, 16) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1700 }
function Off { [L]::SetCursorPos(($screen.Width - 1), 700) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1500 }
function See($name) { $b = Grab; Say $name $b; $b.Dispose() }
Set-Up "Liquid Glass"; Start-Dockt; Off; Tell 0; Start-Sleep 1; See "notch-small"; Tell 1; Start-Sleep -Milliseconds 1800; See "notch-music"
Over; See "notch-open"; Off; Toggle; Start-Sleep 1; See "notch-start"; Toggle; Start-Sleep 1; Tell 10 60; Start-Sleep -Milliseconds 800; See "notch-brightness"; Start-Sleep 3; Tell 11; Start-Sleep 1; See "notch-notification"; Stop-Dockt
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2
foreach ($look in "Windows", "Mac", "Liquid Glass", "Aero", "Clear", "Linux", "Kashkool", "Frosted") {
  $name = $look -replace ' ', '-'; Set-Up $look; Start-Dockt; Tell 1; Start-Sleep 1; Shot "desktop-$name"; Over; See "open-$name"; Off; Stop-Dockt
}
# The same as a film, picture by picture on Dockt's own film clock: 60 a second, nothing left out.
$env:DOCKT_FILM = "1"; New-Item -ItemType Directory -Force "$PWD\film" | Out-Null
[L]::SetCursorPos(300, 900) | Out-Null; Set-Up "Liquid Glass"; Start-Dockt; Tell 0; $n = Notch; $start = Start-Window; $none = [IntPtr]::Zero
$plan = @{ 40 = { Tell 1 }; 170 = { [L]::SetCursorPos($middle + 150, 70) }; 174 = { [L]::SetCursorPos($middle + 20, 18) }; 380 = { [L]::SetCursorPos($middle, 1000) }; 500 = { Toggle }; 640 = { Toggle }
  740 = { [L]::SetCursorPos($middle, 18) }; 860 = { Toggle; [L]::SetCursorPos(300, 900) }; 1000 = { Toggle }; 1100 = { Tell 10 40 }; 1130 = { Tell 10 60 }; 1330 = { Tell 11 } }
$q = New-Object Drawing.Imaging.EncoderParameters 1; $q.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 92L
$fb = New-Object Drawing.Bitmap $screen.Width, $screen.Height; $fg = [Drawing.Graphics]::FromImage($fb)
foreach ($f in 0..1600) {
  if ($plan[$f]) { & $plan[$f] | Out-Null }
  [L]::SendMessageTimeoutW($n, 0x806A, [IntPtr](16 + [int](($f % 3) -gt 0)), $none, 0, 4000, [ref]$none) | Out-Null; $none = [IntPtr]::Zero
  [L]::SendMessageTimeoutW($start, 0x8024, [IntPtr]::Zero, $none, 0, 4000, [ref]$none) | Out-Null; $none = [IntPtr]::Zero
  $fg.CopyFromScreen(0, 0, 0, 0, $fb.Size); $fb.Save("$PWD\film\$('{0:d4}' -f $f).jpg", $jpeg, $q)
}
Stop-Dockt; Remove-Item Env:\DOCKT_FILM
python -m pip install --quiet imageio-ffmpeg 2>&1 | Select-Object -Last 1
$ffmpeg = python -c "import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())"
& $ffmpeg -loglevel error -y -framerate 60 -i "$PWD\film\%04d.jpg" -c:v libx264 -preset medium -crf 15 -pix_fmt yuv420p "$PWD\film.mp4"
"FILM notch " + [Convert]::ToBase64String([IO.File]::ReadAllBytes("$PWD\film.mp4"))
exit 0
