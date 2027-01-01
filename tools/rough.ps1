# What a PC goes through in a week, in ten minutes: the desktop restarts, the screen takes other sizes and scales, the theme
# changes, a window is closed from outside. After each Dockt must be where it belongs. Pictures of every state.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] public static extern uint GetDpiForSystem();
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr o);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, byte[] m, IntPtr h, uint f, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  delegate bool E(IntPtr h, IntPtr l); [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(uint f, out uint p, out uint m);
  [DllImport("user32.dll")] static extern int QueryDisplayConfig(uint f, ref uint p, byte[] paths, ref uint m, byte[] modes, IntPtr t);
  [DllImport("user32.dll")] static extern int DisplayConfigGetDeviceInfo(byte[] b);
  [DllImport("user32.dll")] static extern int DisplayConfigSetDeviceInfo(byte[] b);
  public static int Size(int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsExW(null, m, IntPtr.Zero, 0, IntPtr.Zero); }
  static readonly int[] Steps = { 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500 };
  // The scale of the first screen, as the settings of Windows change it.
  public static string Scale(int percent) {
    uint p, m; GetDisplayConfigBufferSizes(2, out p, out m); var paths = new byte[72 * p]; var modes = new byte[64 * m]; int q = QueryDisplayConfig(2, ref p, paths, ref m, modes, IntPtr.Zero); if (q != 0) return "query " + q;
    var g = new byte[32]; BitConverter.GetBytes(-3).CopyTo(g, 0); BitConverter.GetBytes(32).CopyTo(g, 4); Array.Copy(paths, 0, g, 8, 12); int a = DisplayConfigGetDeviceInfo(g); int min = BitConverter.ToInt32(g, 20), cur = BitConverter.ToInt32(g, 24), max = BitConverter.ToInt32(g, 28);
    int want = Array.IndexOf(Steps, percent) + min; if (want > max) return "at most " + Steps[Math.Max(0, max - min)];
    var s = new byte[24]; BitConverter.GetBytes(-4).CopyTo(s, 0); BitConverter.GetBytes(24).CopyTo(s, 4); Array.Copy(paths, 0, s, 8, 12); BitConverter.GetBytes(want).CopyTo(s, 20); int b = DisplayConfigSetDeviceInfo(s); return b == 0 ? "ok" : "get " + a + " set " + b + " (" + min + "," + cur + "," + max + ")";
  }
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool i, int id); [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr h, uint code);
  public static string End(string id) { return TerminateProcess(OpenProcess(1, false, int.Parse(id)), 0xC0000409) ? "yes" : "no"; }
  public static string Ours() { var o = new List<string>(); EnumWindows((h, l) => { var c = new StringBuilder(99); GetClassNameW(h, c, 99); if (IsWindowVisible(h) && (c.ToString().StartsWith("Dockt") || c.ToString().Contains("TrayWnd"))) { R r; GetWindowRect(h, out r); o.Add(c + " " + r.l + "," + r.t + "," + r.r + "," + r.b); } return true; }, IntPtr.Zero); return string.Join("; ", o); }
}
"@
[void][W]::SetProcessDpiAwarenessContext([IntPtr]-4); [void][W]::SetThreadDpiAwarenessContext([IntPtr]-4)
$fails = 0; $nul = [NullString]::Value; $none = [IntPtr]::Zero; $jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
function Window($c) { [W]::FindWindowW($c, $nul) }
function Rect($c) { $r = New-Object W+R; [void][W]::GetWindowRect((Window $c), [ref]$r); $r }
function Mouse($x, $y) { [void][W]::SetCursorPos([int]$x, [int]$y); [W]::mouse_event(1, 1, 0, 0, $none) }
function Picture($name) { $w = [W]::GetSystemMetrics(0); $h = [W]::GetSystemMetrics(1); $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose(); $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $null); $b.Dispose(); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace "(.{40})", '$1.') }
# The dock's own words about where its signs are; the bar's state is what the windows say.
function Places($when) {
  $w = [W]::GetSystemMetrics(0); $h = [W]::GetSystemMetrics(1); $k = [W]::GetDpiForWindow((Window "DocktNotch")) / 96
  "$when, screen $w x $h at $k`: $([W]::Ours())"
  Check (@(Get-Process Dockt -ErrorAction SilentlyContinue).Count -ge 1) "${when}: Dockt runs"
  $n = Rect "DocktNotch"; $d = Rect "DocktDock"
  Check ([W]::IsWindowVisible((Window "DocktNotch")) -and [math]::Abs(($n.l + $n.r) / 2 - $w / 2) -le 3 -and $n.t -le 2) "${when}: the notch is at the top in the middle: $($n.l),$($n.t),$($n.r),$($n.b)"
  Check ([W]::IsWindowVisible((Window "DocktDock")) -and [math]::Abs(($d.l + $d.r) / 2 - $w / 2) -le 3 -and [math]::Abs($d.b - $h) -le 12) "${when}: the dock is at the foot in the middle: $($d.l),$($d.t),$($d.r),$($d.b)"
  $t = Rect "Shell_TrayWnd"; Check (-not [W]::IsWindowVisible((Window "Shell_TrayWnd")) -or $t.t -ge $h - 3) "${when}: Windows' taskbar is away: $($t.l),$($t.t),$($t.r),$($t.b)"
  $a = [Windows.Forms.SystemInformation]::WorkingArea; "work area $a"
}
function Pages($name, $all = $true) {
  Mouse 60 ([W]::GetSystemMetrics(1) / 2); Start-Sleep 1; Mouse ([W]::GetSystemMetrics(0) / 2) 10; Start-Sleep -Milliseconds 300; Mouse ([W]::GetSystemMetrics(0) / 2 + 5) 12; Start-Sleep 3; Picture "$name-notch"; Mouse 60 ([W]::GetSystemMetrics(1) / 2); Start-Sleep 2
  Start-Process $Exe "--search"; Start-Sleep 3; [Windows.Forms.SendKeys]::SendWait("docu"); Start-Sleep 2; Picture "$name-search"; [Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1; [Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
  if ($all) {
    [void][W]::PostMessageW((Window "DocktDock"), 0x8047, $none, $none); Start-Sleep 2; $item = (Get-Content "$env:DOCKT_FOLDER\dock.txt" -ErrorAction SilentlyContinue | Where-Object { $_ -match "^item (-?\d+) (-?\d+) Task" } | Select-Object -First 1) -split " "
    if ($item.Count -gt 3) { Mouse $item[1] $item[2]; Start-Sleep 2; Picture "$name-dock"; [W]::mouse_event(8, 0, 0, 0, $none); [W]::mouse_event(16, 0, 0, 0, $none); Start-Sleep 2; Picture "$name-menu"; [Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1; Mouse 60 400 }
    [void][W]::PostMessageW((Window "DocktEdit"), 0x803C, [IntPtr]3, $none); Start-Sleep 3; Picture "$name-settings"; [void][W]::PostMessageW((Window "DocktEdit"), 0x803C, [IntPtr]13, $none); Start-Sleep 2; Picture "$name-settings-desk"; [Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
  }
}
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2
"size $([W]::Size(1920, 1080))"; Start-Sleep 3
$env:DOCKT_FOLDER = "$PWD\rough"; $env:KASHKOOL_STYLE = "$PWD\rough-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`nlanguage=en`r`ntile_used=1`r`n"); [IO.File]::WriteAllText("$env:DOCKT_FOLDER\desk.txt", "calendar`t1400`t160`t1`r`nclock`t1400`t560`t1`r`ntodo`t60`t560`t1`r`n")
Start-Process $Exe; Start-Sleep 10; $first = @(Get-Process Dockt | ForEach-Object Id); Places "at first"; Picture "first"
$stood = (Get-Content "$env:DOCKT_FOLDER\desk.txt") -join " "; foreach ($s in @(1366, 768), @(1280, 720), @(1024, 768), @(2560, 1440), @(1920, 1080)) { "size $($s -join 'x'): $([W]::Size($s[0], $s[1]))"; Start-Sleep 5; Places "at $($s -join 'x')"; if ($s[0] -ne 1920) { Pages "size-$($s[0])" ($s[0] -lt 1400) } }
$now = (Get-Content "$env:DOCKT_FOLDER\desk.txt") -join " "; Check ($now -eq $stood) "the widgets stand where they stood before the screen changed: $stood / $now"
foreach ($p in 125, 150, 175, 100) { "scale ${p}: $([W]::Scale($p))"; Start-Sleep 6; Places "at $p percent"; if ($p -ne 100) { Pages "scale-$p" } }
"larger: $([W]::Size(2560, 1440)) $([W]::Scale(200))"; Start-Sleep 6; Places "at 200 percent"; Pages "scale-200"; "back: $([W]::Scale(100)) $([W]::Size(1920, 1080))"; Start-Sleep 6; Places "back at 100"
# The theme changes while it runs.
foreach ($light in 1, 0) { foreach ($n in "AppsUseLightTheme", "SystemUsesLightTheme") { Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" $n $light -Type DWord }; $o = $none; [void][W]::SendMessageTimeoutW([IntPtr]0xFFFF, 0x1A, $none, "ImmersiveColorSet", 2, 2000, [ref]$o); Start-Sleep 3; Picture "theme-$light" }
# The desktop of Windows restarts, twice; the second time while the notch is open.
foreach ($turn in 1, 2) {
  if ($turn -eq 2) { Mouse ([W]::GetSystemMetrics(0) / 2) 10; Start-Sleep 2 }
  Get-Process explorer | Stop-Process -Force; Start-Sleep 6; if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer }; Start-Sleep 12; Mouse 60 500; Start-Sleep 2
  Places "after the desktop restarted $turn"; Picture "explorer-$turn"
}
$live = Get-Content "$env:DOCKT_FOLDER\settings.txt" -Raw; [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "$live`r`nlive=moon`r`n"); [void][W]::PostMessageW((Window "Dockt"), 0x800B, $none, $none); Start-Sleep 5; Picture "live-before"; Get-Process explorer | Stop-Process -Force; Start-Sleep 6; if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer }; Start-Sleep 14; Picture "live-after"; [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", $live); [void][W]::PostMessageW((Window "Dockt"), 0x800B, $none, $none); Start-Sleep 3
Check (($first | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }).Count -eq $first.Count -or @($first | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }).Count -ge 1) "the same Dockt ran all the time"
# The graphics card is taken away and comes back: everything that stood still is painted anew.
function Grey { $w = [W]::GetSystemMetrics(0); $h = [W]::GetSystemMetrics(1); $b = New-Object Drawing.Bitmap 700, 90; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen([int]($w / 2 - 350), $h - 90, 0, 0, $b.Size); $o = for ($x = 5; $x -lt 700; $x += 9) { for ($y = 5; $y -lt 85; $y += 9) { $b.GetPixel($x, $y).ToArgb() } }; $g.Dispose(); $b.Dispose(); , $o }
function Alike($a, $b) { $n = 0; for ($i = 0; $i -lt $a.Count; $i++) { if ($a[$i] -ne $b[$i]) { $n++ } }; [int](100 * $n / $a.Count) }
Mouse 60 500; Start-Sleep 3; $rest = Grey; [void][W]::PostMessageW((Window "Dockt"), 0x809A, $none, $none); Start-Sleep 2; $d = Alike $rest (Grey); Check ($d -le 6) "the dock is there after the graphics card was taken away: $d percent of its points differ"; Picture "revived"; Pages "revived" $false
Get-Process dwm | Stop-Process -Force; Start-Sleep 12; "size $([W]::Size(1920, 1080))"; Start-Sleep 8; $d = Alike $rest (Grey); Check ($d -le 6) "the dock is there after the compositor restarted: $d percent of its points differ"; Places "after the compositor restarted"; Picture "dwm"; Pages "dwm" $false
# It stops on a fault of its own: a new one comes by itself.
function Owner { [uint32]$p = 0; [void][W]::GetWindowThreadProcessId((Window "DocktNotch"), [ref]$p); $p }
# The number of a process that ended can be given out again at once, so the moment it began counts too.
function Since($p) { (Get-Process -Id $p -ErrorAction SilentlyContinue).StartTime.Ticks }
$was = Owner; $then = Since $was; $ended = [W]::End("$was"); Start-Sleep 14; $now = Owner; Check ($was -and $now -and ($now -ne $was -or (Since $now) -ne $then)) "it comes back after a fault of its own: $was, $now, ended $ended"; Places "after a fault"
# It is ended from outside: the taskbar of Windows must come back by itself.
Get-Process Dockt | Sort-Object WorkingSet64 -Descending | Select-Object -First 1 | Stop-Process -Force; Start-Sleep 8; $h = [W]::GetSystemMetrics(1); $t = Rect "Shell_TrayWnd"; "after it was killed: $([W]::Ours())"; Check ([W]::IsWindowVisible((Window "Shell_TrayWnd")) -and $t.t -lt $h - 20) "Windows' taskbar comes back after Dockt was ended from outside"; Picture "killed"
Get-ChildItem $env:DOCKT_FOLDER -Recurse | Where-Object { $_.Name -match "crash|panic|error" } | ForEach-Object { "$($_.Name):"; Get-Content $_.FullName -TotalCount 30; $fails++ }
Get-WinEvent -FilterHashtable @{ LogName = "Application"; Id = 1000, 1002 } -MaxEvents 10 -ErrorAction SilentlyContinue | Where-Object { $_.Message -match "Dockt" } | ForEach-Object { "FAILED  $($_.Message)"; $fails++ }
Get-Content "$env:DOCKT_FOLDER\stuck.txt" -TotalCount 260 -ErrorAction SilentlyContinue | ForEach-Object { "STUCK $_" }
"$fails failed"; if ($fails) { exit 1 }
