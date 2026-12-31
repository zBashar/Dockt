# What Windows says about the size of a window's picture, and where the picture's points lie: with the unseen edges, or without.
param([string]$Exe = "", [string]$Old = "")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class S {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] public struct Z { public int x, y; }
  [StructLayout(LayoutKind.Sequential)] public struct P { public uint f; public R to, from; public byte o; public int seen, client; }
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out R v, int s);
  [DllImport("dwmapi.dll")] public static extern int DwmRegisterThumbnail(IntPtr on, IntPtr of, out IntPtr t);
  [DllImport("dwmapi.dll")] public static extern int DwmQueryThumbnailSourceSize(IntPtr t, out Z z);
  [DllImport("dwmapi.dll")] public static extern int DwmUpdateThumbnailProperties(IntPtr t, ref P p);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  // The hand: takes a window, moves it a little to and fro, and lets go.
  public static bool Holds; public static void Carry(int x, int y) { Holds = true; new System.Threading.Thread(() => { SetCursorPos(x, y); System.Threading.Thread.Sleep(300); mouse_event(2, 0, 0, 0, IntPtr.Zero); for (int i = 0; i < 90; i++) { System.Threading.Thread.Sleep(16); SetCursorPos(x + (int)(40 * Math.Sin(i / 9.0)), y + i / 3); } mouse_event(4, 0, 0, 0, IntPtr.Zero); System.Threading.Thread.Sleep(900); Holds = false; }).Start(); }
  public static string Say(R r) { return r.l + "," + r.t + "," + r.r + "," + r.b + " (" + (r.r - r.l) + " x " + (r.b - r.t) + ")"; }
}
"@
[void][S]::SetProcessDpiAwarenessContext([IntPtr]-4)
function Wait($ms) { $until = [DateTime]::Now.AddMilliseconds($ms); while ([DateTime]::Now -lt $until) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 15 } }
$on = New-Object Windows.Forms.Form -Property @{ FormBorderStyle = "None"; StartPosition = "Manual"; BackColor = "Black"; TopMost = $true; ShowInTaskbar = $false }
$on.Bounds = New-Object Drawing.Rectangle 0, 0, 500, 400; $on.Show()
# The columns and rows of its content are told by their colour: red counts across, green counts down.
$w = 520; $t = 360; $map = New-Object Drawing.Bitmap $w, $t
for ($x = 0; $x -lt $w; $x += 1) { $pen = [Drawing.Color]::FromArgb([math]::Floor($x / 2) % 256, 0, 200); for ($y = 0; $y -lt $t; $y += 1) { $map.SetPixel($x, $y, [Drawing.Color]::FromArgb($pen.R, [math]::Floor($y / 2) % 256, 200)) } }
$own = New-Object Windows.Forms.Form -Property @{ Text = "Pattern"; StartPosition = "Manual"; BackgroundImage = $map; BackgroundImageLayout = "None" }
$own.Location = New-Object Drawing.Point 520, 60; $own.ClientSize = New-Object Drawing.Size $w, $t; $own.Show()
$edge = Start-Process "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe" "--no-first-run --user-data-dir=$env:TEMP\edge --app=data:text/html,<title>one</title>two --window-size=836,592 --window-position=100,100" -PassThru
$pad = Start-Process notepad -PassThru
Wait 9000
$all = @(, @("pattern", $own.Handle)) + @(Get-Process msedge, notepad -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0 | ForEach-Object { , @($_.ProcessName, $_.MainWindowHandle) })
foreach ($one in $all) {
  $h = $one[1]; $r = New-Object S+R; $e = New-Object S+R; $z = New-Object S+Z; $k = [IntPtr]::Zero
  [void][S]::GetWindowRect($h, [ref]$r); [void][S]::DwmGetWindowAttribute($h, 9, [ref]$e, 16)
  [void][S]::DwmRegisterThumbnail($on.Handle, $h, [ref]$k); [void][S]::DwmQueryThumbnailSourceSize($k, [ref]$z)
  "$($one[0]): own $([S]::Say($r)) seen $([S]::Say($e)) picture $($z.x) x $($z.y) dpi $([S]::GetDpiForWindow($h))"
  if ($one[0] -ne "pattern") { continue }
  $c = $own.PointToScreen((New-Object Drawing.Point 0, 0)); "its content begins at $($c.X), $($c.Y): $($c.X - $r.l), $($c.Y - $r.t) in its own rectangle, $($c.X - $e.l), $($c.Y - $e.t) in the seen one"
  $shot = New-Object Drawing.Bitmap 500, 400; $g = [Drawing.Graphics]::FromImage($shot)
  foreach ($from in @(@(100, 100, 300, 300), @(0, 0, 200, 200), @(($z.x - 200), ($z.y - 200), $z.x, $z.y), @(($r.r - $r.l - 200), ($r.b - $r.t - 200), ($r.r - $r.l), ($r.b - $r.t)))) {
    $p = New-Object S+P; $p.f = 1 + 2 + 4 + 8 + 16; $p.o = 255; $p.seen = 1; $p.client = 0
    $to = New-Object S+R; $to.r = 200; $to.b = 200; $p.to = $to
    $f = New-Object S+R; $f.l = $from[0]; $f.t = $from[1]; $f.r = $from[2]; $f.b = $from[3]; $p.from = $f
    $ok = [S]::DwmUpdateThumbnailProperties($k, [ref]$p); Wait 500; $g.CopyFromScreen(0, 0, 0, 0, $shot.Size)
    "from $($from -join ','): $ok; at 50,50 $($shot.GetPixel(50, 50)); at 150,150 $($shot.GetPixel(150, 150)); at 190,190 $($shot.GetPixel(190, 190)); at 199,199 $($shot.GetPixel(199, 199))"
  }
}

