# A wallpaper that moves lies behind windows on their way: Dockt covers the desktop while they glide, and what it shows
# there has to be the same wallpaper, never black. Four kinds: a still picture, Dockt's own scene, a web page put behind
# the icons as wallpaper programs do it, and a video of Dockt's.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "", [string]$Only = "", [switch]$Look)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives, System.Collections, System.Console, System.Runtime.InteropServices, Microsoft.Win32.Primitives, System.Threading.Thread, System.Threading -TypeDefinition @"
using System; using System.Runtime.InteropServices; using System.Text; using System.Collections.Generic;
public static class L {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential, Pack = 1)] public struct T { public int f; public R to; public R from; public byte o; public int v; public int c; }
  [StructLayout(LayoutKind.Sequential)] public struct BI { public int s, w, h; public short p, b; public int c, i, x, y, u, m; }
  public delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint how);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr GetWindowLongPtrW(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern IntPtr SetWindowLongPtrW(IntPtr h, int i, IntPtr v);
  [DllImport("user32.dll")] public static extern bool SetLayeredWindowAttributes(IntPtr h, uint k, byte a, uint f);
  [DllImport("user32.dll")] public static extern IntPtr SetParent(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr o);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr CreateWindowExW(uint x, string c, string n, uint s, int l, int t, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr q);
  [DllImport("user32.dll")] public static extern bool DestroyWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool UpdateWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr h);
  [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr h, IntPtr d);
  [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr d);
  [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr d);
  [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr o);
  [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr d, IntPtr o);
  [DllImport("gdi32.dll")] static extern IntPtr CreateDIBSection(IntPtr d, ref BI b, uint u, out IntPtr bits, IntPtr s, uint o);
  [DllImport("gdi32.dll")] static extern bool BitBlt(IntPtr d, int x, int y, int w, int h, IntPtr s, int a, int b, uint r);
  [DllImport("dwmapi.dll")] public static extern int DwmRegisterThumbnail(IntPtr d, IntPtr s, out IntPtr t);
  [DllImport("dwmapi.dll")] public static extern int DwmUnregisterThumbnail(IntPtr t);
  [DllImport("dwmapi.dll")] public static extern int DwmUpdateThumbnailProperties(IntPtr t, ref T p);
  [DllImport("dwmapi.dll")] public static extern int DwmFlush();
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int s);
  public static int[] Seen(IntPtr h) { R r; DwmGetWindowAttribute(h, 9, out r, 16); return new int[] { r.l, r.t, r.r, r.b }; }
  public static int[] Where(IntPtr h) { R r; GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
  public static string Class(IntPtr h) { var s = new StringBuilder(99); GetClassNameW(h, s, 99); return s.ToString(); }
  static string Line(IntPtr h, string pad) { var w = Where(h); return pad + Class(h) + " " + h.ToString("x") + " " + string.Join(",", w) + " visible " + IsWindowVisible(h) + " style " + GetWindowLongPtrW(h, -16).ToString("x") + " more " + GetWindowLongPtrW(h, -20).ToString("x"); }
  static void Under(IntPtr h, string pad, List<string> o) { for (var c = GetWindow(h, 5); c != IntPtr.Zero; c = GetWindow(c, 2)) { o.Add(Line(c, pad)); if (pad.Length < 9) Under(c, pad + "  ", o); } }
  public static IntPtr[] Ground() { var o = new List<IntPtr>(); EnumWindows((h, l) => { var c = Class(h); if (IsWindowVisible(h) && (c == "Progman" || c == "WorkerW")) o.Add(h); return true; }, IntPtr.Zero); return o.ToArray(); }
  public static string[] Tree() { var o = new List<string>(); EnumWindows((h, l) => { var c = Class(h); if ((c == "Progman" || c == "WorkerW") && IsWindowVisible(h)) { o.Add(Line(h, "")); Under(h, "  ", o); } return true; }, IntPtr.Zero); return o.ToArray(); }
  // The middle colour of a part: of the screen (print -1), or of what a window prints of itself with these flags.
  public static int[] Colour(IntPtr h, int print, int x, int y, int w, int t) {
    var s = GetDC(print == -2 ? h : IntPtr.Zero); var d = CreateCompatibleDC(s); int W = w, H = t, ox = 0, oy = 0;
    if (print >= 0) { var p = Where(h); W = p[2] - p[0]; H = p[3] - p[1]; ox = x - p[0]; oy = y - p[1]; }
    var b = new BI(); b.s = 40; b.w = W; b.h = -H; b.p = 1; b.b = 32; IntPtr bits; var m = CreateDIBSection(d, ref b, 0, out bits, IntPtr.Zero, 0); var was = SelectObject(d, m);
    bool ok = print >= 0 ? PrintWindow(h, d, (uint)print) : BitBlt(d, 0, 0, w, t, s, x, y, 0x00CC0020);
    long r = 0, g = 0, l = 0, n = 0;
    for (int v = oy; v < oy + t; v += 3) for (int u = ox; u < ox + w; u += 3) { if (u < 0 || v < 0 || u >= W || v >= H) continue; int c = Marshal.ReadInt32(bits, (v * W + u) * 4); l += c & 255; g += c >> 8 & 255; r += c >> 16 & 255; n++; }
    SelectObject(d, was); DeleteObject(m); DeleteDC(d); ReleaseDC(print == -2 ? h : IntPtr.Zero, s); if (n == 0) n = 1;
    return new int[] { (int)(r / n), (int)(g / n), (int)(l / n), ok ? 1 : 0 };
  }
  // The screen where a thumbnail of these windows lies over it.
  public static int[] Thumb(IntPtr[] of, int x, int y, int w, int t, bool client) {
    var own = CreateWindowExW(0x08200088, "Static", "over", 0x80000000, x, y, w, t, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); var all = new List<IntPtr>(); int code = 0;
    foreach (var h in of) { IntPtr n; code = DwmRegisterThumbnail(own, h, out n); if (code != 0) continue; var p = Where(h); var a = new T(); a.f = 1 | 4 | 8 | 16; a.to.l = p[0] - x; a.to.t = p[1] - y; a.to.r = p[2] - x; a.to.b = p[3] - y; a.o = 255; a.v = 1; a.c = client ? 1 : 0; code = DwmUpdateThumbnailProperties(n, ref a); all.Add(n); }
    ShowWindow(own, 4); for (int i = 0; i < 12; i++) DwmFlush(); var c = Colour(IntPtr.Zero, -1, x + 10, y + 10, w - 20, t - 20); c[3] = code; foreach (var n in all) DwmUnregisterThumbnail(n); DestroyWindow(own); DwmFlush(); return c;
  }
  // How bright a few rows of the screen are, again and again, while something else goes on: "time:brightness".
  public static volatile bool Go; public static List<int[]> Log = new List<int[]>();
  public static void Watch(int x, int y, int w, int t) { Go = true; Log.Clear(); var k = System.Diagnostics.Stopwatch.StartNew(); var th = new System.Threading.Thread(() => { while (Go) { var c = Colour(IntPtr.Zero, -1, x, y, w, t); Log.Add(new int[] { (int)k.ElapsedMilliseconds, (c[0] + c[1] + c[2]) / 3 }); System.Threading.Thread.Sleep(4); } }); th.Start(); }
}
"@
[L]::SetProcessDPIAware() | Out-Null
$one = [Windows.Forms.Screen]::PrimaryScreen.Bounds; "Windows $([Environment]::OSVersion.Version) screen $one"
$fails = 0; function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Picture($name) { $b = New-Object Drawing.Bitmap $one.Width, $one.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $null); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace "(.{40})", '$1.'); $g.Dispose(); $b.Dispose() }
$nul = [NullString]::Value; $shell = New-Object -ComObject Shell.Application
function Behind { $p = [L]::FindWindowW("Progman", $nul); $o = [IntPtr]::Zero; [L]::SendMessageTimeoutW($p, 0x052C, [IntPtr]13, [IntPtr]1, 0, 1000, [ref]$o) | Out-Null; Start-Sleep -Milliseconds 500
  if ([L]::FindWindowExW($p, [IntPtr]::Zero, "WorkerW", $nul) -ne [IntPtr]::Zero) { return $p }
  $a = [IntPtr]::Zero; while (($a = [L]::FindWindowExW([IntPtr]::Zero, $a, "WorkerW", $nul)) -ne [IntPtr]::Zero) { if ([L]::FindWindowExW($a, [IntPtr]::Zero, "SHELLDLL_DefView", $nul) -ne [IntPtr]::Zero) { return [L]::FindWindowExW([IntPtr]::Zero, $a, "WorkerW", $nul) } }; $p }
