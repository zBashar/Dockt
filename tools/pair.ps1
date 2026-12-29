# Two windows of ONE program in one small place of a layout, neither of which can be very narrow: both stay on the
# screen, and when the second is closed, hidden or put away the first glides back into all of the room at once.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int s);
  public static int[] Seen(IntPtr h) { R r; DwmGetWindowAttribute(h, 9, out r, 16); return new int[] { r.l, r.t, r.r, r.b }; }
}
"@
[L]::SetProcessDPIAware() | Out-Null; $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $wide = [int]($screen.Width * 0.33)
"screen $($screen.Width)x$($screen.Height), the pair is at least $wide wide"
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
function Say($name) { $b = New-Object Drawing.Bitmap $screen.Width, $screen.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose(); $s = New-Object Drawing.Bitmap $b, ([int]($screen.Width / 2)), ([int]($screen.Height / 2)); $m = New-Object IO.MemoryStream; $s.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg); "LOOK $name " + [Convert]::ToBase64String($m.ToArray()); $b.Dispose(); $s.Dispose() }
$code = @'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Name D -Namespace D -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();'; [D.D]::SetProcessDPIAware() | Out-Null
function New($name, $colour, $least, $x) { $f = New-Object Windows.Forms.Form; $f.Text = $name; $f.BackColor = $colour; $f.StartPosition = "Manual"; $f.Bounds = New-Object Drawing.Rectangle $x, 150, 640, 420; if ($least) { $f.MinimumSize = New-Object Drawing.Size WIDE, 200 }; $f }
$script:two = $null
if ("KIND" -eq "pair") {
  $a = New "Pair One" "DarkSlateGray" $true 900
  $t = New-Object Windows.Forms.Timer; $t.Interval = 60
  $t.Add_Tick({
    if (Test-Path "FOLDER\open") { Remove-Item "FOLDER\open"; $script:two = New "Pair Two" "SteelBlue" $true 1000; $script:two.Show() }
    if (Test-Path "FOLDER\hide") { Remove-Item "FOLDER\hide"; $script:two.Hide() }
  }); $t.Start(); [Windows.Forms.Application]::Run($a)
} else { [Windows.Forms.Application]::Run((New "KIND" "Maroon" $false 200)) }
'@
function Window($kind) { $c = $code -creplace "KIND", $kind -creplace "WIDE", "$wide" -creplace "FOLDER", "$PWD"; Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($c))) }
function Find($name) { [L]::FindWindowW([NullString]::Value, $name) }
function Until($what) { foreach ($n in 1..80) { if (& $what) { return }; Start-Sleep -Milliseconds 200 } }
Window "pair"; Until { (Find "Pair One") -ne [IntPtr]::Zero }; Start-Sleep 1; Window "Upper"; Until { (Find "Upper") -ne [IntPtr]::Zero }; Start-Sleep 1; Window "Left"; Until { (Find "Left") -ne [IntPtr]::Zero }; Start-Sleep 1
$env:DOCKT_QUIET = "1"; $env:KASHKOOL_STYLE = "$PWD\pair-style"; New-Item -ItemType Directory -Force $env:KASHKOOL_STYLE | Out-Null
$fails = 0; $check = $true
function Check($ok, $what) { if ($ok) { "ok      $what" } elseif ($check) { "FAILED  $what"; $script:fails++ } else { "was so  not: $what" } }
function At($name) { [L]::Seen((Find $name)) }
function Same($a, $b) { @(0..3 | Where-Object { [Math]::Abs($a[$_] - $b[$_]) -gt 3 }).Count -eq 0 }
function With($file, $what, $layouts) {
  foreach ($layout in $layouts) {
    $env:DOCKT_FOLDER = "$PWD\pair-$([Guid]::NewGuid().ToString('N').Substring(0, 6))"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
    [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndock=1`r`ntiling=1`r`nlayout=$layout`r`ntile_used=1`r`n"); Start-Process $file; Start-Sleep 8
    foreach ($way in "closed", "hidden", "put away", "closed", "closed") {
      $alone = At "Pair One"; [IO.File]::WriteAllText("$PWD\open", ""); Until { (Find "Pair Two") -ne [IntPtr]::Zero }; Start-Sleep 3
      $a = At "Pair One"; $b = At "Pair Two"; if ($way -eq "closed") { Say "$what-$layout-both" }
      Check ($a[0] -ge -2 -and $b[0] -ge -2 -and $a[2] -le $screen.Width + 2 -and $b[2] -le $screen.Width + 2) "$what, layout ${layout}: both on the screen: $a | $b"
      $over = [Math]::Min($a[2], $b[2]) - [Math]::Max($a[0], $b[0]); $under = [Math]::Min($a[3], $b[3]) - [Math]::Max($a[1], $b[1])
      Check ($over -le 2 -or $under -le 2) "and not over one another"
      if ($way -eq "closed") { [L]::PostMessageW((Find "Pair Two"), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null } elseif ($way -eq "hidden") { [IO.File]::WriteAllText("$PWD\hide", "") } else { [L]::ShowWindow((Find "Pair Two"), 6) | Out-Null }
      Start-Sleep -Milliseconds 1100; $now = At "Pair One"; Check (Same $now $alone) "the second ${way}: a second later the first has all of the room again: $now, before $alone"
      if ($way -eq "closed") { Say "$what-$layout-after" } else { [L]::PostMessageW((Find "Pair Two"), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 1 }
    }
    [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
  }
}
if ($Old -and (Test-Path $Old)) { $check = $false; With $Old "before" 0, 2; $check = $true }
With $Exe "now" 0, 2, 3, 6
"$fails failed"; exit $fails
