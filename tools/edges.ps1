# The edge of a panel travels with it: while Start and the notch's board open and close, their side and their foot look as
# they do at rest, in every style. Eight times as slow, over a plain desktop. First the version people have, then this one.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] m, uint f);
  public static int Size(int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsW(m, 0); }
  static int Off(byte[] p, int a, int b) { return Math.Max(Math.Abs(p[a] - p[b]), Math.Max(Math.Abs(p[a + 1] - p[b + 1]), Math.Abs(p[a + 2] - p[b + 2]))); }
  // Where the shape is: its left, right and lowest row, told from the plain desktop.
  public static int[] Shape(byte[] p, int w, int h, int middle) {
    int l = -1, r = -1, b = -1, y = 74, plain = (y * w + 300) * 4;
    for (int x = 300; x < middle; x++) if (Off(p, (y * w + x) * 4, plain) > 5) { l = x; break; }
    for (int x = w - 300; x > middle; x--) if (Off(p, (y * w + x) * 4, plain) > 5) { r = x; break; }
    if (l < 0 || r < 0) return new int[] { 0, 0, 0 };
    for (int v = h - 1; v > 60; v--) if (Off(p, (v * w + l + 60) * 4, plain) > 5 || Off(p, (v * w + r - 60) * 4, plain) > 5) { b = v; break; }
    return new int[] { l, r, b };
  }
  // The edge: rows (or columns) of points from the outside in, one after another.
  static List<int[]> Edge(byte[] p, int w, int[] s, bool foot, int deep) {
    var all = new List<int[]>();
    if (foot) { for (int x = s[0] + 40; x < s[1] - 40; x += 5) { var one = new int[deep]; for (int d = 0; d < deep; d++) one[d] = ((s[2] - d) * w + x) * 4; all.Add(one); } }
    else for (int y = 66; y < s[2] - 60; y += 5) foreach (bool far in new bool[] { false, true }) { var one = new int[deep]; for (int d = 0; d < deep; d++) one[d] = (y * w + (far ? s[1] - d : s[0] + d)) * 4; all.Add(one); }
    return all;
  }
  static double[] Usual(byte[] p, List<int[]> all, int deep) { var o = new double[deep * 3]; for (int d = 0; d < deep; d++) for (int c = 0; c < 3; c++) { var v = new List<int>(); foreach (var one in all) v.Add(p[one[d] + c]); v.Sort(); o[d * 3 + c] = v.Count == 0 ? 0 : v[v.Count / 2]; } return o; }
  // The line at the rim: the brightest of the outermost four rows of points. Half way between two rows it is spread over
  // both; the plain desktop shining through a missing one gives 113 at the most.
  public static double Rim(byte[] p, int[] s, int w, bool foot) {
    const int deep = 4; var a = Usual(p, Edge(p, w, s, foot, deep), deep); double best = 0;
    for (int d = 0; d < deep; d++) best = Math.Max(best, (a[d * 3] + a[d * 3 + 1] + a[d * 3 + 2]) / 3); return best;
  }
  // How far the edge of a picture is from the one at rest, in brightness: the mean over its depth of what most of it shows.
  public static double Far(byte[] now, int[] s, byte[] rest, int[] r, int w, bool foot) {
    const int deep = 12; var a = Usual(now, Edge(now, w, s, foot, deep), deep); var b = Usual(rest, Edge(rest, w, r, foot, deep), deep);
    double sum = 0; for (int i = 0; i < a.Length; i++) sum += Math.Abs(a[i] - b[i]); return sum / a.Length;
  }
}
"@
"size $([L]::Size(1920, 1080))"; Start-Sleep 3
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $middle = [int]($screen.Width / 2); "screen $screen"; $script:fails = 0; $high = [Math]::Min(760, $screen.Height - 60)
# A plain desktop, in a colour no style has.
$paper = New-Object Drawing.Bitmap 64, 64; $g = [Drawing.Graphics]::FromImage($paper); $g.Clear([Drawing.Color]::FromArgb(70, 120, 150)); $g.Dispose(); $paper.Save("$PWD\plain.bmp", [Drawing.Imaging.ImageFormat]::Bmp)
Set-ItemProperty "HKCU:\Control Panel\Desktop" WallpaperStyle 2; [L]::SystemParametersInfoW(20, 0, "$PWD\plain.bmp", 3) | Out-Null
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
$shot = New-Object Drawing.Bitmap $screen.Width, $high, ([Drawing.Imaging.PixelFormat]::Format32bppRgb); $pen = [Drawing.Graphics]::FromImage($shot); $area = New-Object Drawing.Rectangle 0, 0, $screen.Width, $high
function Take { $pen.CopyFromScreen(0, 0, 0, 0, $shot.Size); $d = $shot.LockBits($area, 1, $shot.PixelFormat); $o = New-Object byte[] ($d.Stride * $high); [Runtime.InteropServices.Marshal]::Copy($d.Scan0, $o, 0, $o.Length); $shot.UnlockBits($d); , $o }
function Say($name) { $m = New-Object IO.MemoryStream; $shot.Save($m, $jpeg, $null); "LOOK $($name -replace '\W+', '-') " + ([Convert]::ToBase64String($m.ToArray()) -replace "(.{40})", '$1.') }
function Mouse($x, $y) { [L]::SetCursorPos($x, $y) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero) }
function Win { [L]::keybd_event(0x5B, 0, 1, [IntPtr]::Zero); [L]::keybd_event(0x5B, 0, 3, [IntPtr]::Zero) }
# Follows a way of the panel and answers how far its edge was from the one at rest, at the worst of its middle part.
function Follow($what, $rest, $r, $name) {
  $foot = 0; $side = 0; $n = 0; $lost = 0; $full = @([L]::Rim($rest, $r, $screen.Width, $true), [L]::Rim($rest, $r, $screen.Width, $false)); $worst = @($full[0], $full[1]); $said = $false; $clock = [Diagnostics.Stopwatch]::StartNew()
  while ($clock.ElapsedMilliseconds -lt 4200) {
    $p = Take; $s = [L]::Shape($p, $screen.Width, $high, $middle); $part = $s[2] / $r[2]
    if ($s[2] -lt 190 -or $part -gt 0.93 -or $s[1] - $s[0] -lt 300) { continue }
    $n++; $foot = [Math]::Max($foot, [L]::Far($p, $s, $rest, $r, $screen.Width, $true)); $side = [Math]::Max($side, [L]::Far($p, $s, $rest, $r, $screen.Width, $false))
    $bad = $false
    foreach ($i in 0, 1) {
      $rim = [L]::Rim($p, $s, $screen.Width, ($i -eq 0)); if ([Math]::Abs($rim - $full[$i]) -gt [Math]::Abs($worst[$i] - $full[$i])) { $worst[$i] = $rim }
      # A bright line has to be there with nearly half of its strength; without one the rim stays as dark as it is.
      if ($full[$i] -gt 140) { if ($rim -lt 113 + 0.45 * ($full[$i] - 113)) { $bad = $true } } elseif ($rim -gt $full[$i] + 45) { $bad = $true }
    }
    if ($bad) { $lost++ }
    if (-not $said -and $part -gt 0.5 -and $part -lt 0.85) { $said = $true; $script:look = Say "$name $what" }
  }
  $script:line = "{0,-13} {1,-6} rim at the foot {2:0} of {3:0}, at the side {4:0} of {5:0}, missing in {6} of {7} pictures; foot {8:0.0} side {9:0.0}" -f $name, $what, $worst[0], $full[0], $worst[1], $full[1], $lost, $n, $foot, $side
  if ($n -lt 2) { $script:line += "  (too few)" }
  # Between two rows of points a line of one point is shared out to both, and the brighter half alone is too faint to
  # count: that is so in some pictures of every way. In all of them it was missing in the version before the edge travelled.
  $lost * 3 -le $n * 2 -and $n -ge 8
}
foreach ($turn in @(@($Old, "before"), @($Exe, "now")) | Where-Object { $_[0] }) {
  foreach ($style in "Windows", "Mac", "Liquid Glass", "Aero", "Clear", "Linux", "Kashkool", "Frosted") {
    $env:DOCKT_FOLDER = "$PWD\edges-$($turn[1])-$($style -replace ' ')"; $env:KASHKOOL_STYLE = "$PWD\edges-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; $env:DOCKT_SLOW = "8"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
    [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=$style`r`ndock=0`r`ndark=1`r`ncursors=0`r`ntile_used=1`r`n"); Mouse 200 600; Start-Process $turn[0]; Start-Sleep 14
    [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x8044, [IntPtr]0, [IntPtr]0) | Out-Null; Start-Sleep 8
    foreach ($panel in "Start", "board") {
      # Windows' own Start, should it have come, would lie over everything that follows: said, and put away.
      Get-Process StartMenuExperienceHost, SearchHost -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 2
      $open = { if ($panel -eq "Start") { Win } else { Mouse $middle 14 } }; $shut = { if ($panel -eq "Start") { Win } else { Mouse 200 ($high - 20) } }
      & $open; Start-Sleep 7; $rest = Take; $r = [L]::Shape($rest, $screen.Width, $high, $middle); $look = Say "$($turn[1]) $style $panel rest"; if ($turn[1] -eq "now" -or $style -eq "Aero") { $look }
      "        $($turn[1]) $style $panel at rest: $($r -join ' ')"
      foreach ($way in "closes", "opens") {
        if ($way -eq "closes") { & $shut } else { Start-Sleep 3; & $open }
        $ok = Follow "$panel $way" $rest $r "$($turn[1]) $style"
        if ($turn[1] -eq "before") { "        $line" } elseif ($ok) { "ok      $line" } else { "FAILED  $line"; $script:fails++ }
        if (-not $ok -or $turn[1] -eq "now") { $look }
      }
      & $shut; Start-Sleep 5
    }
    [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
  }
}
"$fails failed"; if ($fails) { exit 1 }
