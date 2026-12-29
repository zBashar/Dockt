# Both ends of the dock are each other's mirror: whole, with their round corners and their line, in every style, with few
# and with many programs, and while programs come and go.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  static int Far(byte[] b, int i, int j) { return Math.Abs(b[i] - b[j]) + Math.Abs(b[i + 1] - b[j + 1]) + Math.Abs(b[i + 2] - b[j + 2]); }
  // Where the dock begins and ends, and how far its two ends differ, point by point, at their worst twenty points.
  public static int[] Ends(byte[] b, int stride, int w, int h) {
    int l = -1, r = -1; for (int x = w / 5; x < w && l < 0; x++) for (int y = 0; y < h; y++) if (Far(b, y * stride + x * 4, y * stride) > 24) { l = x; break; }
    for (int x = w * 4 / 5; x >= 0 && r < 0; x--) for (int y = 0; y < h; y++) if (Far(b, y * stride + x * 4, y * stride) > 24) { r = x; break; }
    if (l < 0 || r - l < 60) return new int[] { l, r, 9999 };
    int best = 9999; for (int s = -1; s <= 1; s++) { var all = new System.Collections.Generic.List<int>(); for (int y = 0; y < h; y++) for (int k = 0; k < 7; k++) { int u = l + k, v = r + s - k; if (v < 0 || v >= w) continue; all.Add(Far(b, y * stride + u * 4, y * stride + v * 4)); } all.Sort(); int n = 0; for (int i = all.Count - 20; i < all.Count; i++) n += all[i]; best = Math.Min(best, n / 20); } return new int[] { l, r, best };
  }
}
"@
[L]::SetProcessDPIAware() | Out-Null; $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$paper = New-Object Drawing.Bitmap $screen.Width, $screen.Height; $g = [Drawing.Graphics]::FromImage($paper); $g.Clear([Drawing.Color]::FromArgb(24, 70, 84)); $g.Dispose(); $paper.Save("$PWD\plain.bmp", [Drawing.Imaging.ImageFormat]::Bmp); [L]::SystemParametersInfoW(20, 0, "$PWD\plain.bmp", 3) | Out-Null
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; (New-Object -ComObject Shell.Application).MinimizeAll()
$H = 84; $b = New-Object Drawing.Bitmap $screen.Width, $H, ([Drawing.Imaging.PixelFormat]::Format32bppRgb); $g = [Drawing.Graphics]::FromImage($b); $area = New-Object Drawing.Rectangle 0, 0, $screen.Width, $H; $all = New-Object byte[] ($screen.Width * 4 * $H)
function Ends { $g.CopyFromScreen(0, ($screen.Height - $H), 0, 0, $b.Size); $d = $b.LockBits($area, 1, $b.PixelFormat); [Runtime.InteropServices.Marshal]::Copy($d.Scan0, $all, 0, $all.Length); $b.UnlockBits($d); , [L]::Ends($all, $d.Stride, $screen.Width, $H) }
function Say($name, $e) { $out = New-Object Drawing.Bitmap 480, ($H * 4); $p = [Drawing.Graphics]::FromImage($out); $p.InterpolationMode = "NearestNeighbor"; $p.PixelOffsetMode = "Half"; $p.DrawImage($b, (New-Object Drawing.Rectangle 0, 0, 236, ($H * 4)), (New-Object Drawing.Rectangle ($e[0] - 4), 0, 59, $H), "Pixel"); $p.DrawImage($b, (New-Object Drawing.Rectangle 244, 0, 236, ($H * 4)), (New-Object Drawing.Rectangle ($e[1] - 54), 0, 59, $H), "Pixel"); $m = New-Object IO.MemoryStream; $out.Save($m, [Drawing.Imaging.ImageFormat]::Png); "LOOK $($name -replace '\W+', '-') " + ([Convert]::ToBase64String($m.ToArray()) -replace "(.{40})", '$1.'); $p.Dispose(); $out.Dispose() }
# Two styles are not mirrors by their own design, and were looked at: Liquid Glass has its light from the upper left, and
# Kashkool throws its hard shadow to the right. What they may differ by; 338, whose end was cut, lies above it in glass.
$may = @{ "Liquid Glass" = 130; "Kashkool" = 690 }
$fails = 0; $env:DOCKT_QUIET = "1"; $env:KASHKOOL_STYLE = "$PWD\ends-style"; New-Item -ItemType Directory -Force $env:KASHKOOL_STYLE | Out-Null
$form = 'Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = "Program NAME"; $f.StartPosition = "Manual"; $f.Location = New-Object Drawing.Point 100, 100; [void]$f.ShowDialog()'
$apps = "charmap", "mspaint", "notepad"
foreach ($turn in @(@($Old, "before"), @($Exe, "now")) | Where-Object { $_[0] }) {
  foreach ($style in "Windows", "Mac", "Liquid Glass", "Aero", "Clear", "Linux", "Kashkool", "Frosted") {
    $env:DOCKT_FOLDER = "$PWD\ends-$($turn[1])$($style -replace ' ')"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
    [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=$style`r`ndock=1`r`ndark=1`r`ncursors=0`r`ntile_used=1`r`n"); [L]::SetCursorPos(200, 400) | Out-Null; Start-Process $turn[0]; Start-Sleep 7
    $said = @(); $worst = 0; $opened = @(); $steps = 0; $open = $apps | Select-Object -First $(if ($turn[1] -eq "now") { 3 } else { 1 })
    foreach ($n in 0..$open.Count) {
      if ($n) { $opened += Start-Process $open[$n - 1] -PassThru -WindowStyle Minimized; $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt 1800) { $e = Ends; if ($e[2] -gt $steps) { $steps = $e[2]; if ($turn[1] -eq "now" -and $steps -gt 100 -and -not $may[$style]) { Say "moving $style" $e } } }; Start-Sleep -Milliseconds 700 }
      $e = Ends; $said += "$($e[1] - $e[0] + 1) wide: $($e[2])"; if ($n -eq 0 -or $e[2] -gt [Math]::Max($worst, 60)) { Say "$($turn[1]) $style $n" $e }; $worst = [Math]::Max($worst, $e[2])
    }
    $opened | ForEach-Object { Stop-Process $_.Id -Force -ErrorAction SilentlyContinue }; $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt 1500) { $e = Ends; $steps = [Math]::Max($steps, $e[2]) }
    $line = "$($turn[1]), ${style}: $($said -join '; '); at most $steps while programs come and go"
    if ($worst -le $(if ($may[$style]) { $may[$style] } else { 60 })) { "ok      $line" } elseif ($turn[1] -eq "now") { "FAILED  $line"; $fails++ } else { "        $line" }
    [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 2; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force
  }
}
"$fails failed"; if ($fails) { exit 1 }
