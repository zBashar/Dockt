# What Windows says about the size of a window's picture, and where the picture's points lie: with the unseen edges, or without.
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
