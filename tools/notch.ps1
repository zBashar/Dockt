# The notch on a real desktop: a film of every picture it draws (time goes on by one sixtieth of a second for each), and stills.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string d, int n, byte[] m);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] m, uint f);
  public static int Size(int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsW(m, 0); }
}
"@
"size: $([L]::Size(1920, 1080))"; Start-Sleep 3
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; "screen $($screen.Width)x$($screen.Height)"
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
$q = New-Object Drawing.Imaging.EncoderParameters 1; $q.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 95L
$W = 1280; $H = 520; $X = [int](($screen.Width - $W) / 2)
$b = New-Object Drawing.Bitmap $W, $H; $g = [Drawing.Graphics]::FromImage($b)
function Say($name) { $g.CopyFromScreen($X, 0, 0, 0, $b.Size); $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $q); "LOOK $name " + [Convert]::ToBase64String($m.ToArray()) }
$env:DOCKT_FOLDER = "$PWD\own-notch"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"
New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE, "$PWD\film" | Out-Null
# A desktop of our own: soft colours, light at one side and dark at the other.
$d = New-Object Drawing.Bitmap 1920, 1080; $e = [Drawing.Graphics]::FromImage($d); $e.SmoothingMode = "AntiAlias"
$sky = New-Object Drawing.Drawing2D.LinearGradientBrush (New-Object Drawing.Point 0, 0), (New-Object Drawing.Point 700, 1080), ([Drawing.Color]::FromArgb(233, 139, 90)), ([Drawing.Color]::FromArgb(24, 32, 62)); $e.FillRectangle($sky, 0, 0, 1920, 1080)
foreach ($n in 0..2) { $points = @(New-Object Drawing.PointF 0, 1080) + (0..96 | ForEach-Object { New-Object Drawing.PointF ($_ * 20), (640 + 120 * $n + 60 * [Math]::Sin($_ / 15 + 2 * $n)) }) + @(New-Object Drawing.PointF 1920, 1080); $e.FillPolygon((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(70 + 40 * $n, 18, 16, 40))), [Drawing.PointF[]]$points) }
$d.Save("$PWD\wall.png"); [L]::SystemParametersInfoW(20, 0, "$PWD\wall.png", 3) | Out-Null
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" HideIcons 1 -Type DWord; Stop-Process -Name explorer -Force; Start-Sleep 6
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
function Bar { [L]::FindWindowW("Dockt", [NullString]::Value) }
function Notch { [L]::FindWindowW("DocktNotch", [NullString]::Value) }
function Start-Dockt($look, $more) { [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nlook=$look`r`ndock=1`r`nmore=date,weather`r`ntown=Riyadh`r`ncursors=0`r`n$more"); Start-Process $Exe; foreach ($n in 1..30) { Start-Sleep -Milliseconds 400; if ((Notch) -ne [IntPtr]::Zero) { break } }; Start-Sleep 5 }
function Stop-Dockt { [L]::PostMessageW((Bar), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; foreach ($n in 1..20) { Start-Sleep -Milliseconds 300; if (-not (Get-Process Dockt -ErrorAction SilentlyContinue)) { break } }; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; if (Test-Path "$env:DOCKT_FOLDER\crash.txt") { "FAIL crash: $(Get-Content "$env:DOCKT_FOLDER\crash.txt")"; Remove-Item "$env:DOCKT_FOLDER\crash.txt" } }
function State { $f = "$env:DOCKT_FOLDER\notch.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW((Notch), 0x8069, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; foreach ($n in 1..20) { Start-Sleep -Milliseconds 60; if (Test-Path $f) { break } }; Get-Content $f -ErrorAction SilentlyContinue }
function Check($ok, $what) { if ($ok) { "ok   $what" } else { "FAIL $what" } }
function Made($n) { [L]::PostMessageW((Bar), 0x8044, [IntPtr]$n, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 80 }
$middle = [int]($screen.Width / 2)
# ---- the film
$env:DOCKT_FILM = "1"; [L]::SetCursorPos(300, 800) | Out-Null; Start-Dockt "Island" "dark=1`r`n"; $n = Notch; Made 0
"window $n"; $done = 0; $spent = 0; $none = [IntPtr]::Zero
$plan = @{ 48 = { Made 1 }; 168 = { [L]::SetCursorPos($middle + 200, 60) }; 172 = { [L]::SetCursorPos($middle + 60, 30) }; 175 = { [L]::SetCursorPos($middle + 8, 18) }
  280 = { [L]::SetCursorPos(700, 190) }; 300 = { [L]::SetCursorPos(640, 210) }; 325 = { [L]::SetCursorPos(960, 230) }; 350 = { [L]::SetCursorPos(1420, 120) }; 380 = { [L]::SetCursorPos(1420, 700) }
  500 = { [L]::SetCursorPos($middle - 82, 20) }; 600 = { [L]::SetCursorPos($middle - 82, 600) }; 690 = { Made 0 }
  # Half way in and out again, and once more in: nothing may jump.
  820 = { [L]::SetCursorPos($middle, 18) }; 844 = { [L]::SetCursorPos($middle, 900) }; 878 = { [L]::SetCursorPos($middle, 18) }; 900 = { [L]::SetCursorPos($middle, 900) } }
foreach ($f in 0..1010) {
  if ($plan[$f]) { & $plan[$f] | Out-Null }
  $w = 16 + [int](($f % 3) -gt 0); $t = [Diagnostics.Stopwatch]::StartNew()
  [L]::SendMessageTimeoutW($n, 0x806A, [IntPtr]$w, $none, 0, 4000, [ref]$none) | Out-Null; $spent += $t.Elapsed.TotalMilliseconds; $none = [IntPtr]::Zero
  $g.CopyFromScreen($X, 0, 0, 0, $b.Size); $b.Save("$PWD\film\$('{0:d4}' -f $f).jpg", $jpeg, $q); $done++
  if ($f -in 100, 270, 330) { State | Select-Object -First 90 }
}
"frames $done, each $([int]($spent / $done)) ms"; Stop-Dockt; Remove-Item Env:\DOCKT_FILM
$ffmpeg = python -c "import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())"
& $ffmpeg -loglevel error -y -framerate 60 -i "$PWD\film\%04d.jpg" -c:v libx264 -preset slow -crf 15 -pix_fmt yuv420p "$PWD\film.mp4"
"FILM notch " + [Convert]::ToBase64String([IO.File]::ReadAllBytes("$PWD\film.mp4"))
# ---- as it is used: real time, a real mouse
[L]::SetCursorPos(300, 800) | Out-Null; Start-Dockt "Island" "dark=1`r`n"; Say "small"
$s = State; Check ($s -contains "through 1") "small, the mouse goes through it"
[L]::SetCursorPos($middle, 14) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1500; $s = State
Check (($s -match "^wants 1") -and ($s -match "^open 1\.0|^open 0\.99")) "the mouse on it opens it: $($s[0])"
Check ($s -contains "through 0") "open, it hears the mouse"; Say "open"
[L]::SetCursorPos(300, 800) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1600; $s = State
Check (($s -match "^wants 0") -and ($s -contains "through 1")) "away from it, it shuts: $($s[0])"; Stop-Dockt
foreach ($look in "Liquid", "Mac", "Frosted", "Kashkool", "Pure white", "GNOME") { Start-Dockt $look ""; Say "$look-small"; [L]::SetCursorPos($middle, 14) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 1700; Say "$look-open"; [L]::SetCursorPos(300, 800) | Out-Null; Stop-Dockt }
