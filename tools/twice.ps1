# While tiling is on a window is carried over the others: none of them is ever seen twice, the picture that glides and
# the window itself somewhere else; and the window in the hand has the keyboard after it was let go. With ordinary
# windows and a browser's, on one screen and on two, by the version people have and by this one.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text; using System.Collections.Generic; using System.Threading; using System.Diagnostics;
public static class L {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint how);
  [DllImport("user32.dll")] public static extern IntPtr GetTopWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetWindowLongPtrW(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr o);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, byte[] m, IntPtr h, uint f, IntPtr l);
  public static int Size(string d, int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsExW(d, m, IntPtr.Zero, 1, IntPtr.Zero); }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  static string Name(IntPtr h) { var s = new StringBuilder(99); GetClassNameW(h, s, 99); var t = new StringBuilder(40); GetWindowTextW(h, t, 40); return s + " '" + t + "'"; }
  // All windows that are there, the front one first, down to the desktop.
  public static string[] Order() { var o = new List<string>(); for (var h = GetTopWindow(IntPtr.Zero); h != IntPtr.Zero; h = GetWindow(h, 2)) { if (!IsWindowVisible(h)) continue; R r; GetWindowRect(h, out r); int c; DwmGetWindowAttribute(h, 14, out c, 4); if (r.r - r.l < 2) continue; var n = Name(h); o.Add(n + " " + r.l + "," + r.t + "," + r.r + "," + r.b + (((long)GetWindowLongPtrW(h, -20) & 8) != 0 ? " on top" : "") + (c != 0 ? " cloaked " + c : "")); if (n.StartsWith("Progman")) break; } return o.ToArray(); }
  // How many squares of this colour are on the screen.
  public static int Squares(byte[] b, int stride, int w, int h, int cr, int cg, int cb) {
    int nx = w / 6, ny = h / 6, n = 0; var seen = new bool[nx, ny]; var on = new bool[nx, ny];
    for (int y = 0; y < ny; y++) for (int x = 0; x < nx; x++) { int i = y * 6 * stride + x * 24; on[x, y] = Math.Abs(b[i] - cb) < 14 && Math.Abs(b[i + 1] - cg) < 14 && Math.Abs(b[i + 2] - cr) < 14; }
    var q = new Stack<int>();
    for (int y = 0; y < ny; y++) for (int x = 0; x < nx; x++) { if (!on[x, y] || seen[x, y]) continue; int size = 0; q.Push(y * nx + x); seen[x, y] = true;
      while (q.Count > 0) { int p = q.Pop(), u = p % nx, v = p / nx; size++; for (int k = 0; k < 4; k++) { int a = u + (k == 0 ? 1 : k == 1 ? -1 : 0), c = v + (k == 2 ? 1 : k == 3 ? -1 : 0); if (a >= 0 && c >= 0 && a < nx && c < ny && on[a, c] && !seen[a, c]) { seen[a, c] = true; q.Push(c * nx + a); } } }
      if (size >= 24) n++; }
    return n;
  }
  // The hand: down at the first place, over each of the others with a rest there, and up.
  public static long Up = 0; public static Stopwatch Clock;
  public static void Carry(int[] at) { Clock = Stopwatch.StartNew(); Up = 0; new Thread(() => { SetCursorPos(at[0], at[1]); Thread.Sleep(300); mouse_event(2, 0, 0, 0, IntPtr.Zero); Thread.Sleep(150);
    for (int k = 2; k + 1 < at.Length; k += 2) { for (int n = 1; n <= 40; n++) { SetCursorPos(at[k - 2] + (at[k] - at[k - 2]) * n / 40, at[k - 1] + (at[k + 1] - at[k - 1]) * n / 40); Thread.Sleep(12); } Thread.Sleep(900); }
    mouse_event(4, 0, 0, 0, IntPtr.Zero); Up = Clock.ElapsedMilliseconds; }).Start(); }
}
"@
[L]::SetProcessDPIAware() | Out-Null
. "$PSScriptRoot\second.ps1"
$nul = [NullString]::Value; $none = [IntPtr]::Zero; $script:fails = 0; $script:files = 0
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
# A window in the hand is seen as a whole, as people have it, not as an empty frame; and the runner's terminal goes away.
[L]::SystemParametersInfoW(37, 1, [NullString]::Value, 3) | Out-Null; (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
"sizes: $([L]::Size($other.DeviceName, 1920, 1080)) $([L]::Size([Windows.Forms.Screen]::PrimaryScreen.DeviceName, 1920, 1080))"; Start-Sleep 5
$code = [Windows.Forms.Screen].GetField("s_screens", "NonPublic,Static"); if ($code) { $code.SetValue($null, $null) }; $other = [Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | Select-Object -First 1
$whole = [Windows.Forms.SystemInformation]::VirtualScreen; $one = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $two = $other.Bounds; "both $whole, first $one, second $two"
$shot = New-Object Drawing.Bitmap $whole.Width, $whole.Height, ([Drawing.Imaging.PixelFormat]::Format32bppRgb); $pen = [Drawing.Graphics]::FromImage($shot); $area = New-Object Drawing.Rectangle 0, 0, $whole.Width, $whole.Height; $now = New-Object byte[] ($whole.Width * 4 * $whole.Height)
function Take { $pen.CopyFromScreen($whole.Left, $whole.Top, 0, 0, $shot.Size); $d = $shot.LockBits($area, 1, $shot.PixelFormat); [Runtime.InteropServices.Marshal]::Copy($d.Scan0, $now, 0, $now.Length); $shot.UnlockBits($d) }
function Say($name, $p) { $s = New-Object Drawing.Bitmap $p, 1600, ([int](1600 * $p.Height / $p.Width)); $m = New-Object IO.MemoryStream; $s.Save($m, $jpeg, $null); "LOOK $($name -replace '\W+', '-') " + [Convert]::ToBase64String($m.ToArray()); $s.Dispose() }
$colours = @{ Red = @(220, 40, 40); Green = @(40, 200, 60); Blue = @(50, 90, 230); Pink = @(230, 60, 220) }
function Form($n, $s, $k) { $c = $colours[$n]; $script:files++; $f = "$PWD\twice$($script:files).ps1"
  [IO.File]::WriteAllText($f, "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$f = New-Object Windows.Forms.Form; `$f.Text = '$n'; `$f.StartPosition = 'Manual'; `$f.Bounds = New-Object Drawing.Rectangle $($s.Left + 100 + 90 * $k), $($s.Top + 120 + 60 * $k), 700, 500; `$f.BackColor = [Drawing.Color]::FromArgb(48, 52, 60); `$p = New-Object Windows.Forms.Panel; `$p.Bounds = New-Object Drawing.Rectangle 40, 40, 60, 60; `$p.BackColor = [Drawing.Color]::FromArgb($($c -join ',')); `$f.Controls.Add(`$p); [void]`$f.ShowDialog()")
  Start-Process powershell "-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", $f -PassThru }
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
function Page { $f = "$PWD\Pink.html"; [IO.File]::WriteAllText($f, "<!doctype html><title>Pink</title><body style='margin:0;background:#30343c'><div style='position:absolute;left:40px;top:40px;width:60px;height:60px;background:rgb(230,60,220)'></div>"); Start-Process $edge "--app=file:///$($f -replace '\\', '/')", "--user-data-dir=$PWD\edge-twice", "--no-first-run", "--no-default-browser-check", "--window-position=$($one.Left + 200),$($one.Top + 200)", "--window-size=700,500" }
function Find($n) { [L]::FindWindowW($nul, $n) }
function Box($n) { $r = New-Object L+R; [L]::GetWindowRect((Find $n), [ref]$r) | Out-Null; $r }
function Middle($n) { $r = Box $n; [int](($r.l + $r.r) / 2); [int](($r.t + $r.b) / 2 + 20) }
foreach ($paper in "still", "behind") {
if ($paper -eq "behind") { $screens = @($one, $two); . "$PSScriptRoot\behind.ps1" }
foreach ($turn in @(@($Old, "before"), @($Exe, "now")) | Where-Object { $_[0] }) {
  $env:DOCKT_FOLDER = "$PWD\twice-$paper-$($turn[1])"; $env:KASHKOOL_STYLE = "$PWD\twice-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ncursors=0`r`ntiling=1`r`nlayout=0`r`ntile_used=1`r`n"); [L]::SetCursorPos(($one.Right - 40), ($one.Top + 500)) | Out-Null
  Start-Process $turn[0]; Start-Sleep 8; $own = @(); $k = 0; foreach ($n in "Red", "Green", "Blue") { $own += Form $n $one ($k++); Start-Sleep 3 }; Page; Start-Sleep 9
  foreach ($way in @("a window in the hand", @("Red", "Green", "Blue")), @("another", @("Blue", "Red", "Pink")), @("the browser in the hand", @("Pink", "Green", "Red")), @("back again", @("Green", "Pink", "Green")), @("to the other screen", @("Red", "Blue", "other"))) {
    $names = $way[1]; $r = Box $names[0]; $path = @(($r.l + [int][Math]::Min(260, ($r.r - $r.l) / 2)), ($r.t + 16)); foreach ($n in $names[1..9]) { if ($n -eq "other") { $path += ($two.Left + 900), ($two.Top + 500) } else { $path += Middle $n } }
    $twice = @{}; $looks = 0; $kept = $null; $order = $null; $lost = 0; $after = 0
    [L]::Carry([int[]]$path)
    while ([L]::Up -eq 0 -or [L]::Clock.ElapsedMilliseconds -lt [L]::Up + 1600) {
      Take; $looks++; $front = [L]::GetForegroundWindow(); if ([L]::Up -gt 0) { $after++; if ($front -ne (Find $names[0])) { $lost++; $who = "$front" } }
      foreach ($c in $colours.Keys) { $v = $colours[$c]; if ([L]::Squares($now, $whole.Width * 4, $whole.Width, $whole.Height, $v[0], $v[1], $v[2]) -gt 1) { $twice[$c]++; if (-not $kept) { $order = [L]::Order(); $kept = $shot.Clone(); $when = [L]::Clock.ElapsedMilliseconds } } }
      if ([L]::Clock.ElapsedMilliseconds -gt 15000) { break }
    }
    $sum = ($twice.Values | Measure-Object -Sum).Sum; $line = "$($turn[1]), $paper wallpaper, $($way[0]): seen twice in $([int]$sum) of $looks looks ($(($twice.Keys | ForEach-Object { "$_ $($twice[$_])" }) -join ', ')), without the keyboard in $lost of $after"
    if (-not $sum -and -not $lost -and $looks -gt 20) { "ok      $line" } elseif ($turn[1] -eq "now") { "FAILED  $line"; $script:fails++ } else { "        $line" }
    if ($kept) { "        at $when ms:"; $order | ForEach-Object { "          $_" }; Say "$($turn[1]) $paper $($way[0])" $kept; $kept.Dispose() }
    Start-Sleep 1
  }
  Take; Say "$($turn[1]) $paper at the end" $shot
  [L]::PostMessageW([L]::FindWindowW("Dockt", $nul), 0x8006, $none, $none) | Out-Null; Start-Sleep 1; Get-Content "$env:DOCKT_FOLDER\state.txt" -ErrorAction SilentlyContinue | Where-Object { $_ -match "^(tile|glide|pull|room) " } | ForEach-Object { "        $_" }
  [L]::PostMessageW([L]::FindWindowW("Dockt", $nul), 0x10, $none, $none) | Out-Null; Start-Sleep 3; $own | ForEach-Object { Stop-Process $_.Id -Force -ErrorAction SilentlyContinue }; [L]::PostMessageW((Find "Pink"), 0x10, $none, $none) | Out-Null; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3
}
}
Stop-Process $bands.Id -Force -ErrorAction SilentlyContinue
"$fails failed"; if ($fails) { exit 1 }
