# The shadow somebody asks for lies round the notch and the dock on a plain wallpaper, goes when they go, catches no press,
# and nobody who did not ask has one.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public static class S {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(long p);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  public static string At(int x, int y) { var s = new StringBuilder(64); GetClassNameW(WindowFromPoint(((long)y << 32) | (uint)x), s, 64); return s.ToString(); }
  public static int Lying() { int n = 0; IntPtr h = IntPtr.Zero; while ((h = FindWindowExW(IntPtr.Zero, h, "DocktShade", null)) != IntPtr.Zero) if (IsWindowVisible(h)) n++; return n; }
  // How many points were plain wallpaper before and are darker now, between two heights, and the first of them.
  public static int[] Darker(byte[] a, byte[] b, int stride, int w, int from, int to) {
    int n = 0, fx = -1, fy = -1, most = 0;
    for (int y = from; y < to; y++) for (int x = 0; x < w; x++) { int i = y * stride + x * 4;
      if (Math.Abs(a[i] - 200) + Math.Abs(a[i + 1] - 170) + Math.Abs(a[i + 2] - 140) > 6) continue;
      int d = a[i + 1] - b[i + 1]; if (d < 8 || b[i] < b[i + 2]) continue; n++; if (d > most) { most = d; fx = x; fy = y; } }
    return new int[] { n, most, fx, fy };
  }
}
"@
[S]::SetProcessDPIAware() | Out-Null; $fails = 0; $nul = [NullString]::Value
function Check($good, $words) { if ($good) { "ok      $words" } else { "FAILED  $words"; $script:fails++ } }
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Set-DisplayResolution -Width 1920 -Height 1080 -Force -ErrorAction SilentlyContinue; Start-Sleep 3
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
$s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $W = $s.Width; $H = $s.Height; $mid = [int]($W / 2)
$wall = New-Object Drawing.Bitmap $W, $H; $g = [Drawing.Graphics]::FromImage($wall); $g.Clear([Drawing.Color]::FromArgb(140, 170, 200)); $wall.Save("$PWD\plain.bmp", [Drawing.Imaging.ImageFormat]::Bmp)
[S]::SystemParametersInfoW(20, 0, "$PWD\plain.bmp", 3) | Out-Null
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
$b = New-Object Drawing.Bitmap $W, $H; $g = [Drawing.Graphics]::FromImage($b); $rect = New-Object Drawing.Rectangle 0, 0, $W, $H
function Take($name) {
  $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $k = $b.LockBits($rect, "ReadOnly", "Format32bppArgb"); $all = New-Object byte[] ($k.Stride * $H); [Runtime.InteropServices.Marshal]::Copy($k.Scan0, $all, 0, $all.Length); $b.UnlockBits($k)
  if ($name) { $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $null); Write-Host ("LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace '(..)', '$1.')) }; , $all
}
$env:DOCKT_FOLDER = "$PWD\shade"; $env:KASHKOOL_STYLE = "$PWD\shade-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
function Begin($style, $more) {
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=$style`r`ndark=1`r`ndock=1`r`ncursors=0`r`nmade=name=Try;base=$style$more`r`n")
  [S]::SetCursorPos($mid, 600) | Out-Null; $script:p = Start-Process $Exe -PassThru; Start-Sleep 9
}
function End { $script:p.Kill(); $script:p.WaitForExit(); Get-Process Dockt -ErrorAction SilentlyContinue | Where-Object Path -eq (Resolve-Path $Exe).Path | Stop-Process -Force; Start-Sleep 2 }
foreach ($style in "Windows", "Frosted", "Clear", "Linux", "Kashkool") {
  "== $style"; Begin $style ""
  $rest = Take $null; Check ([S]::Lying() -eq 0) "nobody asked, nothing lies there"
  [S]::SetCursorPos($mid, 6) | Out-Null; Start-Sleep 2; $open = Take $null; End
  Begin $style ";shadow=2"
  $now = Take "$style-rest"; $top = [S]::Darker($rest, $now, $W * 4, $W, 0, 300); $low = [S]::Darker($rest, $now, $W * 4, $W, $H - 200, $H)
  Check ($top[0] -gt 300) "under the notch at rest: $top"; Check ($low[0] -gt 300) "round the dock: $low"
  if ($top[2] -ge 0) { $c = [S]::At($top[2], $top[3]); Check ($c -ne "DocktShade") "a press there meets $c" }
  $steps = @(); [S]::SetCursorPos($mid, 6) | Out-Null; foreach ($n in 1..10) { $t = [S]::Darker($open, (Take $null), $W * 4, $W, 0, 700); $steps += $t[0]; Start-Sleep -Milliseconds 30 }; "opening: $steps"
  Start-Sleep 2; $t = [S]::Darker($open, (Take "$style-open"), $W * 4, $W, 0, 700); Check ($t[0] -gt 1500) "round the open notch: $t"
  [S]::SetCursorPos($mid, 600) | Out-Null; Start-Sleep 3; $t = [S]::Darker($rest, (Take $null), $W * 4, $W, 0, 700); Check ([Math]::Abs($t[0] - $top[0]) -lt 200) "closed again, as it was: $t"
  Check ($script:p.HasExited -eq $false) "still running"; $was = $script:p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 5; $script:p.Refresh(); "work at rest in 5 s: $([int]($script:p.TotalProcessorTime.TotalMilliseconds - $was)) ms"
  End; Check ([S]::Lying() -eq 0) "nothing left behind"
}
"$fails failed"; if ($fails) { exit 1 }