if (-not $Exe) { exit 0 }
# A window that stays where it is while its neighbour is carried: nothing inside it may move, not by a point.
$on.Close(); Get-Process msedge, notepad -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; $own.Close(); (New-Object -ComObject Shell.Application).MinimizeAll(); Wait 1500
function Program($name, $x) { $f = "$PWD\$name.ps1"; [IO.File]::WriteAllText($f, "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$b = New-Object Drawing.Bitmap 64, 64; `$g = [Drawing.Graphics]::FromImage(`$b); `$g.Clear('White'); `$g.FillRectangle([Drawing.Brushes]::Navy, 0, 0, 32, 32); `$g.FillRectangle([Drawing.Brushes]::Navy, 32, 32, 32, 32); `$f = New-Object Windows.Forms.Form -Property @{ Text = '$name'; StartPosition = 'Manual'; BackgroundImage = `$b }; `$f.Bounds = New-Object Drawing.Rectangle $x, 120, 420, 400; [Windows.Forms.Application]::Run(`$f)"); Start-Process powershell "-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", $f -PassThru }
$fails = 0; $nul = [NullString]::Value
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
foreach ($turn in @(@($Old, "before"), @($Exe, "now")) | Where-Object { $_[0] }) {
  $two = @((Program "Stays" 60), (Program "Goes" 520)); Wait 5000
  $env:DOCKT_FOLDER = "$PWD\size-$($turn[1])"; $env:KASHKOOL_STYLE = "$PWD\size-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ncursors=0`r`ntiling=1`r`nlayout=0`r`ntile_used=1`r`n"); Start-Process $turn[0]; Wait 11000
  $a = New-Object S+R; $b = New-Object S+R; [void][S]::DwmGetWindowAttribute([S]::FindWindowW($nul, "Stays"), 9, [ref]$a, 16); [void][S]::DwmGetWindowAttribute([S]::FindWindowW($nul, "Goes"), 9, [ref]$b, 16)
  "$($turn[1]): stays $([S]::Say($a)), goes $([S]::Say($b))"
  $wide = [math]::Min($a.r, $b.l) - $a.l - 24; if ($b.l -lt $a.l) { $wide = $a.r - $a.l - 24 }; $tall = $a.b - $a.t - 70; $in = 12; if ($b.l -lt $a.l) { $in = 60; $wide -= 60 } else { $wide -= 48 }
  $shot = New-Object Drawing.Bitmap $wide, $tall; $g = [Drawing.Graphics]::FromImage($shot)
  function Take { $g.CopyFromScreen($a.l + $in, $a.t + 50, 0, 0, $shot.Size); $d = $shot.LockBits((New-Object Drawing.Rectangle 0, 0, $wide, $tall), 1, "Format32bppRgb"); $o = New-Object byte[] ($d.Stride * $tall); [Runtime.InteropServices.Marshal]::Copy($d.Scan0, $o, 0, $o.Length); $shot.UnlockBits($d); , $o }
  $rest = Take; $worst = 0; $looks = 0; $covered = 0
  [S]::Carry(($b.l + 150), ($b.t + 14))
  while ([S]::Holds) {
    $now = Take; $looks++; $n = 0; $all = 0
    for ($i = 0; $i -lt $rest.Length; $i += 4 * 211) { $all++; if ([math]::Abs($rest[$i + 2] - $now[$i + 2]) -gt 60) { $n++ } }
    $n = [int](1000 * $n / $all); if ($n -gt $worst) { $worst = $n }
    $c = New-Object S+R; [void][S]::DwmGetWindowAttribute([S]::FindWindowW($nul, "Goes"), 9, [ref]$c, 16); if ($c.l -ne $b.l) { $covered++ }
  }
  $line = "$($turn[1]): $worst thousandths of the window that stays differ at worst, $looks looks, the other seen on its way in $covered"
  if ($worst -le 4 -and $looks -gt 10) { "ok      $line" } elseif ($turn[1] -eq "now") { "FAILED  $line"; $fails++ } else { "        $line" }
  $g.Dispose(); [void][S]::PostMessageW([S]::FindWindowW("Dockt", $nul), 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Wait 3000; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; $two | ForEach-Object { Stop-Process $_.Id -Force -ErrorAction SilentlyContinue }; Wait 1000
}
# The style Clear: over the desktop one looks through the notch and the search, over a page full of words hardly at all.
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Look($name) { $p = New-Object Drawing.Bitmap 1400, 700; $g = [Drawing.Graphics]::FromImage($p); $w = [Windows.Forms.Screen]::PrimaryScreen.Bounds.Width; $g.CopyFromScreen([int](($w - 1400) / 2), 0, 0, 0, $p.Size); $m = New-Object IO.MemoryStream; $p.Save($m, $jpeg, $null); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace "(.{40})", '$1.'); $g.Dispose(); $p.Dispose() }
$key = Add-Type -PassThru -Name Key -Namespace Own -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);'
function Tap($k) { $key::keybd_event($k, 0, 0, [UIntPtr]::Zero); $key::keybd_event($k, 0, 2, [UIntPtr]::Zero) }
$f = "$PWD\words.ps1"; [IO.File]::WriteAllText($f, "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$f = New-Object Windows.Forms.Form -Property @{ Text = 'Words'; WindowState = 'Maximized'; BackColor = 'Black'; ForeColor = 'White' }; `$l = New-Object Windows.Forms.Label -Property @{ Dock = 'Fill'; Font = (New-Object Drawing.Font 'Segoe UI', 16); Text = ((1..30 | ForEach-Object { 'DUNE coffee house, line ' + `$_ + '. The new menus come before the week ends, and the cups are ready to be seen by everybody who walks in.' }) -join [Environment]::NewLine) }; `$f.Controls.Add(`$l); [Windows.Forms.Application]::Run(`$f)")
foreach ($dark in 1, 0) {
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Clear`r`ndark=$dark`r`ndock=1`r`ncursors=0`r`ntile_used=1`r`n"); $mid = [int]([Windows.Forms.Screen]::PrimaryScreen.Bounds.Width / 2)
  foreach ($under in "desktop", "page") {
    $page = if ($under -eq "page") { Start-Process powershell "-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", $f -PassThru } else { $null }
    if ($under -eq "desktop") { (New-Object -ComObject Shell.Application).MinimizeAll() }
    Wait 4000; Start-Process $Exe; Wait 9000
    [void][S]::SetCursorPos($mid, 300); Wait 300; [void][S]::SetCursorPos($mid, 14); Wait 300; [void][S]::SetCursorPos(($mid + 4), 16); Wait 2500; Look "clear-$dark-$under-notch"
    [void][S]::SetCursorPos(30, 700); Wait 2500; Tap 0x5B; Wait 2500; [Windows.Forms.SendKeys]::SendWait("set"); Wait 2500; Look "clear-$dark-$under-search"; Tap 0x1B; Tap 0x1B; Wait 800
    [void][S]::PostMessageW([S]::FindWindowW("Dockt", $nul), 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Wait 3000; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; if ($page) { Stop-Process $page.Id -Force }; Wait 800
  }
}
"$fails failed"; if ($fails) { exit 1 }
