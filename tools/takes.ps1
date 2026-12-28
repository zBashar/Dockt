# Takes for the launch video: Dockt draws its own film, one picture for each sixtieth of a second, at 150 %. The screen of
# the machine stands for the middle of a wider one, once its upper part and once its foot with the dock.
param([string]$Exe = ".\Dockt.exe", [string]$Pictures = ".")
$ErrorActionPreference = "Continue"
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] public static extern uint GetDpiForSystem();
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] public static extern bool Scale(uint a, int b, IntPtr c, uint d);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] m, uint f);
  public static int Size(int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsW(m, 0); }
}
"@
"aware $([L]::SetProcessDpiAwarenessContext([IntPtr](-4)))"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
"size $([L]::Size(1920, 1080))"; Start-Sleep 3
"scale $([L]::Scale(0x9F, 2, [IntPtr]::Zero, 1))"; Start-Sleep 5
$env:DOCKT_FOLDER = "$PWD\own-takes"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; $env:USERNAME = "Layla"; $env:DOCKT_CLOCK = "21:41"
$out = "$PWD\takes"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE, $out, "$PWD\film" | Out-Null
# The wallpaper as it is: Windows would press it to a JPEG of 85 %.
Set-ItemProperty "HKCU:\Control Panel\Desktop" JPEGImportQuality 100 -Type DWord
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" AppsUseLightTheme 0 -Type DWord
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" HideIcons 1 -Type DWord; Stop-Process -Name explorer -Force; Start-Sleep 8
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
function Wall($name) { [L]::SystemParametersInfoW(20, 0, (Resolve-Path "$Pictures\$name.png").Path, 3) | Out-Null; Start-Sleep 3 }
# A window of the machine's own that comes at its start: about its paging file.
function Tidy { Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance, SystemPropertiesComputerName -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Get-Process | Where-Object { $_.MainWindowTitle -eq "System Properties" } | Stop-Process -Force -ErrorAction SilentlyContinue }
function Bar { [L]::FindWindowW("Dockt", [NullString]::Value) }
function Notch { [L]::FindWindowW("DocktNotch", [NullString]::Value) }
function Start-Window { [L]::FindWindowW("DocktFind", [NullString]::Value) }
function Toggle { [L]::PostMessageW((Start-Window), 0x801E, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 400 }
function Key($k) { [L]::keybd_event($k, 0, 0, [UIntPtr]::Zero); [L]::keybd_event($k, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 150 }
function Tell($what, $with = 0) { [L]::PostMessageW((Bar), 0x8044, [IntPtr]$what, [IntPtr]$with) | Out-Null; Start-Sleep -Milliseconds 80 }
function At($x, $y) { [L]::SetCursorPos($x, $y) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero) }
function State { $f = "$env:DOCKT_FOLDER\notch.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW((Notch), 0x8069, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; foreach ($n in 1..20) { Start-Sleep -Milliseconds 60; if (Test-Path $f) { break } }; Get-Content $f -ErrorAction SilentlyContinue }
function Zone($hit) { $z = (State) -match "zone .* $([regex]::Escape($hit))$" | Select-Object -Last 1; if ($z) { $n = $z -split " "; [int](([int]$n[1] + [int]$n[3]) / 2); [int](([int]$n[2] + [int]$n[4]) / 2) } }
function Start-Dockt($look, $dark) { [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nlook=$look`r`ndark=$dark`r`ndock=1`r`nmore=date,weather`r`ntown=Riyadh`r`ncursors=0`r`n"); Start-Process $Exe; foreach ($n in 1..30) { Start-Sleep -Milliseconds 400; if ((Notch) -ne [IntPtr]::Zero) { break } }; Start-Sleep 9; Tidy }
function Stop-Dockt { [L]::PostMessageW((Bar), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; foreach ($n in 1..20) { Start-Sleep -Milliseconds 300; if (-not (Get-Process Dockt -ErrorAction SilentlyContinue)) { break } }; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force }
function Undocked { [L]::ShowWindow([L]::FindWindowW("DocktDock", [NullString]::Value), 0) | Out-Null }
$b = New-Object Drawing.Bitmap 1920, 1080, ([Drawing.Imaging.PixelFormat]::Format24bppRgb); $g = [Drawing.Graphics]::FromImage($b)
function See($name) { $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$out\$name.png", [Drawing.Imaging.ImageFormat]::Png) }
# Our own tools as programs of this machine: an empty program each, with its own sign, and a place in the start menu.
$shell = New-Object -ComObject WScript.Shell
foreach ($n in "Kept", "Snipt", "Typt") {
  $d = "$env:ProgramFiles\$n"; New-Item -ItemType Directory -Force $d | Out-Null; $ico = (Resolve-Path "$Pictures\$n.ico").Path
  powershell -NoProfile -Command "`$c = New-Object Microsoft.CSharp.CSharpCodeProvider; `$p = New-Object System.CodeDom.Compiler.CompilerParameters; `$p.GenerateExecutable = `$true; `$p.OutputAssembly = '$d\$n.exe'; `$p.CompilerOptions = '/target:winexe /win32icon:$ico'; `$r = `$c.CompileAssemblyFromSource(`$p, 'public class P { public static void Main() {} }'); `$r.Errors"
  $l = $shell.CreateShortcut("$env:ProgramData\Microsoft\Windows\Start Menu\Programs\$n.lnk"); $l.TargetPath = "$d\$n.exe"; $l.Save(); "$n $(Test-Path "$d\$n.exe")"
}
Start-Sleep 4
$known = Get-StartApps; $pins = foreach ($n in "Kept", "Snipt", "Typt", "Settings", "Terminal", "File Explorer", "Calculator", "Notepad", "Photos", "Paint", "Clock", "Microsoft Edge", "Snipping Tool", "Character Map", "Control Panel", "Task Manager", "WordPad", "Magnifier", "Remote Desktop Connection", "Windows Media Player Legacy", "Steps Recorder") { $known | Where-Object Name -eq $n | Select-Object -First 1 | ForEach-Object { "shell:AppsFolder\$($_.AppID)" } }
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\brought.txt", "0"); [IO.File]::WriteAllLines("$env:DOCKT_FOLDER\menu.txt", [string[]]$pins); "on the menu: $($pins.Count) $($pins -join ' | ')"
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
[IO.File]::WriteAllLines("$env:DOCKT_FOLDER\pins.txt", [string[]]@("Kept", "Snipt", "Typt" | ForEach-Object { $f = "$env:ProgramFiles\$_\$_.exe"; "$($f.ToLower())`t$_`t$f" }) + "$($edge.ToLower())`tMicrosoft Edge`t$edge")
$ffmpeg = python -c "import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())"

# ---- the stills: the open board and, on the foot of the same desktop, the dock
$looks = @("Windows", 1), @("Liquid Glass", 1), @("Clear", 1), @("Linux", 1), @("Frosted", 1), @("Mac", 0), @("Aero", 0), @("Kashkool", 0)
At 100 1000
foreach ($part in "top", "foot") {
  Wall "full-$part"; if ($part -eq "top") { See "wall-top" } else { See "wall-foot" }
  foreach ($l in $looks) {
    Start-Dockt $l[0] $l[1]; Tell 1; Start-Sleep 2; $name = $l[0] -replace " ", "-"
    if ($part -eq "top") { "$name dpi $([L]::GetDpiForWindow((Notch)))"; Undocked; See "small-$name"; At 960 20; Start-Sleep 2; Undocked; See "board-$name"; At 100 1000; Start-Sleep 1 } else { See "dock-$name" }
    Stop-Dockt
  }
}
Wall "empty-foot"; See "wall-empty-foot"; Start-Dockt "Liquid Glass" 1; See "dock-empty"; Stop-Dockt
Wall "empty-top"; See "wall-empty-top"; Start-Dockt "Liquid Glass" 1; Undocked; Tell 1; Start-Sleep 2; See "small-empty"; Stop-Dockt

# ---- the takes
Wall "full-top"; $env:DOCKT_FILM = "1"; $none = [IntPtr]::Zero
function Take($name, $frames, $song, $plan) {
  Start-Dockt "Liquid Glass" 1; Undocked; $n = Notch; $start = Start-Window; Tell $song
  Get-ChildItem "$PWD\film" | Remove-Item -Force
  foreach ($f in -150..$frames) {
    if ($f -ge 0 -and $plan[$f]) { & $plan[$f] | Out-Null }
    if ($f % 40 -eq 0) { Undocked }
    [L]::SendMessageTimeoutW($n, 0x806A, [IntPtr](16 + [int]([Math]::Abs($f) % 3 -gt 0)), $none, 0, 4000, [ref]$none) | Out-Null; $none = [IntPtr]::Zero
    [L]::SendMessageTimeoutW($start, 0x8024, [IntPtr]::Zero, $none, 0, 4000, [ref]$none) | Out-Null; $none = [IntPtr]::Zero
    if ($f -ge 0) { $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\film\$('{0:d4}' -f $f).bmp", [Drawing.Imaging.ImageFormat]::Bmp) }
  }
  & $ffmpeg -loglevel error -y -framerate 60 -i "$PWD\film\%04d.bmp" -c:v libx264 -preset fast -crf 4 -pix_fmt yuv444p "$out\$name.mp4"
  "$name $((Get-Item "$out\$name.mp4").Length)"; Stop-Dockt; At 100 1000
}
$script:to = @{}
Take "1 music" 270 0 @{ 60 = { Tell 1 } }
Take "2 board" 560 1 @{ 60 = { At 962 20 }; 118 = { foreach ($h in "Part(0)", "Moon", "Part(2)", "Day(12)") { $script:to[$h] = Zone $h } }
  130 = { $a = $to["Part(0)"]; At $a[0] $a[1] }; 160 = { $a = $to["Moon"]; At $a[0] $a[1] }; 190 = { $a = $to["Part(2)"]; At $a[0] $a[1] }; 220 = { $a = $to["Day(12)"]; At $a[0] $a[1] }; 262 = { At 960 1040 } }
"pointer: $(($to.Keys | ForEach-Object { "$_ $($to[$_] -join ',')" }) -join '; ')"
Take "3 start" 420 0 @{ 60 = { Toggle }; 130 = { Key 0x50 }; 142 = { Key 0x41 }; 230 = { Toggle } }
Take "4 volume and notification" 640 0 @{ 60 = { Tell 13 80 }; 90 = { Tell 13 72 }; 97 = { Tell 13 64 }; 104 = { Tell 13 56 }; 175 = { Tell 12 } }
# Everything into the log as well: from there it can be read wherever the store of the pictures cannot.
foreach ($f in Get-ChildItem $out) { "TAKE $($f.Name -replace ' ', '_') " + [Convert]::ToBase64String([IO.File]::ReadAllBytes($f.FullName)) }
exit 0
