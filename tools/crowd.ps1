# Many windows of real programs under tiling, one after another, on three sizes of screen: none lies half over another.
# Where the screen is too small for the least sizes the programs keep to, two share one place, one wholly behind the other.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Collections.Generic; using System.Text; using System.Runtime.InteropServices;
public static class M {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr h, int i);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int n);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int r, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, byte[] m, IntPtr h, uint f, IntPtr l);
  public static int Size(string d, int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsExW(d, m, IntPtr.Zero, 1, IntPtr.Zero); }
  // Every ordinary window on this screen, by the edges that are seen: "l t r b title".
  public static string[] All(int l, int t, int r, int b) { var o = new List<string>(); EnumWindows((h, p) => { if (!IsWindowVisible(h) || IsIconic(h) || (GetWindowLongW(h, -16) & 0x00C00000) != 0x00C00000 || (GetWindowLongW(h, -20) & 0x80) != 0) return true; int c; DwmGetWindowAttribute(h, 14, out c, 4); if (c != 0) return true; R x; DwmGetWindowAttribute(h, 9, out x, 16); var s = new StringBuilder(99); GetClassNameW(h, s, 99); if (s.ToString().StartsWith("Dockt")) return true; var n = new StringBuilder(60); GetWindowTextW(h, n, 60); int mx = (x.l + x.r) / 2, my = (x.t + x.b) / 2; if (mx >= l && mx < r && my >= t && my < b) o.Add(x.l + " " + x.t + " " + x.r + " " + x.b + " " + (n.Length > 0 ? n.ToString() : s.ToString())); return true; }, IntPtr.Zero); return o.ToArray(); }
}
"@
if (-not [M]::SetProcessDpiAwarenessContext([IntPtr]-4)) { [M]::SetProcessDPIAware() | Out-Null }
. "$PSScriptRoot\second.ps1"
$nul = [NullString]::Value; $none = [IntPtr]::Zero; $script:fails = 0; $jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
function Form($n, $least, $fixed) { $f = "$PWD\crowd-$n.ps1"; [IO.File]::WriteAllText($f, "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$f = New-Object Windows.Forms.Form; `$f.Text = '$n'; `$f.StartPosition = 'Manual'; `$f.Location = New-Object Drawing.Point $($at.Left + 200), $($at.Top + 200); `$f.ClientSize = New-Object Drawing.Size 700, 500; `$f.MinimumSize = New-Object Drawing.Size $least; if ($fixed) { `$f.FormBorderStyle = 'FixedSingle'; `$f.MaximizeBox = `$false; `$f.ClientSize = New-Object Drawing.Size 420, 300 }; `$f.BackColor = 'SteelBlue'; [void]`$f.ShowDialog()"); Start-Process powershell "-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", $f -PassThru }
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
function Say($name) { $shot = New-Object Drawing.Bitmap $at.Width, $at.Height; $g = [Drawing.Graphics]::FromImage($shot); $g.CopyFromScreen($at.Left, $at.Top, 0, 0, $shot.Size); $s = New-Object Drawing.Bitmap $shot, 1600, ([int](1600 * $at.Height / $at.Width)); $m = New-Object IO.MemoryStream; $s.Save($m, $jpeg, $null); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace '(..)', '$1.'); $g.Dispose(); $shot.Dispose(); $s.Dispose() }
foreach ($size in @(1920, 1080), @(2560, 1440), @(5120, 1440)) {
  "size: $([M]::Size([Windows.Forms.Screen]::PrimaryScreen.DeviceName, 1920, 1080)) $([M]::Size($other.DeviceName, $size[0], $size[1]))"; Start-Sleep 5
  $code = [Windows.Forms.Screen].GetField("s_screens", "NonPublic,Static"); if ($code) { $code.SetValue($null, $null) }
  $at = ([Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | Select-Object -First 1).Bounds; if ($at.Width -ne $size[0]) { "FAILED  the screen did not become $($size -join 'x') but $at"; $script:fails++; continue }
  $env:DOCKT_FOLDER = "$PWD\crowd$($size[0])"; $env:KASHKOOL_STYLE = "$PWD\crowd-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ncursors=0`r`ntiling=1`r`ntile_used=1`r`n"); [M]::SetCursorPos($at.Left + 900, $at.Top + 500) | Out-Null; Start-Process $Exe; Start-Sleep 9; $own = @(); $count = 0
  $steps = { Form "One" "200, 150" '$false' }, { Form "Two" "200, 150" '$false' }, { Start-Process $edge "--app=https://example.com", "--user-data-dir=$PWD\edge-crowd", "--no-first-run", "--no-default-browser-check", "--window-position=$($at.Left + 200),$($at.Top + 150)" }, { Start-Process notepad -PassThru }, { Start-Process explorer "C:\Windows" }, { Form "Wide" "640, 300" '$false' }, { Form "Fixed" "200, 150" '$true' }, { Start-Process mspaint -PassThru -ErrorAction SilentlyContinue }, { Form "Nine" "200, 150" '$false' }, { Form "Ten" "200, 150" '$false' }, { Form "Eleven" "200, 150" '$false' }, { Form "Twelve" "200, 150" '$false' }
  foreach ($step in $steps) { [M]::SetCursorPos($at.Left + 900, $at.Top + 500) | Out-Null; $p = & $step; if ($p) { $own += $p }; Start-Sleep 5; $count++
    # A program can take long to open: what lies wrong has to lie so once more a little later.
    foreach ($look in 1..3) {
    $all = [M]::All($at.Left, $at.Top, $at.Right, $at.Bottom) | ForEach-Object { $v = $_ -split ' ', 5; [pscustomobject]@{ l = [int]$v[0]; t = [int]$v[1]; r = [int]$v[2]; b = [int]$v[3]; name = $v[4] } }; $all = @($all | Where-Object { $_.name -ne "Fixed" }); $half = @(); $shared = @()
    for ($i = 0; $i -lt $all.Count; $i++) { for ($k = $i + 1; $k -lt $all.Count; $k++) { $a = $all[$i]; $b = $all[$k]; $w = [Math]::Min($a.r, $b.r) - [Math]::Max($a.l, $b.l); $h = [Math]::Min($a.b, $b.b) - [Math]::Max($a.t, $b.t); if ($w -le 2 -or $h -le 2) { continue }
      # The front one comes first: what lies behind it is covered wholly, or it is not a shared place.
      if ($b.l -ge $a.l - 2 -and $b.t -ge $a.t - 2 -and $b.r -le $a.r + 2 -and $b.b -le $a.b + 2) { $shared += "$($b.name) behind $($a.name)" } else { $half += "$($a.name) over $($b.name) by ${w}x$h" } } }
      if (-not $half) { break }; Start-Sleep 2 }
    $line = "$($size -join 'x'), $($all.Count) windows: $($half.Count) lie half over another ($($half -join '; ')), $($shared.Count) share a place ($($shared -join '; ')), the smallest $((($all | ForEach-Object { "$($_.r - $_.l)x$($_.b - $_.t)" }) | Sort-Object { [int]($_ -split 'x')[0] * [int]($_ -split 'x')[1] } | Select-Object -First 1))"
    if ($half) { "FAILED  $line"; $script:fails++; $all | ForEach-Object { "          $($_.l) $($_.t) $($_.r) $($_.b) $($_.name)" } } else { "ok      $line" }
    $small = @($all | Where-Object { $_.r - $_.l -lt 460 -or $_.b - $_.t -lt 300 }); if ($all.Count -le 6 -and $small) { "FAILED  as small as a stamp: $(($small | ForEach-Object { "$($_.name) $($_.r - $_.l)x$($_.b - $_.t)" }) -join '; ')"; $script:fails++ }
    if ($count -in 3, 6, 9, 12) { Say "$($size[0])-$count" } }
  # Dockt starts again, as after an update: every window keeps its place.
  function Places { [M]::All($at.Left, $at.Top, $at.Right, $at.Bottom) | ForEach-Object { $v = $_ -split ' ', 5; [pscustomobject]@{ v = [int[]]$v[0..3]; name = $v[4] } } }
  # And one that was taken out of the tiling by hand goes on lying where it was put.
  foreach ($k in 0x5B, 0x12, 0x4F) { [M]::keybd_event($k, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40 }; foreach ($k in 0x4F, 0x12, 0x5B) { [M]::keybd_event($k, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40 }; Start-Sleep 3; Say "$($size[0])-out"
  $stood = @(Places); [M]::PostMessageW([M]::FindWindowW("Dockt", $nul), 0x10, $none, $none) | Out-Null; Start-Sleep 4; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; $between = @(Places); Start-Process $Exe; Start-Sleep 10; $now = @(Places); $off = @()
  # One taken out by hand that hung over the lower edge may lie wholly on the screen afterwards: Windows lifts it.
  foreach ($s in $stood) { $far = ($now | Where-Object { $_.name -eq $s.name } | ForEach-Object { $n = $_; (0..3 | ForEach-Object { [Math]::Abs($n.v[$_] - $s.v[$_]) } | Measure-Object -Maximum).Maximum } | Measure-Object -Minimum).Minimum; $over = [Math]::Max(0, $s.v[3] - $at.Bottom); if ($null -eq $far -or $far -gt 4 + $over) { $off += "$($s.name) $($s.v -join ',') by $far" } }
  if ($off) { "FAILED  $($size -join 'x'): $($off.Count) of $($stood.Count) windows moved when Dockt started again: $($off -join '; ')"; $script:fails++; $between | ForEach-Object { "          between: $($_.v -join ',') $($_.name)" }; $now | ForEach-Object { "          now: $($_.v -join ',') $($_.name)" } } else { "ok      $($size -join 'x'): all $($stood.Count) windows stand where they stood when Dockt starts again" }
  Say "$($size[0])-again"
  [M]::PostMessageW([M]::FindWindowW("Dockt", $nul), 0x10, $none, $none) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; $own | ForEach-Object { Stop-Process $_.Id -Force -ErrorAction SilentlyContinue }; Get-Process notepad, mspaint, msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  $shell = New-Object -ComObject Shell.Application; $shell.Windows() | ForEach-Object { try { $_.Quit() } catch {} }; Start-Sleep 2
}
"$fails failed"; if ($fails) { exit 1 }
