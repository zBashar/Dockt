# The notes this program shows itself in the place of Windows' own: sound, language, screens. Real keys, in every look.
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
  $name = $name -replace ' ', '-'
  $q = New-Object Drawing.Imaging.EncoderParameters 1
  $q.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 82L
  $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $q)
  "LOOK $name " + [Convert]::ToBase64String($m.ToArray())
}

$fails = 0
function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
$env:DOCKT_FOLDER = "$PWD\own-pops"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"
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
function Pop { [L]::FindWindowW("DocktPop", [NullString]::Value) }
function Told { $all = @{}; Ask "DocktPop" 0x8042 "pop.txt" | ForEach-Object { $n, $v = $_ -split " ", 2; $all[$n] = $v }; $all }
# The keys as they come: down, then up.
function With-Win($k) { [L]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [L]::keybd_event($k, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [L]::keybd_event($k, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [L]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero) }
function Fast($k) { [L]::keybd_event($k, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30; [L]::keybd_event($k, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
function Windows-Own { @(Get-Process SearchHost, StartMenuExperienceHost -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 -and [L]::IsWindowVisible($_.MainWindowHandle) }).Count }
# The part of the screen the note is in, with some of what is around it.
function Cut($name) {
  $r = [L]::Seen((Pop)); $b = Grab; $area = New-Object Drawing.Rectangle ([Math]::Max(0, $r[0] - 60)), ([Math]::Max(0, $r[1] - 40)), ($r[2] - $r[0] + 120), ($screen.Height - [Math]::Max(0, $r[1] - 40))
  Say $name $b.Clone($area, $b.PixelFormat)
}
$env:DOCKT_DEMO = "1"
$all = "Windows", "Mac", "Liquid Glass", "Aero", "Clear", "Linux", "Kashkool", "Frosted"
$looks = for ($i = 0; $i -lt $all.Count; $i++) { if ($i % $Parts -eq $Part) { $all[$i] } }
foreach ($look in $looks) {
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=0`r`nlook=$look`r`ndock=1`r`n")
  Start-Dockt
  $front = [L]::GetForegroundWindow()
  foreach ($n in 1..3) { Fast 0xAF }; Start-Sleep -Milliseconds 700; $t = Told
  Check ($t.visible -eq "1" -and $t.kind -eq "Sound" -and $t.level -eq "68") "${look}: louder three times shows the sound at 68: $($t.visible) $($t.kind) $($t.level)"
  Check ($front -eq [L]::GetForegroundWindow()) "${look}: the program in front keeps the keyboard"
  Cut "pop-$look-sound"
  Fast 0xAD; Start-Sleep -Milliseconds 200; $t = Told
  Check ($t.off -eq "1") "${look}: the mute key turns it off: $($t.off)"
  Fast 0xAD
  With-Win 0x20; Start-Sleep -Milliseconds 600; $t = Told
  Check ($t.visible -eq "1" -and $t.kind -eq "Language" -and $t.chosen -eq "1") "${look}: Windows+Space shows the languages, the second chosen: $($t.visible) $($t.kind) $($t.chosen)"
  Cut "pop-$look-language"
  With-Win 0x50; Start-Sleep -Milliseconds 600; $t = Told
  Check ($t.visible -eq "1" -and $t.kind -eq "Project") "${look}: Windows+P shows the screens: $($t.visible) $($t.kind), chosen $($t.chosen), second $($t.second)"
  Cut "pop-$look-screens"
  Fast 0x1B; Start-Sleep -Milliseconds 600; $t = Told
  Check ($t.visible -eq "0") "${look}: Escape takes it away: $($t.visible)"
  Fast 0xAE; Start-Sleep -Milliseconds 200; $r = [L]::Seen((Pop))
  Start-Sleep -Milliseconds 3400; $t = Told
  Check ($t.visible -eq "0") "${look}: it leaves by itself after the last key"
  Check ((Windows-Own) -eq 0) "${look}: Windows' own Start and search stayed away"
  Stop-Dockt
}

# ---- notifications: a program of our own sends them, and is called back when they are answered
$ear = "{6F0D1B1E-5C1A-4B52-9A55-D0C27E57A001}"; $server = "$PWD\own-ear.exe"; $heard = "$env:DOCKT_FOLDER\heard.txt"
[IO.File]::WriteAllText("$PWD\ear.cs", @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Threading;
[StructLayout(LayoutKind.Sequential)] public struct Written { [MarshalAs(UnmanagedType.LPWStr)] public string Key; [MarshalAs(UnmanagedType.LPWStr)] public string Value; }
[ComImport, Guid("53E31837-6600-4A81-9395-75CFFE746F94"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface ICall { void Activate([In, MarshalAs(UnmanagedType.LPWStr)] string id, [In, MarshalAs(UnmanagedType.LPWStr)] string says, [In, MarshalAs(UnmanagedType.LPArray, SizeParamIndex = 3)] Written[] data, [In] uint count); }
[ClassInterface(ClassInterfaceType.None), ComVisible(true), Guid("6F0D1B1E-5C1A-4B52-9A55-D0C27E57A001"), ComSourceInterfaces(typeof(ICall))]
public class Ear : ICall { public void Activate(string id, string says, Written[] data, uint count) { File.AppendAllText(@"HEARD", id + " | " + says + " | " + (count > 0 ? data[0].Key + "=" + data[0].Value : "") + "\r\n"); } }
public static class Run { public static void Main() { new RegistrationServices().RegisterTypeForComClients(typeof(Ear), RegistrationClassContext.LocalServer, RegistrationConnectionType.MultipleUse); Thread.Sleep(600000); } }
'@.Replace("HEARD", $heard))
& "$env:windir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /out:$server "$PWD\ear.cs"
$k = "HKCU:\Software\Classes\AppUserModelId\Dockt.Test"; New-Item -Force $k | Out-Null; Set-ItemProperty $k DisplayName "Messages"; Set-ItemProperty $k CustomActivator $ear
# For the whole PC: a program with an administrator's rights, as everything on this machine, is not led to a person's own list.
foreach ($at in "HKCU:", "HKLM:") { New-Item -Force "$at\Software\Classes\CLSID\$ear\LocalServer32" | Out-Null; Set-ItemProperty "$at\Software\Classes\CLSID\$ear\LocalServer32" "(default)" "`"$server`"" }
"the listener is there: $(Test-Path $server)"; $i = New-Object Diagnostics.ProcessStartInfo $server; $i.UseShellExecute = $false; $i.RedirectStandardError = $true; $l = [Diagnostics.Process]::Start($i); if ($l.WaitForExit(4000)) { "it ended with $($l.ExitCode): $($l.StandardError.ReadToEnd())" } else { "it runs" }
$w = [Diagnostics.Stopwatch]::StartNew(); try { $it = [Activator]::CreateInstance([Type]::GetTypeFromCLSID([Guid]$ear)); "called by hand: $it" } catch { "called by hand: $($_.Exception.InnerException.Message) $($_.Exception.Message)" }; "after $($w.ElapsedMilliseconds) ms, running: $(@(Get-Process own-ear -ErrorAction SilentlyContinue).Count)"
# A face for the one who writes.
$b = New-Object Drawing.Bitmap 96, 96; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::FromArgb(222, 140, 90)); $g.FillEllipse([Drawing.Brushes]::Bisque, 28, 18, 40, 44); $g.FillEllipse([Drawing.Brushes]::SteelBlue, 12, 64, 72, 60); $g.Dispose(); $face = "$env:DOCKT_FOLDER\face.png"; $b.Save($face)
function Send($xml, $id = "Dockt.Test", $tag = "") {
  $c = "`$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; `$null = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]; `$x = New-Object Windows.Data.Xml.Dom.XmlDocument; `$x.LoadXml('$xml'); `$t = [Windows.UI.Notifications.ToastNotification]::new(`$x); if ('$tag') { `$t.Tag = '$tag'; `$t.Group = 'g' }; [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('$id').Show(`$t)"
  powershell -NoProfile -EncodedCommand ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($c))) 2>&1 | Select-Object -First 3
}
function Toast { [L]::FindWindowW("DocktToast", [NullString]::Value) }
function Cards { Ask "DocktToast" 0x8042 "toast.txt" }
function Zone($all, $what) { $z = @($all | Where-Object { $_ -match "^zone -?\d+ -?\d+ \d+ $what" })[0]; if ($z) { $z = $z -split " "; [int]$z[1], [int]$z[2] } }
function Press-At($p) { if (-not $p) { return }; [L]::SetCursorPos($p[0], $p[1]) | Out-Null; Start-Sleep -Milliseconds 250; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40; [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
$talk = '<toast launch="open=1"><visual><binding template="ToastGeneric"><text>Sara</text><text>Are we still on for four? I can bring the first prints of the new cups.</text><image placement="appLogoOverride" hint-crop="circle" src="FACE"/></binding></visual><actions><input id="answer" type="text" placeHolderContent="Reply"/><action content="Send" arguments="send" hint-inputId="answer"/><action content="Like" arguments="like"/><action content="Mute" arguments="mute"/></actions></toast>'.Replace("FACE", $face)
$code = '<toast launch="open=2"><visual><binding template="ToastGeneric"><text>Your bank</text><text>Your login code is 482913. Do not share it with anybody.</text></binding></visual></toast>'
$plain = '<toast launch="open=3"><visual><binding template="ToastGeneric"><text>Backup finished</text><text>All your files are safe.</text></binding></visual></toast>'
# With Do Not Disturb on nothing shows; off again, it does.
"do not disturb on: $([L]::Disturb(1))"; [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=0`r`nlook=Liquid Glass`r`ndock=1`r`nnotes=1`r`n"); Start-Dockt
Send $plain; Start-Sleep 1; Check ((Cards) -match "^cards 0") "Do Not Disturb keeps the cards away"; Stop-Dockt
"do not disturb off: $([L]::Disturb(0))"
# Do Not Disturb is on in the first hour of a new Windows: switched off where a person does it, in the notification panel.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
function Quiet-Off {
  # The panel opens with its Do Not Disturb button chosen: the space bar presses it.
  Key 0x5B; Tap 0x4E; Key 0x5B $true; Start-Sleep 3
  $e = [Windows.Automation.AutomationElement]::FocusedElement; "quiet: chosen is '$($e.Current.Name)' [$($e.Current.AutomationId)] $($e.Current.ClassName)"
  Tap 0x20; Start-Sleep 2; Say "quiet" (Grab); Tap 0x1B; Start-Sleep 1
}
Quiet-Off
# The banner of Windows and our card: first that this machine shows banners at all, then that none is seen beside ours.
function Watch-Banner($time) {
  $w = [Diagnostics.Stopwatch]::StartNew(); $frames = @(); $wide = 460
  while ($w.ElapsedMilliseconds -lt $time) { $b = New-Object Drawing.Bitmap $wide, $screen.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($screen.Width - $wide, 0, 0, 0, $b.Size); $g.Dispose(); $frames += [pscustomobject]@{ at = $w.ElapsedMilliseconds; b = $b }; Start-Sleep -Milliseconds 15 }
  $frames
}
# How much of the lower part, where Windows has its banner, is another than at first.
function Changed($a, $b) { $n = 0; for ($y = $screen.Height - 260; $y -lt $screen.Height - 52; $y += 4) { for ($x = 40; $x -lt 450; $x += 6) { $p = $a.GetPixel($x, $y); $q = $b.GetPixel($x, $y); if ([Math]::Abs($p.R - $q.R) + [Math]::Abs($p.G - $q.G) + [Math]::Abs($p.B - $q.B) -gt 30) { $n++ } } }; $n }
function Send-Soon($xml, $id) { $f = "$env:TEMP\soon.xml"; [IO.File]::WriteAllText($f, $xml); Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes("`$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; `$null = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]; `$x = New-Object Windows.Data.Xml.Dom.XmlDocument; `$x.LoadXml([IO.File]::ReadAllText('$f')); [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('$id').Show([Windows.UI.Notifications.ToastNotification]::new(`$x))"))) }
function Film($name, $frames) { $pick = @(0..7 | ForEach-Object { $frames[[int](($frames.Count - 1) * $_ / 7)] }); $s = New-Object Drawing.Bitmap (230 * 8), ([int]($screen.Height / 2)); $g = [Drawing.Graphics]::FromImage($s); $n = 0; foreach ($f in $pick) { $g.DrawImage($f.b, (New-Object Drawing.Rectangle (230 * $n++), 0, 229, $s.Height)) }; $g.Dispose(); Say $name $s }
if ($Part -eq 0) {
  [L]::SetCursorPos(300, 500) | Out-Null; Send-Soon $talk "Dockt.Test"; $f = Watch-Banner 6000; $most = ($f | ForEach-Object { Changed $f[0].b $_.b } | Measure-Object -Maximum).Maximum; "Windows alone: $($f.Count) stills, most changed $most"; Film "banner-windows" $f; $shows = $most -gt 200; Start-Sleep 6
  foreach ($round in 1..3) {
    if ($round -eq 1) { Start-Dockt; [L]::SetCursorPos(300, 500) | Out-Null; Start-Sleep 1 }
    Send-Soon $talk "Dockt.Test"; $f = Watch-Banner 6000; $each = @($f | ForEach-Object { Changed $f[0].b $_.b }); $most = ($each | Measure-Object -Maximum).Maximum
    if ($shows) { Check ($most -lt 20) "Windows' banner is not seen beside the card, round ${round}: $($f.Count) stills, most changed $most, at $(@(0..($f.Count - 1) | Where-Object { $each[$_] -ge 20 } | ForEach-Object { $f[$_].at }) -join ' ')" } else { "this machine shows no banner of its own: nothing proven" }
    Check ((Cards) -match "^cards [123]") "and ours is there"; Film "banner-ours-$round" $f; Start-Sleep 6
  }
  # Several at once: Windows shows its own one after the other, long after ours were seen. None of them is to be seen.
  function Watch-Foot($time) {
    $w = [Diagnostics.Stopwatch]::StartNew(); $first = $null; $script:late = @()
    while ($w.ElapsedMilliseconds -lt $time) {
      $b = New-Object Drawing.Bitmap 460, $screen.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($screen.Width - 460, 0, 0, 0, $b.Size); $g.Dispose()
      if (-not $first) { $first = $b; continue }
      if ((Changed $first $b) -ge 60) { if (-not $script:late.Count) { Say "banner-late" $b }; $script:late += [int]($w.ElapsedMilliseconds / 100) / 10 }
      $b.Dispose(); Start-Sleep -Milliseconds 150
    }
  }
  foreach ($n in 1..6) { Send ($plain -replace "Backup finished", "Message $n") }
  Watch-Foot 50000
  if ($shows) { Check (-not $script:late.Count) "six at once: none of Windows' own comes late, seen at seconds $($script:late -join ' ')" }
  Stop-Dockt
  # Dockt's own Focus: nothing shows, not from Windows either.
  $env:DOCKT_FOCUS = "1"; Start-Dockt; $env:DOCKT_FOCUS = $null; [L]::SetCursorPos(300, 500) | Out-Null; Start-Sleep 1
  foreach ($n in 1..2) { Send ($plain -replace "Backup finished", "Quiet $n") }
  Watch-Foot 20000
  Check ((Cards) -match "^cards 0") "Focus keeps our cards away"
  if ($shows) { Check (-not $script:late.Count) "and Windows' own, seen at seconds $($script:late -join ' ')" }
  Stop-Dockt
}
foreach ($look in $looks) {
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=0`r`nlook=$look`r`ndock=1`r`nnotes=1`r`n"); Remove-Item $heard, "$env:DOCKT_FOLDER\notes-gone.txt" -ErrorAction SilentlyContinue
  [L]::SetCursorPos(300, 500) | Out-Null; Start-Dockt; Start-Sleep 1
  Send $plain; Send $code; Send $talk "Dockt.Test" "sara"; Start-Sleep -Milliseconds 1200
  $all = Cards; Check ($all -match "^cards [23]" -and ($all -match "Messages \| Sara")) "${look}: what arrives shows as cards: $(@($all | Where-Object { $_ -match '^card' }) -join '; ')"
  $r = [L]::Seen((Toast)); $shot = Grab; $area = New-Object Drawing.Rectangle ([Math]::Max(0, $r[0] - 120)), 0, ([Math]::Min($screen.Width, $r[2] + 40) - [Math]::Max(0, $r[0] - 120)), ([Math]::Min($screen.Height, $r[3] + 40)); Say "toast-$look" $shot.Clone($area, $shot.PixelFormat)
  # A panel opens where the cards are: they stand beside it.
  With-Win 0x41; Start-Sleep -Milliseconds 1500; $p = [L]::Seen([L]::FindWindowW("DocktSheet", [NullString]::Value)); $c = [L]::Seen((Toast)); Say "toast-$look-beside" (Grab)
  Check ($c -and $p -and ((Cards) -match "^cards [123]") -and ($c[2] -le $p[0] -or $p[2] -le $c[0])) "${look}: beside an open panel, not under it: cards $c, panel $p"
  With-Win 0x41; Start-Sleep -Milliseconds 800; $all = Cards; $f = [L]::GetForegroundWindow(); $s = [L]::Seen($f); Check ($s[0] -gt -10000 -or $s[0] -eq -32000) "${look}: the panel closed, the keyboard is not with a window out of sight: $f at $s"; $area.X = [Math]::Max(0, [L]::Seen((Toast))[0] - 120)
  Press-At (Zone $all "Field"); Start-Sleep -Milliseconds 500; Check ([L]::GetForegroundWindow() -eq (Toast)) "${look}: the line has the keyboard"; [Windows.Forms.SendKeys]::SendWait("yes, four"); Start-Sleep -Milliseconds 400
  $all = Cards; Check (@($all | Where-Object { $_ -match "typed yes, four" }).Count -eq 1) "${look}: the line takes what is written"
  $shot = Grab; Say "toast-$look-written" $shot.Clone($area, $shot.PixelFormat)
  [Windows.Forms.SendKeys]::SendWait("{ENTER}"); foreach ($n in 1..20) { Start-Sleep -Milliseconds 250; if (Test-Path $heard) { break } }
  $h = "$(Get-Content $heard -ErrorAction SilentlyContinue)"; Check ($h -match "Dockt.Test \| send \| answer=yes, four") "${look}: Enter sends it to the program: $h ($(Get-Content "$env:DOCKT_FOLDER\answered.txt" -ErrorAction SilentlyContinue))"
  Start-Sleep -Milliseconds 500; $all = Cards; Check (-not ($all -match "Messages \| Sara")) "${look}: answered, it is gone"
  Press-At (Zone $all "Code"); Start-Sleep -Milliseconds 400; Check ((Get-Clipboard) -eq "482913") "${look}: the code is copied: $(Get-Clipboard)"
  [L]::SetCursorPos(300, 500) | Out-Null; Start-Sleep 9; Check ((Cards) -match "^cards [01]") "${look}: they leave by themselves: $(@(Cards)[0])"
  Stop-Dockt
}
# What this program cannot answer stays with Windows: an alarm, and buttons of a program that does not listen from outside.
Start-Dockt; $alarm = '<toast scenario="alarm"><visual><binding template="ToastGeneric"><text>Wake up</text></binding></visual><actions><action content="Snooze" arguments="snooze" activationType="system"/></actions></toast>'
Send $alarm; Start-Sleep 1; Check ((Cards) -match "^cards 0") "an alarm stays with Windows"
Send ($talk.Replace("Sara", "Omar")) '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'; Start-Sleep 1; Check ((Cards) -match "^cards 0") "buttons that only Windows can hand on stay with Windows"
# The bar of Windows, brought up by something else than the keys this program takes: it goes and ours comes.
[L]::keybd_event(0xAF, 0, 0, [UIntPtr]0x446F636B); [L]::keybd_event(0xAF, 0, 2, [UIntPtr]0x446F636B); Start-Sleep -Milliseconds 900; $t = Told; Check ($t.visible -eq "1") "a sound changed elsewhere shows here too: $($t.visible) $($t.kind)"; $shot = Grab; Say "pop-elsewhere" $shot
Stop-Dockt; Start-Process $Exe "--notes" -Wait; Get-Content "$env:DOCKT_FOLDER\notes.txt"
Get-Process own-ear -ErrorAction SilentlyContinue | Stop-Process -Force
# Switched off, the keys are Windows' own again.
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=0`r`nlook=Liquid Glass`r`ndock=1`r`npops=0`r`n"); Start-Dockt
Fast 0xAF; Start-Sleep -Milliseconds 500; $t = Told; Check ($t.visible -eq "0") "switched off, Dockt leaves the key to Windows"
Stop-Dockt
"$fails failed"
exit $(if ($fails) { 1 } else { 0 })
