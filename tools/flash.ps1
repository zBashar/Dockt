# While the line between two tiled windows is pulled by a window's own edge, both stay in sight: the picture of the desktop
# that covers the screen never lies over those of the windows, not for a moment. The version before must show the fault.
param([string]$Exe = ".\Dockt.exe", [string]$Old)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Diagnostics; using System.Text; using System.Threading; using System.Runtime.InteropServices;
public static class F {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SystemParametersInfoW(uint a, uint b, IntPtr c, uint d);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int n);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int r, int n);
  public static int[] Where(string n) { R r; DwmGetWindowAttribute(FindWindowW(null, n), 9, out r, 16); return new int[] { r.l, r.t, r.r, r.b }; }
  public static int Looks, Covered, Up, Moved, Still; public static int[] Parts, All; static volatile bool on; static Thread a;
  public static void Watch(int wide) {
    Looks = Covered = Up = Still = 0; var own = FindWindowW(null, "Two"); int had = -1; long at = 0; Parts = new int[24]; All = new int[24]; var t = Stopwatch.StartNew(); on = true;
    a = new Thread(() => { var s = new StringBuilder(64); while (on) { bool found = false, cover = false; EnumWindows((h, p) => { if (!IsWindowVisible(h)) return true; GetClassNameW(h, s, 64); if (s.ToString() != "DocktGlide") return true;
        int c; DwmGetWindowAttribute(h, 14, out c, 4); if (c != 0) return true; R r; GetWindowRect(h, out r); if (r.l < -9000) return true; found = true; cover = r.r - r.l >= wide; return false; }, IntPtr.Zero); R o; GetWindowRect(own, out o); long ms = t.ElapsedMilliseconds; if (o.r - o.l != had) { had = o.r - o.l; at = ms; } if (ms > 2000 && ms < 5500) Still = Math.Max(Still, (int)(ms - at)); Looks++; int q = Math.Min(23, (int)(t.ElapsedMilliseconds / 250)); All[q]++; if (found) { Up++; Parts[q]++; } if (cover) Covered++; } });
    a.Start();
  }
  public static void End() { on = false; a.Join(); }
}
"@
[F]::SetProcessDPIAware() | Out-Null; $nul = [NullString]::Value; $none = [IntPtr]::Zero; $fails = 0
function Check($good, $words) { if ($good) { "ok      $words" } else { "FAILED  $words"; $script:fails++ } }
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Set-DisplayResolution -Width 1920 -Height 1080 -Force -ErrorAction SilentlyContinue; Start-Sleep 3; (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
# A server only draws the outline of a window that is pulled; every other Windows shows the window itself.
"shows windows while they are pulled: $([F]::SystemParametersInfoW(0x25, 1, [IntPtr]::Zero, 3))"
$s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; "screen $s"
function Form($n) { $f = "$PWD\flash-$n.ps1"; [IO.File]::WriteAllText($f, "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$f = New-Object Windows.Forms.Form; `$f.Text = '$n'; `$f.ClientSize = New-Object Drawing.Size 700, 500; `$f.BackColor = 'Orange'; [void]`$f.ShowDialog()"); Start-Process powershell "-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", $f -PassThru }
function Go($x, $y) { [F]::SetCursorPos([int]$x, [int]$y) | Out-Null; [F]::mouse_event(1, 0, 0, 0, $none) }
# `$rest`: the hand rests in the gap first, so that the handle is there to pull; else it takes the window's own edge at once.
function Attempt($name, $exe, $rest, $carry) {
  $env:DOCKT_FOLDER = "$PWD\flash-$name"; $env:KASHKOOL_STYLE = "$PWD\flash-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ncursors=0`r`ntiling=1`r`ntile_used=1`r`n")
  Go 300 900; $p = Start-Process $exe -PassThru; Start-Sleep 8; $own = @(); foreach ($n in "One", "Two") { $own += Form $n; Start-Sleep 5 }
  $a = [F]::Where("One"); $b = [F]::Where("Two"); $l, $r = if ($a[0] -lt $b[0]) { $a, $b } else { $b, $a }; "${name}: left $l right $r" | Out-Host
  $x = $l[2] + 3; $y = [int](($l[1] + $l[3]) / 2) + 90; if ($rest) { Go $x $y; Start-Sleep -Milliseconds 900 } else { Go ($x - 200) $y; Start-Sleep -Milliseconds 400; Go $x $y; Start-Sleep -Milliseconds 40 }
  # Or a window is carried by its title over the other and back, again and again: the two change places each time.
  $far = -260; if ($carry) { $far = 600; $x = $l[0] + 220; $y = $l[1] + 14; Go $x $y; Start-Sleep -Milliseconds 400 }
  [F]::Watch($s.Width); [F]::mouse_event(2, 0, 0, 0, $none)
  foreach ($k in 1..360) { Go ($x + $far - $far * [Math]::Cos($k / $(if ($carry) { 26 } else { 12 }))) $y; Start-Sleep -Milliseconds 16; if ($carry -and $k % 40 -eq 0) { "carried: hand $([Windows.Forms.Cursor]::Position) One $([F]::Where("One")) Two $([F]::Where("Two"))" | Out-Host } }
  Go ($x - 150) $y; Start-Sleep -Milliseconds 300; [F]::mouse_event(4, 0, 0, 0, $none); Start-Sleep -Milliseconds 100; [F]::End(); Start-Sleep 1
  "${name}: looked $([F]::Looks) times, the pictures were up in $([F]::Up), the desktop lay over them in $([F]::Covered); the window itself kept one size for $([F]::Still) ms at the longest" | Out-Host
  "${name}: up in each quarter of a second, in percent: $((0..23 | Where-Object { [F]::All[$_] } | ForEach-Object { [int](100 * [F]::Parts[$_] / [F]::All[$_]) }) -join ' ')" | Out-Host
  $m = [F]::Where("One"); $n = [F]::Where("Two"); "${name}: afterwards $m and $n" | Out-Host
  [F]::Moved = [Math]::Min($m[2], $n[2]) - $l[2]
  $own | ForEach-Object { Stop-Process $_.Id -Force -ErrorAction SilentlyContinue }; [F]::PostMessageW([F]::FindWindowW("Dockt", $nul), 0x10, $none, $none) | Out-Null; if (-not $p.WaitForExit(4000)) { $p.Kill() }; Start-Sleep 1
  , @([F]::Up, [F]::Covered, [Math]::Abs([F]::Moved), @(0..23 | Where-Object { [F]::Parts[$_] -gt [F]::All[$_] / 2 }).Count, [F]::Still)
}
if ($Old) { $o = Attempt "before" $Old $false; Check ($o[1] -gt 0) "the version before shows the desktop over the windows: $($o[1])"; Check ($o[4] -gt 600) "and leaves the window behind its picture: $($o[4]) ms" }
foreach ($rest in $false, $true) {
  $how = if ($rest) { "handle" } else { "edge" }; $n = Attempt $how $Exe $rest; Check ($n[2] -gt 100) "${how}: the line went with the hand: $($n[2])"
  Check ($n[3] -ge 12) "${how}: the pictures are up while the line is pulled: $($n[3]) quarters of a second"; Check ($n[1] -eq 0) "${how}: and the desktop never lies over them: $($n[1])"
  Check ($n[4] -lt 350) "${how}: the window itself follows, not only its picture: at most $($n[4]) ms at one size"
}
$n = Attempt "carried" $Exe $false $true; Check ($n[3] -ge 12) "carried: the pictures are up: $($n[3]) quarters of a second"; Check ($n[1] -eq 0) "carried: the desktop never lies over the windows: $($n[1])"
"$fails failed"; if ($fails) { exit 1 }
