# The handle in the gap between two tiled windows: it comes when the mouse rests there, moves both edges, lets the two
# change places with one click, upright and lying, and goes again. The window in use wears a line.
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
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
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
function Form($n, $least, $fixed) { $f = "$PWD\swap-$n.ps1"; [IO.File]::WriteAllText($f, "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; `$f = New-Object Windows.Forms.Form; `$f.Text = '$n'; `$f.StartPosition = 'Manual'; `$f.Location = New-Object Drawing.Point $($at.Left + 200), $($at.Top + 200); `$f.ClientSize = New-Object Drawing.Size 700, 500; `$f.MinimumSize = New-Object Drawing.Size $least; if ($fixed) { `$f.FormBorderStyle = 'FixedSingle'; `$f.MaximizeBox = `$false; `$f.ClientSize = New-Object Drawing.Size 420, 300 }; `$f.BackColor = 'SteelBlue'; [void]`$f.ShowDialog()"); Start-Process powershell "-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File", $f -PassThru }
function Say($name) { $shot = New-Object Drawing.Bitmap $at.Width, $at.Height; $g = [Drawing.Graphics]::FromImage($shot); $g.CopyFromScreen($at.Left, $at.Top, 0, 0, $shot.Size); $s = New-Object Drawing.Bitmap $shot, 1600, ([int](1600 * $at.Height / $at.Width)); $m = New-Object IO.MemoryStream; $s.Save($m, $jpeg, $null); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace '(..)', '$1.'); $g.Dispose(); $shot.Dispose(); $s.Dispose() }

