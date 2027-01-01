# A line pulled between a program that takes 50 to 150 ms for every new size (a stand-in for a drawing program) and a
# browser. One row of the screen is looked at all the while: how wide the ground shows between the two, and at the edges.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$inner = @("System.Private.Windows.Core", "System.Private.Windows.GdiPlus" | ForEach-Object { "$PSHOME\$_.dll" } | Where-Object { Test-Path $_ })
Add-Type -ReferencedAssemblies (@("System.Drawing.Common", "System.Drawing.Primitives", "System.Collections", "System.Runtime", "System.Threading", "System.Threading.Thread", "System.Windows.Forms") + $inner) @"
using System; using System.Drawing; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Threading;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll")] public static extern bool SetSysColors(int n, int[] i, int[] c);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int s);
  public static int[] Seen(IntPtr h) { R r; DwmGetWindowAttribute(h, 9, out r, 16); return new int[] { r.l, r.t, r.r, r.b }; }
  static bool Ground(Color c) { return c.B > 200 && c.R < 40 && c.G < 40; }
  // Pulls the line to and fro and looks at the row meanwhile. For each look: ground between the windows, at the left, at the right.
  public static List<int[]> Pull(int x, int y, int row, int wide, int far, int time) {
    var all = new List<int[]>(); var w = System.Diagnostics.Stopwatch.StartNew(); bool done = false;
    var eye = new Thread(() => { using (var b = new Bitmap(wide, 1)) using (var g = Graphics.FromImage(b)) while (!done) {
      g.CopyFromScreen(0, row, 0, 0, new Size(wide, 1)); int left = 0, right = 0, most = 0, run = 0, line = -1;
      while (left < wide && Ground(b.GetPixel(left, 0))) left++; while (right < wide - left && Ground(b.GetPixel(wide - 1 - right, 0))) right++;
      for (int i = left; i < wide - right; i++) { if (Ground(b.GetPixel(i, 0))) { run++; if (run > most) { most = run; line = i; } } else run = 0; }
      all.Add(new int[] { (int)w.ElapsedMilliseconds, most, left, right, line }); Thread.Sleep(4); } }); eye.Start();
    SetCursorPos(x, y); Thread.Sleep(300); mouse_event(2, 0, 0, 0, IntPtr.Zero); Thread.Sleep(80);
    while (w.ElapsedMilliseconds < time) { SetCursorPos(x + (int)(far * Math.Sin((w.ElapsedMilliseconds - 380) / 420.0)), y); Thread.Sleep(6); }
    mouse_event(4, 0, 0, 0, IntPtr.Zero); Thread.Sleep(900); done = true; eye.Join(); return all;
  }
}
"@
[L]::SetProcessDPIAware() | Out-Null; $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
[L]::SystemParametersInfoW(20, 0, "", 3) | Out-Null; [L]::SetSysColors(1, @(1), @(0xFF0000)) | Out-Null
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
$heavy = 'Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = "Heavy"; $f.BackColor = "Khaki"; $f.StartPosition = "Manual"; $f.Bounds = New-Object Drawing.Rectangle 60, 120, 480, 460; $d = New-Object Random 7; $f.Add_Resize({ [Threading.Thread]::Sleep($d.Next(50, 150)) }); [void]$f.ShowDialog()'
Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($heavy)))
[IO.File]::WriteAllText("$PWD\page.html", "<!doctype html><title>DUNE Notes</title><body style='margin:0;padding:30px;background:#eee;font:16px Segoe UI'>$('<p>Beans arrive on Tuesday. The new bags for DUNE are printed and the shop opens at eight.</p>' * 40)</body>")
Start-Process "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe" "--app=file:///$("$PWD\page.html" -replace '\\', '/')", "--user-data-dir=$PWD\edge", "--no-first-run", "--no-default-browser-check", "--window-size=460,460", "--window-position=560,120"
foreach ($n in 1..80) { if ([L]::FindWindowW([NullString]::Value, "DUNE Notes") -ne [IntPtr]::Zero -and [L]::FindWindowW([NullString]::Value, "Heavy") -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 }; Start-Sleep 4
$env:DOCKT_QUIET = "1"; $env:KASHKOOL_STYLE = "$PWD\heavy-style"; New-Item -ItemType Directory -Force $env:KASHKOOL_STYLE | Out-Null; $fails = 0
function With($file, $what, $check) {
  $env:DOCKT_FOLDER = "$PWD\heavy-$([Guid]::NewGuid().ToString('N').Substring(0, 6))"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndock=1`r`ntiling=1`r`nlayout=6`r`ntile_used=1`r`n"); Start-Process $file; Start-Sleep 12
  $a = [L]::Seen([L]::FindWindowW([NullString]::Value, "Heavy")); $b = [L]::Seen([L]::FindWindowW([NullString]::Value, "DUNE Notes")); if ($a[0] -gt $b[0]) { $a, $b = $b, $a }
  $b2 = New-Object Drawing.Bitmap $screen.Width, $screen.Height; $g2 = [Drawing.Graphics]::FromImage($b2); $g2.CopyFromScreen(0, 0, 0, 0, $b2.Size); $g2.Dispose(); $m2 = New-Object IO.MemoryStream; $b2.Save($m2, [Drawing.Imaging.ImageFormat]::Jpeg); "LOOK heavy-$what " + [Convert]::ToBase64String($m2.ToArray())
  "$what  the two lie at $a and $b"; $line = [int](($a[2] + $b[0]) / 2); $row = [int](($a[1] + $a[3]) / 2) + 90
  $seen = [L]::Pull($line, ([int](($a[1] + $a[3]) / 2)), $row, $screen.Width, 170, 5600); $rest = $seen[0]
  $between = @($seen | ForEach-Object { $_[1] } | Sort-Object); $right = @($seen | ForEach-Object { $_[3] } | Sort-Object); $left = @($seen | ForEach-Object { $_[2] } | Sort-Object)
  $places = @(); foreach ($s in $seen) { if (-not $places.Count -or $places[-1][1] -ne $s[4]) { $places += , @($s[0], $s[4]) } }
  "wide  " + (@($seen | Where-Object { $_[1] -gt $rest[1] + 3 } | Select-Object -First 60 | ForEach-Object { "$($_[0]):$($_[1])@$($_[4])" }) -join " ")
  "places " + (@($places | Select-Object -First 120 | ForEach-Object { "$($_[0]):$($_[1])" }) -join " "); "bare " + (@($seen | Where-Object { $_[2] -gt $rest[2] + 3 -or $_[3] -gt $rest[3] + 3 } | Select-Object -First 20 | ForEach-Object { "$($_[0]):$($_[2]),$($_[3])" }) -join " ")
  $gaps = @(for ($i = 1; $i -lt $places.Count; $i++) { $places[$i][0] - $places[$i - 1][0] }) | Where-Object { $_ -lt 700 } | Sort-Object
  if (-not $gaps.Count) { $gaps = @(0) }
  "line  {0,-8} at rest: between {1}, left {2}, right {3}.  Pulled: between at most {4} (usual {5}), left {6}, right {7}.  New places of the line {8}, usual {9} ms apart, longest {10}" -f $what, $rest[1], $rest[2], $rest[3], $between[-1], $between[[int]($between.Count / 2)], $left[-1], $right[-1], $places.Count, $gaps[[int]($gaps.Count / 2)], $gaps[-1]
  if ($check) {
    foreach ($t in @(($between[-1] -le $rest[1] + 3), "the gap never grows while the line is pulled"), @(($right[-1] -le $rest[3] + 3 -and $left[-1] -le $rest[2] + 3), "nothing shows at the edges of the screen")) { if ($t[0]) { "ok   $($t[1])" } else { "FAIL $($t[1])"; $script:fails++ } }
  }
  [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
}
if ($Old -and (Test-Path $Old)) { With $Old "before" $false }
With $Exe "now" $true
Get-Content "$env:DOCKT_FOLDER\stuck.txt" -TotalCount 260 -ErrorAction SilentlyContinue | ForEach-Object { "STUCK $_" }
"$fails failed"; exit $fails
