# Nothing of Dockt flickers: in every style the notch, its board, Start and the dock are watched at rest, while they open
# and close and while the style changes, over a wallpaper that moves and on two screens. A place that gets lighter and is
# as before a picture later (or the other way round) has flickered. The version people have first, then this one.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Collections.Generic; using System.Diagnostics;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr o);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, byte[] m, IntPtr h, uint f, IntPtr l);
  [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr d);
  [DllImport("gdi32.dll")] static extern IntPtr CreateDIBSection(IntPtr d, byte[] about, uint how, out IntPtr bits, IntPtr s, uint o);
  [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr d, IntPtr o);
  [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr o);
  [DllImport("gdi32.dll")] static extern bool BitBlt(IntPtr d, int x, int y, int w, int h, IntPtr s, int l, int t, uint how);
  [DllImport("dwmapi.dll")] static extern int DwmFlush();
  public static int Size(string d, int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsExW(d, m, IntPtr.Zero, 1, IntPtr.Zero); }
  // What was seen: the pictures, the moments a place flickered in, and the three pictures of the worst of them.
  public static int Frames, Flickers, Worst, Spots; public static string When; public static byte[][] Kept; public static int W, H;
  const int B = 12;
  // Watches a part of the screen for so long. How light every small square is, picture after picture: there and back
  // again within one picture, on a whole group of squares, is a flicker.
  public static void Watch(int l, int t, int w, int h, int ms) {
    W = w; H = h; Frames = Flickers = Worst = Spots = 0; When = ""; Kept = null; var screen = GetDC(IntPtr.Zero); var dc = CreateCompatibleDC(screen); IntPtr bits; var about = new byte[40]; about[0] = 40; BitConverter.GetBytes(w).CopyTo(about, 4); BitConverter.GetBytes(-h).CopyTo(about, 8); about[12] = 1; about[14] = 32;
    var map = CreateDIBSection(dc, about, 0, out bits, IntPtr.Zero, 0); SelectObject(dc, map);
    int nx = w / B, ny = h / B; var means = new List<float[]>(); var pics = new List<byte[]>(); var clock = Stopwatch.StartNew();
    while (clock.ElapsedMilliseconds < ms) {
      DwmFlush(); BitBlt(dc, 0, 0, w, h, screen, l, t, 0x40CC0020); var p = new byte[w * h * 4]; Marshal.Copy(bits, p, 0, p.Length); Frames++;
      var m = new float[nx * ny]; for (int y = 0; y < ny; y++) for (int x = 0; x < nx; x++) { int s = 0; for (int v = 0; v < B; v += 2) for (int u = 0; u < B; u += 2) { int i = ((y * B + v) * w + x * B + u) * 4; s += p[i] + p[i + 1] * 2 + p[i + 2]; } m[y * nx + x] = s / (float)(B * B / 4 * 4); }
      // The same picture taken twice says nothing.
      if (means.Count > 0) { bool same = true; var q = means[means.Count - 1]; for (int i = 0; i < m.Length && same; i++) same = Math.Abs(q[i] - m[i]) < 0.02; if (same) continue; }
      means.Add(m); pics.Add(p); if (means.Count > 3) { means.RemoveAt(0); pics.RemoveAt(0); } if (means.Count < 3) continue;
      int n = 0; float top = 0; for (int i = 0; i < m.Length; i++) { float a = means[1][i] - means[0][i], b = means[2][i] - means[1][i], c = means[2][i] - means[0][i]; if (a * b < 0 && Math.Abs(a) > 7 && Math.Abs(b) > 7 && Math.Abs(c) < Math.Min(Math.Abs(a), Math.Abs(b)) * 0.6f) { n++; top = Math.Max(top, Math.Abs(a)); } }
      if (n >= 8) { Flickers++; When += clock.ElapsedMilliseconds + " "; if (n > Spots) { Spots = n; Worst = (int)top; Kept = pics.ToArray(); } }
    }
    DeleteObject(dc); DeleteObject(map);
  }
}
"@
[L]::SetProcessDPIAware() | Out-Null
. "$PSScriptRoot\second.ps1"
$nul = [NullString]::Value; $none = [IntPtr]::Zero; $script:fails = 0
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
"sizes: $([L]::Size($other.DeviceName, 1920, 1080)) $([L]::Size([Windows.Forms.Screen]::PrimaryScreen.DeviceName, 1920, 1080))"; Start-Sleep 5
$code = [Windows.Forms.Screen].GetField("s_screens", "NonPublic,Static"); if ($code) { $code.SetValue($null, $null) }
$screens = [Windows.Forms.Screen]::AllScreens | Sort-Object { -not $_.Primary } | ForEach-Object { , $_.Bounds }; $one = $screens[0]; $two = $screens[1]; $whole = [Windows.Forms.SystemInformation]::VirtualScreen; "first $one, second $two"
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
# A program that draws the wallpaper itself, a window per screen behind the icons: soft bands of light that drift.
$o = $none; [L]::SendMessageTimeoutW([L]::FindWindowW("Progman", $nul), 0x052C, [IntPtr]13, [IntPtr]1, 0, 1000, [ref]$o) | Out-Null; Start-Sleep 1
$list = ($screens | ForEach-Object { "$($_.Left - $whole.Left),$($_.Top - $whole.Top),$($_.Width),$($_.Height)" }) -join ";"
[IO.File]::WriteAllText("$PWD\bands.ps1", @"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing 'using System; using System.Drawing; using System.Windows.Forms; using System.Runtime.InteropServices; public class Bands : Form { int at; Bitmap b; [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string n); [DllImport("user32.dll")] public static extern IntPtr SetParent(IntPtr h, IntPtr p); [DllImport("user32.dll")] public static extern IntPtr SetWindowLongPtrW(IntPtr h, int i, IntPtr v); [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
public Bands(int w, int h) { FormBorderStyle = FormBorderStyle.None; ShowInTaskbar = false; DoubleBuffered = true; b = new Bitmap(1200, h); using (var g = Graphics.FromImage(b)) for (int x = 0; x < 1200; x++) { double v = Math.Sin(x * Math.PI / 300) * 0.5 + 0.5; using (var p = new Pen(Color.FromArgb((int)(20 + 200 * v), (int)(40 + 120 * v), (int)(90 + 140 * v)))) g.DrawLine(p, x, 0, x, h); } var t = new Timer(); t.Interval = 33; t.Tick += (s, e) => { at = (at + 3) % 1200; Invalidate(); }; t.Start(); }
protected override void OnPaintBackground(PaintEventArgs e) { } protected override void OnPaint(PaintEventArgs e) { for (int x = -at; x < Width; x += 1200) e.Graphics.DrawImageUnscaled(b, x, 0); } }'
`$nul = [NullString]::Value; `$p = [Bands]::FindWindowW('Progman', `$nul); `$w = [Bands]::FindWindowExW(`$p, [IntPtr]::Zero, 'WorkerW', `$nul); if (`$w -eq [IntPtr]::Zero) { `$a = [IntPtr]::Zero; while ((`$a = [Bands]::FindWindowExW([IntPtr]::Zero, `$a, 'WorkerW', `$nul)) -ne [IntPtr]::Zero) { if ([Bands]::FindWindowExW(`$a, [IntPtr]::Zero, 'SHELLDLL_DefView', `$nul) -ne [IntPtr]::Zero) { `$w = [Bands]::FindWindowExW([IntPtr]::Zero, `$a, 'WorkerW', `$nul) } } }
`$all = foreach (`$s in '$list'.Split(';')) { `$n = [int[]]`$s.Split(','); `$f = New-Object Bands `$n[2], `$n[3]; `$f.Show(); [void][Bands]::SetWindowLongPtrW(`$f.Handle, -16, [IntPtr]0x50000000); [void][Bands]::SetParent(`$f.Handle, `$w); [void][Bands]::SetWindowPos(`$f.Handle, [IntPtr]::Zero, `$n[0], `$n[1], `$n[2], `$n[3], 0x0070); `$f }
[Windows.Forms.Application]::Run()
"@)
$bands = Start-Process powershell "-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", "$PWD\bands.ps1" -PassThru; Start-Sleep 7
function Mouse($x, $y) { [L]::SetCursorPos($x, $y) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none) }
function Win { [L]::keybd_event(0x5B, 0, 1, $none); [L]::keybd_event(0x5B, 0, 3, $none) }
# The three pictures beside each other: before, the moment itself, after.
function Say($name) { if (-not [L]::Kept) { return }; $w = [L]::W; $h = [L]::H; $s = New-Object Drawing.Bitmap ($w * 3), $h, ([Drawing.Imaging.PixelFormat]::Format32bppRgb)
  foreach ($k in 0..2) { $d = $s.LockBits((New-Object Drawing.Rectangle ($w * $k), 0, $w, $h), 2, $s.PixelFormat); for ($y = 0; $y -lt $h; $y++) { [Runtime.InteropServices.Marshal]::Copy([L]::Kept[$k], $y * $w * 4, [IntPtr]::Add($d.Scan0, $y * $d.Stride), $w * 4) }; $s.UnlockBits($d) }
  $c = New-Object Drawing.Bitmap $s, 1800, ([int](600 * $h / $w)); $m = New-Object IO.MemoryStream; $c.Save($m, $jpeg, $null); "LOOK $($name -replace '\W+', '-') " + ([Convert]::ToBase64String($m.ToArray()) -replace "(.{40})", '$1.'); $c.Dispose(); $s.Dispose() }
$middle = $one.Left + [int]($one.Width / 2); $board = @(($middle - 480), $one.Top, 960, 700); $dock = @(($middle - 480), ($one.Bottom - 110), 960, 110); $far = @(($two.Left + [int]($two.Width / 2) - 300), $two.Top, 600, 120)
function Look-At($what, $part, $ms) {
  [L]::Watch($part[0], $part[1], $part[2], $part[3], $ms); $line = "{0,-7} {1,-13} {2,-16} flickers {3,3}, at most {4,4} squares by {5,3}, {6} pictures  {7}" -f $turn[1], $style, $what, [L]::Flickers, [L]::Spots, [L]::Worst, [L]::Frames, ([L]::When.Trim() -split " " | Select-Object -First 12) -join " "
  if (-not [L]::Flickers) { "ok      $line" } elseif ($turn[1] -eq "now") { "FAILED  $line"; $script:fails++ } else { "        $line" }
  if ([L]::Flickers) { Say "$($turn[1]) $style $what" }
}
foreach ($turn in @(@($Old, "before"), @($Exe, "now")) | Where-Object { $_[0] }) {
  foreach ($style in "Windows", "Mac", "Aero", "Frosted", "Liquid Glass", "Clear", "Linux", "Kashkool") {
    $env:DOCKT_FOLDER = "$PWD\flicker-$($turn[1])-$($style -replace ' ')"; $env:KASHKOOL_STYLE = "$PWD\flicker-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
    $settings = "$env:DOCKT_FOLDER\settings.txt"; [IO.File]::WriteAllText($settings, "look=$style`r`ndock=1`r`ndark=1`r`ncursors=0`r`ntile_used=1`r`n"); Mouse ($one.Left + 200) ($one.Top + 600); Start-Process $turn[0]; Start-Sleep 12; $dockt = Get-Process Dockt | Select-Object -First 1
    [L]::PostMessageW([L]::FindWindowW("Dockt", $nul), 0x8044, [IntPtr]0, [IntPtr]0) | Out-Null; Start-Sleep 5
    $dockt.Refresh(); $cpu = $dockt.TotalProcessorTime.TotalMilliseconds; Start-Sleep 4; $dockt.Refresh(); "        $($turn[1]) $style works $([int](($dockt.TotalProcessorTime.TotalMilliseconds - $cpu) / 4)) thousandths of a second in each second at rest"
    Look-At "notch at rest" $board 3000; Look-At "dock at rest" $dock 3000; Look-At "other screen" $far 1500
    Mouse $middle ($one.Top + 14); Look-At "board opens" $board 1100; Start-Sleep 2; Look-At "board at rest" $board 3000
    Mouse ($one.Left + 200) ($one.Bottom - 200); Look-At "board closes" $board 1100; Start-Sleep 1
    Win; Look-At "Start opens" $board 1100; Start-Sleep 2; Look-At "Start at rest" $board 2500; Win; Look-At "Start closes" $board 1100; Start-Sleep 1
    [L]::PostMessageW([L]::FindWindowW("Dockt", $nul), 0x10, $none, $none) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
  }
}
Stop-Process $bands.Id -Force -ErrorAction SilentlyContinue
"$fails failed"; if ($fails) { exit 1 }
