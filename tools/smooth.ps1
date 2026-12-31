# How long a window waits before it is put away, brought back and made large, with no Dockt, with the version people have
# and with this one, tiling off and on; and how much Dockt works in the second after.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("dwmapi.dll")] static extern int DwmFlush();
  [StructLayout(LayoutKind.Sequential)] struct A { public uint size; public int on; }
  [DllImport("user32.dll")] static extern bool SystemParametersInfoW(uint a, uint b, ref A c, uint d);
  // Windows' own movements on, as on everybody's PC; a server has them off.
  public static void Moves() { var a = new A { size = 8, on = 1 }; SystemParametersInfoW(0x49, 8, ref a, 2); }
  public static double Show(IntPtr h, int how) { var w = System.Diagnostics.Stopwatch.StartNew(); ShowWindow(h, how); return w.Elapsed.TotalMilliseconds; }
  // The pictures of the screen while it moves: the longest pause between two.
  public static double[] Pictures(int time) { var w = System.Diagnostics.Stopwatch.StartNew(); double last = 0, most = 0; int n = 0; while (w.ElapsedMilliseconds < time) { DwmFlush(); double t = w.Elapsed.TotalMilliseconds; if (n > 0 && t - last > most) most = t - last; last = t; n++; } return new double[] { n, most }; }
}
"@
[L]::Moves()
$code = 'Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = "Window N"; $f.StartPosition = "Manual"; $f.Bounds = New-Object Drawing.Rectangle X, 120, 640, 460; [void]$f.ShowDialog()'
foreach ($n in 1..6) { Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes(($code -creplace "\bN\b", "$n" -creplace "\bX\b", "$(40 * $n)")))) }
foreach ($n in 1..80) { if ([L]::FindWindowW([NullString]::Value, "Window 6") -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 }; Start-Sleep 3
$env:DOCKT_QUIET = "1"; $env:KASHKOOL_STYLE = "$PWD\smooth-style"; New-Item -ItemType Directory -Force $env:KASHKOOL_STYLE | Out-Null
function Try-It($what) {
  $h = [L]::FindWindowW([NullString]::Value, "Window 3"); $p = Get-Process Dockt -ErrorAction SilentlyContinue | Sort-Object WorkingSet64 -Descending | Select-Object -First 1
  foreach ($move in @(("put away", 6), ("brought back", 9), ("made large", 3), ("small again", 9))) {
    $waits = @(); $works = @(); $pause = @()
    foreach ($round in 1..6) {
      if ($move[0] -eq "brought back") { [L]::Show($h, 6) | Out-Null } elseif ($move[0] -eq "small again") { [L]::Show($h, 3) | Out-Null } else { [L]::Show($h, 9) | Out-Null }
      Start-Sleep -Milliseconds 900
      if ($p) { $p.Refresh(); $before = $p.TotalProcessorTime.TotalMilliseconds }
      $waits += [L]::Show($h, $move[1]); $pic = [L]::Pictures(700); $pause += $pic[1]
      if ($p) { $p.Refresh(); $works += $p.TotalProcessorTime.TotalMilliseconds - $before }
    }
    $mid = { param($a) $s = @($a | Sort-Object); if ($s.Count) { $s[[int][Math]::Floor($s.Count / 2)] } else { 0 } }
    "move  {0,-22} {1,-13} waits {2,6:0.0} ms (most {3,6:0.0})  Dockt works {4,5:0} ms  longest pause {5,5:0.0} ms" -f $what, $move[0], (& $mid $waits), ($waits | Measure-Object -Maximum).Maximum, (& $mid $works), (& $mid $pause)
  }
}
function With($file, $what, $more) {
  $env:DOCKT_FOLDER = "$PWD\smooth-$([Guid]::NewGuid().ToString('N').Substring(0, 6))"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Liquid Glass`r`ndock=1`r`n$more")
  Start-Process $file; Start-Sleep 9; Try-It $what
  [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3
  Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
}
Try-It "no Dockt"
if ($Old -and (Test-Path $Old)) { With $Old "before" ""; With $Old "before, tiling" "tiling=1`r`nlayout=0`r`n" }
With $Exe "now" ""; With $Exe "now, tiling" "tiling=1`r`nlayout=0`r`n"
