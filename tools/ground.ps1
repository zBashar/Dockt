# The desktop stands still while windows leave it and come back: on two screens, also of different sizes, every point of
# the wallpaper and the icons looks on the way as it does at rest. With a plain wallpaper, and with one of a program that
# lays a window per screen behind the icons.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text; using System.Collections.Generic;
public static class L {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] public struct S { public int w, h; }
  [StructLayout(LayoutKind.Sequential, Pack = 1)] public struct T { public int f; public R to; public R from; public byte o; public int v; public int c; }
  public delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string n);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint how);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetWindowLongPtrW(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr o);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, byte[] m, IntPtr h, uint f, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr CreateWindowExW(uint x, string c, string n, uint s, int l, int t, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr q);
  [DllImport("user32.dll")] public static extern bool DestroyWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("dwmapi.dll")] public static extern int DwmRegisterThumbnail(IntPtr d, IntPtr s, out IntPtr t);
  [DllImport("dwmapi.dll")] public static extern int DwmUnregisterThumbnail(IntPtr t);
  [DllImport("dwmapi.dll")] public static extern int DwmQueryThumbnailSourceSize(IntPtr t, out S s);
  [DllImport("dwmapi.dll")] public static extern int DwmUpdateThumbnailProperties(IntPtr t, ref T p);
  [DllImport("dwmapi.dll")] public static extern int DwmFlush();
  public static int Size(string d, int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsExW(d, m, IntPtr.Zero, 1, IntPtr.Zero); }
  static string Class(IntPtr h) { var s = new StringBuilder(99); GetClassNameW(h, s, 99); return s.ToString(); }
  static string Line(IntPtr h, string pad) { R r; GetWindowRect(h, out r); return pad + Class(h) + " " + r.l + "," + r.t + "," + r.r + "," + r.b + " visible " + IsWindowVisible(h) + " more " + GetWindowLongPtrW(h, -20).ToString("x"); }
  static void Under(IntPtr h, string pad, List<string> o) { for (var c = GetWindow(h, 5); c != IntPtr.Zero; c = GetWindow(c, 2)) { o.Add(Line(c, pad)); if (pad.Length < 9) Under(c, pad + "  ", o); } }
  public static List<IntPtr> Ground() { var o = new List<IntPtr>(); EnumWindows((h, l) => { var c = Class(h); if (IsWindowVisible(h) && (c == "Progman" || c == "WorkerW" || c == "DocktDesk" || c == "DocktLive")) o.Add(h); return true; }, IntPtr.Zero); return o; }
  // The windows the desktop is made of, and how large Windows says the picture of each is.
  public static string[] Tree() { var o = new List<string>(); var own = CreateWindowExW(0x08200088, "Static", "ask", 0x80000000, 0, 0, 9, 9, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
    foreach (var h in Ground()) { IntPtr t; S s = new S(); int code = DwmRegisterThumbnail(own, h, out t); if (code == 0) { DwmQueryThumbnailSourceSize(t, out s); DwmUnregisterThumbnail(t); } o.Add(Line(h, "") + " PICTURE " + s.w + "x" + s.h + " code " + code); Under(h, "  ", o); } DestroyWindow(own); return o.ToArray(); }
  // A picture of the desktop's own window laid over one screen, from this part of it.
  public static IntPtr Over(IntPtr of, int x, int y, int w, int h, int fl, int ft, int fr, int fb) { var own = CreateWindowExW(0x08200088, "Static", "over", 0x80000000, x, y, w, h, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); IntPtr n; DwmRegisterThumbnail(own, of, out n); var a = new T(); a.f = 1 | 2 | 4 | 8 | 16; a.to.r = w; a.to.b = h; a.from.l = fl; a.from.t = ft; a.from.r = fr; a.from.b = fb; a.o = 255; a.v = 1; DwmUpdateThumbnailProperties(n, ref a); ShowWindow(own, 4); for (int i = 0; i < 12; i++) DwmFlush(); return own; }
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(long p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint how);
  public static R At(int x, int y) { R r; GetWindowRect(GetAncestor(WindowFromPoint(((long)y << 32) | (uint)x), 2), out r); return r; }
  // The hand: down here, over there and back to there, and up.
  public static bool Holds; public static void Carry(int x, int y, int[] by) { Holds = true; new System.Threading.Thread(() => { SetCursorPos(x, y); System.Threading.Thread.Sleep(300); mouse_event(2, 0, 0, 0, IntPtr.Zero); System.Threading.Thread.Sleep(150); int u = x, v = y; for (int k = 0; k + 1 < by.Length; k += 2) { int a = x + by[k], b = y + by[k + 1]; for (int n = 1; n <= 40; n++) { SetCursorPos(u + (a - u) * n / 40, v + (b - v) * n / 40); System.Threading.Thread.Sleep(12); } u = a; v = b; System.Threading.Thread.Sleep(500); } mouse_event(4, 0, 0, 0, IntPtr.Zero); System.Threading.Thread.Sleep(900); Holds = false; }).Start(); }
  // Every place of the wallpaper has its own colour: how many of its points stand where they do not belong, in thousandths, and how many were known at all.
  public static int Known; public static int Astray(byte[] b, int stride, int x, int y, int w, int h) { int n = 0, all = 0; Known = 0; for (int v = 4; v < h; v += 9) for (int u = 4; u < w; u += 9) { all++; int p = (y + v) * stride + (x + u) * 4; bool odd; if (Math.Abs(b[p] - 220) < 4) odd = true; else if (Math.Abs(b[p] - 110) < 4) odd = false; else continue; int c = (b[p + 2] - 40 + 3) / 6, d = (b[p + 1] - 60 + 4) / 9; if (c < 0 || c > 31 || d < 0 || d > 17 || Math.Abs(b[p + 2] - 40 - c * 6) > 2 || Math.Abs(b[p + 1] - 60 - d * 9) > 3 || ((c + d) % 2 == 1) != odd) continue; Known++; if (Math.Abs(c - u * 32 / w) > 1 || Math.Abs(d - v * 18 / h) > 1) n++; } return n * 1000 / all; }
  // How many of the points of two pictures differ, in thousandths, leaving out these parts ("l,t,r,b" each).
  public static int Differ(byte[] a, byte[] b, int stride, int x, int y, int w, int h, int[] not) { int n = 0, all = 0; for (int v = y + 60; v < y + h - 110; v += 9) for (int u = x + 8; u < x + w - 8; u += 9) { bool skip = false; for (int i = 0; i + 3 < not.Length; i += 4) if (u >= not[i] && v >= not[i + 1] && u < not[i + 2] && v < not[i + 3]) skip = true; if (skip) continue; all++; int p = v * stride + u * 4; if (Math.Abs(a[p] - b[p]) + Math.Abs(a[p + 1] - b[p + 1]) + Math.Abs(a[p + 2] - b[p + 2]) > 40) n++; } return all == 0 ? 0 : n * 1000 / all; }
}
"@
[L]::SetProcessDPIAware() | Out-Null
. "$PSScriptRoot\second.ps1"
$first = [Windows.Forms.Screen]::PrimaryScreen.DeviceName; $second = $other.DeviceName; $nul = [NullString]::Value; $none = [IntPtr]::Zero
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
# Every place of the wallpaper has its own colour: rows of tiles, brighter to the right and greener to the foot.
$paper = New-Object Drawing.Bitmap 1920, 1080; $g = [Drawing.Graphics]::FromImage($paper)
foreach ($x in 0..31) { foreach ($y in 0..17) { $odd = ($x + $y) % 2; $c = [Drawing.Color]::FromArgb(40 + $x * 6, 60 + $y * 9, $(if ($odd) { 220 } else { 110 })); $brush = New-Object Drawing.SolidBrush $c; $g.FillRectangle($brush, $x * 60, $y * 60, 60, 60); $brush.Dispose() } }
$g.Dispose(); $paper.Save("$PWD\tiles.bmp", [Drawing.Imaging.ImageFormat]::Bmp); Set-ItemProperty "HKCU:\Control Panel\Desktop" WallpaperStyle 10; [L]::SystemParametersInfoW(20, 0, "$PWD\tiles.bmp", 3) | Out-Null
$jobs = @(); $script:fails = 0
# The runner's own terminal lies on the first screen: away with it.
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2
function Program($code) { $script:files++; $f = "$PWD\ground$($script:files).ps1"; [IO.File]::WriteAllText($f, "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $code"); Start-Process powershell "-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", $f -PassThru }
function WinD { [L]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); [L]::keybd_event(0x44, 0, 0, [UIntPtr]::Zero); [L]::keybd_event(0x44, 0, 2, [UIntPtr]::Zero); [L]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero) }
function Say($name, $p) { $s = New-Object Drawing.Bitmap $p, 1600, ([int](1600 * $p.Height / $p.Width)); $m = New-Object IO.MemoryStream; $s.Save($m, $jpeg, $null); "LOOK $($name -replace '\W+', '-') " + ([Convert]::ToBase64String($m.ToArray()) -replace "(.{40})", '$1.'); $s.Dispose() }
foreach ($wide in @(1920, 1080), @(5120, 1440)) {
  "sizes: $([L]::Size($second, $wide[0], $wide[1])) $([L]::Size($first, 1920, 1080))"; Start-Sleep 5
  $code = [Windows.Forms.Screen].GetField("s_screens", "NonPublic,Static"); if ($code) { $code.SetValue($null, $null) }
  $screens = [Windows.Forms.Screen]::AllScreens | Sort-Object { -not $_.Primary } | ForEach-Object { , $_.Bounds }; $whole = [Windows.Forms.SystemInformation]::VirtualScreen; "both $whole : $($screens -join ' and ')"
  $shot = New-Object Drawing.Bitmap $whole.Width, $whole.Height, ([Drawing.Imaging.PixelFormat]::Format32bppRgb); $pen = [Drawing.Graphics]::FromImage($shot); $area = New-Object Drawing.Rectangle 0, 0, $whole.Width, $whole.Height
  $rest = New-Object byte[] ($whole.Width * 4 * $whole.Height); $now = New-Object byte[] $rest.Length
  function Take($into) { $pen.CopyFromScreen($whole.Left, $whole.Top, 0, 0, $shot.Size); $d = $shot.LockBits($area, 1, $shot.PixelFormat); [Runtime.InteropServices.Marshal]::Copy($d.Scan0, $into, 0, $into.Length); $shot.UnlockBits($d) }
  foreach ($kind in "still", "behind") {
    $extra = $null
    if ($kind -eq "behind") {
      $o = $none; [L]::SendMessageTimeoutW([L]::FindWindowW("Progman", $nul), 0x052C, [IntPtr]13, [IntPtr]1, 0, 1000, [ref]$o) | Out-Null; Start-Sleep 1
      $list = ($screens | ForEach-Object { "$($_.Left - $whole.Left),$($_.Top - $whole.Top),$($_.Width),$($_.Height)" }) -join ";"
      $extra = Program @"
Add-Type 'using System; using System.Runtime.InteropServices; public static class U { [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string n); [DllImport("user32.dll")] public static extern IntPtr SetParent(IntPtr h, IntPtr p); [DllImport("user32.dll")] public static extern IntPtr SetWindowLongPtrW(IntPtr h, int i, IntPtr v); [DllImport("user32.dll")] public static extern bool SetLayeredWindowAttributes(IntPtr h, uint k, byte a, uint f); [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f); }'
`$nul = [NullString]::Value; `$p = [U]::FindWindowW('Progman', `$nul); `$w = [U]::FindWindowExW(`$p, [IntPtr]::Zero, 'WorkerW', `$nul); if (`$w -eq [IntPtr]::Zero) { `$a = [IntPtr]::Zero; while ((`$a = [U]::FindWindowExW([IntPtr]::Zero, `$a, 'WorkerW', `$nul)) -ne [IntPtr]::Zero) { if ([U]::FindWindowExW(`$a, [IntPtr]::Zero, 'SHELLDLL_DefView', `$nul) -ne [IntPtr]::Zero) { `$w = [U]::FindWindowExW([IntPtr]::Zero, `$a, 'WorkerW', `$nul) } } }
`$all = foreach (`$s in '$list'.Split(';')) { `$n = [int[]]`$s.Split(','); `$f = New-Object Windows.Forms.Form; `$f.FormBorderStyle = 'None'; `$f.ShowInTaskbar = `$false; `$f.BackgroundImage = [Drawing.Image]::FromFile('$PWD\tiles.bmp'); `$f.BackgroundImageLayout = 'Stretch'; `$f.Show(); [void][U]::SetWindowLongPtrW(`$f.Handle, -16, [IntPtr]0x50000000); [void][U]::SetParent(`$f.Handle, `$w); [void][U]::SetWindowPos(`$f.Handle, [IntPtr]::Zero, `$n[0], `$n[1], `$n[2], `$n[3], 0x0070); `$f }
[Windows.Forms.Application]::Run()
"@; Start-Sleep 7
    }
    foreach ($turn in @(@($Old, "before"), @($Exe, "now")) | Where-Object { $_[0] }) {
      # Two windows on each screen, right at its far side; they are left out of what is compared.
      $own = @(); $not = @(); foreach ($s in $screens) { foreach ($k in 0, 1) { $x = $s.Left + $s.Width - 640 + 60 * $k; $y = $s.Top + 200 + 90 * $k; $own += Program "`$f = New-Object Windows.Forms.Form; `$f.Text = 'Small'; `$f.StartPosition = 'Manual'; `$f.Bounds = New-Object Drawing.Rectangle $x, $y, 480, 360; `$f.BackColor = 'Teal'; [void]`$f.ShowDialog()" } ; $not += ($s.Left - $whole.Left + $s.Width - 700), ($s.Top - $whole.Top + 150), ($s.Left - $whole.Left + $s.Width), ($s.Top - $whole.Top + 700); $not += ($s.Left - $whole.Left), ($s.Top - $whole.Top + 150), ($s.Left - $whole.Left + 700), ($s.Top - $whole.Top + 700) }
      $env:DOCKT_FOLDER = "$PWD\ground-$($turn[1])-$kind-$($wide[0])"; $env:KASHKOOL_STYLE = "$PWD\ground-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
      [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ncursors=0`r`ntile_used=1`r`n"); [L]::SetCursorPos(900, 700) | Out-Null; Start-Process $turn[0]; Start-Sleep 9
      if ($turn[1] -eq "now") { [L]::Tree() | ForEach-Object { "        $_" } }
      foreach ($way in "leave", "come back") {
        Take $rest; $worst = @(0) * $screens.Count; $looks = 0; $kept = $null; WinD; $t = [Diagnostics.Stopwatch]::StartNew()
        while ($t.ElapsedMilliseconds -lt 1100) { Take $now; $looks++; for ($i = 0; $i -lt $screens.Count; $i++) { $s = $screens[$i]; $d = [L]::Differ($rest, $now, $whole.Width * 4, $s.Left - $whole.Left, $s.Top - $whole.Top, $s.Width, $s.Height, [int[]]$not); if ($d -gt $worst[$i]) { $worst[$i] = $d; if ($d -gt 30) { if ($kept) { $kept.Dispose() }; $kept = $shot.Clone() } } } }
        $line = "$($turn[1]), second screen $($wide -join 'x'), $kind, windows ${way}: $($worst -join ' and ') thousandths differ at worst, $looks looks"
        if (($worst | Measure-Object -Maximum).Maximum -le 30 -and $looks -gt 4) { "ok      $line" } elseif ($turn[1] -eq "now") { "FAILED  $line"; $script:fails++ } else { "        $line" }
        if ($kept) { Say "$($turn[1]) $($wide[0]) $kind $way" $kept; $kept.Dispose() }; Start-Sleep 2
      }
      # The same while a tiled window is carried over the first screen: what is seen of the desktop lies where it belongs.
      if ($wide[0] -eq 1920) {
        [L]::PostMessageW([L]::FindWindowW("Dockt", $nul), 0x10, $none, $none) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force
        [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ncursors=0`r`ntiling=1`r`nlayout=0`r`ntile_used=1`r`n"); [L]::SystemParametersInfoW(37, 1, $nul, 3) | Out-Null; Start-Process $turn[0]; Start-Sleep 10
        $s = $screens[0]; $r = [L]::At(($s.Left + [int]($s.Width / 4)), ($s.Top + 540)); $worst = 0; $looks = 0; $seen = 0; $kept = $null
        [L]::Carry(($r.l + 200), ($r.t + 14), [int[]]@(($s.Width / 3), 60, 0, 90, 40, 20))
        while ([L]::Holds) { Take $now; $looks++; $d = [L]::Astray($now, $whole.Width * 4, $s.Left - $whole.Left, $s.Top - $whole.Top, $s.Width, $s.Height); $seen = [Math]::Max($seen, [L]::Known); if ($d -gt $worst) { $worst = $d; if ($kept) { $kept.Dispose() }; $kept = $shot.Clone() } }
        $line = "$($turn[1]), $kind, a window $($r.l),$($r.t),$($r.r),$($r.b) carried on the first screen: $worst thousandths of the desktop astray at worst, $seen points of it known, $looks looks"
        if ($worst -le 5 -and $seen -gt 1500 -and $looks -gt 10) { "ok      $line" } elseif ($turn[1] -eq "now") { "FAILED  $line"; $script:fails++ } else { "        $line" }
        if ($kept) { Say "$($turn[1]) $kind carried" $kept; $kept.Dispose() } else { Say "$($turn[1]) $kind carried last" $shot }
      }
      [L]::PostMessageW([L]::FindWindowW("Dockt", $nul), 0x10, $none, $none) | Out-Null; Start-Sleep 3; $own | ForEach-Object { Stop-Process $_.Id -Force -ErrorAction SilentlyContinue }; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
    }
    if ($extra) { Stop-Process $extra.Id -Force; Start-Sleep 1; [L]::SystemParametersInfoW(20, 0, "$PWD\tiles.bmp", 3) | Out-Null; Start-Sleep 1 }
  }
}
"$fails failed"; if ($fails) { exit 1 }