"size: $([M]::Size($other.DeviceName, 1920, 1080))"; Start-Sleep 4
function Check($good, $words) { if ($good) { "ok      $words" } else { "FAILED  $words"; $script:fails++ } }
$code = [Windows.Forms.Screen].GetField("s_screens", "NonPublic,Static"); if ($code) { $code.SetValue($null, $null) }
$at = ([Windows.Forms.Screen]::AllScreens | Where-Object Primary).Bounds
function Go($x, $y) { [M]::SetCursorPos($x, $y) | Out-Null; [M]::mouse_event(1, 0, 0, 0, $none) }
function State { $f = "$env:DOCKT_FOLDER\handle.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [M]::PostMessageW([M]::FindWindowW("DocktHandle", $nul), 0x8002, $none, $none) | Out-Null; Start-Sleep -Milliseconds 300; Get-Content $f -ErrorAction SilentlyContinue }
function Spots { $all = @{}; [M]::All($at.Left, $at.Top, $at.Right, $at.Bottom) | ForEach-Object { $v = $_ -split ' ', 5; $all[$v[4]] = @([int]$v[0], [int]$v[1], [int]$v[2], [int]$v[3]) }; $all }
function Tell($r) { ($r.Keys | Sort-Object | ForEach-Object { "$_ $($r[$_] -join ',')" }) -join "; " }
foreach ($look in "Mac", "Kashkool", "Liquid Glass") {
  $env:DOCKT_FOLDER = "$PWD\swap-$($look -replace ' ')"; $env:KASHKOOL_STYLE = "$PWD\swap-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=$look`r`ndark=1`r`ndock=1`r`ncursors=0`r`ntiling=1`r`ntile_used=1`r`ntile_line=2`r`n$(if ($look -eq "Liquid Glass") { "tile_pads=0:8,8,8,8,8`r`n" })"); Go 300 900; Start-Process $Exe; Start-Sleep 9
  $own = @(); foreach ($n in "One", "Two", "Three") { $own += Form $n "200, 150" '$false'; Start-Sleep 5 }
  $r = Spots; "$look first: $(Tell $r)"; $names = @($r.Keys)
  # The upright gap: beside the window that reaches from the top to the foot.
  $left = $names | Sort-Object { $r[$_][0] } | Select-Object -First 1; $right = $names | Where-Object { $_ -ne $left } | Sort-Object { $r[$_][1] } | Select-Object -First 1; $low = $names | Where-Object { $_ -notin $left, $right } | Select-Object -First 1
  $x = [int](($r[$left][2] + $r[$right][0]) / 2); $y = [int](($r[$right][1] + $r[$right][3]) / 2); Go ($x - 200) $y; Start-Sleep -Milliseconds 300; Check ("$(State)" -match "gap None") "${look}: over a window there is no handle"
  # In a gap of 8 points, and three points beside it.
  if ($look -eq "Liquid Glass") { Check ([Math]::Abs($r[$left][0] - $r[$right][2]) -le 9 -or [Math]::Abs($r[$right][0] - $r[$left][2]) -le 9) "the gap is a narrow one"; $x += 7 }
  Go $x $y; Start-Sleep -Milliseconds 900; $s = State; Check ("$s" -match "upright: true" -and "$s" -match "there 1.00") "${look}: in the gap it comes: $s"; Say "$look-comes"
  $h = ($s -match "^at ") -split " "; Go ([int](([int]$h[1] + [int]$h[3]) / 2)) ([int]$h[4] - 14); Start-Sleep -Milliseconds 600; $s = State; Check ("$s" -match "Swap" -and "$s" -match "lit 1.00") "${look}: on the button both light up: $s"; Say "$look-swap"
  [M]::mouse_event(2, 0, 0, 0, $none); [M]::mouse_event(4, 0, 0, 0, $none); Start-Sleep -Milliseconds 250; Say "$look-swapping"; Go 300 1000; Start-Sleep 2; $n = Spots; Check (($n[$left] -join ",") -eq ($r[$right] -join ",") -and ($n[$right] -join ",") -eq ($r[$left] -join ",") -and ($n[$low] -join ",") -eq ($r[$low] -join ",")) "${look}: they changed places: $(Tell $n)"
  Check ("$(State)" -match "gap None") "${look}: and the handle is gone"
  # The bar.
  Go $x $y; Start-Sleep -Milliseconds 900; [M]::mouse_event(2, 0, 0, 0, $none); for ($k = 1; $k -le 30; $k++) { Go ($x - $k * 6) $y; Start-Sleep -Milliseconds 16 }; Say "$look-pulled"; Start-Sleep -Milliseconds 300; [M]::mouse_event(4, 0, 0, 0, $none); Start-Sleep 2; $m = Spots
  Check ([Math]::Abs($m[$right][2] - ($n[$right][2] - 180)) -le 8 -and [Math]::Abs($m[$left][0] - ($n[$left][0] - 180)) -le 8 -and $m[$left][0] - $m[$right][2] -eq $n[$left][0] - $n[$right][2]) "${look}: the bar moved both edges and the gap is as it was: $(Tell $m)"
  # The lying gap, between the two on the right.
  $x = [int](($m[$left][0] + $m[$left][2]) / 2); $y = [int](($m[$left][3] + $m[$low][1]) / 2); Go $x $y; Start-Sleep -Milliseconds 900; $s = State; Check ("$s" -match "upright: false") "${look}: the lying gap has one too: $s"
  $h = ($s -match "^at ") -split " "; Go ([int]$h[3] - 14) ([int](([int]$h[2] + [int]$h[4]) / 2)); Start-Sleep -Milliseconds 600; Say "$look-lying"; [M]::mouse_event(2, 0, 0, 0, $none); [M]::mouse_event(4, 0, 0, 0, $none); Go 300 1000; Start-Sleep 2; $k = Spots
  Check (($k[$left] -join ",") -eq ($m[$low] -join ",") -and ($k[$low] -join ",") -eq ($m[$left] -join ",")) "${look}: they changed places: $(Tell $k)"; Check ("$(State)" -match "lined [1-9]") "${look}: the window in use wears the line"
  [M]::PostMessageW([M]::FindWindowW("Dockt", $nul), 0x10, $none, $none) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; $own | ForEach-Object { Stop-Process $_.Id -Force -ErrorAction SilentlyContinue }; Start-Sleep 1
}
"$fails failed"; if ($fails) { exit 1 }