# A web page behind the icons, as the programs for moving wallpapers do it.
function Page {
  [IO.File]::WriteAllText("$PWD\wall.html", "<title>Moving city</title><body style='margin:0;background:#f2a090;overflow:hidden'><div id=a style='position:absolute;top:0;width:90px;height:100%;background:#c24d74'></div><script>let n=0;(function f(){n+=3;a.style.left=n%innerWidth+'px';requestAnimationFrame(f)})()</script>")
  $edge = "msedge.exe", "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe", "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe" | Where-Object { Test-Path $_ } | Select-Object -First 1
  Start-Process $edge "--app=file:///$($PWD -replace '\\','/')/wall.html", "--user-data-dir=$PWD\wallpaper-edge", "--no-first-run", "--disable-features=CalculateNativeWinOcclusion", "--disable-backgrounding-occluded-windows", "--window-size=900,600"
  foreach ($n in 1..60) { $h = [L]::FindWindowW("Chrome_WidgetWin_1", "Moving city"); if ($h -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 500 }
  Start-Sleep 3; $back = Behind; $icons = [L]::FindWindowExW($back, [IntPtr]::Zero, "SHELLDLL_DefView", $nul)
  [L]::SetWindowLongPtrW($h, -16, [IntPtr]0x50000000) | Out-Null
  if ($icons -ne [IntPtr]::Zero) { [L]::SetWindowLongPtrW($h, -20, [IntPtr]0x08080000) | Out-Null; [L]::SetLayeredWindowAttributes($h, 0, 255, 2) | Out-Null }
  "      page $h into $([L]::Class($back)): $([L]::SetParent($h, $back))"
  [L]::SetWindowPos($h, $icons, 0, 0, $one.Width, $one.Height, 0x0270) | Out-Null; Start-Sleep 3; $script:page = $h
}
# A video player behind the icons, drawing with the graphics card straight into a window of its own.
function Player($api) {
  $film = "$PWD\city.mp4"
  if (-not (Test-Path $film)) { $ff = python -c "import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())"; & $ff -loglevel error -y -f lavfi -i "color=0xf2a090:s=1024x768:r=30:d=8,drawbox=x=300:y=0:w=90:h=768:color=0xc24d74:t=fill" -pix_fmt yuv420p -c:v libx264 $film }
  if (-not (Test-Path "$PWD\mpv\mpv.exe")) {
    $r = Invoke-RestMethod "https://api.github.com/repos/shinchiro/mpv-winbuild-cmake/releases/latest" -Headers @{ Authorization = "Bearer $env:GH_TOKEN" }; $a = $r.assets | Where-Object { $_.name -match "^mpv-x86_64-2.*\.7z$" } | Select-Object -First 1
    Invoke-WebRequest $a.browser_download_url -OutFile mpv.7z; 7z x mpv.7z -ompv -y | Out-Null; "      $($a.name)" }
  Start-Process "$PWD\mpv\mpv.exe" "--no-config", "--loop", "--no-audio", "--no-osc", "--no-border", "--gpu-api=d3d11", "--d3d11-warp=yes", "--d3d11-flip=$api", "--title=Playing-city", "--geometry=800x500", "--log-file=mpv.txt", "city.mp4"
  foreach ($n in 1..60) { $h = [L]::FindWindowW($nul, "Playing-city"); if ($h -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 500 }; Start-Sleep 2; Put $h
  Get-Content mpv.txt | Select-String "flip|swapchain|VO:" | Select-Object -First 6 | ForEach-Object { "      $_" }
}
function Put($h) {
  $back = Behind; $icons = [L]::FindWindowExW($back, [IntPtr]::Zero, "SHELLDLL_DefView", $nul); [L]::SetWindowLongPtrW($h, -16, [IntPtr]0x50000000) | Out-Null
  if ($icons -ne [IntPtr]::Zero) { [L]::SetWindowLongPtrW($h, -20, [IntPtr]0x08080000) | Out-Null; [L]::SetLayeredWindowAttributes($h, 0, 255, 2) | Out-Null }
  "      $h into $([L]::Class($back)): $([L]::SetParent($h, $back))"; [L]::SetWindowPos($h, $icons, 0, 0, $one.Width, $one.Height, 0x0270) | Out-Null; Start-Sleep 3
}
function Look-At($what) {
  "      ---- $what"; [L]::Tree() | ForEach-Object { "      $_" }
  $x = $one.Width - 420; $y = 120; $w = 300; $t = 260
  "      the screen itself: $([L]::Colour([IntPtr]::Zero, -1, $x, $y, $w, $t))"
  $g = [L]::Ground(); [array]::Reverse($g)
  "      pictures of all: $([L]::Thumb($g, $x, $y, $w, $t, $false)), contents only: $([L]::Thumb($g, $x, $y, $w, $t, $true))"
  foreach ($h in $g) { "      picture of $([L]::Class($h)) $($h.ToString('x')): $([L]::Thumb(@($h), $x, $y, $w, $t, $false))"
    foreach ($f in 0, 2, 3) { "        prints itself, flags ${f}: $([L]::Colour($h, $f, $x, $y, $w, $t))" }
    for ($c = [L]::GetWindow($h, 5); $c -ne [IntPtr]::Zero; $c = [L]::GetWindow($c, 2)) { "        inside $([L]::Class($c)): prints $([L]::Colour($c, 2, $x, $y, $w, $t)), its own ground $([L]::Colour($c, -2, $x, $y, $w, $t)), picture $([L]::Thumb(@($c), $x, $y, $w, $t, $false))" } }
}
$env:DOCKT_FOLDER = "$PWD\own-wall"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
$form = 'Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $f = New-Object Windows.Forms.Form; $f.Text = "Window NAME"; $f.StartPosition = "Manual"; $f.Bounds = New-Object Drawing.Rectangle X, Y, 420, 320; $f.BackColor = [Drawing.Color]::COLOR; [void]$f.ShowDialog()'
function Find($n) { [L]::FindWindowW($nul, "Window $n") }
function Window($name, $x, $y, $colour) { Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes(($form -creplace "NAME", $name -creplace "\bX\b", $x -creplace "\bY\b", $y -creplace "COLOR", $colour)))); foreach ($n in 1..80) { if ((Find $name) -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 } }
function Quit { [L]::PostMessageW([L]::FindWindowW("Dockt", $nul), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3 }
function Start-It($exe, $live) { [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ntiling=1`r`nlayout=0`r`nlive=$live`r`n"); Start-Process $exe; Start-Sleep 9 }
# Window A is carried about and let go, three times; the free strip at the foot of the screen is looked at all the while.
function Drag($label) {
  $strip = @(20, ($one.Height - 14), 240, 8); $rest = [L]::Colour([IntPtr]::Zero, -1, $strip[0], $strip[1], $strip[2], $strip[3]); $rest = ($rest[0] + $rest[1] + $rest[2]) / 3
  [L]::Watch($strip[0], $strip[1], $strip[2], $strip[3])
  foreach ($n in 1..3) {
    $r = [L]::Seen((Find "A")); $x = ($r[0] + $r[2]) / 2; $y = $r[1] + 12; [L]::SetCursorPos([int]$x, [int]$y) | Out-Null; Start-Sleep -Milliseconds 250; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 60
    $tx = if ($x -lt $one.Width / 2) { $one.Width * 0.72 } else { $one.Width * 0.28 }
    foreach ($k in 1..30) { [L]::SetCursorPos([int]($x + ($tx - $x) * $k / 30), [int]($y + 160 * $k / 30)) | Out-Null; Start-Sleep -Milliseconds 20; if ($n -eq 1 -and $k -eq 18) { Picture "wall $label" } }
    [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1400
  }
  [L]::Go = $false; Start-Sleep -Milliseconds 100; $all = [L]::Log.ToArray(); $dark = @($all | Where-Object { [Math]::Abs($_[1] - $rest) -gt 25 }).Count
  "      ${label}: at rest $([int]$rest), looks $($all.Count), other than at rest $dark, darkest $(($all | ForEach-Object { $_[1] } | Measure-Object -Minimum).Minimum)"
  $script:dark = $dark; $script:all = $all
}
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force; $shell.MinimizeAll(); Start-Sleep 2
$exes = @(); if ($Old) { $exes += , @("before", $Old) }; $exes += , @("now", $Exe)
$ff = python -c "import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())"; & $ff -loglevel error -y -f lavfi -i "color=0xf2a090:s=1024x768:r=30:d=8,drawbox=x=300:y=0:w=90:h=768:color=0xc24d74:t=fill" -pix_fmt yuv420p -c:v libx264 "$PWD\city.mp4"; "film $((Get-Item "$PWD\city.mp4").Length)"
Window "A" 80 100 "Teal"; Window "B" 300 160 "Maroon"; Window "C" 500 120 "Navy"; Start-Sleep 1
foreach ($kind in $(if ($Only) { $Only -split "," } else { "still", "scene", "page", "film", "flip", "copy" })) {
  if ($kind -eq "page") { Page } elseif ($kind -eq "flip") { Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force; Player "yes" } elseif ($kind -eq "copy") { Get-Process mpv -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1; Player "no" }
  foreach ($e in $exes) {
    Start-It $e[1] $(if ($kind -eq "scene") { "datums light" } elseif ($kind -eq "film") { "video:$PWD\city.mp4" } else { "" })
    if ($Look -and $e[0] -eq "now") { foreach ($n in "A", "B", "C") { [L]::ShowWindow((Find $n), 7) | Out-Null }; Start-Sleep 2; Look-At $kind; Picture "wall $kind bare"; foreach ($n in "A", "B", "C") { [L]::ShowWindow((Find $n), 4) | Out-Null }; Start-Sleep 2 }
    Drag "$kind $($e[0])"
    if ($e[0] -eq "now") { Check ($dark -eq 0 -and $all.Count -gt 50) "$kind wallpaper: what lies behind moving windows stays as it is ($dark looks differ)" }
    Quit
  }
}
"$fails failed"; if ($fails) { exit 1 }
